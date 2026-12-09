# 115 — Fișiere de sute de MB (și mai mari), deschise și folosite fără să se simtă

Cerut 2026-12-03, reluat 2026-12-05. E mare: o felie nouă a editorului, făcută pe pași, fiecare
cu măsurătorile lui înainte și după.

## Ce e azi

- Un fișier peste **64 MB** (`MAX_TEXT_LEN`) nu se deschide ca text: e refuzat înainte de a fi
  citit („too large to open as text”).
- Unul sub limită e **citit întreg** (`storage.read`), decodat întreg și ținut întreg într-un
  `ropey::Rope` — memoria e ~1–2× fișierul, iar deschiderea așteaptă citirea toată.
- Câteva lucruri parcurgeau **tot documentul pe firul interfeței**: aparițiile cuvântului selectat
  (61 ms pe 60 MB) — mutate deja pe worker de planul 107 (pe loc doar rândurile vizibile), la fel
  copiile textului la tastare. Rămânea cel mai lat rând, numărat întreg la prima desenare.
- `memmap2` e deja în proiect (indexarea).

## Ținta

| Mărime | Deschiderea | Memoria | Derularea, selecția | Editarea |
|---|---|---|---|---|
| < 64 MB | ca azi | ca azi | 120 fps, nimic pe firul interfeței peste un cadru | ca azi |
| 64 MB – 2 GB | primul ecran < 200 ms | câțiva MB peste ce se vede (fișierul mapat) | 120 fps | da (pasul 115e) |
| > 2 GB | la fel | la fel | la fel | citire (editarea după măsurători) |

## Principii

- **Ce vede utilizatorul rămâne**: un fișier mic se deschide și se poartă exact ca azi; doar
  fișierele mari intră pe calea nouă, și tot ce se poate face pe ele se face la fel (aceleași
  taste, aceeași căutare, aceeași selecție, aceeași copiere).
- **Firul interfeței doar desenează și răspunde**: citirea, indexul rândurilor, căutarea,
  aparițiile, salvarea — pe workeri, rezultatele venite treptat.
- **Nimic încărcat înainte să fie nevoie**: fișierul mapat, citit doar unde se vede (plus o
  margine); indexul rândurilor făcut treptat, primul ecran înainte de restul.
- **Un singur document**, nu un editor al doilea: documentul primește un **depozit de text**
  (un trait: `TextStore`) cu două implementări — rope-ul de azi și unul pe fișier mapat. Tot ce
  citește textul trece prin el.

## Pași

| Pas | Ce | Măsurat |
|---|---|---|
| **115a** | **Măsurătorile de pornire**: fișiere de probă de 60 MB, 500 MB, 2 GB (un jurnal, un JSON pe un rând, un CSV), `EDITOR_SNAPSHOT_FRAMES` (+ `_DRAG`): timpul până la primul ecran, memoria, cadrele la derulare, selecție, căutare; ce parcurge tot textul pe firul interfeței (un profil) | cifrele de azi, scrise aici |
| **115b** | **Ce parcurge tot textul, mutat pe workeri** — pentru toate mărimile, și cele mici: aparițiile cuvântului selectat, potrivirea parantezelor departe, numărarea rândurilor, căutarea; rezultate venite treptat, cele vechi lăsate | 0 ms pe firul interfeței pe 60 MB |
| **115c** | **`TextStore`**: documentul citește textul printr-un trait (bucăți, rânduri, un interval) — rope-ul de azi e prima implementare, nimic nu se schimbă la vedere; testele documentului trec pe amândouă | nicio diferență pe fișierele mici |
| **115d** | **Fișierul mapat, doar citire**: peste prag (64 MB), fișierul nu e citit întreg: mapat (`memmap2`), decodat doar unde se vede; **indexul începuturilor de rând** făcut pe un worker, compact (un offset la 64 de rânduri, restul aflat pe loc), treptat — primul ecran îndată, bara de derulare crescând pe măsură ce indexul înaintează; selecția ține doar capetele; copierea unei selecții uriașe în flux; căutarea pe bucăți, rezultatele venind | primul ecran < 200 ms pe 2 GB; memoria ≈ ce se vede |
| **115e** | **Editarea unui fișier mare**: un strat de modificări peste fișierul mapat (piece table: bucăți din fișier + bucăți noi); undo pe straturi; salvarea în flux într-un fișier temporar, apoi mutat peste cel vechi (atomic); fișierul schimbat pe disc între timp: spus, ca acum | tastarea < 1 cadru; salvarea pe 2 GB fără a ține fișierul în memorie |
| **115f** | **Ce se oprește pentru un fișier mare** (spus în bara de stare, cu motivul): evidențierea pe tot fișierul → doar pe fereastra vizibilă (sau deloc peste un prag), indexarea și verificările (servere de limbaj, diagnostice) oprite, împachetarea (wrap) doar pe ce se vede (`WrappedRows` o face deja), harta din dreapta din index | — |
| **115g** | **Codificări și capete de rând**: UTF-8 direct; UTF-16 și altele decodate pe bucăți; CRLF numărat în index | testele pe fiecare |

## Ce rămâne neatins

- Fișierele mici: aceeași cale, același cod de citire și salvare.
- Vizualizatoarele (imagini, CSV ca tabel, Markdown): fiecare își alege singur; un CSV de 2 GB
  deschis ca text merge pe calea nouă, ca tabel rămâne al modulului lui.

## Riscuri și cum le ținem

- **Fișierul se schimbă pe disc cât e mapat** (un jurnal care crește): pe Unix maparea vede
  schimbările, pe Windows fișierul e blocat la scriere de alții — citit în bucăți acolo, nu mapat,
  dacă e nevoie; un fișier care crește: indexul continuat la capăt, spus.
- **Un rând uriaș** (un JSON minificat de 500 MB pe un rând): fereastra pe coloane, nu doar pe
  rânduri; împachetarea doar a ce se vede.
- **Windows**: maparea și mutarea atomică la salvare, testate în CI pe Windows.

## Bifat la sfârșit

- Un jurnal de 2 GB se deschide în sub 200 ms, se derulează, se caută și se selectează la 120
  fps, cu memoria la câțiva MB peste ce se vede; editat și salvat fără să fie ținut în memorie.
- Fișierele mici: aceleași cifre ca înainte (măsurate la 115a).

## Făcut (2026-12-05)

**115a — măsurat** (release, M2 Max, un jurnal sintetic; `cargo test -p document --release
--lib -- --ignored --nocapture costs`):

| | 60 MB | 500 MB |
|---|---|---|
| rope (cum era: plus citirea și decodarea de dinainte) | 20 ms, tot textul în memorie | 174 ms, tot textul în memorie |
| bucăți peste fișier (verificarea UTF-8 + indexul) | 12 ms | 105–119 ms |
| un rând citit | 0,7 µs | 0,75 µs |
| rândul unui offset | 0,4 µs | 0,4 µs |
| memoria indexului | ~0,2 MB | ~2 MB (≈ 4 MB la 2 GB) |

Primele variante citeau un rând în 17 µs (căutarea lui `\n` octet cu octet pe 16 KB, apoi o
bucată de 64 KB verificată ca UTF-8 întreagă); acum: numărare vectorizată pe 512 octeți, blocuri
de 4 KB, rândul citit în ferestre de 256 de octeți dublate.

**În aplicația reală** (release, `--snapshot`, HOME izolat, jurnale sintetice în scratch):

| | 500 MB | 2 GB | un fișier mic (bază) |
|---|---|---|---|
| memoria proprie (peak footprint) | 40 MB | 48 MB | 37 MB |
| deschiderea (fișierul în cache) | ~0,8 s | ~0,8 s | — |
| derulare, 200 de cadre (mediana / max) | 0,27 / 0,48 ms | 0,27 / 0,45 ms | — |
| selecție trasă (mediana / max) | 0,20 / 0,84 ms | 0,22 / 0,77 ms | — |
| căutarea întreagă (pe worker) | 0,26 s fără rezultat, 0,64 s cu 6,4 mil. | ~1 s / ~2,6 s | — |

Găsite pe drum și reparate: `after_grace` (serverele) copia tot textul ca să afle începutul
cuvântului de sub cursor — acum doar rândul până la cursor (ajută și fișierele mici); două
ajutoare de snapshot căutau pe o copie; căutarea întreagă mergea rând cu rând (27 s pe 2 GB) —
acum pe blocuri de rânduri de 64 KB, citite pe rânduri doar unde blocul are o potrivire (doar
pentru textele mapate; testat că găsește exact ce găsește rope-ul).

**115b** — făcut în mare de planul 107 (aparițiile pe worker); cel mai lat rând: la un fișier mare
se măsoară doar rândurile arătate, lățimea crescând când vine unul mai lat
(`EditorView::seen_width`), nimic numărat întreg.

**115c — `TextBuffer` pe două depozite** (`buffer.rs`: `Store::Rope` | `Store::Pieces`), același
API; rope-ul neschimbat apel cu apel. Un test randomizat (200 de cazuri) aplică aceleași editări
pe amândouă și compară fiecare răspuns (rânduri, offseturi, caractere, bucăți, căutare).

**115d — fișierul mapat** (`pieces.rs`): portul `TextSource` (octeții, domeniul nu deschide
fișiere), `DocumentStorage::map` (implicit: nimic), `fs-local` cu `memmap2`. `check_text` dă
`TextCheck::Large` pentru un fișier peste 64 MB și până la 4 GB (`MAX_LARGE_LEN`) al cărui
început e UTF-8 fără BOM și fără CRLF: se deschide peste fișier, **blocat** (citit, nu editat),
ca text simplu (fără limbaj: nicio parsare a lui întreg). Indexul: `\n` și caracterele dinaintea
fiecărui bloc de 4 KB, deci numărul de caractere al unei selecții e o diferență, ca la rope.
Editările (dacă e deblocat) merg ca bucăți peste original; memoria raportată (Task Manager):
indexul și editările, nu fișierul.

**Deschiderea fără așteptare (toate fișierele)** — `files/opening.rs`: o deschidere din arbore,
din meniu, din dialog, prin tragere sau din „Recente” (`show_file`) citește fișierul pe worker-ul
`file-open` (alegerea vizualizatorului, care poate citi începutul, tot acolo); tab-ul apare la un
poll. Un fișier mare trimite întâi **începutul** (256 KB, rânduri întregi, decodat în formatul lui),
arătat îndată, blocat, ca text simplu (`Tab::partial`). Întregul îi ia locul păstrând cursorul,
iar vizualizatorul de alături vine o dată cu el. Ce sare la un rând imediat după deschidere
(navigarea, căutarea, definițiile) rămâne pe `open_file`, sincron, cum era. Sesiunea redeschide
fișierele mari la fel: începutul îndată, întregul pe worker (`reopen_file`).

**Fișierele mari pe worker-ele lor (2026-12-09):** întregul unui fișier mare se citește pe
`file-open-large`, iar salvarea lui în flux se scrie pe `file-save-large`, ca fișierele mici
deschise sau salvate între timp să nu stea la coadă după secundele lui. Motivul a fost măsurat
la gate: cu firele procesului peste buget, fiecare pool păstrează un singur fir. Pe acel fir o
salvare de 64 MB a ținut 3–6 s sub încărcare, iar autosave-urile mici așteptau după ea peste
10 s. Tot de atunci, un pool lăsat de toți cei care îl țineau (al unui proiect închis) își
oprește îndată firele fără lucru, după joburile din coadă, în loc să le țină 30 s. În binarul de
teste al aplicației, firele vii au scăzut de la ~606 la ~55.

**115e — editarea și salvarea în flux:** un fișier mare se deschide **deblocat**, ca oricare.
`PreparedSave.contents` e `Bytes` sau `Streamed(TextBuffer)`: textul mare e scris bucată cu bucată
(`write_encoded`) prin portul nou `DocumentStorage::write_with`. `fs-local` scrie într-un fișier
temporar, apoi îl redenumește atomic; fără scriere pe loc, căci fișierul vechi poate fi chiar cel
mapat. Salvarea pornită de utilizator merge și ea pe worker. Amprenta textului se calculează acum
pe worker pentru toate fișierele. După salvare, documentul e pus peste fișierul nou, mapat din nou
(`Document::reseat`), iar bucățile editate sunt eliberate. Curățarea spațiilor de la capăt de rând
nu parcurge fișierele mari.

**Schimbat pe disc:** un fișier mare e citit din nou pe worker. Unul care **a crescut** (un jurnal)
e indexat doar în partea nouă (`TextBuffer::grown`: ultimul bloc comparat, apoi numărate doar
blocurile noi). E dat mai departe ca o inserare la capăt (`Document::follow`): istoria se păstrează,
iar cursorul aflat la capăt urmează textul. Unul schimbat altfel e luat întreg, cu istoria începută
din nou. Unul modificat și nesalvat e semnalat, ca fișierele mici.

**115g — alte formate:** orice text peste 64 MB și sub 4 GB se deschide. Formatul se află din
început (`large_format`). UTF-8 cu `\n` se mapează direct. CRLF, BOM, UTF-16 și Latin-1 sunt
convertite o singură dată, în bucăți de 1 MB (`Converter`, pur, în domeniu), într-un fișier temporar
mapat (`map_converted`). Pe Unix, fișierul temporar e șters imediat; pe Windows, când e eliberat.
Un fișier UTF-8 invalid mai încolo e citit ca Latin-1, cum îl citește și citirea întreagă. La
salvare, textul e scris înapoi în formatul lui.

Măsurat (release, M2 Max, 500 MB, `cargo test -p fs-local --release --lib -- --ignored costs`):

| | deschis | salvat (în flux) | memorie ținută |
|---|---|---|---|
| UTF-8, `\n` (mapat) | 208 ms | 272 ms | 2 MB (indexul) |
| CRLF (convertit) | 756 ms | 411 ms | 2 MB |
| un jurnal crescut cu 1000 de rânduri | 0,47 ms (doar partea nouă) | — | — |

Toate acestea rulează pe worker; firul interfeței doar primește rezultatul.

**Save As pe un fișier mare** merge tot pe worker, ca salvarea obișnuită. Cât timp se scrie un
fișier mare (salvat sau salvat ca), tab-ul e **blocat** (nu se editează; blocarea de dinainte e
pusă la loc la final), iar peste text apare pastila comună (`ds::info_pill`): „Se salvează…
(fișierul e blocat până se termină)”. La fel, „Se citește restul fișierului…” cât timp se vede
doar începutul. Fișierul (sau folderul lui) e **ocupat**: gazda răspunde la `WorkbenchHost::busy`.
Arborele refuză ștergerea lui, cu un mesaj, iar aplicația refuză mutarea și redenumirea
(`move_file`).

**Un rând uriaș** (un JSON de 300 MB pe un singur rând). Editorul citea rândul întreg la
fiecare cadru (desenare, lățimea cea mai mare, rânduri împărțite, accesibilitate, ghidaje,
culorile din cod), iar mișcările cursorului și coloana din bara de stare îl copiau și ele.
Acum:
- rândul se citește până la `SHOWN_LINE` (256 KB, `TextBuffer::write_line_upto`, tăiat la
  începutul unui caracter); după el apare `…`. Restul rămâne în document;
- mișcările (caracter, cuvânt, început de rând) citesc doar în jurul cursorului (`STEP_READ`,
  64 KB);
- o coloană departe se numără pe caractere, din index (`visual_column`,
  `TextBuffer::char_offset`). Bara de stare folosește aceeași funcție;
- `Pieces::line_len` se calculează din index, fără să parcurgă rândul.

Măsurat pe 300 MB, într-un singur rând, compilare optimizată:

| | înainte | după |
|---|---|---|
| cadru nemișcat | 1300 ms | 0,8 ms |
| derulare | 142 ms | 0,05 ms |
| tragere | 830 ms | 0,8 ms |
| memorie maximă | 1,1 GB | 325 MB |

**Saltul la un loc la deschidere** (definiții, rezultatele căutării și ale navigării, legături
`fișier:rând:coloană`, rândurile panourilor și ale vizualizatorilor). Fișierul se citește pe
worker; locul (`files::place::Place`: offset, rând sau rând și coloană) se ține pe citirea în
curs și se aplică înainte de cadrul de după sosirea documentului întreg (`pending_place`).
Pentru un fișier deja deschis, sau fără waker (teste, instantanee), saltul se face pe loc.
Redeschiderea ultimului tab închis și fișierul nou creat din arbore se deschid tot pe worker.

**Recenzia** (un agent separat, 2026-12-05) a găsit 16 probleme. Reparate, fiecare cu testul ei:
- ⌘S sau Save As pe tab-ul care arată doar începutul unui fișier mare scria acel început peste
  fișier. Acum e refuzat (și salvarea automată).
- Un fișier citit întreg care trecea de 64 MB nu mai era urmărit. Acum trece peste fișier, ca
  text simplu; cu modificări nesalvate e marcat „schimbat pe disc”.
- `char_offset` se oprea la caracterele de mai mulți octeți („Mergi la rând:coloană”, legăturile
  cu coloană). Căutarea binară e acum pe octeți.
- Două salvări suprapuse ale aceluiași fișier mare lăsau tab-ul blocat. Acum lacătul de dinainte
  se pune la loc la sfârșitul ultimei.
- ⌘S în timpul unei salvări mari aștepta pe firul interfeței până la 10 s. Acum nu mai așteaptă:
  salvarea în curs scrie deja tot (tab-ul e blocat cât scrie).
- Un fișier mare convertit (`\r\n`) care nu e UTF-8 mai departe era citit cu U+FFFD și stricat
  la salvare. Acum e citit ca Latin-1, ca la o citire întreagă.
- Un loc cerut cât se vedea doar începutul se pierdea sau ajungea în început. Acum așteaptă
  întregul.
- Începutul închis și fișierul cerut din nou nu mai deschidea nimic. Acum întregul face un tab.
  Întregul îl înlocuiește în orice grup.
- Întregul care înlocuia începutul pierdea `.editorconfig`.
- Un fișier mapat tăiat de alt program se citește cât mai există (lungimea verificată la 50 ms).
- Un log cu caractere de mai mulți octeți care creștea era reindexat întreg. Acum se verifică
  doar octeții noi; se compară și primul bloc.
- Coloana pe un rând lung cu tab-uri: aceeași regulă în ambele sensuri.

Cântărite: două locuri sosite în același cadru (câștigă ultimul clic). Restul e în TODO.

## Lăsat (deocamdată)

Ce a rămas e în `TODO.md` („Fișierele foarte mari: ce a rămas după planul 115”).

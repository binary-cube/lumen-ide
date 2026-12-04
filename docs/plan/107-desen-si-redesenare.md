# 107 — Desenul și redesenarea: cum funcționăm și cum putem fi mai optimi

**Ce cere planul** (cerut 2026-12-02, reluat 2026-12-03): o privire de ansamblu asupra felului în
care se desenează și se redesenează interfața. Comparația e cu un cadru de UI open-source pe GPU,
scris în Rust, pe care l-a indicat utilizatorul. Acolo, contextul fiecărei vederi spune când ceva
s-a schimbat. Planul descrie cum funcționăm noi azi, cum funcționează acel cadru (după sursa lui
din 3 decembrie 2026, citită, nu din documentație) și ce merită luat.

**Doar plan.** Se arată utilizatorului înainte de primul pas. Ce vede utilizatorul nu se schimbă:
nicio vedere nu arată și nu se poartă altfel, doar costul de sub ea scade.

**Ținta** (cerută 2026-12-03: „același comportament vizual ce este acum, dar totul în spate să
fie făcut super optim și reactiv, […] cu consum mic de resurse, ca să fim cât mai responsive”):

- **Aceiași pixeli.** Orice cadru cu refolosire e identic cu același cadru desenat de la zero.
  Un test o arată pe secvențe de cadre, iar o variabilă de mediu scoate refolosirea, pentru
  comparat oricând.
- **Reactiv, nu întrebat.** O schimbare își spune singură partea (o versiune care crește, o
  generație `reactive`). Nimeni nu întreabă toate părțile „s-a schimbat ceva?”, iar o parte
  neschimbată nu costă nimic.
- **Răspuns rapid.** Timpul de la input la cadrul care îl arată (`input-to-frame`, măsurat deja)
  scade sau rămâne; nu crește în niciun scenariu. Tastarea și derularea au prioritate față de
  orice animație.
- **Nimic când nu se întâmplă nimic:**
  - o fereastră nefolosită, fără animații, cere zero cadre;
  - o animație mică (cursorul, un spinner) costă doar elementul ei, nu fereastra;
  - CPU-ul și GPU-ul unei ferestre în repaus tind spre zero.
- **Memoria ținută sub control.** Primitivele păstrate pe părți au o limită și se eliberează
  odată cu partea; ce se câștigă pe CPU nu se plătește cu memorie fără margini.

Fiecare pas se judecă după aceste ținte, cu cifre măsurate înainte și după, scrise în plan.

## 1. Cum funcționăm noi azi

### Când se cere un cadru

- **Un eveniment al ferestrei** (o tastă, mouse-ul, rotița, focusul) marchează fereastra
  `dirty` și cere un cadru (`EditorApp::event`, `crates/app/app/src/app/mod.rs`). **Orice**
  eveniment, în afară de un cadru cerut, face următorul cadru întreg. Chiar și mouse-ul mișcat
  peste o zonă unde nu se schimbă nimic.
- **O trezire** (`PlatformEvent::Wake`: un worker a terminat, un model a primit un mesaj):
  `on_wake` (`app/events.rs`) întreabă la rând fiecare parte cu `poll_*`:
  - sintaxa, indexul, simbolurile, fișierele, vederile;
  - salvările, diagnosticele, serverele de limbaj, paginile web și altele.

  Dacă vreuna spune `true`, se cere un cadru. Vederile au deja `Viewer::poll() -> bool`, la fel
  `hover`, `scroll`, `drag`, dar răspunsul spune doar „un cadru”, nu „care parte”.
- **Termenele**: la sfârșitul fiecărui cadru se adună momentele la care cineva vrea următorul
  cadru, apoi `request_redraw_at`:
  - clipirea cursorului, cardul de hover, salvarea automată;
  - răspunsul unui server, contorul din bara de stare;
  - fiecare vedere (`frame_deadline`), fiecare fereastră peste editor (`overlays_due`).
- **Mișcarea**: `each_frame_asker` (`workbench/frame_askers.rs`) parcurge, după nume, doar ce e
  pe ecran.
  - Cât timp ceva se mișcă (`animating`), cadrul următor vine imediat sau după `ANIMATION_FLOOR`
    (8,3 ms), dacă ultimul n-a arătat nimic nou.
  - Cât timp ceva se încarcă (`loading`), vine la 33 ms.
  - O parte care spune că se mișcă fără ca ecranul să se schimbe e numită în jurnal
    (`UnseenMotion`).
- **O fereastră acoperită** nu desenează nimic. Decorațiunile temei au un ritm mic al lor, pe
  care îl opresc când fereastra stă nefolosită.

### Ce face un cadru (`app/frame.rs`, `workbench/paint.rs`)

1. **Cadru întreg** (fereastra e `dirty` sau a venit un termen):
   - `scene.reset`;
   - `Workbench::paint_with_floating` desenează **tot ce e pe ecran**, de la zero: rama, grupurile
     de editoare, panourile laterale, fereastra de jos, bara de stare, bara de sus, ferestrele
     peste editor, tooltip-urile;
   - fiecare vedere vizibilă își face `paint` din nou.
2. **Două scurtături** păstrează scena de data trecută:
   - **doar decorațiunile:** nu s-a întâmplat nimic altceva, iar decorațiunile temei sunt desenate
     din nou peste scena păstrată;
   - **doar paginile:** o pagină web are un cadru nou, restul ferestrei stă pe loc.
3. **Randarea** (`render_api::DamageTracker`, planul 11):
   - scena nouă e comparată cu cea de data trecută, primitivă cu primitivă;
   - GPU-ul desenează **doar zonele schimbate** (cel mult 8 dreptunghiuri, cu scissor) într-o
     textură păstrată;
   - fără nicio schimbare, nu se prezintă nimic (`stats.skipped`).

### Ce e deja ținut minte

- formele textului (`TextSystem`) și atlasul glifelor;
- arborii de sintaxă, după versiunea documentului;
- generațiile din `reactive` (`Tracked`, `Derived`, `Store::generation`): un model știe ce s-a
  schimbat de la ultima citire.

### Unde plătim mai mult decât trebuie

- **CPU-ul refăcut pentru toată fereastra.** Cursorul care clipește, un hover într-o listă, un
  contor care se schimbă: pentru fiecare, toate vederile de pe ecran își refac primitivele, iar
  `DamageTracker` le compară pe toate. GPU-ul lucrează puțin, dar CPU-ul face tot drumul.
- **Evenimente care nu schimbă nimic tot fac un cadru întreg.** Mouse-ul mișcat peste o zonă
  moartă face un cadru întreg, iar abia comparația găsește că nu e nimic de arătat.
- **Trezirea întreabă pe toată lumea.** Un singur rezultat de la un worker trece prin toate
  `poll_*`.
- **Ce s-a măsurat** (planul 11, release, Apple M2 Max):
  - clipirea cursorului: ~0,55 % CPU;
  - decorațiunile animate: 3,2–3,7 % CPU;
  - aproximativ 2 ms de CPU per cadru prezentat, care nu depind de câți pixeli se desenează.

  Nu știm încă, pe părți, cât din acest CPU e refacerea scenei și cât e prezentarea. Asta e
  primul lucru de măsurat (107a).

## 2. Cum funcționează cadrul indicat

### O schimbare se spune, nu se ghicește

- Starea stă în **entități** (un model cu un id). Când o schimbă, codul cheamă `cx.notify()`
  pe contextul entității.
- Cât desenează o vedere, cadrul **notează ce entități a citit** (`detect_accessed_entities`).
  La sfârșitul cadrului ține minte, pentru fiecare fereastră, ce entități arată.
- `notify(entity)` caută ferestrele care arată acea entitate. În fiecare, `WindowInvalidator`:
  - pune vederea în `dirty_views`;
  - marchează fereastra `dirty`;
  - trezește platforma **o singură dată**, la prima schimbare din cadru.

  O entitate pe care nicio fereastră n-o arată nu cere niciun cadru.
- **Dependențele se urmăresc singure:** o vedere care a citit modelul X e invalidată când X își
  face `notify`, fără ca cineva să le lege de mână.

### Cadrul vine de la ecran și e sărit când nu e nimic de făcut

- Cadrele sunt cerute de ritmul ecranului (display link / vsync). La fiecare, cadrul se desenează
  doar dacă fereastra e `dirty` sau cineva a cerut un callback pentru cadrul următor
  (`on_next_frame`; `request_animation_frame` e un `notify` pe sine la cadrul următor).
- Ritmul e limitat după starea ferestrei și a sistemului:
  - o fereastră inactivă: ritm mai mic;
  - modul de economisire a bateriei, căldura procesorului: ritm mai mic;
  - o animație cu ritmul ei maxim.

### Desenul refolosește ce nu s-a schimbat

- La începutul cadrului, fiecare vedere din `dirty_views` își marchează și **strămoșii** ca
  murdari (`mark_view_dirty`, pe calea din arborele cadrului trecut).
- O vedere marcată „păstrată” (`AnyView::cached`) are o cheie: marginile, masca, stilul textului,
  opacitatea. Dacă cheia e aceeași și vederea nu e murdară, **nu se mai desenează**.
  - `reuse_prepaint` și `reuse_paint` copiază din cadrul trecut **intervalul ei** de primitive,
    zone de click, tooltip-uri și câmpuri de text.
  - Fără `render`, fără layout, fără formă de text.
- Sunt două cadre, cel arătat și cel următor, schimbate între ele la sfârșit. Intervalele (indici
  în listele cadrului) se recalculează la fiecare desen.
- **Animațiile simple ale scenei** (rotiri, opacitate pe sprite-uri) avansează la prezentare, fără
  un desen nou.

### La GPU desenează tot

În sursa citită nu există redesenare parțială: fiecare prezentare trimite scena întreagă și
desenează toată suprafața. Aici suntem deja înainte (planul 11).

## 3. Pe scurt, unul lângă altul

| | Noi azi | Cadrul indicat |
|---|---|---|
| Cine spune că s-a schimbat | Evenimentul (oricare) sau `poll` → `bool` pentru toată fereastra | `notify()` pe entitate → doar vederile care au citit-o |
| Granularitatea | fereastra | vederea (și strămoșii ei) |
| Scena pe CPU | refăcută toată la fiecare cadru întreg | intervalele vederilor curate copiate, doar cele murdare refăcute |
| Comparația | `DamageTracker` pe toată scena | nu are (nu e nevoie: știe ce a refăcut) |
| GPU | doar zonele schimbate, nimic dacă nu s-a schimbat nimic | toată suprafața, la fiecare prezentare |
| Ritmul | termene + `ANIMATION_FLOOR`, decorațiunile încetinite când nu e nimeni | ritmul ecranului + limite pentru inactiv, baterie, căldură |
| Animații | un cadru întreg pe pas | sprite-uri mutate la prezentare, fără desen |

**Concluzia:** au granularitate pe CPU (o vedere curată nu costă nimic), noi avem granularitate pe
GPU. Cel mai mult câștigăm luând prima idee peste ce avem: pe GPU suntem deja bine.

## 4. Ce propunem

Pașii merg de la ce se măsoară la ce se schimbă, fiecare cu `./scripts/check.sh` și cu cifrele
scrise în plan. Ordinea poate fi schimbată după ce arată 107a.

### 107a — Întâi măsurăm

Scenarii de profil (`kernel::probe`, release, HOME izolat), fiecare cu:
- timpul de construire a scenei, pe părți (`paint_phases` există);
- numărul de primitive;
- timpul comparației din `DamageTracker`;
- CPU-ul procesului.

Scenariile: cursorul clipind, hover peste o listă lungă, tastare, derulare, inactiv cu bara de
stare vie, decorațiunile animate, un fișier mare deschis lângă două panouri.

Pentru fiecare scenariu se mai măsoară și timpul de la input la cadru (`input-to-frame`), plus
memoria ferestrei.

Din cifre se vede cât ar câștiga fiecare pas de mai jos. Un pas care n-ar aduce nimic măsurabil
nu se face.

**Măsurat (2026-12-03, făcut).** Unealta: `EDITOR_SNAPSHOT_FRAMES=<n>` (`snapshot/frames.rs`).
După ce ecranul s-a așezat, fereastra e desenată de `n` ori ca un cadru întreg, iar fiecare cadru
e comparat cu cel dinainte, ca în renderer. Condiții: release, Apple M2 Max, scara 2, HOME izolat,
un proiect de probă cu un fișier Rust de ~670 de rânduri.

| Scenariu | Scena | Desenul scenei (mediana / 90% / max) | Comparația |
|---|---|---|---|
| doar editorul (1200×700) | 25 straturi, 139 quad-uri, 1441 glife | 0,06 / 0,18 / 0,83 ms | 0,004 ms |
| editor împărțit + panou + terminal | 45 straturi, 291 quad-uri, 891 glife | 0,12 / 0,25 / 0,41 ms | 0,005 ms |
| la fel, 1800×1100 | 45 straturi, 335 quad-uri, 2299 glife | 0,16 / 0,42 / 0,89 ms | 0,007 ms |

- **Pe părți** (mediana): textul editorului 0,02–0,03 ms, terminalul din fereastra de jos
  0,04–0,08 ms (cea mai scumpă parte), bara de stare ~0,01 ms, restul sub 0,01 ms.
- **Pe GPU**, codarea unui cadru (`EDITOR_SNAPSHOT_GPU=300`): 0,09 ms mediana.
- **Aplicația reală**, nefolosită 20 s, fereastra fără focus: 0,07 s de CPU, adică ~0,35 %.
- **Planul 11:** ~2 ms de CPU pe fiecare cadru **prezentat** (`nextDrawable`, firele Metal /
  Core Animation, kernelul), indiferent câți pixeli se desenează.

**Ce înseamnă:**
- Refacerea scenei pe CPU, partea pe care cadrul indicat o evită cu vederile păstrate, costă la
  noi ~0,1 ms. E o douăzecime din costul unui cadru prezentat.
- Comparația e neglijabilă (sub 0,01 ms).
- Costul real e **numărul de cadre prezentate** și bucla din jurul lor, nu desenul scenei.

Așa că planul își schimbă centrul:
- **107c (părțile care își păstrează primitivele) se amână:** ar aduce cel mult ~0,1 ms pe cadru,
  cu multă mecanică (chei, versiuni, intervale în scenă) și cu riscul unei imagini vechi. Se
  reia doar dacă o vedere ajunge scumpă la desen, iar `EDITOR_SNAPSHOT_FRAMES` arată asta pe
  părți. Atunci se poate păstra doar acea vedere, nu toate.
- **107d se amână odată cu 107c.**
- Câștigul stă în:
  - cadre prezentate doar când se vede ceva nou;
  - nicio trezire și niciun poll fără motiv;
  - ritmul cadrelor în fundal și pe baterie (107b, 107e, 107g);
  - mai jos, 107h: de unde vine CPU-ul în repaus.

**Despre GPU:** desenul scenei pe CPU (layout, text, ce se vede) costă ~0,1 ms, iar GPU-ul face
deja rasterizarea, doar în zonele schimbate. Mutarea mai multor operații pe GPU (derularea ca
offset, opacitatea animațiilor) n-ar scădea costul care contează: un cadru tot trebuie prezentat
ca să se vadă mișcarea.

### 107i — Sacadele la interacțiune (făcut, primul caz)

Costul care se simte nu e cel din repaus, ci cel din timpul unei interacțiuni: o selecție trasă,
o derulare, o fereastră deschisă. Acolo contează cel mai lent cadru, nu mediana. Utilizatorul a
văzut, pe device-ul mai slab al unui coleg, selecția mișcându-se greu într-un jurnal mare.

**Unealta:** `EDITOR_SNAPSHOT_FRAMES_DRAG=1` trage o selecție prin textul editorului, câțiva
pixeli pe cadru, și numește partea care a trecut de 8 ms (`slow parts`).

**Ce a găsit:** pe un jurnal de 60 MB (fișierele peste 64 MB nu se deschid ca text), cadrul cel mai
lent avea 61 ms, toate în `editor.occurrences`. Cât timp selecția e un singur cuvânt, aparițiile
lui erau căutate prin tot documentul, pe firul interfeței, la fiecare schimbare a selecției
(`match_indices` pe textul întreg).

**Făcut** (`workbench/occurrences.rs`):
- căutarea merge pe bucățile rope-ului (`TextBuffer::find`), fără copia textului;
- un document mic (sub 1 MB, pragul find-ului) e căutat întreg, pe loc;
- unul mare e căutat pe loc doar pe rândurile vizibile, așa că ce se vede e luminat în același
  cadru; tot documentul (semnele de lângă scrollbar, numărul din bara de stare) se caută pe un
  worker (`occurrences`), cu răspunsul luat la trezire;
- o căutare înlocuită de o selecție mai nouă înainte să pornească iese fără să caute.

**Măsurat** (release, M2 Max, aceeași tragere de 200 de cadre):

| | Mediana | 90% | Cel mai lent |
|---|---|---|---|
| jurnal de 60 MB, înainte | 0,08 ms | 0,10 ms | 60,9 ms |
| jurnal de 60 MB, după | 0,16 ms | 0,36 ms | 3,3 ms |
| fișier de 670 de rânduri, după | 0,09 ms | 0,12 ms | 0,38 ms |

**Tastarea** (`EDITOR_SNAPSHOT_FRAMES_ACTION=type`, un caracter pe cadru, un rând nou la 30):
pe jurnalul de 60 MB, mediana era 10,9 ms pe tastă, iar cel mai lent cadru 63 ms. Eșantionat cu
`sample` (macOS), timpul era în trei locuri:
- **Completarea** (`update_completion`) lua tot textul documentului (`Tab::text()`: o copie din
  rope plus una în `Arc<str>`, 60 MB fiecare) la fiecare tastă, înainte să vadă că nimeni nu
  sugerează nimic într-un `.log`. Acum întreabă întâi, din memorie, dacă poate răspunde cineva
  (motorul limbajului, un server, un asistent al unui modul, un framework al proiectului); dacă
  nu, lista se închide ca înainte, fără copie.
- **Ascunderea secretelor** (`sync_concealed`) lua textul la fiecare versiune nouă de îndată ce
  exista vreun modul care ascunde ceva (cel pentru `.env`), chiar dacă niciunul nu e pentru
  limbajul fișierului. Acum iese devreme.
- **Rândul cel mai lat** (lățimea pentru derularea orizontală): când rândul cel mai lat era
  scurtat (un Enter în el), tot documentul era numărat din nou pe firul interfeței (57 ms). Acum
  se țin cele mai late 32 de rânduri și un prag (niciun alt rând nu e mai lat). După o editare,
  rândurile atinse sunt măsurate din nou, iar cele din listă își mută numerele. Rezultatul e
  exact; numărarea întreagă revine doar când toate cele 32 au fost scurtate sub prag. Un test
  randomizat (2000 de editări) îl compară la fiecare pas cu numărarea întreagă și verifică
  pragul.

**Măsurat după toate trei** (release, M2 Max, 300 de cadre pe jurnalul de 60 MB):

| Acțiune | Mediana | Cel mai lent, înainte | Cel mai lent, după |
|---|---|---|---|
| tastare | 0,13 ms | 63 ms (mediana 10,9 ms) | 0,77 ms |
| selecție trasă | 0,09 ms | 61 ms | 0,33 ms |
| derulare | 0,19 ms | 0,73 ms | 0,68 ms |

**Deschiderea ferestrelor** (`EDITOR_SNAPSHOT_FRAMES_OPEN=<comandă>`, cu `FRAMES=<n>`): o fereastră
e deschisă de `n` ori, desenată până se așază și închisă la loc; se arată prima deschidere și
mediana celorlalte. Măsurat (release, M2 Max, 8 deschideri fiecare):

| Fereastra | Primul cadru, prima dată | Primul cadru, apoi | Gata în |
|---|---|---|---|
| căutarea în proiect (`project.search`) | 3,0 ms | 0,2 ms | ~155 ms (animația apariției) |
| lista proiectelor (`projects.switcher`) | 2,0 ms | 0,2 ms | ~155 ms (animația apariției) |
| structura, serviciile, HTTP (panouri) | 0,6–2,8 ms | sub 0,15 ms | sub 4 ms |
| terminalul, înainte | 13,3 ms | 0,2 ms | 14 ms |
| terminalul, după | 2,5 ms | 0,1 ms | 13 ms (shell-ul pornit pe worker) |

**Terminalul** își pornea shell-ul (fork, PTY-ul deschis) la primul `paint`, pe firul interfeței:
~11 ms. Acum pornirea merge pe un worker (`terminal-start`, `view/starting.rs`, un
`kernel::work::Pending`). Primul cadru arată ecranul gol, cum arăta oricum până la primul output al
shell-ului, iar sesiunea e luată la poll-ul următor. Fără o fereastră de trezit (teste, snapshot-uri),
pornirea rămâne pe loc, ca înainte.

**Comparația cu un conținut mare** (profilul înregistrat de utilizator: istoricul local al unui
fișier, comparat cu o versiune mult schimbată; derularea și redimensionarea sacadau, CPU-ul urca,
aplicația îngheța uneori). Fiecare cadru al vederii de comparație costa 184 ms în medie și până la
333 ms, chiar și în repaus. Eșantionat cu `sample` în aplicația lui: aproape totul în
`code_tokens::tokens`, din `draw_code_part`, pentru fiecare rând vizibil. Reprodus în snapshot cu un
rând schimbat de 2 MB: 15,5 ms pe cadru. La fiecare cadru și pentru fiecare coloană, un rând lung
era:
- copiat cu tab-urile ca spații;
- rupt în toate bucățile de wrap;
- tokenizat întreg pentru **fiecare** bucată (pătratic: N bucăți × lungimea rândului);
- desenat și în bucățile de deasupra sau de dedesubtul ecranului;
- trecut prin `inline_change`, prin numărarea tab-urilor și prin măsurarea porțiunii schimbate.

**Făcut:**
- **în componentă** (`ui-components`, pentru toate vederile):
  - `draw_runs_part`: o bucată desenată din porțiunile colorate ale rândului (`run_ranges`,
    intervale de bytes) făcute o dată, prima porțiune găsită prin căutare binară;
    `draw_code_part` trece prin ea;
  - răspunsul HTTP folosește și el porțiunile făcute o dată și sare rândurile din afara
    ecranului;
- **în comparație** (`views/lines.rs`):
  - un rând de peste 1 KB e pregătit o dată (textul cu tab-uri expandate, bucățile de wrap,
    culorile, unde începe fiecare a 1024-a coloană) și păstrat cât timp nu se schimbă
    generația rândurilor, coloanele de wrap, extensia sau tema, cu cel mult 256 de rânduri
    păstrate;
  - diferența din interiorul unui rând lung e păstrată la fel;
  - se desenează doar bucățile și coloanele vizibile; măsurătorile se opresc la lățimea
    coloanei.

| Rândul de 2 MB | Înainte | După |
|---|---|---|
| cu wrap, în repaus | 15,5 ms | 0,09 ms |
| cu wrap, la derulare | 15,5 ms | 0,16 ms |
| fără wrap, în repaus și la derulare | 15,5 ms | 0,10–0,11 ms |

### 107j — Componentele comune, pentru conținut mare (făcut)

Cerut 2026-12-03: „toate editoarele să fie super optime, și să avem pe componente optimizările”.
Ce se repară într-o componentă comună ajunge la toate vederile care o folosesc.

**Făcut:**
- **`code_tokens::tokens` e un iterator leneș:** porțiunile colorate ale unui rând se fac pe măsură
  ce sunt cerute. `draw_code` se oprește la marginea dreaptă fără să mai parcurgă restul rândului
  (îl folosesc consola, profilul, parametrii, confirmările, pânza de cod, răspunsul HTTP,
  comparația), iar `draw_code_fitted` se oprește din măsurat de îndată ce știe că rândul nu
  încape;
- **`draw_runs_part` / `run_ranges`** (mai sus, la comparație): o bucată dintr-un rând deja colorat.

**Măsurat:** editorul pe un fișier cu un singur rând JSON de 2 MB, cu parsarea pe workerul ei ca
în aplicație: tastarea 1,2 ms pe tastă (cel mai lent cadru 3,1 ms), derularea 0,56 ms. Fără worker
(teste, snapshot-uri vechi), parsarea sincronă costa 147 ms; măsurătoarea (`work_on_workers`)
pornește acum și workerul de parsare.

**De verificat în continuare, cu `EDITOR_SNAPSHOT_FRAMES`:** jurnalul (`log_view`, Output), textul de
citit (`read_text`), grila de date (celule lungi), rezultatele căutării în proiect (rânduri lungi,
mii de rezultate), Markdown-ul cu blocuri de cod mari, terminalul cu un output uriaș.

**De continuat:** aceeași măsurare pentru deschiderea
ferestrelor (setări, căutarea în proiect, Git) și deschiderea unui proiect. Fiecare parte care
trece de 8 ms e numită, iar munca ei se mută pe un worker sau se mărginește la ce se vede.
Profilele înregistrate de utilizator în aplicație (pe device-ul lui și pe unul mai slab) arată
ce nu acoperă snapshot-urile.

### 107h — De unde vine CPU-ul în repaus (făcut: nimic de tăiat)

**Măsurat (2026-12-03):** aplicația reală (release, HOME izolat, proiectul de probă), lăsată
nefolosită: 0,03 s de CPU în 20 s (~0,15 % dintr-un nucleu). Eșantionată cu `sample` 20 s: toate
firele dorm în așteptări (`__psynch_cvwait`, `semaphore_wait`, `mach_msg`), câteva eșantioane de
muncă în sute de mii. Cele ~0,35 % de la 107a includeau finalul pornirii. Nu e nimic de rărit;
pasul rămâne doar ca verificare când se adaugă ceva care trezește fereastra.

**Auditul de la 107j, terminat pe scenariile mari:** căutarea în proiect (51 de rezultate,
derulare) 0,1 ms / cel mai lent 0,3 ms; terminalul cu 200.000 de rânduri de output 0,4 / 0,9 ms;
Markdown cu 6.000 de rânduri de cod și un rând de 200 KB 0,3 / 0,6 ms. Măsurătoarea așteaptă acum
și indexarea înainte de cadre (căutarea are rezultate).

Planul vechi pentru 107h:

~0,35 % CPU cu fereastra nefolosită și nimic în mișcare înseamnă ~3,5 ms pe secundă. Cu o
înregistrare de profil (`kernel::probe`, cauzele cadrelor din `count_due_askers`) se află cine
trezește fereastra și cine cere cadre: eșantionarea resurselor pentru bara de stare, termenele
vederilor, watcher-ul de fișiere. Ce nu arată nimic nou se scoate sau se rărește. Ținta: aproape
zero cadre și treziri cu fereastra în repaus.

### 107b — Un eveniment care nu schimbă nimic nu face un cadru întreg

Mișcarea mouse-ului, rotița la capăt, o tastă pe care n-o ia nimeni: `dirty` se pune doar când
partea care a primit evenimentul spune că s-a schimbat ceva. Răspunsurile `bool` există deja
(`hover`, `scroll`, `drag`, `OverlaySlot::hover`…); le folosim în loc de „orice eveniment”.
Hover-ul, cursorul mouse-ului și tooltip-urile trebuie să se poarte exact ca acum.

### 107c — Părțile ferestrei își păstrează primitivele (amânat: vezi 107a)

Scena primește **intervale pe părți**: un grup de editoare, fiecare panou lateral, fereastra de
jos, bara de stare, bara de sus, fiecare fereastră peste editor. Fiecare parte are o cheie:
- marginile, scara, paleta (generația temei), opțiunile textului;
- o **versiune a ei**, care crește când i se schimbă ceva.

Dacă cheia e aceeași, partea își copiază primitivele (straturi, quad-uri, glife, imagini) din
cadrul trecut, fără `paint`. Altfel se desenează ca acum.

Versiunea vine din semnale pe care le avem deja:
- `poll` / `hover` / `scroll` / `click` → `true` pe vederea ei;
- generațiile `reactive` ale modelelor ei;
- clipirea cursorului, propria animație (`frame_deadline`).

Nu luăm sistemul lor de entități cu urmărirea automată a citirilor: ar însemna rescrierea fiecărei
vederi. Generațiile din `reactive` dau același semnal, spus explicit.

**Ordinea:** întâi părțile ieftine și dese (bara de stare, panourile, fereastra de jos), apoi
ferestrele peste editor, editorul la sfârșit. Editorul e cel mai mare și are cele mai multe
semnale (cursorul, selecția, decorațiunile, diagnosticele).

**Siguranța:**
- o variabilă de mediu (ca `EDITOR_FULL_REDRAW`) dezactivează refolosirea, pentru comparat;
- un test desenează aceleași secvențe o dată cu refolosire, o dată fără, și compară scenele
  primitivă cu primitivă (ca testele „parțial față de întreg” din planul 11);
- o parte uitată nemarcată ar rămâne cu imaginea veche: testul trebuie s-o prindă.

### 107d — Comparația doar pe ce s-a desenat din nou (amânat, cu 107c)

O parte copiată nu are ce compara. `DamageTracker` primește din 107c intervalele refăcute și le
compară doar pe ele. Ce e copiat neschimbat nu produce zone afectate.

### 107e — Trezirea spune cine

`on_wake` nu mai întreabă toate părțile la fiecare trezire. Fiecare inbox sau worker își notează
partea (vederea, serviciul) la trezire, iar la poll se întreabă doar acelea. Versiunea părții
crește doar acolo.

### 107f — Cursorul și animațiile mici, fără parte întreagă

Clipirea cursorului, un spinner sau un fade pe o bară de derulare desenează doar elementul lor,
peste partea păstrată: o parte mică a lor, sau ceva cu efectul animațiilor de scenă de acolo,
mutate la prezentare. Se decide după cifrele din 107a.

### 107g — Ritmul după starea ferestrei și a sistemului

Animațiile (nu tastarea, nu input-ul) într-o fereastră care nu are focusul merg la un ritm mai mic.
Pe baterie, în modul de economisire, la fel. Decorațiunile fac deja ceva asemănător; regula devine
una pentru toate.

## 5. Ce nu se face

- **GPU-ul rămâne cum e:** redesenarea parțială din planul 11 e mai bună decât a cadrului indicat.
- **Modelul de entități și urmărirea automată a citirilor nu se iau:** generațiile `reactive` și
  `bool`-urile din contracte spun același lucru fără rescrierea vederilor.
- **Nicio schimbare vizibilă:** dacă o refolosire ar putea arăta ceva vechi, partea se desenează
  din nou.

## 6. Părțile atinse

| Parte | Ce îi trebuie | Stare |
|---|---|---|
| Bucla cadrului (`app/frame.rs`, `app/events.rs`) | `dirty` doar la schimbări (107b), trezirea pe părți (107e), ritmul (107g) | de făcut |
| Scena (`render_api::Scene`) | intervale pe părți, copiate din cadrul trecut (107c) | de făcut |
| `DamageTracker` | comparația doar pe ce s-a refăcut (107d) | de făcut |
| Bara de stare | cheie + versiune (107c) | de făcut |
| Panourile laterale, fereastra de jos | cheie + versiune, din vederile lor (107c) | de făcut |
| Ferestrele peste editor (`OverlaySlot`) | cheie + versiune (107c) | de făcut |
| Grupurile de editoare | cheie + versiune; cursorul separat (107c, 107f) | de făcut |
| `Viewer`, `OverlaySlot` (contracte) | eventual o versiune proprie, cu implementare implicită | de hotărât după 107a |

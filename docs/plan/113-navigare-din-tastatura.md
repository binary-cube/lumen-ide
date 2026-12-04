# 113 — Navigarea din tastatură în zonele cu rânduri

Cerut 2026-12-04, prioritate mare: „să pot naviga și din tastatură […] ca orice comportament
normal de navigare cum e și pe alte aplicații”, cu mare grijă când e deschis un câmp (un
fișier sau folder nou, o redenumire).

## Regula

Un clic pe un rând dintr-o zonă (arbore, listă, panou, tabel) îi dă tastatura acelei zone:

- ↑ ↓ mută selecția; Home / End la primul / ultimul rând; Page Up / Down cu o pagină;
- → deschide un folder închis, pe unul deschis coboară la primul copil;
- ← închide un folder deschis, altfel urcă la părinte;
- ↵ deschide rândul (un fișier: în editor; un folder: îl deschide / închide);
- scrisul caută după nume (o zonă care are o căutare a ei o pornește, ca arborele proiectului;
  celelalte sar la rândul care începe cu ce s-a scris);
- **cât e deschis un câmp** (fișier / folder nou, redenumire, căutarea panoului) tastele sunt
  ale câmpului: ← → mută cursorul în text, ↵ confirmă, Esc renunță; rândurile de sub el nu
  primesc nimic.

## Cum

O singură componentă, `ui_components::row_keys`: ce face o tastă pe niște rânduri (un pas:
alege rândul i, deschide / închide folderul i, deschide rândul i), din ce spun rândurile despre
ele (câte sunt, adâncimea, dacă e folder și dacă e deschis, numele) — fără să știe ce sunt.
Fiecare zonă își dă rândurile și face pasul (o selecție, o deschidere, un fișier deschis). Ce
are deja taste făcute de mână trece pe componentă, comportamentul păstrat.

## Părțile

| Parte | Ce îi trebuie | Starea |
|---|---|---|
| `row_keys` (componenta) | pașii, căutarea după primele litere, testele | done (113a) |
| Arborele proiectului | nimic din tastatură azi: rândurile pe componentă; câmpul nou / redenumirea neatinse | done (113a) |
| Sesiunile agenților | nimic din tastatură azi | done (113b) |
| Structure | nimic din tastatură azi | done (113b) |
| Fereastra de diagrame | nimic din tastatură azi | done (113b) |
| Database (fereastra cu arborele) | taste de mână: pe componentă | done (113c) |
| Git (log, fișierele schimbate) | taste de mână / `changed_files`: pe componentă | done (113c) |
| Căutarea în proiect, rezultatele | câmp + listă: doar ↑ ↓ ale listei (Home / End / ← → ale câmpului) | lăsat (vezi 113c) |
| Task Manager, Services, istoricul local, HTTP (arborele cererilor) | taste de mână: pe componentă | done (113c) |
| `tree_table`, `changed_files` (componentele) | ale componentelor: pe `row_keys` | done (113c) |
| `data_grid`, `picker` | tabel pe celule / câmp + listă: altă regulă | lăsat (vezi 113c) |
| Focusul vizibil (inelul) în zona care are tastatura; Tab între câmp și rânduri | lipsă în panourile laterale | done (113d) |

## Pași

- **113a** — componenta `row_keys` și arborele proiectului.
- **113b** — panourile fără taste: sesiunile agenților, Structure, diagramele.
- **113c** — cele cu taste de mână, trecute pe componentă (fiecare cu testul tastelor ei).
- **113d** — focusul vizibil și Tab între părți.

## 113a — Făcut

- `ui_components::row_keys`: `step(key, At { current, page }, &dyn Rows) -> Option<Step>`
  (`Select`, `Unfold`, `Fold`, `Open`) și `TypeAhead` (literele scrise sar la rândul care
  începe cu ele; aceeași literă din nou merge la următorul; o pauză de 0,9 s începe alt nume).
  Rândurile spun doar câte sunt, adâncimea, dacă sunt foldere deschise și numele.
- Arborele proiectului: cât rândurile au tastatura (`Keys::Tree`), tastele merg prin
  componentă (`panel/keys.rs`): ↑ ↓ Home End Page Up / Down aleg și derulează la rând
  (`reveal`), → / ← deschid / închid folderul ca un clic (citit pe firul listării, niciodată
  pe al ferestrei), urcă la părinte sau intră în folder, ↵ deschide fișierul în editor sau
  folderul. Scrisul pe rânduri pornește în continuare căutarea panoului (cum era). Cât e
  deschis câmpul unui fișier nou sau al unei redenumiri, tastele sunt ale câmpului.
- Teste: pașii componentei, literele, și tastele arborelui pe un proiect de probă (inclusiv
  câmpul deschis care nu lasă rândurile să se miște).

## 113a — Lăsat

- ⇧ + săgeți (selecția extinsă din tastatură): la 113c, odată cu celelalte zone.
- Inelul de focus al zonei: 113d.

## 113b — Făcut

- **Sesiunile agenților:** un rând ales (ținut de panou, desenat cu evidențierea comună: în
  accent cât panoul are tastatura, gri altfel), pus și de clic; ↑ ↓ Home End Page Up / Down,
  → / ← pe foldere (deschise / închise ca la clic), ↵ continuă sesiunea în terminalul ei (care
  primește tastatura) sau deschide / închide folderul; scrisul pe rânduri pornește căutarea
  panoului. Cât un câmp are tastele (căutarea, o redenumire, lista agenților), rândurile nu.
- **Structure:** clic pe panou îi dă tastatura (`takes_keys`); rândul aprins e cel ales din
  taste cât panoul are tastatura, altfel cel de la cursor (ca înainte); ↑ ↓ Home End Page Up /
  Down îl mută și panoul derulează la el, ← urcă la declarația care îl ține, ↵ îl arată în
  editor (care primește tastatura).
- **Diagramele:** clic pe fereastră îi dă tastatura; rândul ales ținut după cale (rămâne la
  o listare din nou); → / ← deschid și închid folderele, ↵ deschide diagrama (tab-ul ei
  primește tastatura) sau folderul; cât se scrie un nume, tastele sunt ale câmpului.
- Teste pentru fiecare: mutarea, capetele, folderele, ↵ și predarea tastaturii, câmpul care
  ține tastele, tastatura plecată în altă parte.

## 113b — Lăsat

- Structure și diagramele (în dreapta) iau acum tastatura la un clic, cum o iau panourile din
  stânga: după un clic pe un rând, scrisul nu mai merge în editor până nu dai clic în el (sau
  ↵, care o predă). Așa cere regula planului („un clic pe un rând îi dă focusul acelei zone”).

## 113b — Făcut după (cerut: „totul agnostic, scalabil, decuplat”)

- Ce ținea fiecare panou pe lângă pas (rândul ales, „are tastatura”, predarea după ↵,
  evidențierea rândului ales) e acum o singură parte a componentei, `row_keys::Cursor<K>`
  (cheia: locul rândului sau calea lui); derularea până la un rând e `row_keys::scrolled_to`.
  Sesiunile, Structure și diagramele nu mai au nimic din acestea scris de ele: doar
  adaptorul rândurilor (`Rows`) și ce înseamnă un pas. Arborele proiectului își păstrează
  selecția lui (mai bogată: mai multe rânduri, o ancoră).

## 113c — Făcut

- **Componentele:** `tree_table` (planul unei interogări, profilul) și `changed_files` (fișierele
  schimbate din Git: commit, log, comparații) iau pașii din `row_keys`; `changed_files` câștigă
  Page Up / Down. Derularea până la un rând din `log_view` e `scrolled_to`.
- **`row_keys::List(n)`:** adaptorul unei liste simple (fără foldere, fără nume de scris), ca
  nicio listă să nu-și scrie unul.
- **Database** (fereastra cu arborele surselor) și **Services**: pașii din `row_keys` (filtrând,
  toate rândurile se văd deschise: ← urcă la părinte), derularea din `scrolled_to`; Esc golește
  filtrul, ca înainte.
- **Git** (log-ul commiturilor) și **istoricul local**: `List` + `step` (câștigă Page Up / Down;
  istoricul și Home / End); ↵ și Esc rămân ale lor; derularea din `scrolled_to`.
- **HTTP** (arborele cererilor): pașii și derularea din componentă; cât se scrie în căutare,
  rândurile primesc tot doar ↑ ↓ și ↵ (restul e al câmpului).
- **Task Manager:** tastele tabelului într-o singură funcție pe `row_keys` (grup → părți →
  programele unei părți); ↓ / → fără nimic ales merg în continuare la prima parte.
- Comportamentul păstrat: testele de taste ale fiecărei zone (vechi) trec neschimbate.

## 113c — Lăsat (cu motiv)

- **Formularele** (sursele Database, schema unei tabele): ↑ ↓ mută între câmpuri, nu printre
  rânduri — altă regulă.
- **Câmp + listă** (căutarea în proiect, selectorul de proiecte, sugestiile, listele din consolă,
  `picker`): Home / End / ← → sunt ale câmpului de deasupra, iar lista ia doar ↑ ↓ — exact ce
  cere regula planului pentru un câmp deschis.
- **`data_grid`:** un tabel pe celule (↑ ↓ ← → între celule), nu pe rânduri cu foldere.
- **Profilerul** derulează un text; **recenzia remote** folosește ← → ca să aleagă partea.
- **Task Manager:** → pe o parte fără programe nu mai coboară la rândul de dedesubt (ca peste
  tot: pe un rând fără nimic de deschis, → nu face nimic).

## 113d — Hotărât (2026-12-04)

- **Conturul zonei care are tastatura:** fin, discret, deloc invaziv; din culorile temei alese
  (accentul ei, cu o transparență mică, ca să se potrivească în lumină și în întuneric și cu
  orice temă); vizibil cât zona are tastatura. Din componenta comună (`ds::focus_ring`),
  desenat de aplicație pentru orice panou — niciun modul nu-l desenează singur.
- **Tab între părți:** prin contractul comun al părților (`Controls`), la fel în fiecare zonă.

## 113a–c — Review-ul (2026-12-04): făcut

- **Sesiunile:** rândul ales ținut după identitatea lui (agentul și id-ul sesiunii, id-ul
  folderului, al favoritului dispărut), nu după loc: o listă făcută din nou (o citire, un pin,
  un folder deschis) nu-l mai mută pe altă sesiune, iar ↵ continuă tot sesiunea aleasă.
- **O tastă de mișcare fără efect** (↓ pe ultimul rând, ← pe nivelul de sus) e luată de zonă
  (`row_keys::is_row_key`): nu mai ajunge la documentul ascuns al unui tab (log-ul Git,
  istoricul local).
- **Fără nimic ales:** ↑ și Page Up aleg primul rând (ca înainte în majoritatea zonelor); End,
  ultimul.
- **Fișierele schimbate:** ↵ fără nimic ales merge mai departe la vederea care le ține.
- **Structure:** un clic pe o utilizare sau o problemă păstrează rândul aprins (nu mai sare la
  primul); literele scrise sar la o declarație după nume. **Diagramele:** literele sar la un
  nume; rândul ales din taste e și locul unde se face ce e nou (ca la clic).
- **Sesiunile:** literele scrise pe rânduri se adaugă la căutarea existentă, nu o înlocuiesc.

Lăsat, cu motiv: după un clic pe un rând în Structure sau în Diagrame, tastatura rămâne la panou
(ca în arborele proiectului și în panourile din stânga), cum cere regula planului; ↵ o predă
editorului sau tab-ului deschis.

## 113d — Făcut

- **Conturul zonei care are tastatura:** `ds::FocusRing` (lățime, cât de tare, pe ce parte a
  marginii), cu `CONTROL` — inelul de azi al controalelor, neschimbat (`focus_ring` îl
  desenează) — și `AREA`: un pixel în accentul temei la 45 %, pe interiorul marginii (zonele se
  ating de vecine). Aplicația îl desenează peste cardul panoului lateral sau al ferestrei de jos
  cât acesta are tastatura (niciodată sub o fereastră deschisă peste editor); niciun modul nu-l
  desenează. Urmează tema aleasă (accentul ei), în lumină și în întuneric.
- **Tab între câmp și rânduri:** `row_keys::tab_between`, în arborele proiectului, sesiuni,
  Database, Services și HTTP (Tab sau ⇧Tab: din câmp la rânduri și înapoi); un nume scris (un
  fișier nou, o redenumire) sau o listă deschisă își păstrează Tab-ul. Celelalte părți ale unei
  zone se parcurg deja cu Tab prin `Controls`.
- Teste: inelul celor două feluri (al controlului, desenat exact ca înainte), cardul conturat
  doar cât are tastatura, Tab în componentă, în arbore și în sesiuni.

## 113d — Review-ul și ce s-a găsit încercând (2026-12-05): făcut

- **Săgețile și ↵ nu mergeau mereu în sesiuni** (raportat cu o captură): panoul ținea un semn
  al lui „am tastatura”, aprins doar de un clic pe un rând — dat cu tastatura prin alt clic (pe
  antet, pe locul gol) sau după ce ea plecase și venise înapoi, ignora tastele. Acum semnul vine
  de la aplicație la fiecare desen (`Cursor::follow_focus(ctx.focused)`) și o tastă care ajunge
  la rânduri le dă tastatura (`take_keys`): tastele nu mai sunt refuzate de panou (aplicația le
  trimite doar zonei care are tastatura). La fel în Structure și în diagrame.
- **Arborele proiectului:** cât lista rezultatelor căutării e pe ecran, Tab nu mai dă tastele
  arborelui ascuns de sub ea.
- **Sesiunile:** Tab din căutare dă rândurilor tastele; rândul ales e găsit o dată pe desen, nu
  făcut pentru fiecare rând.
- **Structure:** rândul ales e o declarație — găsit din nou după nume și nivel când schița se
  face din nou (o declarație nouă deasupra nu-l mai mută pe alta; dispărută: niciunul).
- **Database / Services:** ← pe un rând de sus cât e activ filtrul e luat, ca orice tastă de
  rânduri fără efect.
- **Componenta:** Page Down adună fără depășire (`saturating_add`).
- **Obiceiuri păstrate:** în Task Manager, în planul unei interogări (`tree_table`) și în arborele
  HTTP, ↑ fără nimic ales merge la ultimul rând (cum era acolo); în HTTP, → pe o cerere coboară
  la rândul următor.

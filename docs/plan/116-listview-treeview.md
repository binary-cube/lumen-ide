# 116 — `ListView` și `TreeView`: o singură componentă de liste și arbori

Cerut 2026-12-05: „ce face fiecare zonă care folosește acest sistem de tree și ce nevoie are
fiecare, ca să facem o componentă super configurabilă, extensibilă […] ListView și TreeView,
și poate TreeView extinde ListView […] foarte important să fie super bine gândită și optimă
pentru volum super mare de itemi și icons […] cu drag & drop, expand / collapse […] și
decoratori (PROD și acel numeric)”. Întâi planul, cu bife; apoi câte o zonă, implementată și
testată acolo, înainte de următoarea.

## Ce avem azi

Piese comune, fiecare un singur lucru, pe care fiecare zonă le compune singură:

- `tree` — `chevron`, `guides`, `highlight`, `item` (accesibilitatea unui rând), `TreeList`
  (ce rânduri de o înălțime se văd), `EntryLayout` + `entry_icon` (un arbore de fișiere),
  `Unfold` (animația deschiderii), `FileIcons`.
- `row_keys` — tastele (`step`, `TypeAhead`, `Cursor`, `scrolled_to`).
- `ds::RowHighlight` — rândul ales / sub mouse / cu tastele (`.keyed`); `ds::KeysRing` —
  inelul de Tab doar în jurul a ce nu-și arată singur focusul.
- `tree_table` (arbore pe coloane), `changed_files` (arborele fișierelor schimbate),
  `log_view`, `data_grid`, `picker` — componente întregi, fiecare cu modelul ei.

Fiecare zonă își ține deci singură: lista aplatizată a rândurilor, selecția, derularea,
desenul rândului, insignele din dreapta, tragerea, redenumirea pe loc. Aceleași lucruri,
scrise de ~20 de ori, fiecare puțin altfel (ce s-a văzut azi: o zonă sărea părinții la ↑ ↓,
alta avea conturul dublu, alta nu derula după rândul ales).

## Analiza zonelor

Volum: cât poate ține realist (S < 100, M < 5 000, L < 100 000, XL peste).

| Zonă | Ce arată | Volum | Are azi | Îi lipsește / de unificat |
|---|---|---|---|---|
| Arborele proiectului (`project/tree`) | fișiere, foldere | XL | rânduri vizibile doar, citire la cerere a folderelor, selecție multiplă (⌘ / ⇧), redenumire și fișier nou pe loc, drag & drop, mărci (git, notițe), iconițe, animație de deschidere, tastele (113a) | modelul lui de rânduri e al lui; insignele și notițele desenate de mână |
| Database: explorer (`database/explorer/window`) | surse → scheme → tabele → coloane, indexuri, chei | XL | foldere, încărcare la cerere, filtru, insigne (PROD, număr), detaliu secundar (driver), tastele | coloana din dreapta aliniată de mână; rândurile refăcute într-un `Vec` la fiecare schimbare |
| Database: sursele (fereastra) | foldere, surse | M | foldere, drag & drop în foldere, insigne PROD + număr + driver aliniate, tastele (azi) | același desen ca explorer-ul, scris a doua oară |
| Database: schema / crearea | coloane, chei, indexuri | M | selecție, insigne | listă simplă, desen propriu |
| Git: ramuri și locuri (`log_view/branches`) | secțiuni, foldere de ramuri, ramuri, etichete | L | secțiuni, foldere, filtru, insigne (ahead / behind), încărcare | secțiunile scrise de mână |
| Git: fișierele unui commit / schimbate (`changed_files`) | arbore de fișiere | L | componentă comună, mărci de stare | e deja componentă: devine un `TreeView` configurat |
| Sesiunile agenților | foldere, sesiuni | M | foldere, favorite, redenumire, tastele | desen propriu |
| Structure | simbolurile fișierului | L | tastele, căutare după litere | desen propriu |
| Fereastra de diagrame | foldere, fișiere | M | tastele, selecție | desen propriu |
| HTTP: arborele cererilor | foldere, cereri | M | `TreeList`, tastele, redenumire | desen propriu |
| Services | grupuri, servicii | S–M | `TreeList`, selecție multiplă, tastele | desen propriu |
| Task Manager | grupuri, părți, programe (pe coloane) | M | coloane, grupuri, inelul pe rând (`keyed`), tastele | tabel: rămâne pe `table` / `tree_table`, ia doar rândul și tastele |
| Mărimea folderelor | foldere cu mărimi | L | bare de mărime | desen propriu |
| Proiecte la distanță: folderele | foldere de pe server | L | încărcare la cerere | desen propriu |
| Istoricul local | versiuni | M | tastele | listă simplă |
| Rezultatele căutării | fișiere → potriviri | XL | grupuri, potriviri evidențiate | desen propriu |
| Lista proiectelor | proiecte, sesiuni | S | avatar, insigne | listă simplă |
| `tree_table` (componentă) | arbore pe coloane (profilul unei interogări) | M | componentă | rămâne; își ia rândurile din `TreeView` |

### Ce se vede în zone (din capturile utilizatorului, 2026-12-05)

Ce trebuie să poată componenta, adunat din cum arată zonele azi (lista crește: utilizatorul
adaugă ce mai găsește):

| Zonă | Ce se vede |
|---|---|
| Arborele proiectului | ghidajele pe fiecare nivel; iconițe după tipul fișierului (Rust) și foldere colorate după rol (`src`, `tests`, `tools`); rândul ales pe toată lățimea; în antet: nou, arată fișierul curent, deschide tot / închide tot, meniu, ascunde; câmpul de căutare deasupra |
| Database (panoul) | foldere și surse cu numele **îngroșat**; text secundar pe același rând, după nume (`PostgreSQL · every project`); insigna PROD și numărul aliniate pe coloane în dreapta; săgeată pe o sursă necitită încă (se deschide la cerere); ghidaje; filtru |
| Git: locurile commit-ului | secțiuni cu iconiță și titlu cu majuscule (etichete, REMOTES); rânduri cu iconiță (eticheta); foldere (un remote) cu săgeată; rânduri fără iconiță sub ele |
| Git: ramurile din log | rânduri fixate sus (All branches, HEAD (main) — cel curent în accent); o secțiune care se pliază (Local, îngroșată); foldere din numele ramurii (`a` → `b`); iconiță pe fiecare ramură |
| Diagrame | foldere imbricate adânc; iconițe colorate pentru fișierele zonei |

De aici, în plus față de cele de mai sus:

- **secțiuni de două feluri**: titluri fixe (REMOTES) și secțiuni care se pliază ca un nod
  (Local), amândouă cu iconiță opțională;
- **rânduri fixate** deasupra listei (All branches, HEAD), care nu derulează cu ea, sau la
  începutul ei;
- **elementul curent** (HEAD, fișierul deschis) într-un ton al lui (accent), deosebit de cel
  ales;
- **greutatea și tonul textului** pe rând (îngroșat, estompat), din model;
- **iconița cu tonul ei** (un folder după rol, un fișier după tip, o sursă după culoarea ei);
- **comenzile din antet** ale panoului care țin de arbore: deschide tot, închide tot, arată
  elementul curent (derulat și deschis până la el) — oferite de componentă, folosite de
  panou;
- **imbricare adâncă**: indentarea plafonată unde lățimea nu mai ajunge (numele rămân
  citibile), ghidajele continuă.

Rămân pe componentele lor (au alt rost, nu sunt liste de navigat): `picker`, meniurile,
completarea, `data_grid`, `log_view` (liniile unui jurnal). Iau doar piesele comune (rândul,
tastele) unde se potrivesc.

## Designul

### `ListView` — o listă de rânduri

- **Datele prin contract, niciodată copiate.** Zona dă un `ListSource` (trăsătură): câte
  rânduri, cheia stabilă a rândului `i` (un id, nu poziția), și ce arată, cerut doar pentru
  rândurile vizibile. Componenta nu ține o copie a datelor.
- **Doar ce se vede.** Se așază și se desenează doar rândurile din fereastră (`TreeList`
  generalizat), oricât de multe ar fi; înălțimea rândului fixă (densitate configurabilă),
  deci poziția oricărui rând e o înmulțire, nu o parcurgere.
- **Celula, configurabilă.** Un rând are părți standard, fiecare opțională: iconiță
  (`IconId`, flyweight), text principal (cu potrivirile filtrului evidențiate), text secundar
  estompat, **decoratori** în dreapta, notiță, marcă în stânga (`SideMark`). Ce nu se
  potrivește: un rând desenat de zonă (`paint_row`, metodă implicită suprascrisă).
- **Decoratori** (ce se vede la PROD și la număr): `Badge` (ton, text), număr, punct,
  iconiță de stare, bară de mărime — așezați în **coloane aliniate** între rânduri (lățimea
  fiecărei coloane măsurată o dată pe generație, nu pe cadru), ca PROD-urile și numerele să
  stea unele sub altele.
- **Secțiuni**: titluri care nu sunt rânduri de ales (PROJECT, EVERY PROJECT), sărite de
  taste; o secțiune goală își spune golul.
- **Selecția**: una sau mai multe (⌘ / Ctrl, ⇧ cu ancoră), ținută după cheie (supraviețuiește
  filtrului, sortării, reîmprospătării); rândul ales, cel sub mouse, cel cu tastele
  (`RowHighlight` + `.keyed`); lista fără tastatură: alegerea în gri.
- **Tastele**: `row_keys` (↑ ↓ Home End Page, căutare după litere), focusul prin `KeysRing` /
  `.keyed`; Tab între listă și câmpul ei.
- **Derularea**: bara comună (`EdgeScrollbar`, trasă, cu rotița), rândul ales adus în vedere
  (`scrolled_to`), poziția păstrată la reîmprospătare (ancorată pe cheia rândului de sus).
- **Meniul de click dreapta**: ținta (rândurile alese) dată ca `ActionContext`, meniul e al
  aplicației.
- **Drag & drop**: o sursă (ce se trage, după chei) și o țintă (`can_drop` → înainte / după /
  în), linia sau conturul țintei desenate de componentă, derulare automată la margini;
  aceeași pentru tragerea între zone (fișiere din arbore în editor).
- **Rânduri de editat pe loc**: redenumirea și un element nou — un câmp (`TextInput`) în
  locul textului; cât e deschis, tastele sunt ale câmpului (regula din 113).
- **Stări**: goală, se încarcă (un rând de încărcare, nu un ecran), eroare.
- **Accesibilitatea**: fiecare rând își spune numele, locul („3 din 10”), starea.
- **Animația**: rânduri care apar / pleacă (`anim`), oprită cu animațiile.

### `TreeView` — un `ListView` peste un arbore

- **Extinde `ListView`**: aceleași rânduri, aceeași selecție, aceleași taste — plus adâncimea,
  săgeata de pliere, ghidajele, deschiderea.
- **Liniile care unesc nivelurile** (ghidajele de indentare, ca în arborele proiectului): o
  linie verticală subțire sub fiecare folder deschis, de la primul copil până la ultimul, pe
  fiecare nivel; cea a folderului în care e rândul ales (sau cel cu tastele) ceva mai
  vizibilă; opționale (o zonă le poate opri), în culoarea temei (`indent_guide`). Desenate doar
  pentru rândurile vizibile, ca segmente pe rând (`tree::guides`), fără să parcurgă arborele;
  continuă corect și când primul sau ultimul copil e derulat afară din vedere.
- **Modelul**: un `TreeSource` (copiii unui nod, după cheie; dacă are copii; dacă sunt deja
  citiți). Componenta ține doar **lista aplatizată a nodurilor deschise**, refăcută **parțial**
  la o deschidere (se inserează doar copiii nodului, nu tot arborele) și ținută după o
  generație (nimic refăcut pe cadru).
- **Încărcare la cerere**: un nod necitit arată un rând de încărcare; citirea e pe un worker,
  niciodată pe firul ferestrei (regula proiectului); se deschide când vin copiii.
- **Expand / collapse**: clic pe săgeată, → / ←, dublu-clic, „deschide tot / închide tot”;
  starea deschisă ținută după cheie (și salvată, unde zona vrea).
- **Filtrul**: păstrează potrivirile și strămoșii lor, deschide drumul până la ele;
  potrivirile evidențiate.
- **Drag & drop**: „în” un nod (folder), cu deschiderea lui după o clipă de așteptare.
- **Animația deschiderii**: `tree::Unfold` (rândurile alunecă).

### Volum mare — ce se măsoară înainte de a alege (regula „măsoară înainte”)

- 1 000 000 de rânduri într-o listă, 100 000 de noduri deschise într-un arbore: aplatizarea,
  o deschidere, o derulare, un cadru — timpi scriși aici.
- Memoria pe rând: ținta, câțiva octeți (o cheie, o adâncime), nimic per rând nevăzut.
- Textele formate (`shape_line`) doar pentru rândurile vizibile, păstrate după (cheie,
  generație); iconițele după `IconId`.
- Niciun `Vec` nou pe cadru (testul „o redesenare identică nu alocă”).

## Inelul tastaturii: `RowHighlight::keyed` și `KeysRing`

| Unde | Ce | Stare |
|---|---|---|
| `ds::RowHighlight::keyed` | marginea rândului cu tastele, o linie (nu un inel desenat peste) | done (2026-12-05) |
| `ds::KeysRing` | inelul de Tab doar în jurul a ce nu-și arată singur focusul | done (2026-12-05) |
| Task Manager | rândurile (toate felurile, grupurile incluse) și filtrul | done (2026-12-05) |
| `ListView` / `TreeView` | hotărât cu utilizatorul (2026-12-05): cardul spune *că* are tastele (inelul aplicației, `FocusRing::AREA`), plinul rândului ales spune *care* rând (accent / gri); `.keyed` doar prin opțiunea `ListLook::keys_edge`, oprită implicit peste tot (și cu filtru: cerut 2026-12-05, încurca redenumirea) și niciodată sub un câmp de redenumire; păstrată pentru zonele care o vor cere | done (116c) |
| Celelalte zone | prin `ListView` / `TreeView`, odată cu fiecare | cu fiecare zonă |

## Zonele, de bifat

Ordinea (cerut 2026-12-05: „la implementare doar o zonă de test mai aparte, ca să iterăm
repede”): întâi **zona de test, fereastra de diagrame** — un modul mic, separat de tot ce e
important, cu un arbore adevărat (foldere imbricate adânc, fișiere cu iconițe colorate, folder
nou, selecție, tastele). Acolo se iterează până componenta e bună (utilizatorul o încearcă
după fiecare pas); abia apoi celelalte, de la mijloc spre cele mari. Una e `done` abia după
gate-ul pasului ei și o verificare în aplicație.

| # | Zonă | ListView / TreeView | Stare |
|---|---|---|---|
| 1 | **Fereastra de diagrame — zona de test** | TreeView | trecută (116a), de încercat de utilizator |
| 2 | Database: fereastra surselor | TreeView (secțiuni, foldere, PROD + număr + driver, drag & drop) | trecută (116d), de încercat de utilizator |
| 3 | Database: explorer | TreeView (încărcare la cerere, XL) | trecută (116e), de încercat de utilizator |
| 4 | Arborele proiectului | TreeView (XL, redenumire, fișier nou, selecție multiplă, mărci) | trecută (116f), de încercat de utilizator |
| 5 | Git: ramuri și locuri | TreeView (secțiuni, foldere) | trecută (116g), de încercat de utilizator |
| 6 | `changed_files` (Git: commit, fișiere schimbate; cerut 2026-12-06: „sa avem search-urile / filtrarile”) | TreeView configurat: căutarea fișierelor (`SearchField` + filtrul arborelui), numărul de fișiere al folderului ca detaliu, semnul stării la dreapta, strânge / desfă tot | trecută (116j), de încercat de utilizator |
| 6″ | Git: locurile ferestrei de commit (Workspace: File status / History / Search, BRANCHES cu foldere, TAGS; cerut 2026-12-06) | TreeView (secțiuni, foldere, rândul în vigoare aprins) | trecută (116h), de încercat de utilizator |
| 6′ | Git: listele cu bife ale commit-ului (Staged / Unstaged files) | ListView cu bifă pe rând (`Row::check`, bifa titlului pentru toată lista) | trecută (116k), de încercat de utilizator |
| 7 | Sesiunile agenților | TreeView (steaua și „⋮” ca butoane în rând, memoria și luna terminalului, rândul colorat de etichetă) | trecută (116r), de încercat |
| 8 | Structure | TreeView (litera felului, eticheta în fontul de cod, derulat cu secțiunile de deasupra) | trecută (116p), de încercat |
| 9 | HTTP: arborele cererilor | TreeView (metoda cererii în locul iconiței, colecția numită pe rândul ei, cererea trasă în alt folder) | trecută (116s), de încercat |
| 10 | Services | TreeView (starea serviciului ca decorație: spinner, alertă, insigna tranzacției) | trecută (116q), de încercat |
| 11 | Mărimea folderelor | ListView plat (bara de mărime ca decorație, pătrățelul feliei înaintea iconiței) | trecută (116t), de încercat |
| 12 | Proiecte la distanță: folderele | ListView (pasul 2) și TreeView cu bife, încărcat la cerere (pasul 3) | trecută (116u), de încercat |
| 13 | Rezultatele căutării | ListView cu secțiuni fixate (nu arbore: lista e plată) | trecută (116v), de încercat |
| 14 | Istoricul local | ListView (rânduri-card, „Revert” ca buton în rând) | trecută (116m), de încercat de utilizator |
| 15 | Lista proiectelor | TreeView (nouă feluri de rânduri, șase înălțimi: pregătite în 116n) | trecută (116o), de încercat |
| 16 | Database: schema / crearea | ListView (doar coloanele indexului: restul e formular) | amânată, în `TODO.md` |
| 17 | Task Manager | rândul și tastele (rămâne tabel) | trecută (116w) |
| 18 | `tree_table` | rândurile din TreeView | trecută (116x) |

## Pași

- **116a** — `ListView`: contractul (`ListSource`), rândurile vizibile, celula standard și
  decoratorii aliniați, secțiunile, selecția, tastele, derularea, `.keyed` / `KeysRing`,
  accesibilitatea; pagina din ghidul UI; testele (inclusiv volumul și „nu alocă”); măsurătorile
  scrise aici.
- **116b** — `TreeView` peste `ListView`: modelul, aplatizarea parțială, expand / collapse,
  liniile care unesc nivelurile, încărcarea la cerere, filtrul, animația; testele și
  măsurătorile.
- **116c** — drag & drop (sursă, țintă, înainte / după / în, derulare la margini) și rândurile
  de editat pe loc (redenumire, element nou).

  **Făcut (116a, prima iterație, necomis — utilizatorul vrea să vadă codul):**
  - `ui-components`: `list_view.rs` (+ `list_view/paint.rs`) și `tree_view.rs`.
    - `ListSource` (generație, număr, cheie, `Row` împrumutat: etichetă, iconiță, detaliu,
      tare / estompat, până la 4 decoratori — insignă, număr, text — în coloane aliniate pe
      rândurile vizibile);
    - `ListView<K>` ține tot ce ține de desen și input: `Cursor` (rândul ales, tastele),
      `TypeAhead`, derularea și bara (`EdgeScrollbar`), hover, ținta unui drag, rândul editat
      (`editing_at` dă locul câmpului); răspunde cu `ListEvent` (`Chosen`, `Opened`,
      `Toggled`);
    - `TreeView<K>` = `ListView` + folderele închise (după cheie) + rândurile arătate,
      recalculate doar la (generație, plieri) schimbate; liniile de ghidaj, chevronul,
      tastele de arbore (← / → / ↵), click pe folder pliază.
  - Fereastra de diagrame trecută pe `TreeView<PathBuf>`: sursa `Entries` citește intrările
    fără copie; câmpurile `folded`, `rows`, `hovered`, `scroll`, `content_h`, `bar`,
    `cursor`, `ahead` și calculul rândurilor vizibile au dispărut din modul; tastele
    (`window/keys.rs`) au scăzut de la ~110 la ~45 de rânduri. Comportamentul păstrat:
    redenumirea pe loc, drag & drop cu ținta luminată, cardul tras, starea goală, folderul
    curent.
  - Pagini în ghid: `docs/ui/components/list-view.md`, `tree-view.md`; rând nou în
    `.claude/rules/ui-components.md`.
  - Teste: 5 în `ui-components` (inclusiv 100 000 de noduri: ~11 rânduri desenate oriunde
    e derulat, rândurile arătate calculate o dată pe generație) + cele 11 ale ferestrei de
    diagrame, neschimbate în ce verifică.

  **Lăsat (116a, pentru iterațiile următoare):** secțiunile și rândurile fixate, `.keyed` pe
  rândul ales (după ce încearcă utilizatorul), testul „o repictare identică nu alocă” pentru
  listă, măsurătorile scrise aici; drag & drop și editarea în componentă rămân 116c (acum
  ținta și locul câmpului sunt ale listei, logica tragerii a modulului).

  **Făcut (116b, necomis):**
  - `row_keys`: `Rows::selectable` (implicit da) — tastele (↑ ↓, Home / End, pagini, ←
    spre părinte, literele) sar peste titluri, pentru toate listele care folosesc `row_keys`.
  - `ListView`: `Row::header` (titlu între rânduri: mic, estompat, nealegibil, neclicabil),
    `Row::current` (elementul curent în accent), `ListSource::pinned` (rânduri fixate sus,
    restul derulează sub ele, bara doar pe partea care derulează), `ListLook::keys_edge`,
    `ListLook::active_guide` (ghidajul folderului rândului ales mai vizibil, culoare nouă în
    paletă `indent_guide_active` / `tree.indentGuide.active`), indentarea plafonată la
    jumătate din lățime (`MOST_INDENT`); un rând care iese întreg din parte nu mai e
    înregistrat ca desenat. Locul rândului ales și ghidajul activ se află o dată pe
    (rânduri arătate, alegere), nu pe cadru.
  - Nimic alocat la o redesenare identică (testat): numerele scrise pe stivă, etichetele
    tăiate cu `draw_ellipsized`.
  - `TreeView`: `fold_all`, `reveal` (deschide drumul, alege, derulează la cadrul următor).
  - Teste: titluri + rânduri fixate, „nu alocă”, numărul, ghidajul activ, reveal / fold_all,
    tastele peste titluri în `row_keys`.
  - **Măsurători** (release, 2026-12-05, 1 000 000 de noduri, o treime foldere): rândurile
    arătate calculate în ~2,6 ms (toate deschise), după o pliere ~3,1 ms; un cadru (~29 de
    rânduri, scala 2) ~5 µs, la fel derulat la rândul 600 000; memoria: 8 octeți pe rând
    arătat.

  **Lăsat (116b):** filtrul (păstrează potrivirile și strămoșii) și încărcarea la cerere vin
  cu primele zone care le au (sursele / explorer-ul din Database); animația deschiderii
  (`tree::Unfold`) — diagramele n-au avut-o, se adaugă când o zonă care o are trece pe
  componentă; butoanele de antet (deschide / închide tot, arată curentul) le pune panoul
  care le vrea, componenta are metodele.

  **Făcut (116c, necomis):**
  - **Drag & drop în componentă** (`list_view/drag.rs`): apăsarea, pragul (4 px), ținta —
    folderul de sub mouse, folderul unei frunze, `DropInto::Top` sub rânduri — întrebată
    proprietarului (`accepts`), luminată, cardul tras (`drag_card`), derularea singură lângă
    marginea de sus / jos (cadre cerute doar cât se mișcă), `ListEvent::Dropped`; o apăsare
    lăsată fără mișcare e click.
  - **Redenumirea pe loc** (`list_view/edit.rs`): câmpul ținut de listă, desenat în locul
    etichetei cu stilul comun (`ds::field_style`), tastele lui, `ListEvent::Renamed` (numele
    verificat de proprietar); renunțat la Esc, la o apăsare în altă parte, la un drag, când
    pleacă tastatura.
  - **Animația plierii**: `tree::Unfold` aplicat în listă (rândurile alunecă, cele noi ies de
    sub folder, tăiate de unde încep); doar la o pliere, nu la filtru sau la o listare nouă.
  - **Filtrul**: `TreeView::set_filter` (potrivirile, fără diferență de majuscule, și
    folderele de pe drum, deschise; textul găsit în accent, fără alocare la desen) și câmpul
    lui în componentă (`with_filter(Filter { placeholder, nothing, letters })`): câmpul comun
    deasupra rândurilor, Tab între el și rânduri, Esc îl golește, ↑ ↓ ↵ trec la rânduri,
    comenzile de editare, „nimic nu se potrivește”; literele tastate pe rânduri sar la un nume
    (`Letters::Jump`, cum era în diagrame) sau intră în filtru (`Letters::Filter`, cum e în
    Database) — ca fiecare zonă să-și păstreze comportamentul. Conturul `keyed` pe rândul ales rămâne oprit și cu filtru (cerut 2026-12-05: cu
    el, câmpul de redenumire nu se vedea bine) și nu se desenează niciodată sub un câmp;
    opțiunea rămâne pentru zonele care o vor.
  - **Diagrame**: au pierdut `pressed`, `dragging`, `Dragging`, `DRAG_START`, `renaming`,
    stilul câmpului lor, `drag_to`, tastele câmpului, desenul cardului și al câmpului; au
    câștigat filtrul (texte noi în `locales`). Câmpul de redenumire ia stilul comun
    (colțurile `radius::MD`, marginea accent) în locul celui propriu.
  - Teste: drag (folder, frunză, sus, refuzat, click), redenumire, filtru, alunecare, derulare
    la margine, câmpul de filtru (litere, Tab, ↓, Esc), plus testul ferestrei de diagrame cu
    filtrul.

  **Lăsat (116c):** „înainte / după” la drag (doar „în” acum: nicio zonă de test nu
  reordonează), deschiderea unui folder ținut sub un drag după o clipă, selecția multiplă,
  rândul nou de editat (fișier nou pe loc) — vin cu zonele care le au (arborele proiectului).
  *Făcute în 116c′, mai jos (cerute 2026-12-05).*

  **Făcut (116c′, necomis; cerut 2026-12-05: „ar fi bine să avem și feature-urile”):**
  fiecare e o opțiune a componentei, oprită implicit, ca nicio zonă să nu se schimbe fără să
  ceară.
  - **Înainte / după** (`ListLook::reorder`, `DropInto::Before` / `After`): sfertul de sus /
    jos al unui folder, jumătatea unei frunze; niciodată „după” un folder deschis (acolo e
    „în el”); o linie în accent între rânduri, de la adâncimea rândului; `accepts` decide tot
    proprietarul.
  - **Folderul care se deschide singur** (`ListLook::spring_open`, `SPRING_OPEN` = 600 ms):
    lista ține folderul închis de sub drag și de când, `next_frame` cere cadrul în care e
    gata, arborele îl deschide (alunecând). Pornit în fereastra de diagrame.
  - **Selecția multiplă** (`ListLook::multi`, `list_view/select.rs`): ⌘ / Ctrl+click adaugă
    sau scoate, ⇧+click alege șirul de la ultimul rând apăsat (peste titluri); click simplu,
    o tastă sau o literă lasă unul; ceilalți ținuți după cheie (`HashSet`: o verificare pe
    rând desenat), desenați cu plinul celui ales; `press_with`, `selection`, `is_selected`,
    `clear_selection`. Cheia listelor cere acum `Eq + Hash` (cum o cerea deja arborele).
  - **Elementul nou pe loc** (`begin_new(NewItem { under, folder, icon })`): un rând gol cu
    câmpul după folderul lui, un nivel mai adânc (sus, după rândurile fixate, fără folder),
    rândurile de după el mai jos cu un rând, derulat în vedere; locul lui se caută o dată pe
    rândurile arătate; ↵ → `ListEvent::Created { under, name, folder }`, Esc renunță. Arborele
    deschide folderul întâi, fără alunecare.
  - Teste: linia și „după” / „înainte” (și „sus” fără opțiune), ⌘ / ⇧ (și click simplu fără
    opțiune), rândul nou în listă (Esc, ↵) și în arbore (folderul deschis, rândurile
    mutate), folderul deschis sub drag (și rămas închis fără opțiune).

  **Lăsat (116c′):** ⇧+↑ / ↓ (tastele nu poartă modificatorii până la listă: vine cu zona
  care îl cere, prin `ViewerKey`); fereastra de diagrame rămâne cu un singur rând ales și cu
  „Untitled” la crearea unei diagrame (comportamentul ei de azi), opțiunile fiind acolo
  pentru când le vrea.

- **116d — Database: fereastra surselor** pe `TreeView`.

  **Făcut (116d, necomis):**
  - Componenta a primit ce-i lipsea zonei (opțiuni, implicitul neschimbat):
    - `RowKind::Note` (`Row::note`): o linie estompată, niciodată aleasă, sărită de taste
      („nicio sursă” sub o listă goală);
    - un titlu (`Row::header`) ține rândurile de la nivelul de sus de sub el până la
      următorul: un rând lăsat pe el, pe nota lui sau lângă un rând de sus intră în el
      (`DropInto::Folder` cu cheia titlului), luminat ca un folder;
    - `Row::mark` (semnul de culoare de la începutul rândului: culoarea sursei) și
      `Row::flag` (punctul după nume: schimbări neaplicate);
    - `ListLook::fold_by_chevron`: click pe rândul unui folder îl alege, doar chevronul îl
      pliază (cum era în fereastră);
    - `TreeSource::open`: o sursă care își ține singură plierile (editorul ferestrei își
      păstrează plierile și filtrul lui: un folder potrivit cu filtrul își arată tot
      conținutul).
  - Fereastra: `views/sources/rows.rs` (sursa peste rândurile editorului: titluri, notă,
    foldere cu număr și PROD, surse cu driver, PROD, culoare, punctul de schimbare, iconița
    motorului) și `views/sources/list.rs` (fostul `keys.rs`: tastele, apăsarea, tragerea,
    eliberarea, evenimentele aplicate editorului). Au dispărut desenul de mână al rândurilor
    (~270 de rânduri), `list_scroll`, `list_max`, `reveal_chosen`, `pressed`, `dragging`,
    `drop`, `drag_at`, `place_at`, `last_scope_above`, cardul tras propriu. Câștigă bara de
    derulare comună, hover-ul și ghidajele arborelui, derularea la margini în drag.
  - Teste: componenta (titlu ca țintă, nota sărită, chevronul, sursa cu plierile ei);
    fereastra: drag-ul unei surse într-un folder (în locul testului cardului), rotița pe
    listă, tastele (neschimbate).

  - **Nimic refăcut la fiecare cadru** (cerut 2026-12-05: „scopul e să facem mai bine”):
    rândurile editorului se țin sub `Editor::rows_stamp` (filtrul, plierile, fiecare folder și
    sursă — locul, numele) și se refac doar când se schimbă; amprenta e o trecere fără
    alocare, `list_rows` (cu numărătoarea pe folder) doar la o schimbare. Decorațiile stau
    în rândul însuși (`Decorations`, până la 4, în DTO-ul `Row`): o sursă le face când i se
    cere un rând, nimic ținut pentru ele, niciun `Vec` pe cadru.
  - **Animația plierii și aici** (cerut 2026-12-05): o sursă care își ține plierile se
    relistează la o pliere (locurile rândurilor se mută), așa că arborele ține cheile
    rândurilor de dinainte (doar la o pliere) și alunecă de la ele când sursa le dă din nou.

  **Lăsat (116d):** aspectul se aliniază la componentă (înălțimea titlurilor 30 în loc de
  28, fontul rândului, plinul alegerii), de văzut de utilizator.
  - **Titlurile au 28 peste tot** (cerut 2026-12-05): `ListLook::header_height` (implicit
    `HEADER_HEIGHT` = 28), oricât de înalte sunt rândurile. Înălțimea e a listei, nu a
    rândului (DTO-ul): cât timp titlurile și rândurile au aceeași înălțime, locul unui rând
    e un multiplu (nimic ținut, nimic parcurs); când diferă, începuturile rândurilor se
    adună o dată pe rândurile arătate (`list_view/heights.rs`) și se caută prin înjumătățire.
    Fereastra surselor are titlurile la 28 iar, rândurile la 30.

- **116e — Database: panoul (explorer-ul)** pe `TreeView` (cerut 2026-12-05: „da sa avem
  animatii”).

  **Făcut (116e, necomis):**
  - Componenta a primit ce-i lipsea panoului (opțiuni, implicitul neschimbat): culoarea
    proprie a etichetei (`Row::color`: o eroare în roșu, rândurile de sub o sursă puțin mai
    stinse), punctul de pe icon (`Row::icon_dot`: sesiunea deschisă / căzută, inelat în ce e
    sub el), detaliile aliniate pe o coloană (`ListLook::aligned_details`: tipurile coloanelor
    unui tabel, după cel mai lung nume dintre vecinii de același nivel; lățimile într-o listă
    refolosită de la cadru la cadru), iconul de sub mouse (`ListView::icon_at`,
    `icons_drawn`: ancora tooltip-ului).
  - Panoul (`views/window/nodes.rs`) citește rândurile arborelui de surse acolo unde sunt
    (`NodeRows`: nimic copiat în afară de textele insignelor, făcute o dată); rândurile se
    refac doar la o schimbare și generația crește doar dacă diferă de cele de dinainte.
    Arborele de surse își ține plierile (`TreeSource::open`), așa că o pliere alunecă prin
    cheile ținute (116d).
  - Comportamentul păstrat: un clic alege, chevronul pliază, dublu-clicul acționează (un
    grup deschis, datele unui tabel); ↵ acționează; ← cu filtru urcă la părinte; alegerea
    ferestrei (`selected`: meniuri, consolă, „reveal”) dată arborelui doar când ea sau
    rândurile s-au schimbat (rândul ei sau cel mai apropiat arătat); încărcarea la cerere,
    filtrul, rândurile de eroare / notă, numărul, TX și PROD ca decorații, culoarea sursei
    ca semn și culoare a iconului, tooltip-urile iconițelor.
  - Desenul de mână (evidențieri, ghidaje, chevron, iconițe, coloane, bara de derulare)
    scos: îl desenează componenta.
  - Teste: componenta (iconul sub mouse, detaliile aliniate), panoul (chevronul alunecă, un
    clic doar alege, dublu-clicul deschide grupul și tabelul).

  - **Închiderea alunecă și la ultimul folder** (cerut 2026-12-05: „cand strang prod, nu se
    mai animeaza … pai sunt itemi sub prod”): la închidere se mișcau doar rândurile de după
    bloc, iar cele din folder dispăreau pe loc, deci un folder fără nimic după el (`prod`,
    ultimul din listă) nu arăta nicio mișcare. Acum rândurile care pleacă sunt copiate o
    dată, la pliere, cât încap în înălțimea listei (`list_view/ghost.rs`), și desenate
    alunecând înapoi sub folder; eliberate când se oprește. Merge și pentru sursele care își
    țin plierile (nu le mai listează) și în toate arborii.

  - **PROD aliniat** (cerut 2026-12-05): un rând fără număr își punea PROD în coloana
    numărului. Componenta are acum `Decoration::Empty` (coloana ținută, nimic desenat):
    panoul dă mereu număr / TX / PROD pe locurile lor. O coloană goală pe toate rândurile nu
    mai ia loc, iar eticheta ajunge până la ultima decorație a rândului ei (un rând fără
    nimic, până la capăt).
  - **Costul** (cerut: „super optim … volum mare de date”): copia rândurilor care pleacă se
    face doar la o pliere, cât încape în înălțimea listei, și se eliberează la oprire; în
    cadre nu se alocă nimic nou (coloanele detaliilor într-o listă refolosită, decorațiile
    în rând); cadrele se cer doar cât alunecă ceva; rândurile panoului se refac doar la o
    schimbare, iar generația crește doar dacă ies altele (altfel arborele nu reface nimic).

  **Lăsat (116e):** insignele TX / PROD nu se mai ascund sub 120 px de loc (coloanele
  decorațiilor sunt ținute pentru toate rândurile, ca în fereastra surselor); semnul culorii
  e la începutul rândului după adâncime, ca în celelalte arbori; de văzut de utilizator.
  Panoul nu trage rânduri (doar bara lui).

- **Următoarele (cerut 2026-12-06: „urmatoarele 2 zone … sunt sanse sa raman fara tokeni deci
  cand o sa-si revina continui”)** — de reluat de aici:
  - **116f — Arborele proiectului** (zona 4, XL): modulul are un arbore al lui
    (`project/tree/src/tree_view.rs` + `tree_view/paint.rs`, ~900 de rânduri); componenta a
    primit deja ce avea el (selecție multiplă, redenumire și rând nou pe loc, drag & drop,
    deschidere sub drag, animația). Pașii: o sursă peste intrările lui (`panel/entries.rs`,
    `listing.rs`; citirea la cerere a folderelor rămâne a lui), mărcile git și notițele ca
    `Row::mark` / `flag` / decorații, evenimentele (`ListEvent`) pe operațiile lui
    (`operations.rs`), tastele (`panel/keys.rs`) prin `TreeView::key`; desenul lui scos.
    Testele lui de taste și mouse rămân și trec.
    **Inventar (2026-12-06, de la care se continuă)** — ce desenează azi rândul lui
    (`tree_view/paint.rs::paint_row`) și ce trebuie să capete componenta (opțiuni, implicitul
    neschimbat) înainte de mutare, ca nimic din ce vede utilizatorul să nu se piardă:
    - **derulare orizontală** (`scroll_x`, nume lungi în foldere adânci; lățimea conținutului
      din rândurile în vedere): componenta n-o are → `ListLook::horizontal` + bara ei;
    - **numele tăiat la mijloc** (`ds::ellipsize_file`, extensia păstrată) și tooltip-ul cu
      numele întreg pe un nume tăiat (`cut_name_at`) → `Row::file_name` (tăierea fișierelor)
      și `ListView::cut_at(p)`;
    - **semnul de după nume** (nor pentru absent, conflict…: `mark_icon`, 12 px, tooltip
      `mark_at`) → un `Row::after_icon` cu locul lui în `icons_drawn`-ul decorațiilor;
    - **eticheta și nota din dreapta** (`mark_tag` în culoarea semnului, nota în warning /
      muted, tooltip `note_at`, ascunse sub 90 px de loc) → `Decoration::Tinted` /
      `Text` + `decoration_at` (de verificat ascunderea sub 90 px: o opțiune a decorației);
    - **culoarea numelui** după semnul git (local / schimbat / conflict, absent și exclus
      estompate, adâncimea 0 plină, restul 0.86) → `Row::color`;
    - **iconița** (folderul după nume cu culoarea lui `folder_color` sau a semnului, fișierul
      după `file_icon`; estompată la jumătate când lipsește de pe disc) → `RowIcon::Folder` /
      `Icon` + o opțiune `dim`;
    - **rândul nou / redenumirea** cu câmpul lui (`PendingEntry`: validare, chenar roșu la
      eroare, placeholder „fișier nou / folder nou”) → `begin_new` / `begin_edit` ale
      componentei + `set_edit_error`;
    - **cache-ul semnelor** (`MarkedRows`, max 4096) rămâne al modulului: sursa îl citește;
      rândurile vizibile vin din `FileTree::visible_rows` (citire leneșă a folderelor:
      rămâne a lui);
    - **bara ascunsă în repaus** (`EdgeScrollbar` auto-hiding) → opțiune pe bara listei;
    - API-ul folosit din afară (`select`, `reveal`, `selection`, `node_at`, `hover`,
      `set_drop_target`, `begin_new`, `begin_rename`, `page_rows`) rămâne, delegat la
      componentă; testele panoului (`panel/*`) și snapshot-urile arborelui trebuie să treacă
      neschimbate.
    Ordinea propusă: întâi opțiunile componentei, fiecare cu testul ei; apoi sursa și
    mutarea, într-un singur pas verificat de gate.
    **Făcut (116f, 2026-12-06):** componenta a primit, ca opțiuni oprite implicit, fiecare cu
    testul ei (`cut_names_and_icons_after_them_are_found_and_notes_yield`,
    `a_refused_name_shows_until_the_edit_ends`): `Row::file_name` (tăierea la mijloc cu
    `ds::ellipsize_file`, făcută doar când numele nu încape), `Row::after` + `after_at` (iconița
    de după nume, 12 px la 6 px), `Row::dimmed`, `Row::quiet` (alfa etichetei cât rândul nu e
    ales: 0.86 sub rădăcină), `cut_at` (numele tăiate, pentru tooltip), `ListLook::label_room`
    (decorațiile cedează numelui sub 90 px), `bar_hides` (bara ascunsă în repaus),
    `snug_field` (câmpul potrivit rândului: colțuri 5, 6 până la text), `set_edit_error` +
    `NewItem::hint` (chenarul roșu și „Fișier nou / Folder nou”), `begin_edit_with` (câmpul
    pregătit de proprietar: doar numele fără extensie selectat), `set_drop_target` (ținta unui
    drag venit din afară), `TreeView::click_with` (⌘ / ⇧ pentru un proprietar care își
    rutează clicurile). `FileTree::rows_version` dă generația rândurilor (mutată doar când
    sunt refăcute). `ProjectTreeView` e acum o fațadă peste `TreeView<NodeId>`
    (`tree_view/rows.rs`: sursa `FileRows`, cache-ul semnelor `Marking`, cuvintele semnelor
    făcute o dată în `MarkTexts`, nu `i18n::t` pe rând pe cadru ca înainte); API-ul folosit de
    panou rămâne (`input()` / `input_mut()` iau locul lui `PendingEntry::input`; `mark_at`,
    `note_at`, `cut_name_at` primesc arborele). Desenul lui de mână (~300 de rânduri) e scos.
    Testele arborelui și ale panoului trec (un clic găsește rândul unde a fost desenat: testele
    desenează întâi, ca un cadru).
    **Lăsat (116f):** derularea orizontală nu mai era folosită (arborele o ținea la 0, numele
    lungi tăiate) — n-a intrat în componentă. `reveal` derulează cât trebuie, nu mai
    centrează rândul. Ținta unui drag e cea a componentei (accentul slab, conturat), nu
    selecția conturată; eticheta semnului e în fontul decorațiilor (-1.5) în loc de 0.86 din
    font, și pe coloana ei (nota se aliniază după ea). De văzut de utilizator.
  - **116h — Git: locurile ferestrei de commit** (zona 6″, cerut 2026-12-06).
    **Făcut:** `commit_view/place_rows.rs` (`PlaceKey`, `PlaceTexts` făcute cu rândurile —
    numele secțiunilor cu majuscule, cele trei locuri ale spațiului de lucru, `2↑` —,
    `PlaceNodes`, `PlaceTree` 28 / 14), ca la panoul de ramuri: secțiunile sunt titluri
    (`Row::header`) care se pliază, rândurile desenate sunt `Hit::Place` (clic, dublu clic,
    meniul), plierea alunecă (`TreeView::folding`), rândurile reîntocmite (și generația mutată)
    doar când diferă. Componenta: un titlu care se pliază arată, strâns, chevron-ul în dreapta
    lui (ca înainte). Bara locurilor e acum o parte (`control::ListBar`), rotița prin
    `ListView::scroll`, filtrul le duce sus. Test:
    `the_places_are_the_shared_tree_and_a_section_folds_sliding`.
    **Lăsat:** ramura curentă are iconița ramurii în accent (ca în panoul de ramuri), nu
    punctul; folderele de ramuri au și ghidajele arborelui; fontul rândurilor e al listei
    (cu 0.5 mai mare). De văzut de utilizator.
  - **116i — tastele arborilor rutați de view** (cerut 2026-12-06: „daca dau de sagesi in jos nu
    merge down/up left/right pe acel tree, comenzile se duc pe lista de langa”).
    **Făcut:** `control::RowsLane` (ui-components): o bandă a tastaturii fără loc al ei, focusată
    de view când se dă clic pe un rând; ia ↑ ↓, Home / End, Page Up / Down, → ←, ↵ și literele,
    pe care view-ul le dă lui `TreeView::key` / `typed`. Locurile ferestrei de commit
    (`Keys::PlaceRows`) și ramurile din Log o folosesc: ↵ face ce face clicul (un folder se
    pliază, o ramură își arată logul), un clic în altă parte ia tastele înapoi. Teste:
    `a_place_clicked_takes_the_arrows`, `a_branch_clicked_takes_the_arrows`.
    **Lăsat:** titlurile secțiunilor (WORKSPACE, BRANCHES…) sunt sărite de taste, ca orice
    titlu: se pliază din clic.
  - **116j — fișierele schimbate** (zona 6, `ui-components/src/changed_files`, cerut
    2026-12-06: „sa avem search-urile / filtrarile”).
    **Făcut:** `FilesTree` rămâne fațada (căutarea fuzzy pe căi, Tree / List, Expand /
    Collapse All, numărul de sus, aceleași metode pentru Changes, Conflicts, Log și fișierele
    de trimis ale proiectelor remote), dar rândurile sunt ale lui `TreeView`
    (`changed_files/rows.rs`: `ChangedRows`): alegerea (⌘ / ⇧, ⌘A), tastele, bara care se
    ascunde, hover-ul și plierea care alunecă sunt ale componentei. Un rând e știut după calea
    lui (`RowKey`, hash-ul căii: ce e ales rămâne ales când se schimbă fișierele); cheile și
    textele de după nume (numărul unui folder, numele vechi, nota) se fac o dată cu rândurile,
    nu pe cadru. Componenta a primit (opțiuni, implicitul neschimbat): `Row::cut`
    (`LabelCut::End / FileName / Path / Start`; `file_name(true)` rămâne), `Row::found`
    (literele găsite de o căutare, în accent), `Row::struck` (fișier șters, tăiat cu o linie),
    `Row::detail_color` (nota unui eșec în culoarea avertismentului),
    `Decoration::Change(ChangeState)` (insigna stării, `ds::change_badge`),
    `ListView::select_also` (⌘A). Teste: `a_folder_folds_and_a_file_opens_by_the_mouse`,
    `the_rows_say_each_file_s_change`, plus cele vechi (alegerea făcută acum prin clicuri).
    **Lăsat:** numele vechi al unei redenumiri și nota sunt un singur detaliu (despărțite de
    două spații), nu două texte; un folder cu toate fișierele alese prin ⌘ nu se mai aprinde
    singur (doar dacă e ales el); căutarea rămâne a ei (fuzzy, pe căi), nu filtrul arborelui
    (care caută doar în nume).
  - **116k — listele cu bife ale commit-ului** (zona 6′, Staged / Unstaged).
    **Făcut:** componenta a primit `Row::check` (bifa comună `ds::Checkbox`, în locul
    chevron-ului unui rând fără copii, înaintea lui la un folder; clicul pe ea e
    `ListEvent::Checked`, nimic ales; `check_at` / `checks_drawn`), `RowIcon::Change` (insigna
    stării în locul iconiței), `ListView::reveal` public. Fereastra de commit
    (`commit_view/file_rows.rs`): două `ListView<usize>` (cheia: locul fișierului), rândurile
    fiecărei liste făcute doar când fișierele sunt citite din nou, numele și folderul fiind
    felii din cale (nimic făcut pe cadru); ce e ales rămâne al ferestrei (fișierul arătat,
    cele marcate cu el, tastele care trec dintr-o listă în alta) și listele îl află doar când
    se schimbă (`marked_mut` mută o versiune). Clicurile pe rânduri, pe bife și tooltip-urile
    insignelor vin din ce a desenat lista; bara și rotița sunt ale ei (`ListBar`). Bifa din
    capul cardului (toată lista) rămâne a cardului. Test:
    `the_files_are_the_shared_list_with_their_checkboxes`.
    **Lăsat:** evidențierea e a listei (accentul cu tastele, gri fără ele), nu cele două
    alfa-uri de dinainte (0.12 / 0.2); folderul e detaliul rândului (tăiat la capăt), nu la
    mijloc.
  - **116g — Git: ramuri și locuri** (zona 5, `vcs/git/src/views/log_view/branches.rs`):
    secțiunile ca titluri (`Row::header`), folderele de ramuri ca foldere, insignele
    ahead / behind ca decorații (cu `Decoration::Empty` ca să stea pe coloane), filtrul.
  - **Bifa pe rând** (zona 6′, cerut 2026-12-06: „la git avem acele liste ce au si
    checkboxuri … e bine sa folosim componenta de listview”): componenta primește
    `Row::check: Option<bool>` (bifa shared `ds::Checkbox` înaintea iconului, clic pe ea →
    `ListEvent::Checked(key)`, spațiul pe rândul ales la fel) și titlul listei cu bifa
    tuturor; lista Staged / Unstaged din fereastra de commit (`views/commit_view.rs`) trece
    pe ea.

- **116g — Git: ramuri și locuri** pe `TreeView` (făcut 2026-12-06, necomis):
  - Componenta a primit (opțiuni, implicitul neschimbat): `Row::lit` (ce e în vigoare pe
    lângă rândul ales: ramurile arătate de log, plinul accentului slab),
    `Decoration::Tinted` (`↗2` în accent, `↙1` în culoarea modificărilor),
    `ListView::decoration_at` / `decorations_drawn` (unde e o decorație: ancora tooltip-ului),
    bara listei ca parte a unei vederi (`control::ListBar`), o pliere rutată de proprietar
    care tot alunecă (`TreeView::folding`).
  - Panoul (`log_view/branch_rows.rs`) citește rândurile acolo unde sunt; textele lor (All,
    linia HEAD, săgețile fiecărei ramuri) se fac o dată cu rândurile, nu pe cadru; săgețile
    stau pe coloane (`Empty` unde lipsesc). Clicurile și meniurile rămân ale vederii (tabelul
    ei de zone, `Hit::Branch` / `BranchSync` din ce a desenat arborele: doar rândurile în
    vedere, o trecere); bara, derularea, hover-ul și alunecarea sunt ale componentei.
  - Test: ramura arătată aprinsă, tooltip-ul săgeților, plierea unui folder alunecă.

- **116l — Review după zonele 6 și 6′** (făcut 2026-12-06, necomis):
  - **Făcut:** lista nu mai știe de git: un semn generic (`ds::Sign { icon, fill }`,
    `ds::sign_badge`; `RowIcon::Sign`, `Decoration::Sign`), schimbarea unui fișier fiind doar
    unul dintre semne (`Sign::of_change`); ce desenează un rând vine într-o singură valoare
    (`RowLook { icons, palette }`), nu șase alias-uri `Look` scrise în fiecare modul;
    arborii cu un aspect al lor sunt un `tree_view::Preset` (o metodă-fabrică), nu patru
    învelișuri `Deref` scrise din nou; înălțimile și indentările rândurilor sunt constante
    comune (`ROW_HEIGHT`, `ROOMY_ROW_HEIGHT`, `INDENT`, `NARROW_INDENT`).
  - **Făcut:** pictarea nu mai face o cheie pe rând la fiecare cadru: `ListSource::is_key`
    compară pe loc (ramurile, locurile și diagramele, ale căror chei au text, îl suprascriu);
    o cheie se face doar când sunt și alte rânduri alese.
  - **Făcut:** listele commit-ului folosesc banda comună (`RowsLane` cu `LaneLook`: Tab
    păstrat, fără → / ←, orice text — spațiul pune fișierul în stage), nu o copie a ei;
    numărul fișierelor din capul cardului se citește din rândurile așezate, nu dintr-o
    listă făcută la fiecare cadru; termenul următorului cadru al unui arbore e scris o dată
    (`frame_deadline`), nu în fiecare fațadă; `ListView::click_with` ca la arbore; `Flat::of`
    în loc de șapte construcții; sursa și forma listei mutate în `list_view/source.rs`
    (fișierul principal sub 800 de rânduri). Tiparele sunt numite în comentarii și în
    `docs/patterns` (adaptor: `ListSource`; strategie: `Shape`; lanț de responsabilitate:
    `RowsLane`; metodă-fabrică: `TreePreset`).
  - **Făcut (al doilea review):** arborele nu mai face o cheie pentru fiecare folder arătat
    la fiecare cadru ca să afle dacă e închis: plierea fiecărui rând arătat se află o dată cu
    rândurile (`lay_folds`), iar forma pe care o citește lista se face într-un singur loc
    (`parts`), nu de șapte ori; căutările după cheie (dezvăluire, ancora ⇧+clic, rândul tras,
    folderul unui rând nou) compară pe loc (`is_key`); arborele bazelor de date își compară
    și el cheile pe loc; fiecare sursă care suprascrie `is_key` are un test că se potrivește
    cu `key` (`list_view::keys_disagree`); numerele desenului au nume (fontul mic, banda
    decorațiilor, câmpul de redenumire, golul de după iconul unui titlu). Două teste ale
    arborelui proiectului foloseau același folder temporar (`project("keys")`) și picau uneori
    în paralel: al doilea are acum folderul lui.
  - **Lăsat:** amprenta rândurilor din editorul surselor (`Editor::rows_stamp`) se calculează
    la fiecare desen: o trecere fără alocări prin folderele și sursele unei liste mici, aleasă
    în locul unui contor mutat de mână, care ar putea scăpa o schimbare.
  - **Lăsat:** `Ghost` (rândurile unui folder care se închide) nu e numit memento: nu se
    restaurează nimic din el, doar se desenează până se termină alunecarea.

- **116m — Istoricul local** pe `ListView` (făcut 2026-12-06, necomis; cerut 2026-12-06:
  „hai cu propunerea oferita, deci incepem cu 14”):
  - **Făcut:** rândurile desenate de mână (rândurile vizibile, lovirile, derularea și bara ei,
    tastele) sunt acum ale listei comune: sursa `VersionRows` peste textele versiunilor
    (`views/view/rows.rs`), făcute o dată când lista e luată — vârsta refăcută doar când se
    schimbă minutul, nu la fiecare cadru ca înainte. Vârsta e eticheta, data e detaliul aliniat
    într-o coloană (`aligned_details`); la dreapta, ca decorații: de ce a fost păstrată
    versiunea, „current”, mărimea și „Revert”. Componentei i s-au adăugat trei opțiuni, cu
    valorile implicite neschimbate: `Decoration::Button` (o acțiune pe rând, buton soft,
    găsit cu `decoration_at`), `ListLook::rest_fill` (fiecare rând un card slab în
    repaus) și `ListLook::row_gap` (spațiul dintre cardurile rândurilor: 4 px, ca înainte).
    După prima încercare (cerut 2026-12-06: „acuma zici ca e un soi de glitch vizual”, „la
    refer la cum apare acel revert button”): rândul arată din nou ca înainte — eticheta de la
    marginea rândului (`ListLook::icon_room` oprit: niciun loc de iconiță), data într-o
    coloană la 150 px de vârstă (`ListLook::detail_from`), insignele imediat după dată
    (`Row::tags`, noi), iar „Revert” nu mai ține o coloană pe toate rândurile: pe celelalte
    mărimea stă la margine, numai rândul cu butonul își mută mărimea lângă el (înainte, cu
    o coloană goală, toate mărimile săreau când apărea butonul pe un rând).
    Clicul pe rând compară, pe „Revert” aduce versiunea înapoi, ↵ compară cea aleasă; bara
    de derulare e a listei (`control::ListBar`). Teste: butonul găsit și coloana păstrată,
    cardurile cu spațiul dintre ele (componenta); „Revert” pe rândul de sub mouse și pe cel
    ales, clicul pe el și lângă el (istoricul); cele vechi mutate pe listă.
    Bara de derulare stă iar în afara rândurilor, în marginea paginii (cerut 2026-12-06:
    „scrollbarul il prefer iesit … dar sa fie ca si optiune”): `ListLook::bar_beside`, o
    bandă de 14 px la dreapta rândurilor; fără ea, ca în celelalte liste, peste marginea lor.
  - **Lăsat:** culorile rândului ales și ale celui de sub mouse sunt ale listei
    comune (aceleași ca în celelalte liste), nu tonurile proprii de dinainte.

- **116n — Rândul comun, flexibil pentru orice fel de rând** (cerut 2026-12-06: „mai bine
  upgradam componenta noastra sa poata fi ajustata / configurata cat mai flexibil ca sa
  suportam n variante … si sa arate si bine si sa fie si optima treaba”). Nu se refac
  `ListView` / `TreeView`: sursa, rândurile arătate, tastele, derularea, drag & drop-ul,
  ghidajele și foldurile rămân; rândului i se adaugă mecanisme generale, fiecare cu valorile
  implicite neschimbate, un test și pagina lui în `docs/ui`. Prima care le folosește e Lista
  proiectelor (zona 15: nouă feluri de rânduri, șase înălțimi), apoi celelalte zone.

  | Parte | Ce aduce | Stare |
  |---|---|---|
  | Înălțimea pe rând | `Row::height` + `ListLook::own_heights`: pozițiile adunate o dată pe generație, găsite prin înjumătățire; fără opțiune, înmulțirea de acum; folderul care se deschide / închide alunecă cu înălțimea blocului (`Unfold::shift_by`) | făcut |
  | A doua linie | `Row::subtitle`: mic și estompat sub etichetă; eticheta urcă deasupra mijlocului, detaliul și insignele rămân pe linia ei (numele la 22, calea la 40 într-un rând de 50, ca în lista veche) | făcut |
  | Avatar ca iconiță | `RowIcon::Avatar` (inițialele pe `ds::Avatar` plin, cât cere rândul) și semnul din colț ca opțiune a avatarului comun (`ds::AvatarMark`), nu desenat în listă | făcut |
  | Tastele ca decorație | nu e nevoie: lista veche scrie scurtătura ca text mic, estompat, la dreapta — exact `Decoration::Text`; o tastă desenată ar schimba ce se vede | nu e cazul |
  | Titluri cu acțiuni | `ListLook::headers` (`HeaderLook`): fontul, marginea, locul de deasupra textului, săgeata arătată mereu, titlurile alese de taste și de clic (↵ / ← → / clicul le strâng); decorațiile titlului înaintea săgeții („New group”), găsite cu `decoration_at`; textul cu majuscule îl dă sursa (făcut o dată, nu la fiecare cadru) | făcut |

  **Recenzia** (cerută 2026-12-06, pe ce era în stage), reparate toate, fiecare cu testul ei:
  clicul pe acțiunea unui titlu nu-l mai strânge; „Revert” e găsit doar unde a fost desenat
  (o dimensiune sub un rând ales între timp nu-l mai pornește) și se aprinde din prima mișcare;
  golirea istoricului uită mouse-ul; rândurile ascunse ale unui titlu alunecă cu înălțimea
  titlului (fără o listă făcută la fiecare cadru); cu înălțimi pe rând, câmpul de redenumire
  are înălțimea rândului și Page Up / Down sare cât încape; fără loc pentru iconițe, un rând cu
  iconiță își pune eticheta după ea; insignele de după etichetă sunt găsite la clic
  (`MOST_DECORATIONS` + a câta). Punctul de culoare acoperit de insigne nu era o problemă:
  lățimea etichetei îl cuprinde.

  **Tastele în fiecare zonă** (punctul „Navigarea din tastatură în zonele cu rânduri” din
  `TODO.md`): fiecare zonă trecută pe componentă primește tastele ei (↑ ↓ ← → ↵, Home / End,
  Page Up / Down, căutarea după nume, Esc; un câmp deschis ia tastele) și un test al lor.

- **116o — Lista proiectelor pe `TreeView`** (cerut 2026-12-06: „trecem la urmatorul pas
  mutarea Listei proiectelor pe TreeView”).
  - **Făcut:** aceeași listă e în fereastra din bara de sus și pe ecranul gol, deci s-au
    mutat amândouă odată. Rândurile (acțiuni, titluri, grupuri, proiecte, fișiere, sesiuni,
    ferestrele și fișierele lor) sunt sursa unui `TreeView` (`projects_picker/rows.rs`):
    textele, iconițele și culorile se fac o dată, când lista se schimbă (titlurile cu
    majuscule, avatarele), nu la fiecare cadru. Înălțimile vechi rămân (`own_heights`, cu
    2 px între evidențieri), proiectul are avatarul cu semnul tipului, numele, insigna după el
    și calea sub el, „open now” în dreapta; grupul are săgeata, folderul și numărul; sesiunea
    are „Reopen”, „New group” e pe titlul istoricului (`HeaderLook`: titluri alese de taste,
    strânse de săgeată). Foldurile rămân ale listei (grupurile în modelul proiectelor,
    sesiunile și secțiunile în listă), iar arborele alunecă la fiecare. Tragerea e a
    componentei (`drag.rs` spune doar ce se poate pune unde: un proiect în grup sau între două
    proiecte ale unui grup, un grup în altul, înainte sau după el, sus prin titlu; niciodată
    în el însuși sau în grupul „recent”). API-ul folosit de aplicație n-a schimbat nimic;
    ↑ ↓ trec de la un capăt la celălalt, ca înainte. Testele vechi trec pe noua listă, plus
    unul pentru capete.
  - **Lăsat:** geometria e a listei comune (marginea de 14, locul săgeții înaintea iconiței,
    ghidajele ei), nu pozițiile vechi (+10 / +12); butoanele „Reopen” și „New group” sunt
    butoanele rândului (soft, fără iconiță); semnele de cădere sunt ale listei (rândul
    luminat, linia dintre rânduri). De văzut de utilizator; ce nu-i place se ajustează prin
    opțiunile listei.
  - **După prima încercare** (2026-12-06: „animatiile sunt sacadate, scrollbarul … intra peste
    elemente, trebuie spre exterior … raspunde cu intariere cand fac collapse / expand”): lista
    de pe ecranul gol nu era printre părțile care cer cadre (`frame_askers`), deci alunecarea
    mergea doar la mișcarea mouse-ului — acum e întrebată cât se vede (și fereastra din bara de
    sus își spune termenul barei); bara stă în banda ei, în dreapta rândurilor (`bar_beside`),
    ascunsă în repaus ca în lista veche (care n-avea bară), rândurile oprindu-se la marginea
    câmpului. Teste: lista cerută doar cât se vede; bara lângă rânduri, trasă cu mausul.
  - **Review** (2026-12-06, toate reparate, fiecare cu testul ei): un proiect lăsat pe marginea
    unui grup sau a titlului istoricului intră în el (nu mai e refuzat); un grup lăsat pe el
    însuși (și grupul „recent”) nu se mută; filtrând fișierele unui proiect, fișierele venite
    după prima listare iau alegerea făcută singură (↵ deschide primul), una aleasă de taste
    rămâne; rândul proiectului curent e găsit oriunde sunt tastele; fișierul unei sesiuni are
    cheia după locul lui în fereastră (rândurile de deasupra nu i-o mai schimbă); rândurile
    se refac și când se schimbă setul de iconițe; numerele așezării listei sunt constante.

- **116p — Structure pe `TreeView`** (cerut 2026-12-06: „go”, după zona 16 amânată în
  `TODO.md`).
  - **Făcut:** arborele declarațiilor din panoul Structure e un `TreeView` (`views/outline.rs`):
    litera felului (`ƒ`, `C`, `p`…) în locul iconiței (`RowIcon::Glyph`, nou în componentă),
    eticheta în fontul de cod (`Row::code`, nou), ce e scris pe declarație (atributele PHP)
    ca detaliu după ea, cea de la cursor în accent, cele private mai stinse. Panoul derulează
    ca o singură pagină: secțiunile de sus (la cursor, unde e folosită, probleme) și rândurile
    au un singur offset și o singură bară, a panoului; rândurile își primesc partea lor din
    offset la fiecare desen (`ListLook::bar_by_owner`, nou: lista fără bară proprie, și
    `content_height`). Tastele sunt ale arborelui (↑ ↓, Home / End, pagini, ← la declarația
    care o ține, ↵ o arată în editor, care ia tastatura; literele sar la un nume); rândul
    luminat e cel ales cu tastele, altfel cel de la cursor; declarația aleasă e găsită din nou
    când lista se reface. Etichetele scurtate nu mai sunt ținute de panou (`RowLabels` scos):
    le scurtează lista. Teste: litera în locul iconiței și eticheta monospațiată; lista fără
    bară; panoul derulat ca o pagină (rândurile se mișcă exact cât secțiunile, înainte și
    după ce acestea ies din vedere, ultimul rând jos).
  - **Lăsat:** geometria e a listei comune: eticheta începe după locul săgeții (cu ~16 px mai
    la dreapta decât înainte), rândul ales fără taste e gri (al listei), nu culoarea veche.
  - **Review** (2026-12-06, toate reparate): rândul ales de taste rămâne al lor cât tastatura e
    în altă parte (arborele arată între timp pe cel de la cursor) și tastele continuă de la el;
    fără unul, pornesc de la declarația de la cursor, nu de sus; fără fișier, lista se golește
    și pentru taste (generația crește); litera felului nu e citită de cititorul de ecran
    (`access::silent`); câmpul de redenumire al unui rând în fontul de cod e în fontul de cod.
  - **Clasele se strâng** (cerut 2026-12-06: „ar fi util sa fie ca un arbore”): o declarație
    care ține altele (o clasă și membrii ei) e un folder, strâns doar de săgeata lui (un clic pe
    rând o arată în editor, ca înainte), de → / ←; ↵ arată declarația, și o clasă. Strângerile
    sunt ținute după nume și nivel, deci rămân pe aceeași clasă când lista se reface la scris;
    cursorul intrat într-o declarație dintr-o clasă strânsă o deschide. Toate deschise la
    început. Componenta spune unde se vede un rând printre cele arătate (`TreeView::place`:
    rândul luminat, la care panoul derulează). Test: strânsă de săgeată, de taste, ↵, ținută la
    refacere, deschisă de cursor.

- **116q — Services pe `TreeView`** (cerut 2026-12-06: „da, e ok, go”).
  - **Făcut:** arborele ferestrei Services (grupurile contribuitorilor, nodurile lor) e un
    `TreeView` (`views/rows.rs`): iconița nodului în accent sau în culoarea lui, cu marca ei
    pe marginea rândului; grupurile și nodurile de sus îngroșate, grupurile stinse; detaliul
    după nume; starea la dreapta ca decorație — un spinner cât rulează (`Decoration::Busy`,
    nou), alerta în culoarea pericolului când a eșuat (`Decoration::Icon`, nou), insigna
    tranzacției deschise —, fiecare cu tooltip-ul ei (`decoration_at`). Rândurile, filtrul și
    strângerile rămân ale panoului (le listează filtrate și strânse); arborele le arată, le
    derulează (rotița, bara trasă), le alege la clic, strânge din săgeată, activează la dublu
    clic, și le duce tastele (↑ ↓, Home / End, pagini, → / ←; filtrând, ← urcă la părinte; ↵
    activează nodul sau îl strânge). Panoul nu mai desenează rânduri, bară sau ghidaje de mână
    (`TreeList`, `on_chevron`, `Shown` scoase). Teste: clicul alege, săgeata strânge și
    deschide, tooltip-urile stărilor; rotița și bara trasă; în componentă, iconița și
    spinnerul ca decorații. După review: bara își ține cursorul sub mouse și trasă peste
    rânduri; în arbore, o strângere pe care panoul o refuză (← filtrând) nu mai lasă o
    alunecare pentru următoarea listare (`SourceFold`: alunecă doar dacă folderul chiar s-a
    strâns / deschis; test).
  - **Lăsat:** geometria e a listei comune (eticheta după locul săgeții, rândul ales gri, al
    listei). Selecția multiplă din analiză nu exista în panou (un singur nod ales): nu e
    adăugată.

- **116r — Sesiunile agenților pe `TreeView`** (cerut 2026-12-06: „hai cu zona 7”).
  - **Făcut:** lista sesiunilor e un `TreeView` (`panel/rows.rs`): favoritele dispărute (steaua
    lor le scoate, „nu mai există” în culoarea avertismentului), folderele (iconița, numele, câte
    sesiuni țin), sesiunile (un punct înaintea iconiței cât e necitită, `Row::lead`, nou;
    iconița agentului, titlul, stins când e gata; rândul colorat de eticheta lui, `Row::tint`, nou) și „Show more…” ca rând
    de sine (clic sau ↵ citesc mai multe). La dreapta, în coloane aliniate: vârsta (sub mouse,
    „⋮” în locul ei), steaua (`Decoration::Ghost`, nou: un buton-iconiță care își ține locul
    și ascuns, deci titlurile nu se mișcă), pioneza, memoria terminalului sau luna lui, punctul
    verde cât programul rulează (`Decoration::Dot`, nou), fiecare cu tooltip-ul ei. Arborele
    derulează (bara ascunsă în repaus), duce tastele (↑ ↓, Home / End, pagini, → / ←, ↵),
    trage o sesiune într-un folder sau afară din el, iar redenumirea se face în câmpul lui
    din rând (tastele și comenzile trec tot prin câmpul panoului). Vârstele se spun din nou
    doar la jumătate de minut sau când se schimbă rândurile; memoriile se scriu o dată pe
    valoare. Panoul nu mai desenează rânduri, bară, stele sau trageri de mână (`RowDrag`,
    `stars`, `holds`, `more_button`, `more_rect`, `drop_on` scoase). Teste: steaua în aceeași
    coloană pe toate rândurile; „⋮” la mouse; trasul în folder (ținta lui aprinsă) și afară;
    „Show more…”; punctul de necitit și rândul colorat; în componentă, butonul-iconiță ascuns
    care își ține coloana, punctul, rândul colorat. După review: ↵ pe „Show more…” sau pe o
    favorită dispărută lasă tastatura rândurilor (`Cursor::keep_keys`, nou); doar rândurile
    din vedere (plus 16 de fiecare parte, pentru cele care alunecă) își cer starea
    terminalului, fiecare cerere luând lacătul urmăritorului; memoriile scrise, pline, păstrează
    doar ce e pe ecran; rândul de sub mouse se ia direct din locul lui în arbore
    (`TreeView::node_at`, nou), iar „⋮” se aprinde de la prima mișcare; „⋮” rămâne neutru sub
    mouse, ca înainte (`Decoration::Ghost` ia accentul doar din `on`). Teste pentru fiecare.
  - **Lăsat:** geometria e a listei comune (eticheta după locul săgeții, rândul ales al
    listei). Un folder se
    deschide / închide la eliberarea clicului (nu la apăsare), ca în celelalte arbori. Pioneza
    are coloana ei: când o sesiune e fixată, memoria celorlalte stă cu o coloană mai la
    stânga.

- **116s — HTTP: arborele cererilor pe `TreeView`** (cerut 2026-12-07: „hai cu commit si
  dupa trci la urmatorul”).
  - **Făcut:** rândurile arborelui de colecții și cereri (fereastra HTTP, tab-ul unei
    colecții) sunt un `TreeView` (`request_tree/rows.rs`): folderele cu iconița și numele,
    cererile cu metoda în culoarea ei în locul iconiței (`RowIcon::Word`, nou: un cuvânt scurt
    care ține cel puțin o coloană, deci etichetele se aliniază; pe cartonașul tragerii ca
    etichetă), cererea deschisă alături aprinsă (`lit`). Rândurile, căutarea și strângerile
    rămân ale arborelui (le listează căutate și strânse); arborele comun le arată, le
    derulează (rotița, bara trasă, cursorul ei), le alege, le duce tastele (↑ ↓, Home / End,
    pagini, → / ←; ↑ de nicăieri la ultimul rând și → pe o cerere la rândul de dedesubt,
    păstrate), strânge un folder la clic, deschide o cerere la clic, deschide colecția la
    dublu clic pe folder (în afara săgeții), trage o cerere în alt folder (ținta aprinsă; în
    folderul ei nu se mută nimic). Colecția nouă se numește pe un rând al ei în folderul ei
    (`begin_new`), redenumirea în câmpul rândului (`begin_edit_with`): ↵, apăsarea alături sau
    tastatura plecată păstrează numele; un nume greșit e cerut din nou, cu marginea câmpului
    în culoarea pericolului. Arborele nu mai desenează rânduri, ghidaje, bară, zona țintei sau
    câmpul de mână (`TreeList`, `Slot`, `NameFor`, `slots` scoase). Teste: clicul strânge,
    dublul clic deschide colecția; tragerea aprinde folderul țintă; rotița și bara trasă;
    numele păstrat la o apăsare alături; meniurile după rând; în componentă, cuvântul în locul
    iconiței. După review: un rând ales când rândurile s-au listat din nou (o cerere făcută la
    capăt) e adus în vedere abia după ce lista le-a așezat (`ListView::revealing_row`, în
    componentă: înainte, derularea se tăia la înălțimea de dinainte); un folder apăsat nu se
    mai trage (doar cererile se mută); rândurile care alunecă sub un folder strâns își păstrează
    iconița și metoda (culorile ținute de arbore, nu doar la desen); o cerere lăsată sub ultimul
    rând rămâne unde era; un nume refuzat își păstrează câmpul (cursorul, ⌘Z). Teste pentru
    fiecare.
  - **Lăsat:** geometria e a listei comune (eticheta după cuvânt la 7 px, rândul ales al
    listei, zona țintei e rândul folderului, nu tot ce ține). Redenumirea pe loc a cererilor și
    a oricărui folder e în `TODO.md` (cerută 2026-12-07).

- **116t — Mărimea folderelor: lista intrărilor pe `ListView`** (cerut 2026-12-07: „go
  atunci”; plată, ca înainte, nu arbore).
  - **Făcut:** lista din dreapta inelului (tab-ul „Mărimi”) e un `ListView` (`sizes/rows.rs`):
    textele fiecărei intrări (numele sau „încă N foldere”, mărimea, procentul, partea din cea
    mai mare) făcute o dată, când se schimbă folderul arătat, nu la fiecare cadru. Fiecare rând:
    pătrățelul în culoarea feliei lui înaintea iconiței (`Lead::Swatch`, nou în componentă;
    `Row::lead_dot` devenit `Row::lead` cu `Lead::Dot` / `Lead::Swatch`), iconița, numele
    (estompat când nu se intră în el), sub mouse butonul ⌖ (`Decoration::Ghost`, coloana
    păstrată), bara de mărime (`Decoration::Bar`, nouă: lățimea dată de proprietar, cea mai
    mică parte tot se vede), mărimea și procentul, în coloane aliniate. Felia aprinsă în inel
    aprinde rândul ei (umplerea hover-ului, `tint`), rândul sub mouse aprinde felia. Noi:
    tastele (↑ ↓, Home / End, pagini; ↵ intră în folder sau deschide fișierul; ⌫ / ← urcă),
    evidențierea, hover-ul și bara de derulare ale listei comune (trasă, cursorul ei).
    Culorile rândurilor sunt ținute de vedere (refăcute doar la altă temă sau lățime), deci un
    rând e întreg și în afara desenului. Teste: bara și pătrățelul în componentă; în modul,
    lista cu bare într-o coloană, ↓ ↵ ⌫, clicul pe fișier, butonul ⌖, rotița și bara trasă.
  - **Lăsat:** salturile la litere (ar lua literele scurtăturilor aplicației, ca în istoricul
    local); geometria e a listei comune (fontul și locul coloanelor).

- **116u — Proiecte la distanță: folderele serverului pe `ListView` / `TreeView`** (cerut
  2026-12-07: „da, go”; fără commit până la review-ul de la final).
  - **Făcut:** în fereastra de conectare (`connect_view/rows.rs`, `lists.rs`), pasul 2
    („Folderul de pe server”) arată intrările folderului cu un `ListView` (folderele cu `›`,
    fișierele estompate; clic sau ↵ / → intră în folder, ⌫ / ← urcă, ↵ pe un fișier alege
    folderul), iar pasul 3 („Ce se descarcă”) arborele cu bife cu un `TreeView` ale cărui
    strângeri le ține modelul (un folder se citește de pe server când se deschide: spinner
    pe rând până vine lista). Bifa lasă afară, un rând de fișier se bifează la clic, spațiul
    bifează rândul ales; rândurile de sub un folder lăsat afară au bifa blocată
    (`Row::check_locked`, nou în componentă: desenată în afara limitelor, clicul tot
    `Checked`, modelul hotărăște). Listele fac parte din pas, care le derulează cu restul
    (`bar_by_owner`): pasul rezervă locul rândurilor, lista se desenează după el în partea
    vizibilă, rândul ales de taste e ținut în vedere derulând pasul. Scoase: rândurile,
    ghidajele, evidențierea, `highlight` și zonele de clic scrise de mână (`Hit::Enter`,
    `Check`, `Expand`). Teste: clicul pe folder / fișier în listă, tastele listei, rândul
    ales ținut în vedere la 60 de intrări, bifa, bifa blocată, rândul de fișier, spațiul,
    folderul închis și redeschis (cerut serverului).
  - **Lăsat:** salturile la litere (literele merg în câmpurile pasului); geometria e a
    listei comune (indentarea, locul bifei).
- **116v — Căutarea în proiect: rezultatele pe `ListView`** (cerut 2026-12-07: „hai si cu
  13”, apoi „o fac complet”; fără commit până la review-ul de la final).
  - **Făcut:** panoul ⌘⇧F nu e un arbore, ci o listă plată în secțiuni: căutările recente;
    sau fișierele unui tipar de nume; sau fișierele și folderele găsite după nume, fixate sus
    (rânduri `pinned`, cu titlurile lor), apoi ce conțin fișierele, derulat sub ele.
    `search_panel/results.rs` face liniile (titluri și rânduri) o dată la o schimbare a
    listelor sau a ce s-a tastat (o generație), și sursa listei peste ele; un rând de
    conținut: numele (tăiat la mijloc), linia găsită ca insignă imediat după nume, folderul,
    codul liniei dedesubt în fontul de cod (56 px); recentele cu × ca `Decoration::Ghost`
    (pe rândul ales sau sub mouse). Panoul păstrează alegerea (tastele, ↵, acțiunile) și o
    dă listei la desen, rândul ales ținut în vedere; derularea, bara, hover-ul, tooltip-ul
    numelor tăiate (`cut_at`) sunt ale listei. Noi în componentă, implicit oprite:
    `Row::subtitle_code`, `Row::tags_first` (insignele înaintea detaliului, numele le lasă
    loc), `ListView::set_opacity` (lista la opacitatea proprietarului: panoul care apare) și
    `appear_rows` / `rows_appearing` (rândurile unei liste noi apar unul după altul), făcute
    cu un strat nou din `render-api`: `Scene::mark` + `fade_since` / `fade_band` estompează ce
    s-a desenat după un semn. Scoase: `search_panel/rows.rs`, desenul rândurilor, al
    antetelor, al barei, `first`, `rows`, `tips`, `forget_buttons`, `rows_in`, `bar`.
    Teste: secțiunile și insigna liniei (panoul), insigna înaintea detaliului, opacitatea,
    apariția treptată (componenta), estomparea după semn (render-api); cele vechi ale
    panoului (rotița, bara, tastele, recentele uitate, tooltip-ul) trec neschimbate.
  - **Lăsat (116v):** fonturile rândului sunt ale listei comune (numele la 0, nu la +0.5; detaliul
    la mărimea mică a listei); derularea e în pixeli, nu pe rânduri întregi.

- **116w — Task Manager: rândul și tastele** (cerut 2026-12-07: „go cu toate”; fără commit
  până la review-ul de la final).
  - **Făcut:** tabelul avea deja tastele comune (`row_keys::step`) și evidențierea comună
    (`ds::RowHighlight`, cu `keyed`) din 2026-12-05; rămânea scrisă de mână doar aducerea
    rândului ales în vedere, acum `row_keys::scrolled_to` (până la capătul rândurilor
    modelului, nu al ultimului desen). Test: End derulează la ultimul rând, Home înapoi sus.
  - **Lăsat:** tabelul rămâne pe `table` (coloane, grupuri, părți): un `ListView` nu are
    coloane.
- **116x — `tree_table`: rândurile din piesele comune** (cerut 2026-12-07: „go cu toate”).
  - **Făcut:** tastele erau deja `row_keys`, ghidajele și chevronul `tree::guides` /
    `tree::chevron`; evidențierea rândului ales și a celui de sub mouse e acum
    `ds::RowHighlight` (pătrată, cu tokenii arborelui `tree_selection` / `tree_hover`: același
    aspect), aducerea în vedere `row_keys::scrolled_to`. Test: rândul ales luminat o dată,
    pătrat, în tokenul arborelui; End aduce ultimul rând.
  - **Lăsat:** dunga rândului marcat rămâne a ei (pe toată înălțimea, nu `ds::side_mark`,
    rotunjită și retrasă: s-ar vedea altfel); strângerea nu alunecă (animația `TreeView`
    cere rândurile desenate de `ListView`, care nu are coloane).
- **Review-ul de la final (2026-12-07, 116s–x și căderea din ecranul de bun venit).**
  - **Reparat:** rezultatele căutării exacte venite în tranșe nu apăreau (liniile listei se
    refac acum și după lungimile listelor, `append_results` / `set_recent_searches` măresc
    generația; test); în pasul 2 al conexiunii, clicul pe o sugestie de folder peste listă
    intra în folderul de sub ea (`on_rows` cedează sugestiilor; test, care pică fără
    reparație); mâna doar pe rândurile care fac ceva (un fișier păstrează săgeata); `node_at`
    are aceeași pază ca `key_at` (cere sursa); nimic alocat pe cadru la insignele dinaintea
    detaliului și la apariția rândurilor; o limită care nu limita nimic scrisă cinstit;
    fereastra de conectare compară doar culorile pe care le ține, nu toată paleta.
  - **Cântărit, lăsat:** arborele HTTP și dimensiunile folderelor compară încă paleta întreagă
    la desen (citesc multe culori din ea; nu există o generație a temei care s-o înlocuiască).

- **116a–c se fac pe zona de test** (fereastra de diagrame): componenta crește acolo, pas cu
  pas, încercată de utilizator după fiecare; abia când e bună acolo trece mai departe.
- **116d…** — câte o zonă din tabel, în ordine: trecută pe componentă, comportamentul păstrat
  (regula „ce vede utilizatorul rămâne”), testul tastelor și al mouse-ului ei, verificată în
  aplicație, bifată.

## Lăsat (deocamdată)

- Rânduri de înălțimi diferite (liniile care se împachetează): `wrapped::WrappedRows` rămâne
  pentru ele; `ListView` pornește cu înălțime fixă.
- Coloane redimensionabile: rămân ale `table` / `data_grid`.

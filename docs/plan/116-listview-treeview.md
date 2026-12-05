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
| `ListView` / `TreeView` | `.keyed` pe rândul cu tastele, `KeysRing` între listă și câmpul ei | 116a |
| Celelalte zone | prin `ListView` / `TreeView`, odată cu fiecare | cu fiecare zonă |

## Zonele, de bifat

Ordinea: întâi una de mijloc (fereastra surselor de date: foldere, decoratori aliniați,
drag & drop, secțiuni), apoi cele mari. Una e `done` abia după gate-ul pasului ei și o
verificare în aplicație.

| # | Zonă | ListView / TreeView | Stare |
|---|---|---|---|
| 1 | Database: fereastra surselor | TreeView (secțiuni, foldere, PROD + număr + driver, drag & drop) | — |
| 2 | Database: explorer | TreeView (încărcare la cerere, XL) | — |
| 3 | Arborele proiectului | TreeView (XL, redenumire, fișier nou, selecție multiplă, mărci) | — |
| 4 | Git: ramuri și locuri | TreeView (secțiuni, foldere) | — |
| 5 | `changed_files` (Git: commit, fișiere schimbate) | TreeView configurat | — |
| 6 | Sesiunile agenților | TreeView | — |
| 7 | Structure | TreeView | — |
| 8 | Fereastra de diagrame | TreeView | — |
| 9 | HTTP: arborele cererilor | TreeView | — |
| 10 | Services | TreeView | — |
| 11 | Mărimea folderelor | TreeView (bare de mărime ca decorator) | — |
| 12 | Proiecte la distanță: folderele | TreeView (încărcare la cerere) | — |
| 13 | Rezultatele căutării | TreeView (grupuri, potriviri) | — |
| 14 | Istoricul local | ListView | — |
| 15 | Lista proiectelor | ListView | — |
| 16 | Database: schema / crearea | ListView | — |
| 17 | Task Manager | rândul și tastele (rămâne tabel) | — |
| 18 | `tree_table` | rândurile din TreeView | — |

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
- **116d…** — câte o zonă din tabel, în ordine: trecută pe componentă, comportamentul păstrat
  (regula „ce vede utilizatorul rămâne”), testul tastelor și al mouse-ului ei, verificată în
  aplicație, bifată.

## Lăsat (deocamdată)

- Rânduri de înălțimi diferite (liniile care se împachetează): `wrapped::WrappedRows` rămâne
  pentru ele; `ListView` pornește cu înălțime fixă.
- Coloane redimensionabile: rămân ale `table` / `data_grid`.

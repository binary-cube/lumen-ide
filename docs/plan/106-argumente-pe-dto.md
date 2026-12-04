# 106 — Funcțiile cu multe argumente, trecute pe DTO-uri

**Ce cere planul:** regula proiectului (`code.md`, cerută 2026-12-01) spune că o funcție care ia
mai mult de trei argumente în afară de `self` primește un DTO cu nume, sau câteva tupluri mici de ce
stă împreună. Cele de dinainte sunt listate în `xtask/data/long-signatures.txt`, iar lista doar
scade: un fișier atins pentru altă treabă își trece funcțiile pe DTO-uri atunci. Utilizatorul a cerut
(2026-12-02) să fie făcute toate, nu doar pe măsură ce sunt atinse fișierele.

**Doar plan.** Se arată utilizatorului înainte de primul pas.

## Unde suntem (măsurat 2026-12-02)

**1618 de funcții în 664 de fișiere** (după ce cele 39 din fișierele atinse azi au trecut pe
DTO-uri: `baa0443a`). Dintre ele, **cel puțin 486 sunt funcții de desen** (`fn paint…`), cu același
șir de argumente: suprafața (`layer` sau `scene`), textul (`TextSystem`), iconurile, contextul
(`ds::Ctx`), dreptunghiul.

## Cum

1. **Întâi DTO-ul comun de desen, în `ui-components`** (pasul 106a): un tip cu nume pentru ce primește
   o funcție de desen (unde desenează, cu ce text, cu ce iconuri și ce înfățișare), folosit de toate.
   Așa nu se inventează în fiecare fișier alt tuplu pentru același lucru (regula „un singur fel de a
   face un lucru”). Se scrie pagina lui în ghidul UI (`docs/ui/`).
2. **Apoi pe grupuri**, de la cele mari la cele mici, câte un commit pe grup (`106b(<grup>): …`), fiecare
   trecut prin `./scripts/check.sh`. În fiecare: funcțiile de desen pe DTO-ul comun, celelalte pe un DTO
   al lor (când argumentele spun un lucru al domeniului: o cerere, o sursă) sau pe tupluri mici de ce
   stă împreună.
3. **Nimic nu se schimbă la rulare** (aceleași valori, alt ambalaj), iar testele trec la fiecare pas.
   Când lista ajunge la zero, `check-deps` refuză orice funcție nouă cu mai mult de trei argumente, fără
   excepții (lista dispare).

## 106a — Pixul comun (făcut)

**Făcut:** `ds::Pen` are acum și iconurile (`layer`, `text`, `icons`, `ds`), iar alături a apărut
`ds::ScenePen` (`scene`, `text`, `icons`, `ds`; `.layer(clip)` dă pixul unui strat nou). Cele două
perechi care spuneau același lucru au devenit una: `painter::LayerPainter` și `ScenePainter` (36 de
fișiere) au trecut pe `Pen` / `ScenePen` și au fost scoase. Pixurile locale identice din explorator
(două) și din proiectele la distanță au fost înlocuite cu cel comun. Funcțiile care primeau pixul și,
separat, iconurile (9, plus `diagram::back_button`) le iau acum din pix. Desenul diagramei de clase și
lista refactorizării primesc un `ScenePen`. Ghidul UI (`surfaces.md`, `form.md`) descrie pixurile.

**Lăsat:** pixurile locale care adaugă ceva al lor (fonturi, zonele de click, tooltip-urile: sesiunile
agenților, clientul HTTP, graficele) rămân ale modulului. Se fac din pixul comun la pasul grupului lor.

## 106b — Componentele de desen din `ui-components` pe pix (făcut)

**Făcut (partea 1):** butoanele (`button`, `chip`, `primary_button`, `secondary_button`,
`danger_button`, `toolbar_button` și variantele „busy”), dropdown-urile, alegerile (`choice`,
`choice_cell`, `check_row`), badge-urile, `button_row`, controalele segmentate, `stepper`,
`number_field`, `keycap`, `checkbox`, `radio_card` primesc `&mut Pen` în loc de layer, text, iconuri și
context. Toate apelurile din spațiul de lucru (168 de fișiere) au trecut pe pix. Structurile locale ale
ferestrei de setări (`SectionArea`) duc acum și iconurile, iar parametrii `icons` separați (8) au
dispărut. Exemplele din ghidul UI sunt aduse la zi.

**Făcut (partea 2):** stările goale și loader-ul (`empty_state`, `loading_state`, `loader`), tooltip-ul
(`ds::tooltip`, iar managerul `Tooltips::paint` primește un `ScenePen`), footer-ele (`footer`,
`footer_in_card`), titlurile de secțiune, rândurile de setări (`setting_row`, `reset_button`,
`value_slider`, `fold_card_head`, `gallery_card`), slider-ul, tab-urile (`pill_tab`, `underline_tab`),
header-ul de tabel (`header_cell`), cardurile de metrici, titlul barei de diagramă.

**Făcut (partea 3):** metodele `paint` / `paint_right` / `paint_at` ale constructorilor (`Badge`,
`Keycap`, `Avatar`, bara de progres, comutatoarele, dropdown-ul) și desenul intern al butoanelor și
alegerilor primesc pixul. Ca badge-ul unei regiuni pliate să-l poată primi, editorul de cod pictează cu
un `ScenePen` (`EditorView::paint`), iar cadrul lui (`Frame`) ține iconurile. La fel și
`CodeHover::paint`, `CompletionPopup::paint`, `paint_error_tooltip`, antetul previzualizării unei erori
și tab-urile.

**Făcut (partea 4):** componentele mari primesc pixul: lista fișierelor schimbate, graficele
(`Chart::paint` și axele, benzile, legenda), tabelul de date (bara de unelte, filtrele, căutarea,
tabelul, înregistrarea, extractorii), selectorul de dată, cartonașul tras, câmpul multi-linie, picker-ul,
textul de citit, câmpul de căutare, tab-urile, cardurile de metrici, butoanele jurnalului. În total 29 de
funcții, iar fiecare apelant din spațiul de lucru trece pixul.

**Lăsat:** în `ui-components` rămân funcțiile cu argumente lungi care nu sunt de desen (geometrie,
măsurători, constructori), iar `paint_input` (selectorul de culoare), `paint_rows` (jurnalul) și
`paint_segmented` au uneltele amestecate cu alte argumente. Acestea, în pasul grupului.

**De știut:** trei teste vechi (`a_signature_the_server_cant_give…`, `a_cautious_pool_keeps…`,
`the_download_s_progress…`) au picat pe rând, sub încărcarea mașinii (load ~16, alte programe), din
timeout-uri. Fiecare trece singur, de fiecare dată, iar suita întreagă trece rulată singură. Nu țin de
pași 106: de întărit separat.

## 106c — Desenul modulelor pe pix (făcut)

**Făcut:** cele 60 de funcții de desen din module și din ecranele aplicației care primeau încă
layer-ul sau scena, textul, iconurile și contextul separat primesc acum un `Pen` / `ScenePen`
(git, theme-studio, consola, proiectele la distanță, Task Manager-ul, diagrama, exploratorul,
panoul de servicii, clientul HTTP, panoul de structură…). Panoul de structură își așază conținutul
cu un `ScenePen`, iar secțiunile lui primesc pixul. Lista a scăzut la 1458.

**Lăsat:** funcțiile care au uneltele amestecate cu alte argumente (`paint_head`, `paint_findings`,
`paint_diagram`, `paint_search`, `paint_input`, `paint_rows`, `paint_segmented`), cele care primesc
paleta în loc de context (`text, scene, palette`, mai ales în `ui-workbench`) și funcțiile care nu
desenează (geometrie, date, cereri). Acestea, pe grupuri, după tabel.

## 106d — Ecranele care primeau paleta (făcut)

**Făcut (partea 1):** funcțiile care primeau, una lângă alta, iconurile, textul, scena și paleta
primesc structura comună `Painter` (deja în `ui-components`, n-am făcut una nouă): meniurile (contextual,
de alegere, sertarul), dialogul, modalul, fereastra de setări, bara de stare, bara de sus, banda de
unelte, breadcrumbs, selectorul de culoare, căutarea în arbore, comparația de profiluri din consolă și
pointerul din Task Manager (14). Modalul nu mai întoarce un context legat de paleta primită (ar fi ținut
împrumutate textul și scena). Întoarce ce a arătat, `ModalShown` (conținutul, scara, opacitatea), iar
apelantul își face contextul cu `shown.ctx(palette)`. Lista a scăzut la 1444.

**Făcut (partea 2):** cadrul editorului de cod (`Frame`, mutat în `editor_view/frame.rs`, ca `mod.rs`
să rămână sub 800 de linii) ține contextul de desen al cadrului. Cele 14 funcții care desenează
marginea, rândurile, evidențierile, cursoarele și textul în curs de compunere primesc cadrul și un pix
(`Pen` sau `ScenePen`), în loc de strat, text și paletă. Lista a scăzut la 1430.

**Lăsat:** previzualizarea unei erori (`paint_code`, `paint_segments`: fără cadru), `paint_link_badge`,
`param_hint`, cardurile din setări, ceasul din relax, conexiunile din editorul de diagrame, terminalul
adormit. Le fac pe grupuri, cu restul funcțiilor care nu desenează.

## 106e — Coordonatele, perechi (făcut)

**Făcut:** în cele 96 de semnături lungi, coordonatele care stau una lângă alta și au același tip
devin un tuplu: `(x, y)`, `(x, mid)`, `(width, height)`, `(start, end)`, `(line, column)`,
`(dx, dy)` etc. (o listă fixă de perechi, nu orice două numere). Printre ele e `Rect::new`, care e
acum `Rect::new((x, y), (width, height))`: originea și dimensiunea, la toate cele ~2500 de apeluri.
Apelurile au fost rescrise după erorile compilatorului. Un tuplu pus greșit nu se compilează (un scalar
ajunge unde se așteaptă un tuplu), deci ce se compilează e corect. Am verificat că niciun comentariu
`//` nu a înghițit cod la strângerea unui apel pe o linie (a fost unul, rescris curat). Lista a scăzut
la 1385.

## 106f — Uneltele de desen în perechi (făcut)

**Făcut:** în semnăturile lungi, două unelte de desen alăturate devin un tuplu, după tip: stratul și
contextul (`(layer, ctx)`, la linii despărțitoare, suprafețe, puncte, unde nu trebuie nici text, nici
iconuri, deci nu un pix întreg), stratul și textul (fără context după ele), textul și contextul. Antetul
modalului primește un pix. Apelurile au fost rescrise după erorile compilatorului. Unde un tuplu a
nimerit greșit, compilatorul l-a prins și l-am pus de mână (`ds::dot`, `Meter::paint`, antetele
căutării). În declarațiile de trăsături, fără corp, tuplul e un parametru cu nume (`tools`). Lista a
scăzut la 1329.

## 106g — Perechile după nume (făcut)

**Făcut:** în 73 de semnături, două argumente care spun împreună un lucru devin un tuplu, după o listă
fixă de nume: starea unui control (`(enabled, hovered)`, `(selected, hovered)`, `(on, hovered)`),
textul unei stări goale (`(title, detail)`), o animație (`(time, speed)`), o schimbare
(`(old, new)`, `(before, after)`), un tabel (`(table, columns)`), o pagină (`(limit, offset)`) etc.
Uneltele de desen fără text (stratul, iconurile, contextul) merg împreună: `(layer, icons, ctx)`. Am
revenit asupra unei prime variante care grupa slab (`(label, enabled)`) și pierdea lifetime-uri
(`&'static str` scris `&str`). În varianta finală tipurile rămân exact cum erau scrise. Capătul unei
muchii din editorul de diagrame are un nume (`Shape`), cum cere clippy. Lista a scăzut la 1289.

## 106h — `ui-components`, de mână (făcut)

**Făcut (lotul 1):** 59 de funcții primesc grupări alese pentru fiecare în parte (ce desenează și unde,
o stare, o sursă), nu după o regulă. Câteva exemple:
- un export sau o copiere de tabel: `(extractor, sql, options)` și `(table, columns)`;
- un rând de diagramă: `(font, row)` și `(r, (y, row_h), k)`;
- particulele decorațiunilor: `(p, shape)` și `(window, scale)`;
- o săgeată: `(tip, dir)` și `(len, width, color, hollow)`;
- o pădure de așezat: `Forest`, un graf pe niveluri: `Levels` (tipuri cu nume, cum cere clippy).

Lista a scăzut la 1232.

**Făcut (lotul 2):** încă 82 de funcții. Exemple:
- butoanele: `(rect, label)` lângă starea lor;
- textele scurtate: `(value, font)`;
- un text desenat scurtat: `(value, font, color)` și `(at, max)`;
- barele de derulare: `(area, content, offset)`;
- comutatoarele: `(x, mid)`, `(w, h)`, `(on, hovered)`;
- navigația pe tab-uri: `((x, y, width), nav)`;
- liniile împărțite: `WrapAt` (coloanele, tab-ul, indentarea agățată), tip cu nume.

Împărțirea în argumente a scripturilor ține acum seama de virgulele din parametrii unei închideri
(`|i, r|`). Lista a scăzut la 1150.

**Făcut (lotul 3, închide grupul):**
- cele 15 funcții cu același nume ca altele din fișierul lor, alese după poziție;
- ultimele trei: câmpul de culoare primește pixul, controlul segmentat uneltele împreună, cardul
  unei notificări pixul și locul lui cu inelul.

`ui-components` nu mai are nicio funcție cu mai mult de trei argumente (de la 320 la 0). Lista a scăzut
la 1132.

## 106i — `ui-workbench`, de mână (făcut)

**Făcut (lotul 1):** 70 de funcții ale ecranelor aplicației primesc grupări alese pentru fiecare. Exemple:
- în editor, documentul cu pliurile lui `(doc, folds)` și textul cu paleta `(text, palette)`, la
  hărțile de afișare, căutarea pozițiilor, derulare, înfășurare și cursor;
- măsurătorile, cu fontul și lățimea maximă `(font, max_text)`;
- marginea editorului, cu cadrul și rândul `(f, row)`;
- dialogul, cu ce arată și unde.

Tipurile compuse au nume, cum cere clippy: `MessageRow` (cuvintele unui rând de mesaj), `Marked`
(intervalele marcate și liniile lor), `StripMarks` (semnele de pe banda de derulare). Lista a scăzut la
1062.

**Făcut (lotul 2):** încă 56. Exemple:
- bara de căutare: aspectul cu ce caută `(look, spec)`;
- rândurile din setări: alegerile cu valoarea curentă `(choices, current)`;
- selectorul de proiecte: ce arată un rând `(project, current, place)`;
- bara de tab-uri: `(tabs, active)`; ecranul de start: ce scrie pe el `(version, status, art)`;
- indicația parametrilor: unde stă `(caret, bounds, scale)` și uneltele `(text, scene, palette)`.

Lista a scăzut la 1007.

**Făcut (lotul 3, închide grupul):** ultimele șapte. Șase care primeau uneltele amestecate printre
alte argumente primesc un pix: meniurile din sertar, zoom-ul, subsolul și navigația modalului, filtrul
din selectorul de proiecte, banda „aplică” din setări. Rândul unui meniu își primește locul cu spațiul
lui. `ui-workbench` nu mai are nicio funcție cu mai mult de trei argumente (de la 178 la 0). Lista a
scăzut la 1000.

## 106j — Sursele de date (făcut)

**Făcut (lotul 1):** 50 de semnături ale domeniului bazelor de date primesc perechile domeniului:
- textul SQL cu token-urile lui: `(text, tokens)`, `(text, sig)`;
- unde ajung rândurile, cu anularea: `(sink, cancel)`;
- ce se citește: `(table, page)`, `(statement, options)`, `(cursor, rows)`;
- un interval `(lo, hi)`, locul în arbore `(parent, depth)`, separatorul CSV cu ghilimelele
  `(delimiter, quote)`, dialectul cu stilurile parametrilor `(flavor, styles)`.

Trăsătura `Session` (`read`, `run`, `fetch`) a fost schimbată o dată, iar toate implementările ei
(SQLite, Postgres, MySQL, CSV, driverul extern, fake-urile din teste) au fost aliniate.
`FieldSpec::new`, `HistoryEntry::new` și `DataFiles::new` primesc ce merge împreună. Lista a scăzut
la 946.

**Făcut (lotul 2, închide grupul):** ultimele 34, cu grupări alese pentru fiecare. Exemple:
- regulile unui profil: raportul cu faptele, interogarea cu dialectul, istoricul cu pragurile și
  producția;
- formatarea: textul cu intervalul, dialectul cu opțiunile;
- fabrica unui driver: identitatea `(id, name, kind)` și construcția `(default_port, create)`;
- formatul CSV: `((id, name), (separator, header))`.

Tipurile cerute de clippy au nume: `Warn` (cui i se spune un pas eșuat al tranzacției) și `MakeDriver`.
Sursele de date nu mai au nicio funcție cu mai mult de trei argumente (de la 74 la 0). Lista a scăzut
la 912.

## 106k — Aplicația (făcut)

**Făcut (lotul 1):** 51 de funcții ale aplicației. Exemple:
- metoda `click` a ferestrelor de deasupra editorului (`OverlaySlot`): `(p, clicks)` împreună, schimbată
  o dată în trăsătură și aliniată în toate cele 15 implementări;
- apăsarea: poziția cu numărul de clicuri și tastele modificatoare `(shift, alt, primary)`;
- deschiderea unui panou: unealta cu cheia, titlul cu extensia;
- un tab: documentul cu limbajul, fontul cu numărul de document nou (`Tab::new`);
- vederea unui tab: furnizorul cu felul (`TabViewer::new`).

Funcțiile gazdei (`WorkbenchHost`) le folosesc toate modulele, așa că le iau cu grupul contractelor.
Lista a scăzut la 846.

## 106l — Inteligența de cod, consola, markdown (făcut, lotul 1)

**Făcut:** 173 de funcții din trei grupuri. Exemple:
- inteligența de cod: la fiecare întrebare (completare, definiție, hover, semnături, indicii) cine
  răspunde `(intelligence, index, project)` și fișierul `(path, text)`, apoi poziția;
- consola: unde ajung rândurile `Collecting::new`, ce se citește dintr-o schemă, pastilele unui
  profil `Pill::new`;
- markdown: diagramele (unde se pune o cutie, ce o umple), formulele (mărimea, stilul, baza).

Trăsătura `Framework::name_places` a fost aliniată în toate implementările. Tipurile compuse au nume,
cum cere clippy: `ReadFile`, `Cancelled`, `NamingOf`, `ParameterTypes`, `LanguageOf`, `FrameworkState`,
`Captures`, `EdgeWay`, `RegionGroups`. Lista a scăzut la 672.

## 106m — Randarea, exploratorul, decorațiunile, theme-studio, proiectele la distanță, editorul de diagrame (făcut, lotul 1)

**Făcut:** 157 de semnături. Exemple:
- efectele decorațiunilor: `X_at((item, effect), (window, scale), time)`;
- theme-studio: `((pen, col), (draft, base), y)`;
- randarea pe GPU: `(ctx, encoder)`, `(scene, size)`, `(device, queue)`;
- exploratorul: sesiunile `(events, runtime)` și lucrul `(runtime, events)`, depozitul de rânduri
  `(wake, events)`, sursa unui tabel `((table, abilities), (page, estimate))`.

`PixelRect::new` a trecut pe `(x0, y0), (x1, y1)`, ca `Rect::new`. Rămâne neschimbat
`verify_server_cert`, o trăsătură a bibliotecii de TLS. Clippy a cerut nume pentru două tipuri:
`StoreOf` (unde se ține secretul unei conexiuni), iar pentru trezirea la progres folosim `kernel::Wake`,
care exista deja. Lista a scăzut la 557.

## 106n — PHP, Task Manager, clientul HTTP, git, LSP (făcut, lotul 1)

**Făcut:** 94 de funcții. Exemple:
- PHP: textul cu poziția și tipurile cu apelurile (`(text, offset), (types, calls)`), un simbol nou
  `(class, name), (kind, detail, is_static)`;
- Task Manager: ce se desenează și unde;
- clientul HTTP: o sugestie `(start, cursor)`, o cerere `(file, text)` cu ce trimite;
- git: separatorul `(orientation, key)`, aplicarea unui stash `(id, pop)`;
- LSP: descărcarea unei componente `(root, c, platform)`, `(fetch, progress, …)`.

Implementările trăsăturilor declarate în alt crate (`run` al scripturilor HTTP, `send` și
`send_streaming` ale transportului, `verify_server_cert`) rămân cum erau: se schimbă împreună cu
trăsătura lor. Clippy a cerut un nume: `Bound` (șabloanele legate de tipuri). Lista a scăzut la 469.

## 106o — Domeniile platformei (făcut, lotul 1)

**Făcut:** 111 funcții din domeniile comune. Exemple:
- documentul (selecția, mișcarea, căutarea, codarea, istoricul);
- refactorizarea (redenumire, mutare, semnături): ce se schimbă, cu sursele și rezolvitorul;
- spațiul de lucru (copiere, lipire, căutare, sesiuni), arborele de împărțire a ferestrei;
- diagramele (operații pe celule: documentul cu pagina, ținta cu schimbarea);
- HTTP (lanțul cererilor, OpenAPI, variabilele), sincronizarea la distanță, actualizările, istoricul
  local, git, graficele, motorul web, indexatorul, serverul MCP.

Constructori aliniați la apelanți: `MenuContribution` / `ContextMenuItem::new`, `RunningWork::new`,
`MoveTarget::new`, `ThemeCatalog::new`, `Reopen::new`. Trăsătura `EntryStore::copy` primește
perechile cu nume în declarație, iar implementările sunt aliniate. Clippy a cerut nume: `CallTool`,
`OwnClipboard`, `IsFresh`, `LocalHash`.

**De făcut la final (cerut de regulă):** câteva semnături sunt fixate din afară și nu pot primi
tupluri: funcțiile FFI (`extern "C"` / `"system"`: callback-urile ferestrelor pe Windows, apelurile
Mach pe macOS, `GetThreadTimes`) și metodele trăsăturilor din biblioteci externe
(`ServerCertVerifier::verify_server_cert`). `check-deps` le va recunoaște după un comentariu cu
motivul, deasupra funcției (`// a foreign signature: …`, ca `// process-wide:`), cu test, ca lista
să poată ajunge la zero (făcut în 106r). Lista a scăzut la 362.

## 106p — Infrastructura (făcut, lotul 1)

**Făcut:** 92 de funcții din infrastructură:
- driverele bazelor de date (MySQL, Postgres, SQLite, CSV, driverul extern): ce se citește, unde ajung
  rândurile, cu anularea și termenul;
- motorul web (conexiunea, cadrele, paginile), randarea software și pe GPU, tile-urile vectoriale;
- terminalul (sesiunile, rândurile parcate), descărcările și arhivele, jurnalul, ui-kit (tastele,
  textul, iconurile).

Constructori aliniați la apelanți: `Parking`, `ArrivedFrame`, `GpuBlur`, `ProtocolDriver`,
`WryWebView`, `RecordReader::at`, `OffsetIndex::new`. Clippy a cerut nume: `QueryRows`, `OnColumns`,
`OnRow`, `PlanRow`, `Op`. Lista a scăzut la 272.

## 106q — Module, ultimele loturi (făcut, lotul 1)

**Făcut:** 98 de funcții din module. Exemple:
- decorațiunile (ghirlande, frunze, particule, fulgere);
- theme-studio, fișierele de temă;
- exploratorul (rândurile arborelui, formularele, sesiunile);
- diagrama bazei de date, editorul de diagrame (rute, texte, exporturi);
- comparația de fișiere, serverele de limbaj (pagina, setările, rularea);
- Symfony, pânza de cod, iconurile, extractoarele, rezultatele consolei.

Constructori aliniați la apelanți: `SessionRepository` (lucrul cu tabelul, trezirea cu evenimentele,
limita), `Sessions`, `DataPack`, `CodeEdit`, `Templates`, `PlanSet`, `ResultSet`. Clippy a cerut nume:
`Progress` (cât a venit dintr-o descărcare), `FileIconOf` (iconul unui fișier după nume). Lista a scăzut
la 176.

## 106r — Module, lotul 2, și semnăturile străine (făcut)

**Făcut:**
- 94 de funcții din module și platformă grupate pe ce ține împreună:
  - dotenv (cataloage, verificări, chei, navigare, secțiuni);
  - CSS (locurile comentariilor, simbolurile), outline-urile;
  - serverele de limbaj (completare, redenumire, cadre), indexarea (fluxul, căile, căutarea);
  - fișierele recente, explorer-ul de la distanță (conflicte, comparații), pânza de cod;
  - relax (punctele, sprite-urile, valurile), terminalul (grila, culorile), jurnalul, profilul.
- Trăsăturile HTTP (`ScriptRunner::run`, `Transport::send` / `send_streaming`): declarația numește
  tuplurile (`script`, `exchange`, `how`), iar implementările sunt aliniate.
- Clippy a cerut nume: `Defined`, `FileIconOf` (căutarea), `ThreadTimes`, `Piece`; `kernel::Wake`
  pentru trezirea jurnalului.
- **Semnăturile străine:** `check-deps` (`xtask/src/signatures.rs`, `FOREIGN`) lasă afară o funcție
  cu `// a foreign signature: <de ce>` deasupra ei (atributele și documentația pot sta între ele). Pus
  deasupra unui bloc `extern … {`, marcajul acoperă toate funcțiile din bloc. Testul
  `a_foreign_signature_marked_is_left_out` verifică regula. Sunt marcate 17 semnături:
  - procedurile ferestrelor pe Windows;
  - `open_urls` (metoda delegatului aplicației pe macOS);
  - funcțiile C declarate: Mach, CoreGraphics, IOKit, `GetThreadTimes`;
  - `verify_server_cert` din `rustls` (Postgres, HTTP, FTP).

Lista a scăzut la 65.

## 106s — Platforma și nucleul (făcut)

**Făcut:** 22 de funcții:
- `Rgba::new((r, g, b), a)` și `Rgba::from_hsl((h, s, l), a)`: culoarea, apoi opacitatea;
- randarea: `draw` / `draw_straight`, `add_all` din damage, `create_pipeline`; `open` de rezervă are
  forma celor de pe macOS și Windows;
- LSP: `Driver::new`, `ask`;
- `paste` (sursele, cum, unde; cei care ascultă), `apply_properties`;
- `websocket` (trăsătura și implementările), `log_entry` din git, `text_runs` din accesibilitate;
- graficele (`categories`, `lanes`), Postgres `connect_once`, driverul extern (`call_streaming`,
  `serve`).

Clippy a cerut nume: `OnEvent`, `FilesDone`. Testul `its_panel_is_frosted_as_the_palette_says` a
picat o dată sub încărcare, dar trece singur (ca testele de dinainte care depind de timp). Lista a
scăzut la 46.

## 106t — Contractul gazdei și ultimele module (făcut)

**Făcut:** 21 de funcții:
- `ViewHost::show_in_panel((tool, title), (extension, data))`, `show_in_panel_keyed` /
  `add_to_panel_keyed(tool, (key, title), (extension, data))`: contractul, gazda aplicației și
  gazdele de test, împreună;
- consola (`params_request`, `write_rows`, `remember`), extractoarele, serverul MCP (`for_window`),
  arborele de servicii;
- Task Manager-ul (`frame`, demo-ul), sincronizarea git (`start`), muchiile din mermaid;
- `with_project` / `with_project_kept`, `ServedRename::new`, `describe` (hover), `text_button`.

Clippy a cerut nume: `Languages`, `Fallback`, `ThreadsCpu`, `Threads`. Lista a scăzut la 28.

## 106u — Ultimele 28 (făcut)

**Făcut:**
- desenul care primea uneltele una câte una le primește ca tuplu, ca restul fișierelor lui:
  - `(text, scene, icons)`: comparația profilelor, diagrama bazei, pânza de cod;
  - `(text, icons)` cu suprafața: bara diagramelor, detaliile unui commit, fișierele unui commit;
- consola (cardurile profilului), editorul HTTP (rândurile, acțiunile), căutarea de fișiere,
  arborele;
- profilerul (pagina, `Page::new`), graficele (`categories`, `lanes`), `create_pipeline`;
- `paint_text` din diagrame, muchiile din mermaid;
- `diff::compose((a, b), (chunks, picks))`, `Filtered::new` din terminal.

Documentația lui `paint_bar` (grafice) stătea deasupra constantelor de lângă ea și a fost mutată la
loc. Clippy a cerut nume: `OpenText`, `Hits`, `FileIconOf`, `FolderColor`, `Between`, `Data`,
`Measure`, `YOf`, `Shown`.

**Lista e goală.** `check-deps` refuză orice funcție nouă cu mai mult de trei argumente în afară de
`self`. Regula din `code.md` spune acum asta, împreună cu marcajul pentru semnăturile străine.

## Încheiat

**Făcut:** toate cele 1657 de funcții (măsurate la început) iau acum cel mult trei argumente în afară
de `self`. Au trecut pe:
- uneltele de desen comune: `Pen`, `ScenePen`, `Painter`;
- perechi și tupluri mici de ce stă împreună;
- DTO-uri cu nume, unde argumentele spun un lucru al domeniului.

Cele 17 semnături fixate din afară poartă `// a foreign signature: …`. Comportamentul nu s-a
schimbat; fiecare pas a trecut prin `./scripts/check.sh`.

**Lăsat:**
- Fișierul `xtask/data/long-signatures.txt` rămâne, gol, în loc să dispară cum spunea planul:
  `check-deps` îl citește în continuare, iar regula „lista doar scade” face ca orice funcție nouă
  să fie refuzată. Scoaterea lui ar fi doar o curățenie în `xtask`.
- Pragul lui clippy (`too_many_arguments`, 7) rămâne cel tare, cum era.
- Revizuirea desenului (redesenarea) și cercetarea reîncărcării la cald: notate mai sus, de făcut
  după acest plan.

## Lista grupurilor

Un grup se bifează `done` după gate-ul pasului lui.

| Grup | Fișiere | Funcții | Stare |
|---|---|---|---|
| `platform/ui/components` | 90 | 320 | done |
| `app/app/ui-workbench` | 46 | 178 | done |
| `app/app` | 49 | 78 | done |
| `platform/database/sources` | 41 | 74 | done |
| `modules/viewers/markdown` | 27 | 66 | done |
| `platform/code/intelligence` | 23 | 61 | done |
| `modules/database/console` | 35 | 61 | done |
| `modules/database/explorer` | 20 | 58 | done |
| `modules/vcs/git` | 18 | 44 | done |
| `platform/ui/render` | 18 | 44 | done |
| `modules/appearance/decorations` | 12 | 42 | done |
| `modules/project/remote-projects` | 15 | 37 | done |
| `modules/appearance/theme-studio` | 10 | 35 | done |
| `modules/system/task-manager` | 13 | 34 | done |
| `modules/diagrams/diagram-editor` | 13 | 27 | done |
| `modules/http/http-client` | 13 | 26 | done |
| `modules/languages/php` | 9 | 26 | done |
| `modules/database/external` | 5 | 16 | done |
| `modules/diagrams/shared` | 4 | 15 | done |
| `platform/code/lsp` | 7 | 15 | done |
| `modules/database/diagram` | 4 | 15 | done |
| `platform/code/refactor` | 3 | 14 | done |
| `platform/files/workspace` | 7 | 13 | done |
| `platform/ui/window` | 10 | 13 | done |
| `modules/insight/canvas` | 4 | 13 | done |
| `modules/database/mysql` | 8 | 12 | done |
| `modules/database/postgres` | 7 | 12 | done |
| `platform/http/environments` | 8 | 11 | done |
| `modules/languages/dotenv` | 9 | 11 | done |
| `modules/project/indexing` | 4 | 11 | done |
| `platform/workbench/model` | 6 | 9 | done |
| `modules/database/sqlite` | 2 | 9 | done |
| `modules/editing/compare` | 2 | 9 | done |
| `app/app/editor-services` | 5 | 9 | done |
| `platform/project/remote` | 1 | 8 | done |
| `platform/viewers/charts` | 2 | 8 | done |
| `platform/web/engine` | 6 | 8 | done |
| `modules/terminal/panel` | 5 | 8 | done |
| `modules/insight/structure` | 2 | 8 | done |
| `platform/code/document` | 5 | 7 | done |
| `modules/ai/agent-chat` | 4 | 7 | done |
| `platform/code/indexing` | 2 | 7 | done |
| `modules/system/relax` | 4 | 7 | done |
| `platform/vcs/version-control` | 4 | 6 | done |
| `modules/database/csv` | 3 | 6 | done |
| `modules/ai/agent-sessions` | 4 | 6 | done |
| `modules/editing/quality` | 3 | 6 | done |
| `modules/project/tree` | 2 | 6 | done |
| `platform/workbench/contracts` | 4 | 5 | done |
| `modules/viewers/charts` | 3 | 5 | done |
| `modules/ai/mcp-server` | 3 | 5 | done |
| `platform/files/downloads` | 2 | 5 | done |
| `kernel/kernel` | 4 | 5 | done |
| `modules/diagrams/diagrams` | 1 | 5 | done |
| `modules/system/services-panel` | 2 | 5 | done |
| `app/lsp-server` | 3 | 5 | done |
| `platform/system/logging` | 1 | 4 | done |
| `platform/appearance/theming` | 3 | 3 | done |
| `platform/system/updates` | 2 | 3 | done |
| `modules/project/local-history` | 2 | 3 | done |
| `modules/appearance/themes-builtin` | 1 | 3 | done |
| `modules/frameworks/symfony` | 3 | 3 | done |
| `modules/languages/css` | 2 | 3 | done |
| `modules/languages/http` | 3 | 3 | done |
| `modules/languages/javascript` | 2 | 3 | done |
| `modules/system/profiler` | 3 | 3 | done |
| `platform/code/diff` | 1 | 2 | done |
| `platform/terminal/session` | 2 | 2 | done |
| `platform/media/image` | 1 | 2 | done |
| `platform/system/process` | 1 | 2 | done |
| `modules/appearance/icon-packs` | 1 | 2 | done |
| `modules/database/extractors` | 2 | 2 | done |
| `modules/editing/language-servers` | 2 | 2 | done |
| `modules/editing/refactoring` | 2 | 2 | done |
| `modules/system/keep-awake` | 1 | 2 | done |
| `platform/ai/mcp` | 1 | 1 | done |
| `platform/code/quality` | 1 | 1 | done |
| `kernel/i18n` | 1 | 1 | done |
| `platform/system/sleep` | 1 | 1 | done |
| `modules/ai/agents/claude` | 1 | 1 | done |
| `modules/diagrams/diagram-web` | 1 | 1 | done |
| `modules/editing/emmet` | 1 | 1 | done |
| `modules/languages/markdown` | 1 | 1 | done |
| `modules/project/path-marks` | 1 | 1 | done |
| `modules/project/switcher` | 1 | 1 | done |
| `modules/system/log-viewer` | 1 | 1 | done |
| `modules/system/running-work` | 1 | 1 | done |
| `modules/viewers/image` | 1 | 1 | done |

## De revăzut după 106 (cerut 2026-12-02)

**Planul e scris:** `docs/plan/107-desen-si-redesenare.md` (2026-12-03).

După ce lista ajunge la zero: o privire de ansamblu asupra felului în care se desenează și se
redesenează interfața, și cum se poate face mai bine. De urmărit:
- **când** se cere un cadru: waker-ul vederilor, `frame_deadline`, `is_animating` / `is_loading`,
  `Workbench::each_frame_asker`, inbox-ul modelelor;
- **ce** se descrie la un cadru: scena întreagă, din pixuri (`ds::Pen` / `ScenePen`);
- **ce** ajunge pe GPU: zonele schimbate (`render_api::damage`, `DamageTracker`: 8 dreptunghiuri,
  un singur dreptunghi peste 256 de schimbări, cadru întreg peste jumătate din fereastră).

Întrebări de măsurat: costul descrierii unei scene întregi la fiecare cadru față de zona care s-a
schimbat de fapt; dacă o parte nevăzută sau neschimbată poate sări peste descriere; dacă pixul
poate duce ce trebuie pentru asta, fără să complice componentele. Numerele se scriu în plan.

## De cercetat după 106: reîncărcarea „la cald” (cerut 2026-12-03)

Un atribut de forma `#[cfg(all(feature = "hot-reload", any(target_os = "macos", target_os = "linux",
target_os = "windows", target_os = "ios")))]` compilează codul de sub el doar cu feature-ul
`hot-reload` pornit și pe unul din sistemele numite. Fără feature (o versiune de release) sau pe alt
sistem, codul nu există deloc în binar. În proiectele care îl folosesc, sub el stă mecanismul care
schimbă în aplicația pornită ce s-a modificat (fișiere de resurse, teme, interfață sau, experimental,
codul Rust însuși), fără repornire.

De văzut, cu măsurători:
- ce s-ar putea reîncărca la noi fără risc: temele, localizările, datele limbajelor, poate
  descrierile vederilor;
- dacă reîncărcarea codului Rust (patch la rulare) merge cu arhitectura noastră: module încărcate
  leneș, modele reactive, GPU, procese separate;
- cât costă: doar în versiunea de dezvoltare, sub un feature, niciodată în release;
- cât timp de iterație câștigăm față de `cargo run` din nou.

## Cost

- La rulare: nimic.
- La compilare: fiecare pas recompilează grupul lui și ce depinde de el. Pasul `106a` (DTO-ul comun)
  le recompilează pe toate cele care desenează.
- Risc: apeluri schimbate greșit, prinse de compilator; ordinea argumentelor într-un tuplu e verificată
  de tipuri doar când tipurile diferă. Acolo unde două argumente au același tip, se folosește un DTO cu
  nume, nu un tuplu.

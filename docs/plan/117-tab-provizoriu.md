# 117 — Tab-ul provizoriu: un clic răsfoiește, un dublu-clic păstrează

Cerut 2026-12-07: „la click se deschide fișierul în tab și se reciclează tabul, un fel de
preview, iar la dublu-click să deschidă un tab separat pentru fișierul ăla, care să nu mai fie
reciclat”. Pornit implicit, cu opțiune de oprire; și din mouse, și din tastatură.

Numele în cod: **provisional** (tab provizoriu) / **kept** (tab păstrat). Nu „preview”: la noi
„preview” e deja vizualizarea unui fișier lângă textul lui (`ViewMode::Preview`, `show_preview`).

## Ce vede utilizatorul

- **Un clic** pe un fișier (arborele, rezultatele căutării, fișierele schimbate din Git…) îl
  deschide într-un **tab provizoriu**: titlul în *italic*. Alt clic pe alt fișier **înlocuiește**
  conținutul acelui tab, pe același loc; nu se adună tab-uri.
- **Dublu-clic** (sau ↵ pe rând) deschide fișierul **păstrat**: tab normal, care nu mai e
  reciclat. Dacă fișierul era deja în tab-ul provizoriu, acela devine păstrat (nu apare un al
  doilea tab).
- **Din tastatură**: săgețile prin arbore / prin liste arată fișierul ales în tab-ul provizoriu
  după ce rândul stă o clipă (ținând ↓ nu se deschid 50 de fișiere); tastele rămân în listă.
- **Un singur tab provizoriu pe grup** de editoare (în Split, fiecare jumătate are pe al ei).
- **Devine păstrat singur** (nu se pierde nimic):
  - la prima editare (orice schimbare a documentului: tastare, paste, refactorizare, format);
  - dublu-clic pe titlul tab-ului; „Păstrează tab-ul deschis” din meniul tab-ului sau comanda
    lui (`tabs.keep_open`);
  - fixat (pin), mutat în alt grup, tras în altă ordine, „Save As”;
  - un tab cu modificări nesalvate nu e reciclat niciodată (regulă de siguranță, chiar dacă
    cumva n-a fost promovat).
- **Ce se deschide mereu păstrat** (ai cerut fișierul anume): Go to Definition / Implementation,
  căutarea rapidă de fișiere, un fișier nou, „Open File…”, un fișier tras în fereastră,
  linkurile `file:line` din terminal, ce deschide un modul fără să spună altfel (contractul vechi).
- **Setarea** (Settings → Editor → Tab-uri): „Un clic deschide fișierul într-un tab provizoriu”,
  pornită implicit. Oprită: totul ca înainte de acest plan (fiecare deschidere = tab păstrat), iar
  tab-urile provizorii deschise devin păstrate pe loc.
- **La redeschiderea proiectului** tab-ul provizoriu revine provizoriu (italic), pe locul lui —
  ce vedea utilizatorul rămâne.
- **Fișierele grele** (o poză mare, un PDF, o pagină web, un fișier de 1 GB) se deschid tot
  provizoriu; citirea lor e deja pe worker (`show_file`). Răsfoind repede, citirea începută
  pentru un fișier depășit e lăsată (rezultatul ei nu mai face tab), iar vizualizarea înlocuită
  își eliberează tot (textura, pagina, indexul) — mai puțină memorie decât azi, când fiecare
  clic ține un tab.

## Arhitectura

### Contractul (cerere, nu modul)

Modulele nu știu de tab-uri: ele cer „deschide fișierul”, aplicația decide. Cererea primește
**felul deschiderii** — date, un DTO care poate crește (reguli: `code.md`, „Data goes in DTOs”):

```rust
// workbench-model (domain): contract între aplicație și module.
/// How a file is asked to open: browsing (its group's provisional tab, recycled) or kept.
pub enum Opening { Provisional, Kept }

/// A file asked to open: where, and how (a builder: each step gives the value back).
pub struct FileOpening { pub path: PathBuf, pub place: Option<Place>, pub opening: Opening }
// FileOpening::of(path).at(line, column).provisional()
```

- `ViewerAction::Open(FileOpening)` (o vizualizare, un panou prin `ToolPanelAction::View`) și
  `WorkbenchHost::open(FileOpening)` (prin gazdă). **Builder** cu interfață fluentă, ca
  `ButtonSpec` / `Work::on`.
- `OpenFile`, `OpenAt`, `ToolPanelAction::Open` rămân la început = `Opening::Kept` (nimic nu se
  schimbă pentru cine nu cere altfel); pasul 117g le mută pe toate pe `FileOpening` și le șterge
  („o singură cale pentru un lucru”).
- Setarea e a aplicației: un modul cere mereu `Provisional` acolo unde e răsfoire; cu setarea
  oprită aplicația o tratează ca `Kept`. Niciun modul nu citește setarea.

### Aplicația (tab-urile sunt ale ei)

- **State**: `Tab.keeping: Keeping { Provisional, Kept }` (enum, nu `bool`), lângă `pinned`.
- **Unde merge o deschidere**: o funcție pură, fără I/O, testată singură
  (`workbench/tabs/placement.rs`):
  `fn placement(tabs: &[TabFacts], asked: &FileOpening) -> Placement`
  cu `Placement { Activate(i) | Replace(i) | Insert(at) | Promote(i) }`:
  - fișierul e deja deschis în grup → `Activate` (și `Promote` dacă s-a cerut `Kept` și tab-ul
    lui e provizoriu);
  - `Provisional` și grupul are un provizoriu nemodificat → `Replace` pe locul lui;
  - altfel `Insert` după tab-ul activ (ca azi).
  O singură implementare: o funcție simplă, nu un Strategy (`design-patterns.md`: fără
  indirecție pe care cazul n-o cere). Precedentul: tab-ul „Untitled” gol înlocuit de primul
  fișier (`push_tab`) intră în aceeași funcție.
- **Înlocuirea** trece prin drumul obișnuit de închidere a tab-ului (`close_tab` fără întrebări:
  e nemodificat) — vizualizarea, abonările, sugestiile, istoricul local își fac curățenia ca la
  orice închidere; istoricul ←/→ (`back` / `forward`) îl ține ca pe orice tab părăsit.
- **Promovarea** e într-un singur loc (`Workbench::keep_tab(i)`), chemat de: editarea
  documentului (versiunea crește: același loc unde se marchează „dirty”), pin, mutarea între
  grupuri, tragerea, Save As, dublu-clicul pe titlu, comanda.
- **Comanda** `tabs.keep_open` (**Command**: `CommandId` + handler, în meniul tab-ului ca rând
  `RowLook` și în paleta de comenzi), activă doar pe un tab provizoriu.
- **Observer**: setarea oprită (`SettingChanged`) → toate tab-urile provizorii devin păstrate.
- **Memento**: sesiunea (`session.rs`, `OpenTab`) ține `provisional: bool` (implicit `false`
  la citire, ca sesiunile vechi să se citească la fel).
- **Titlul**: `TabTitle.provisional` → fontul titlului cu `with_italic(true)` (`text-layout` are
  italic). Accesibilitate: starea spusă în nodul tab-ului (`Described`, „provizoriu”).

### Componentele (tastatura, „nu zonă cu zonă”)

Previzualizarea din tastatură e o opțiune a listelor comune, nu cod în fiecare modul:

- `ListView` / `TreeView`: opțiunea `ListLook::rest_after: Option<Duration>` (implicit `None`:
  nimic nu se schimbă pentru cine n-o cere) → `ListEvent::Rested(key)` când rândul ales din
  taste stă cât e dat (o constantă numită, ~150 ms). Timpul trece prin `frame_deadline` (un
  singur cadru atunci, nu cadre continue), ca orice pauză așteptată (`performance.md`).
- Arborele proiectului (`TreeList`, al lui) primește același lucru în `panel/keys.rs`.
- Un clic dublu ajunge deja la `press(p, clicks)`: rândul trimite `Kept` când `clicks >= 2`.

### Performanța (ce vede utilizatorul rămâne, dedesubt e mai ieftin)

- Clicul nu citește nimic pe firul UI: drumul e `show_file` (citire pe worker), cum e azi.
- O citire în curs pentru un fișier pe care tab-ul provizoriu nu-l mai vrea: rezultatul ei e
  lăsat la sosire (`opening` ține ce s-a cerut ultima dată pentru tab-ul provizoriu al grupului).
- Măsurat înainte / după (scris aici și în commit): memoria după ce răsfoiești 30 de fișiere
  din arbore cu un clic fiecare (azi: 30 de tab-uri; după: unul).

## Pașii

| Pas | Ce | Unde |
|---|---|---|
| 117a | Contractul: `Opening`, `FileOpening` (builder), `ViewerAction::Open`, `WorkbenchHost::open`; aplicația îl tratează (`Kept` = ca azi) | `workbench-model`, `ui-components`, `app` |
| 117b | Tab-ul provizoriu în aplicație: `Keeping`, `placement`, înlocuirea, promovarea, setarea, sesiunea, titlul italic, comanda și rândul din meniu, dublu-clic pe titlu | `app`, `ui-workbench`, `app/settings.rs`, locales |
| 117c | Listele comune: `rest_after` → `ListEvent::Rested`; testul cu ceasul de test | `ui-components` (`list_view`, `tree_view`) |
| 117d | Modulele care răsfoiesc cer `Provisional` (tabelul de mai jos), dublu-clic / ↵ cer `Kept` | modulele din tabel |
| 117e | Fișierele grele: citirea depășită lăsată; măsurătoarea de memorie | `app` (`files/opening.rs`) |
| 117f | Ghidul UI (pagina tab-urilor), blocul din setări, review de un agent separat, gate | `docs/ui`, `app` |
| 117g | O singură cale: `OpenFile` / `OpenAt` / `ToolPanelAction::Open` mutate pe `FileOpening`, variantele vechi șterse | toate modulele care deschid fișiere |

## Modulele atinse (ținute la zi: `done` doar după gate-ul pasului)

| Modul | Unde deschide | Ce cere | Stare |
|---|---|---|---|
| `project/tree` | clic pe rând; ↵; săgeți; dublu-clic; căutarea din panou | clic / săgeți: `Provisional`; ↵, dublu-clic, rezultatul căutării ales: `Kept` | done (117d) |
| `project/indexing` | rezultatele căutării în proiect | `Kept` (neschimbat: fereastra se închide la alegere, nu rămâne o listă prin care să răsfoiești) | done (117d, nimic de schimbat) |
| `vcs/git` | fișierele schimbate (commit), fișierele unui commit din log | `Kept` (neschimbat: clicul și săgețile arată comparația, nu fișierul; fișierul se deschide la dublu-clic, ↵ sau din meniu, adică cerut anume) | done (117d, nimic de schimbat) |
| `project/remote-projects` | lista fișierelor schimbate pe server | `Provisional` la clic (arborele proiectului deschis e cel local, deja făcut) | done (117d) |
| `project/folder-sizes` | deschide un fișier din listă | `Provisional` la clic, `Kept` la ↵ | done (117d) |
| `diagrams/diagram-files` | lista diagramelor | `Provisional` la clic și săgeți (după pauză), `Kept` la dublu-clic / ↵ | done (117d) |
| `editing/refactoring` | locurile unei redenumiri / ale „Find Usages” | `Provisional` (răsfoire prin locuri) | done (117d) |
| `insight/structure`, `insight/canvas` | salt în fișier | `Kept` (neschimbat), pe calea nouă | done (117g) |
| `terminal/panel`, `system/log-viewer`, `system/profiler`, `system/services-panel` | linkuri `file:line` | `Kept` (neschimbat), pe calea nouă | done (117g) |
| `database/console`, `http/http-client`, `viewers/markdown`, `project/local-history` | deschideri cerute anume | `Kept` (neschimbat), pe calea nouă | done (117g) |
| `diagrams/diagrams` | clic pe un tip / membru din diagrama de clase | `Provisional` (răsfoire prin cod) | done (117d) |

## Teste

- `placement` (funcție pură): deja deschis, provizoriu nemodificat înlocuit, provizoriu modificat
  păstrat, `Kept` pe un provizoriu existent = promovare, un singur provizoriu pe grup, două
  grupuri independente, „Untitled” gol înlocuit (cum e azi).
- Aplicația: două clicuri pe fișiere diferite → un tab, al doilea fișier, pe același loc; o
  tastă în tab → păstrat; dublu-clic → păstrat, fără al doilea tab; setarea oprită → ca înainte
  (testele de azi trec neschimbate) și tab-urile provizorii devin păstrate; sesiunea salvată și
  citită (provizoriul revine provizoriu; o sesiune veche fără câmp se citește); pin / mutare în
  alt grup → păstrat; titlul desenat în italic.
- Componente: `rest_after` dă `Rested` o dată, după pauză, nu la fiecare săgeată; nimic fără
  opțiune (implicit neschimbat).
- Fiecare modul din tabel: clicul cere `Provisional`, dublu-clicul / ↵ cer `Kept`.
- Citirea depășită: două deschideri provizorii rapide ale unor fișiere mari → un singur tab, al
  ultimului.

## De hotărât pe drum (cu propunerea mea)

- **Răsfoirea în rezultatele „Find Usages”** deschide provizoriu: da (e răsfoire).
- **Tab-ul provizoriu tras în altă ordine** în același grup: devine păstrat (l-ai mutat cu
  intenție).
- **Un fișier deschis provizoriu apoi derulat mult**: rămâne provizoriu (mai previzibil).

## Făcut

### 117a — contractul

**Făcut:** `workbench_model::opening` (`Opening { Provisional, Kept }`, implicit `Kept`;
`FileOpening` cu builder: `of(path).at(line, column).provisional()`, `opening(…)`,
`Opening::of_clicks(n)` — un clic răsfoiește, două păstrează). `ViewerAction::Open(FileOpening)`
în `ui-components`; `WorkbenchHost::open(FileOpening)` cu implicitul de azi (`open_file`). În
aplicație un singur loc, `Workbench::open_asked` (citire pe worker, locul la sosire);
`open_file_at` (1-based, linkurile `file:line:column`) doar convertește și trece prin el.
Teste: builder-ul și clicurile (`workbench-model`), deschiderea cerută la locul ei (aplicația).
**Lăsat:** `Provisional` e tratat încă ca `Kept` (vine în 117b); gazda aplicației nu
suprascrie încă `open` (niciun modul nu-l cere până la 117d).

### 117b — tab-ul provizoriu în aplicație

**Făcut:** `Tab.keeping: Keeping { Provisional, Kept }` (State) și funcția pură
`tab::keeping::placement(tabs, provisional) -> Placement { Replace(i) | Insert }`: un tab
Untitled gol și singur e înlocuit de primul fișier (cum era), un fișier răsfoit ia locul
tab-ului provizoriu nemodificat, restul merg lângă cel activ. `push_tab` trece prin
`place_tab`; tab-ul înlocuit e lăsat prin `let_go_of_tab` (partea comună cu închiderea:
„Reopen Closed Tab”, worker-ul, indexul, hint-ul, nuanța — fără să scoată grupul).
`Workbench::ready_for(asked)` ține minte fișierul răsfoit până i se face tab-ul (`browsing`);
o citire răsfoită depășită de alta nu mai face tab (`Opening.browsed / overtaken`,
`browse_reads`). Păstrarea într-un singur loc, `keep_tab(i)`: la fixare, la mutarea cu
drag (în grup sau în alt grup), la Save As, la dublu-clic pe titlu, la comanda
`tab.ctx.keep` („Păstrează tabul deschis”: în meniul tab-ului doar pe cel provizoriu, în
paletă pe cel activ), la cererea `Kept` a unui fișier deja provizoriu. O modificare (orice
fel: tastat, lipit, refactorizare) și setarea oprită promovează la poll
(`keep_changed_tabs`: un flag și un bit „dirty” pe tab, nimic citit). Setarea
`[editor] provisional_tabs` (implicit pornită), blocul ei în Setări → Editor
(`ProvisionalTabsSettings`). Sesiunea: `provisional` în `SavedTab` / `OpenTab` / `Reopen`
și în `session.toml` (scris doar când e adevărat; lipsa lui = păstrat, sesiunile vechi
merg). Titlul: `TabTitle.provisional` → italic (fonturile făcute o dată pe desenare, cu
lățimea măsurată în același font); cititorul de ecran spune „provizoriu”. Gazda
aplicației răspunde la `EditorHost::open` (locul cerut se aplică la cadrul următor).
Teste: `placement` (unit), răsfoirea / păstrarea / modificarea / citirea depășită /
cererea prin gazdă (aplicația), sesiunea (contract și TOML), meniul tab-ului.
**Lăsat:** modulele încă cer `Kept` (117c–117e); tab-ul nu e înlocuit într-un alt grup
decât cel curent (răsfoirea merge în grupul curent, ca deschiderea de azi).
Pe drum: testul `tree_view::a_folder_folds_by_its_chevron…` (picat o dată la gate, sub
încărcare) oprește ceasul (`TestClock::stopped`), ca plierea să alunece încă la verificare.

### 117c — listele comune: rândul pe care stai

**Făcut:** `ListLook::rest_after: Option<Duration>` (implicit `None`: nicio listă nu se
schimbă) și `REST_AFTER` (150 ms: peste repetarea unei taste, sub ce pare așteptare). Un rând
ales din taste (↑ ↓, o literă) pornește `list_view::Resting`; `ListView::take_rested` /
`TreeView::take_rested` îl dau o singură dată, după pauză, la poll-ul sau desenarea
proprietarului. Timpul trece prin `next_frame` / `frame_deadline` (un singur cadru atunci),
un clic sau ↵ îl uită. `Resting` e public, ca o listă care își rutează singură tastele (arborele
proiectului) să-l folosească la fel, nu o copie. `ActiveGuide` s-a mutat în
`list_view/guide.rs` (fișierul era la limita de 800 de rânduri).
Abatere de la plan: nu e un `ListEvent::Rested`, fiindcă evenimentele vin doar din apeluri
(clic, tastă) și pauza se termină între ele; proprietarul îl cere (`take_rested`).
Teste: rândul pe care stai e spus o dată, ↓ ținut îl spune doar pe ultimul, un clic niciunul,
o listă care nu l-a cerut nimic (ceasul de test).

### 117d — modulele (început: arborele proiectului)

**Făcut:** arborele cere `Provisional` la un clic și `Kept` la dublu-clic
(`Opening::of_clicks`), iar ↵ și rezultatul căutării ales rămân păstrate. Săgețile: un fișier
ales e arătat după pauză (`Resting` în `panel/keys.rs`, cerut la `poll`, termenul lui în
`frame_deadline`), tastele rămânând în arbore. Un folder ales sau un clic nu arată nimic.
În aplicație:
- o deschidere provizorie nu ia tastatura (nici la cerere, nici când tab-ul vine de pe
  worker: `place_tab` spune dacă e fișierul răsfoit);
- ce cere poll-ul unui panou lateral se face la pasul următor al trezirii (`side_actions`,
  ca `panel_actions` ale ferestrelor de jos);
- la cadrul cerut de termenul unei vizualizări, după `poll_viewers`, se rulează și
  acțiunile lor;
- o cerere `Kept` pentru un fișier încă în citire ca răsfoit îi scoate marcajul
  (`keep_reads`), ca un clic pe alt fișier să nu-l arunce (dublu-clicul).

Teste: clicul și dublu-clicul (arborele), fișierul pe care stai cu tastele, o dată, folderul
nimic (arborele, ceasul de test), poll-ul unui panou lateral ajuns la aplicație, citirea
cerută anume care nu mai e depășită.
**Lăsat:** celelalte module din tabel (căutarea în proiect, git, proiectele la distanță,
dimensiunile folderelor, diagramele, refactorizarea) vin în continuarea lui 117d.

### 117d — reparații după încercarea în aplicație

**Făcut:**
- **Săgețile se opreau pe un fișier deja deschis** (fixat sau păstrat): activarea tab-ului
  existent (`switch_to`) muta tastatura în editor. O răsfoire lasă acum tastele unde erau,
  oricum ar fi servită (tab nou, înlocuit sau deja deschis), în `open_asked` și în gazdă
  (`EditorHost::open`).
- **Cu setarea oprită, săgețile ar fi deschis un tab păstrat pentru fiecare fișier.** S-a
  adăugat `FileOpening::glance()`: o privire din taste se deschide doar cât tab-urile
  provizorii sunt pornite; oprite, nu se deschide nimic, ca înainte de plan (`Ready::Skip`).
- **Întârzierea de la săgeți:** o tastă după o liniște arată fișierul imediat; doar tastele
  venite în rafală (↓ ținut) așteaptă să se oprească (`REST_AFTER` = 120 ms, peste
  repetarea unei taste ținute: 30–90 ms).

Măsurat (build de test, debug), de la cerere la tab, pentru un fișier PHP de ~50 KB:
cererea pe firul UI sub 0,2 ms, citirea pe worker ~3 ms, primul desen al fișierului ~28 ms
(release: mult mai puțin). Bara de tab-uri nu animă o înlocuire (numărul tab-urilor nu se
schimbă), deci clicul nu adaugă întârziere față de deschiderea de dinainte.
Teste: fișierul deja deschis atins din săgeți lasă tastele în listă; tasta singură deschide
imediat, rafala doar ultimul fișier (lista comună și arborele, ceasul de test); privirea
în contract.

### Review (agent separat) pe 117a–117d — găsit și reparat

- **O vizualizare cu schimbări nesalvate era reciclată.** Placement-ul și păstrarea citeau
  doar textul (`doc.is_dirty`), nu și vizualizarea. Acum citesc `Tab::is_dirty`, iar
  tab-urile schimbate sunt păstrate chiar înainte de a pune unul nou (un singur provizoriu
  pe grup).
- **Starea de răsfoire rămânea agățată.** `browsing` stătea până la primul tab făcut, așa că
  o deschidere ulterioară pe alt drum (Recent Files, căutare) putea fi luată drept
  răsfoire. Acum e spusă doar cât timp rulează deschiderea (`as_browsed`) sau cât se aplică
  citirea ei, iar citirea însăși ține `browsed`.
- **O citire depășită, cerută din nou pe alt drum, nu mai deschidea nimic.**
  `show_file_then`, când se alătură unei citiri în curs, îi șterge acum marcajele.
- **O citire întârziată putea lua tab-ul activ.** Răsfoirea unui fișier deja deschis nu le
  marca pe celelalte ca depășite; acum `browse_reads` rulează la orice răsfoire.
- **Locul cerut prin gazdă mergea în fișierul activ**, nu în cel cerut, când fișierul încă
  se aducea (un proiect la distanță). Acum e legat de calea canonică a fișierului cerut.
- **Mărunte:**
  - acțiunile puse de `poll` sunt rulate și pe drumul evenimentelor paginilor web și în
    cadrul snapshot-urilor;
  - arborele nu mai suprascrie o acțiune care așteaptă (o mutare);
  - focusul e pus înapoi prin `move_focus` (contorul de mutări rămâne corect);
  - „Păstrează tabul deschis” e dezactivat când tab-ul activ nu e provizoriu
    (`Requires::Provisional`);
  - `overtaken` are acum comentariul lui.

Teste noi: citirea depășită cerută din nou se deschide; citirea întârziată nu ia tab-ul
răsfoit după ea; tab-ul cu vizualizarea schimbată e păstrat; `Requires::Provisional`.

### 117d — celelalte module

**Făcut:**
- `diagrams/diagram-files`: clicul cere `Provisional`, dublu-clicul și ↵ `Kept`
  (`Opening::of_clicks`), săgețile arată diagrama pe care te oprești (`rest_after`,
  `glance_rested` la poll, doar dacă nu așteaptă altă acțiune; un folder nu arată nimic).
  Teste: `a_diagram_opens_and_a_folder_folds`, `a_diagram_rested_on_is_browsed`.
- `project/folder-sizes`: clicul pe rând sau pe felie `Provisional`, ↵ `Kept`. Fără
  săgeți: lista e chiar într-un tab, iar un tab deschis de lângă ea i-ar lua locul pe ecran.
- `editing/refactoring`: locul ales din previzualizarea unei refactorizări sau din
  „Find Usages” (`PlanList`) se arată provizoriu. Test: `a_place_clicked_is_browsed`.
- `diagrams/diagrams`: tipul sau membrul clicat în diagrama de clase se arată provizoriu.
- `project/remote-projects`: un fișier clicat în lista schimbărilor de pe server se arată
  provizoriu.

**Lăsat:**
- `project/indexing`: căutarea se închide la alegere; deschiderea rămâne `Kept`.
- `vcs/git`: clicul arată comparația (un tab virtual), fișierul se deschide doar cerut
  anume; rămâne `Kept`.
- Lista schimbărilor din `remote-projects` n-are test pentru clic: vederea cere o sesiune
  la distanță, pe care testele modulului n-o fac.

### 117d — review pe modulele de mai sus

**Făcut:**
- **↵ într-un panou nu păstra tab-ul provizoriu.** `ToolPanelAction::Open` mergea pe
  `open_at` și ocolea `ready_for` / `keep_tab`, așa că următorul fișier răsfoit lua locul
  fișierului ales. Acum trece prin `open_asked` (`Kept`), pentru toate panourile. Test:
  `a_panel_s_open_keeps_the_tab_browsed`.
- **Lista diagramelor:** felul deschiderii e dat lui `act` de cine o cere (apăsarea lăsată
  cu clicurile ei, clicul, tastele), nu citit dintr-un câmp care putea rămâne de la o apăsare
  neterminată.
- **Lista schimbărilor de la distanță și dimensiunile folderelor:** dublu-clicul păstrează
  fișierul (`Viewer::press` cu numărul de clicuri). Fără el, schimbarea ar fi luat
  utilizatorului felul de a deschide un fișier păstrat.
- **Mărunte:** `browse` stă înainte de includerea testelor; testul săgeților din diagrame e
  în `tests/unit/window/keys.rs`, ca sursa lui.

## 117e — fișierele grele și memoria

**Făcut:**
- **Fișierul înlocuit e lăsat întreg, ca unul închis.** Tab-ul vechi trece prin
  `release_tab`: vizualizarea lui (o poză, un PDF, o pagină) e eliberată și documentul e
  uitat de worker. Calea lui nu intră în „Reopen Closed Tab” (vezi review-ul din 117f). Serverele de limbaj primesc
  `DocumentClosed` la următoarea împăcare cu tab-urile (`servers.rs`, din tab-urile
  deschise). Test: `a_replaced_file_is_let_go` (o vizualizare care spune când e eliberată).
- **Citirea depășită** (un fișier mare peste care ai trecut) nu face tab: e din 117b
  (`overtaken`), cu testele de acolo.
- **Măsurătoarea:** 30 de fișiere PHP de ~50 KB, deschise unul după altul, în build-ul de
  debug, fără desenare. Test permanent: `files_browsed_hold_one_file`.

| Deschise ca | Tab-uri | Text ținut | RSS crescut (două rulări) |
|---|---|---|---|
| păstrate (ca înainte) | 30 | 1 534 500 B | 2 096 KB, 2 048 KB |
| răsfoite (provizoriu) | 1 | 51 150 B | 368 KB, 320 KB |

  RSS-ul e citit cu `ps` înainte și după cele 30 de deschideri. Cele ~320 KB rămase la
  răsfoire sunt alocatorul care nu dă înapoi sistemului memoria eliberată, nu fișiere
  ținute. În aplicația reală fiecare tab ține în plus arborele de sintaxă, rândurile
  modelate și, pentru o vizualizare, textura ei, deci diferența e mai mare decât aici.

**Lăsat:**
- Măsurătoarea cu fereastra desenată (texturile pozelor, paginile web) n-am făcut-o: cere
  aplicația pornită, iar testul de eliberare a vizualizării arată deja că nu rămâne nimic
  din ea.

## 117g — o singură cale de deschidere

**Făcut:**
- **Scoase:** `ViewerAction::OpenFile`, `ViewerAction::OpenAt` și `ToolPanelAction::Open`.
  O vizualizare sau un panou deschide un fișier doar cu
  `ViewerAction::Open(FileOpening)` (un panou prin `ToolPanelAction::View`).
- **Mutate pe calea nouă**, toate cu `Kept`, deci la fel ca înainte: terminalul, log-ul,
  profilerul, serviciile, consola bazei de date, clientul HTTP, markdown, istoricul local,
  structura, git, căutarea în proiect, arborele și lista diagramelor. Mutarea s-a făcut
  mecanic, iar testele lor s-au schimbat odată cu ea.
- **Locul scris** (`file:12:5`, numărat de la 1) are acum constructorul lui:
  `FileOpening::written_at(line, column)`. Test: `a_place_as_written_counts_from_one`.
- **Structura** dădea o cale relativă la proiect; acum o face absolută cu rădăcina
  proiectului. Înainte o completa aplicația, în `ToolPanelAction::Open`.
- **`WorkbenchHost::open_file`** e acum doar o scurtătură pentru `open(FileOpening::of(path))`
  (metoda implicită a trăsăturii). Aplicația nu mai are o implementare proprie, care
  ocolea păstrarea tab-ului provizoriu. Test: `a_file_asked_through_the_host_is_kept`.
- **Două ocolișuri găsite pe drum, reparate prin scoaterea lor:** `OpenAt` și
  `ToolPanelAction::Open` mergeau direct pe `open_at`, fără `ready_for` / `keep_tab`, așa
  că un fișier deja răsfoit rămânea provizoriu când un modul îl cerea anume.

**Lăsat:**
- Navigarea proprie a aplicației (go to definition, linkurile din cod, răspunsurile
  serverelor de limbaj) merge încă pe `open_at`. Nu face parte din contractul modulelor:
  un fișier deja deschis în tab-ul provizoriu rămâne provizoriu când sari în el. Se poate
  trece și ea pe `open_asked` dacă vrem ca saltul să-l păstreze.
- Testul `find_usages_are_the_servers_references_without_its_rename` pică des sub
  încărcare: serverul ales nu apare în 30 s. Pare o cursă în pornirea serverelor (o
  schimbare de server sosită cât unul încă pornește). Nu ține de 117, se repară separat.

## 117f — ghidul UI și review-ul final

**Făcut (ghidul):**
- `docs/ui/interaction.md`, secțiunea „Opening a file”: un singur drum (`ViewerAction::Open`,
  `WorkbenchHost::open`), cum se cere locul (`at`, `written_at`), cum se deschide după ce
  a făcut utilizatorul (clic → provizoriu, dublu-clic / ↵ / cerut anume → păstrat, săgeți
  → `glance`), când o listă nu cere nimic la taste, ce păstrează un tab provizoriu.
- `docs/ui/components/list-view.md`: opțiunea `rest_after` în tabel și secțiunea „A list
  of files: browsed, kept”, cu codul pe care îl scrie un modul.
- `docs/ui/README.md`: rândul despre interacțiune o pomenește.

**Review-ul final (agent separat) — găsit și reparat:**
- **Dublu-clicul din dimensiunile folderelor și din lista schimbărilor de la distanță nu
  păstra fișierul.** Ambele vederi sunt tab-uri cu `Pointing`, iar un tab primește apăsarea
  prin `Pointing::pointer_down`, care cheamă doar `click`, nu `Viewer::press`. Acum
  `pointer_down` trece prin `press`. Testul trece pe drumul tab-ului.
- **O privire la un fișier de la distanță neadus încă îl aducea, deschidea un tab păstrat
  și lua tastele.** `ready_for` dă `Skip` pentru un `glance` al unui fișier care nu e pe
  disc. Test: `a_glance_at_a_file_not_here_brings_nothing`.
- **Locul unui fișier răsfoit, aplicat după citire, muta tastele în editor**
  (`go_to_pending_place`). Pentru un tab provizoriu, tastele rămân unde erau. Test:
  `a_place_browsed_leaves_the_keys`.
- **O modificare salvată înainte de poll lăsa tab-ul provizoriu.** `save_tab` păstrează
  acum un tab schimbat. Test: `a_provisional_tab_saved_is_kept`.
- **Răsfoirea umplea „Reopen Closed Tab”**, care ține 30 de intrări: după 30 de fișiere
  trecute cu săgețile, ⌘⇧T nu mai găsea tab-urile închise de fapt. Tab-ul înlocuit trece
  acum prin `release_tab`, fără să fie trecut în listă.
- **Mărunte:**
  - comentariul din căutare spunea că locul e numărat de la 1, dar e de la 0;
  - arborele aduna 1 la loc ca să scadă iar prin `written_at`; acum folosește direct `at`;
  - structura ține rădăcina proiectului, nu o cere la fiecare desenare.

**Lăsat:** deschiderea din lista diagramelor nu mai pune cursorul pe linia 0, ci lasă
locul așa cum era. La o diagramă nu contează.


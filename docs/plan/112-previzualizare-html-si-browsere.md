# 112 — Previzualizarea HTML și browserele instalate

Cerut 2026-12-04: un fișier `.html` deschis se poate vedea și ca pagină, din colțul din
dreapta sus al tabului, cum se vede un Markdown. Pagina se poate arăta:
- în aplicație, cu motorul nostru (Chromium, ca la draw.io);
- în aplicație, cu motorul sistemului;
- în oricare browser instalat pe calculator.

Aplicația știe ce browsere sunt instalate. **Stare: plan; deciziile luate 2026-12-04 (mai jos),
de început cu 112a.**

## Ce vede utilizatorul

- **Un `.html` / `.htm` deschis e doar codul**, ca azi. Nimic din previzualizare nu se face,
  nu se încarcă și nu se caută până nu o cere utilizatorul: niciun motor pornit, niciun
  browser căutat, modulul de previzualizare neîncărcat (decizia 4).
- **În colț e un singur buton mic, „Previzualizare ▾”** (o iconiță cu ochi). Meniul lui:
  - **Arată aici** (Split: codul și pagina alături) sau **Doar pagina**;
  - **motorul**: al aplicației (Chromium) sau al sistemului. Cel al aplicației apare doar cât
    e instalat; altfel rândul oferă descărcarea, ca la draw.io. Cel al sistemului apare doar
    unde sistemul are unul;
  - **Deschide în ▸**: browserele găsite, cu numele și iconița date de sistem, cel implicit
    primul și marcat. Lista se caută abia la prima deschidere a acestui submeniu;
  - **Scripturile: pornite / oprite** (decizia 1).
- **Odată cerută previzualizarea,** bara devine **Editor · Split · Preview**, ca la Markdown,
  cu butonul motorului și „Deschide în ▾” lângă ea. Alegerile (motorul, scripturile, ultima
  vedere) se țin minte pe fișier, în proiect. Un fișier redeschis pornește tot în editor,
  fără pagină, până o ceri din nou.
- **„Deschide în ▾”** apare și la clic-dreapta pe un `.html` în arborele proiectului și în tab.
  Și acolo browserele se caută abia când se deschide submeniul.
- **Scripturile rulează implicit,** ca într-un browser. Butonul din bară le oprește pentru
  fișierul acela, iar pagina se reîncarcă fără ele (decizia 1).
- **Rețeaua e permisă:** CDN-uri, fonturi, imagini de pe internet. La fel fișierele din folderul
  paginii: CSS, JS, imagini, fonturi locale (decizia 2).
- **Pagina arată fișierul salvat** și se reîncarcă la fiecare salvare și când se schimbă un
  fișier din folderul ei pe care îl folosește. Locul derulat se păstrează cât se poate
  (decizia 3).
- **Un link din pagină** se deschide în browserul implicit, nu în tab. Un link spre alt `.html`
  din același folder se deschide ca previzualizare în același tab.
- **Fără motor deloc:** în locul paginii apare un mesaj cu cele două ieșiri, descărcarea
  motorului și „Deschide în browser”.

## Cum e făcut (agnostic, pe contractele de azi)

### 1. Browserele instalate: o capabilitate a platformei

`crates/platform/system/browsers/{domain,infra}`, cu anatomia unui modul.

- **domain:**
  - `Browser { id, name, icon, default }`: `id` e al sistemului (un bundle id, o cheie din
    registru, un nume de fișier `.desktop`), niciodată o cale arătată;
  - portul `BrowserFinder` (`installed() -> Vec<Browser>`) și portul `BrowserLauncher`
    (`open(browser, path)`);
  - regulile pure: ordinea (implicitul primul, apoi după nume), ce intră și ce nu (un
    program care doar se declară handler de `http` fără să fie browser), citirea unui
    `.desktop` și a unor intrări de registru date ca text, ca să poată fi testate.
- **infra**, câte un adaptor pe sistem:
  - **macOS:** aplicațiile care deschid `https` (Launch Services), numele și iconița din
    bundle; deschidere cu aplicația aleasă;
  - **Windows:** `StartMenuInternet` din registru (HKLM și HKCU), implicitul din
    `UrlAssociations\https\UserChoice`, iconița din executabil; deschidere cu executabilul
    și calea;
  - **Linux:** fișierele `.desktop` din locurile XDG cu `x-scheme-handler/https`, implicitul
    din `xdg-settings` / `mimeapps.list`, iconița din tema de iconițe; deschidere după `Exec`.
- **Lista se face pe un worker,** la prima nevoie: deschiderea meniului o cere, iar până vine,
  rândul spune „se caută…”. Se păstrează după o ștampilă (folderele de aplicații,
  `mimeapps.list`, cheile din registru) și se reface doar când ștampila s-a schimbat. Meniurile
  citesc doar ce e în memorie.
- **Ajunge la module ca cerere** (`contracts::browsers`): `InstalledBrowsers` (lista) și
  `OpenInBrowser { path, browser }`. Răspunde platforma, prin gazdă. `None` înseamnă că nu
  răspunde nimeni, iar atunci rămâne doar „Deschide în browserul implicit”, ca azi.
- **Confidențialitate:** lista nu ajunge în jurnal decât ca număr. Căile programelor nu apar
  nicăieri.

### 2. Pagina unui fișier de pe disc: o sursă nouă

`WebSource` are azi două feluri:
- `Html`: un text dat, fără scripturi;
- `App`: o aplicație de încredere, fără rețea.

Pentru un fișier al utilizatorului e nevoie de un al treilea, **`WebSource::File { root,
entry, scripts }`**:
- pagina citește doar din folderul fișierului (`root`), prin schema noastră, nu prin `file://`;
- scripturile rulează, ca într-un browser, cât `scripts: true`; oprite, pagina se face din nou
  fără ele;
- rețeaua e permisă (un CDN, un font), dar ferestrele noi și navigarea în afara folderului nu
  se deschid în tab: devin `WebEvent::OpenLink`.

Ambele motoare primesc sursa nouă:
- motorul nostru: în `web-engine-protocol`. Asta înseamnă protocol nou, deci **un motor
  publicat înaintea aplicației** (regula celor două build-uri);
- al sistemului: în `platform-api`, pe macOS, Windows și Linux.

### 3. Motorul cerut de o pagină

`WebPage` primește **`engine: WebEngine`** (`Any` implicit, `Own`, `System`):
- `Any` e ce se întâmplă azi pentru orice pagină (draw.io, răspunsurile HTTP): nimic nu se
  schimbă pentru ele;
- `Own` / `System` cer un anume motor. Unul care lipsește spune `WebEvent::Failed` cu
  motivul (`Unavailable`), iar vederea îl arată.

Ce motoare există e citit din memorie (`presence`): rândul unui motor lipsă nu apare, sau e
gri, cu descărcarea.

### 4. Colțul tabului: butoanele unei vederi

Bara Editor / Split / Preview e azi a aplicației și nu știe ce vede. Se adaugă un contract
generic (`ui-components`):
- **`InTab::corner(&self) -> Vec<CornerItem>`**: butoane (iconiță, text scurt, ▾), puse în
  aceeași bară, după moduri, de orice vedere;
- **un buton cu ▾** își cere meniul cu `Viewer::take_menu`, ca orice meniu sub un buton.
  Rândurile vin înapoi ca comenzile vederii.

Aplicația nu știe ce sunt butoanele. Markdown-ul ar putea folosi și el contractul (un
„Deschide în ▾” pentru previzualizarea lui), fără nimic schimbat în aplicație.

### 5. Modulul: `crates/modules/viewers/html-preview`

- **se încarcă abia la cerere** (decizia 4): ce stă la start e doar o contribuție mică, o
  comandă „Previzualizare” și butonul din colț pentru `html`, `htm`, `xhtml` (o constantă).
  Vederea, modelul, motorul și browserele se fac la primul clic. Un fișier deschis fără
  cerere nu costă nimic în plus față de azi. Butonul din colț e un `CornerItem` al aplicației
  pentru fișierul text, dat de o contribuție (`FileCornerContribution`: extensiile și
  comanda), nu o vedere deschisă;
- vederea (`src/views/`) e un `WebView` cu sursa `File`, motorul cerut și butoanele din colț;
- modelul (`src/application/`) ține motorul ales, scripturile pornite sau oprite, lista de
  browsere așteptată, starea paginii (se încarcă, arătată, eșuată) și reîmprospătarea; e testat
  cu porturi false pe `Manual`;
- urmărește salvările și schimbările de pe disc din folderul fișierului pe magistrala
  proiectului (`kernel::queue`, ca să nu reîncarce de zece ori la o salvare cu formatare);
- alegerea motorului e păstrată în `PerProject`, pe fișier;
- textele în `locales/{ro,en}.toml`;
- **adormirea:** pagina lăsată în pace adoarme ca draw.io (`SleepPart`), cu poza în loc;
- nu știe de modulul de limbaj HTML, iar acela nu știe de el. Scos oricare, celălalt
  funcționează.

## Pași

| Pas | Ce | Stare |
|---|---|---|
| 112a | `browsers` domain: `Browser`, porturile, ordinea, citirea `.desktop` și a intrărilor de registru ca text; testele pe date sintetice | done |
| 112b | `browsers` infra: macOS, Windows, Linux (găsit + deschis), ștampila, worker-ul; cererile `contracts::browsers` cu răspunsul gazdei; „Deschide în ▾” în meniul arborelui pentru `.html` | done |
| 112c | `WebSource::File`: schema care servește doar folderul, scripturile, rețeaua, linkurile spre afară; în motorul sistemului (cele trei sisteme) | done (macOS, Windows; Linux n-are motorul sistemului: pagina e `Failed`, vederea oferă browserul) |
| 112d | `WebSource::File` în motorul nostru: protocolul (`PROTOCOL` + 1), `web-host`; **motorul publicat întâi** | done (cod; de publicat: motorul întâi) |
| 112e | `WebPage::engine` (`Any` / `Own` / `System`), `Failed` cu motiv, prezența motoarelor; nimic schimbat pentru paginile de azi | done |
| 112f | Colțul tabului: `InTab::corner` + meniurile sub butoane, desenate în bara modurilor; butonul unui fișier text dat de o contribuție (`FileCornerContribution`), fără nicio vedere făcută; teste cu o vedere și o contribuție de probă | done |
| 112g | Modulul `html-preview`: butonul din colț, vederea făcută la cerere, modelul, motorul, scripturile pornite/oprite, reîmprospătarea, adormirea, textele; un test că un `.html` deschis fără cerere nu face nimic din ele; testul cu modulul scos | done (reîncărcarea la schimbarea altor fișiere din folder și adormirea: lăsate, mai jos) |
| 112h | Snapshot-uri doar la cerere; documentația în `docs/ui`; regulile și README-ul (funcția nouă) | done (`docs/ui/components/sleep.md`: `PageSleep`, `SleepSettings`; `corner-bar.md`: cine pune butoane, unde stă bara; regulile: rândurile noi din tabelul componentelor; README: „Page preview”) |

Ordinea: 112a–b sunt de sine stătătoare și utile imediat, pentru meniul „Deschide în ▾”. 112e
și 112f nu depind de motor. 112c și 112d deschid sursa nouă, iar 112g le leagă.

## Făcut

**112a–b** (2026-12-04):
- **Unde stau:** browserele sunt ale unui modul, `crates/modules/system/web-browsers`, cu
  familia lui: `domain/` (crate-ul `browsers`) și `infra/` (`browsers-system`), cum stă
  `power` la keep-awake. Planul le punea în platformă, dar le folosește un singur modul, iar
  ceilalți le cer prin `contracts::browsers` (`InstalledBrowsers`, `OpenInBrowser`), deci
  anatomia unui modul se potrivește mai bine.
- **domain:** `Browser`, porturile `BrowserFinder` / `BrowserLauncher`, ordinea (implicitul
  primul, apoi după nume, fiecare id o dată), intrările `.desktop` și `mimeapps.list`,
  răspunsurile `reg query`, comanda făcută pentru o pagină (`%u`, `%U`, `%f`, `%1`,
  ghilimele). 10 teste pe date sintetice.
- **infra:**
  - **macOS:** Launch Services (`NSWorkspace`: aplicațiile pentru o adresă `https`,
    implicitul). E aceeași listă pe care o oferă sistemul la alegerea browserului implicit:
    pe un Mac de test, 6 programe în ~0,7 s, inclusiv un terminal care se declară pentru
    linkuri. O probă cu un fișier `.html` nu l-a scos și dubla timpul, așa că am renunțat la
    ea.
  - **Windows:** `reg query` pe `StartMenuInternet` (HKLM, HKCU) și `UserChoice`.
  - **Linux:** intrările `.desktop` din locurile XDG (și flatpak), implicitul din
    `mimeapps.list`.

  Windows și Linux sunt compilate și testate pe orice sistem (porturi pentru registru și
  disc). Ștampila e făcută din datele de modificare ale locurilor urmărite.
- **Modulul:**
  - lista e căutată pe un worker la prima nevoie (`Pending`, luată la poll) și reverificată
    cel mult o dată la 5 minute. Cu aceeași ștampilă nu se citește nimic din nou;
  - o pagină e deschisă pe un worker, iar implicitul prin felul sistemului (`open`,
    `xdg-open`, asocierea shell-ului);
  - răspunde la cele două cereri.
- **Meniurile:** o secțiune nouă, `MenuSection::OpenIn` („Deschide în ›”). Aplicația arată
  ca submeniu rândurile listate de orice modul (`listed_submenus`) în meniul arborelui, al
  editorului și al tabului, fără să știe ale cui sunt. Pentru `.html`, `.htm`, `.xhtml`
  apare „Browserul implicit”, apoi fiecare browser găsit, cel implicit marcat.

**Lăsat la 112a–b:** iconițele browserelor (din bundle, executabil, tema de iconițe); în
meniu e deocamdată globul pentru toate.

**După review și cererile din 2026-12-04:**
- **Ochiul deschide un meniu**, nu pagina direct. Clicul întreabă gazda (motoarele, browserele),
  apoi oferă: aici cu motorul aplicației (Chromium; „descărcat întâi” cât lipsește), aici cu
  motorul sistemului, sau „Deschide în” fiecare browser. `FileCornerContribution::menu` (o
  `MenuList`) e generic: comanda butonului rulează întâi, apoi meniul se face pentru fișierul
  activ.
- **Bara din colț nu mai intră sub pagină:** în Split stă în jumătatea cu codul; peste o pagină
  arătată singură e o „gaură” în ea (zonele care plutesc peste pagini, ca meniurile).
- **↻ Reîncarcă** în colț.
- **Adormirea, pe componente comune** (nimic inventat de două ori):
  - `ui_components::sleep::PageSleep` e partea unei vederi cu pagină web care adoarme (poza,
    pagina eliberată, poza cu cardul, trezirea, meniul). Mutată din draw.io, care o folosește
    acum și el, cu cele 49 de teste ale lui trecute;
  - `ui_components::sleep::SleepSettings` e blocul „adoarme după X minute”, comun, folosit de
    draw.io și de previzualizare (oprit implicit, ca la draw.io).
- **Iconițele browserelor**, în modulul `web-browsers` (`icons/`, din Simple Icons 16.39.0,
  CC0, cu README-ul lor): Chrome, Firefox, Safari, Brave, Opera, Vivaldi, Arc, DuckDuckGo, Tor,
  Zen, LibreWolf; altele, globul. Contribuite ca `IconSvg`, alese de `browsers::icons::icon_for`
  după un cuvânt din id-ul sau numele browserului. Le poartă `BrowserChoice::icon` și
  `ListedRow::icon` (un rând listat poate avea iconița lui), deci apar în „Deschide în ›”, în
  meniul ochiului și în cel din colțul previzualizării.
- **X-ul** din setările seriilor (grafice): iconița cerută era `close`, care nu există; acum e `x`.

**112d** (2026-12-04):
- **CEF local:** e în `~/.local/share/cef` (unde gate-ul îl caută). Pentru build s-au instalat
  CMake și Ninja. De acum gate-ul verifică și `web-host` (`web-host-clippy: ok`). La primul
  build, `web-host/Cargo.lock` era rămas în urmă (lipsea dependența de `kernel` a două
  crate-uri comune) și a fost adus la zi.
- **Protocolul 4:** `Source::Page { root, entry, scripts }`. Testul de mesaje îl trece dus-întors.
- **Motorul** (`web-host`, `BUILD` 5 → 6):
  - `Kind::Page { scripts }`: folderul servit cu `web_pages::Root::page` (fără politica
    aplicațiilor), resursele de pe rețea lăsate să se încarce, navigarea doar în folder (ce iese e
    spus aplicației ca link), scripturile pornite cât cere pagina;
  - nu ia alt HTML în locul ei și nu trimite mesaje (ca o aplicație). Un test pe regulile ei.
- **Aplicația:** o pagină de fișier merge și la motorul nostru (pe alb, ca un browser).
  `WebEngines::own_downloadable` spune că motorul se poate descărca aici. Meniul ochiului oferă
  „aici · motorul aplicației (Chromium)” sau, cât lipsește, „(Chromium, descărcat întâi)”;
  alegerea lui face aplicația să ofere descărcarea. O pagină eșuată rămâne cerută și apare singură
  după instalare.
- **Publicarea, în ordine:**
  1. motorul: tag `web-engine-v156.0.8078.100-6` → `web-engine.yml` îl construiește pentru cele
     trei sisteme → rulat cu `publish`;
  2. apoi aplicația care vorbește protocolul 4.

  O aplicație cu protocolul 4 nu folosește motorul 3 (îl caută pe al ei), deci până la
  publicarea motorului paginile ei sunt ale motorului sistemului.

**112f, a doua parte, și 112g** (2026-12-04):
- **Butoanele unei vederi în colț** (`InTab::corner` → `CornerItem`, `InTab::corner_menu`),
  după Editor · Split · Preview, în aceeași bară (`corner_bar`, un buton cu meniu are ▾ și e
  cât îi spune componenta de butoane). La clic vederea primește întâi comanda ei, unde își
  poate cere gazdei ce va lista (`WithHost`), și abia apoi aplicația îi cere rândurile
  meniului și îl deschide sub buton. Fiecare are tooltip. Testul aplicației folosește o vedere
  de probă.
- **O previzualizare doar la cerere:** un provider spune `ViewerProvider::on_request()`, iar
  aplicația nu-l mai întreabă la deschiderea fișierului. Un modul îl cere cu
  `WorkbenchHost::show_preview(provider)`: vederea e făcută atunci și pusă lângă text, Split.
  Testul aplicației folosește un provider de probă.
- **Modulul `html-preview`** (`crates/modules/viewers/html-preview`, cu `domain/` și `infra/`):
  - la start contribuie doar butonul din colț (`eye`, pentru `.html`, `.htm`, `.xhtml`), comanda
    „Previzualizează pagina” și providerul (doar la cerere). Un `.html` deschis rămâne doar cod;
  - **domain:** ce e o pagină, folderul și intrarea ei (numele escapat ca adresă),
    `Choices { engine, scripts }` (scripturile pornite la început);
  - **modelul** (`application::Preview`): pagina, alegerile, starea (se încarcă, arătată,
    eșuată), id-ul paginii, nou la o salvare (nesalvat → salvat), la alt motor sau la
    scripturi comutate. Testat fără fereastră;
  - **vederea:** pagina `WebSource::File` cu motorul ales (`Any` / `Own` / `System`). În colț
    sunt motorul ▾ (motorul care o arată bifat, unul care lipsește aici gri), scripturile (aprinse
    cât rulează, clic le oprește) și „Deschide în ▾” (browserele, implicitul primul și marcat;
    cât se caută, un rând gri). Un link care iese din folder merge în browser. Fără niciun
    motor apare un mesaj, iar „Deschide în” rămâne în colț;
  - alegerile se țin minte pe fișier cât rulează aplicația;
  - nu depinde de niciun alt modul: browserele prin `contracts::browsers` (nimeni nu răspunde →
    browserul implicit al sistemului), motoarele prin `WorkbenchHost::web_engines()`.

**112c** (2026-12-04):
- **`WebSource::File { root, entry, scripts }`** în `ui-components` și `platform-api`: pagina
  unui utilizator dintr-un folder, generică (orice modul o poate arăta).
- **`web_pages::Root::page`:** fișierele servite prin aceeași schemă și cu aceleași reguli ca
  ale unei aplicații (strict în folder, linkurile care ies de pe disc prinse), dar HTML-ul fără
  politica aplicațiilor, deci CDN-uri și fonturi de pe internet merg ca într-un browser.
  `Root::new` rămâne neschimbat: programul motorului, construit separat, îl folosește la fel.
- **Motorul sistemului** (`platform-winit`, `file_page`): scripturile oprite cât `scripts` e
  fals. O navigare în afara folderului sau o fereastră nouă nu se deschide în pagină, ci e
  spusă vederii (`WebEvent::OpenLink`), care o trimite în browser. Pagina nu primește mesaje și
  nu ia alt HTML în locul ei.
- **Motorul nostru** nu arată încă o pagină de fișier (protocolul n-o poartă: 112d). Aplicația
  o dă motorului sistemului; cerută explicit cu `Own`, ea nu se face (`Failed`).

**112e** (2026-12-04):
- **`WebPage::engine`** (`WebEngine`: `Any` implicit, `Own`, `System`). Paginile de azi
  (draw.io, răspunsurile HTTP) cer `Any` și se comportă ca înainte. `Own` fără motorul
  nostru nu se face (`WebEvent::Failed`, ca pagina fără motor de azi). `System` e arătat de
  motorul sistemului chiar cât al nostru e instalat, iar instalarea motorului nostru nu-l
  mai reface. Motivul eșecului îl știe vederea: e motorul pe care l-a cerut.
- **`WorkbenchHost::web_engines()`** (`WebEngines { own, system }`): ce motoare sunt aici,
  citit din memorie. Spre deosebire de `usable()`, întrebarea nu oferă descărcarea și nu
  pornește nimic, deci meniul motorului o poate pune oricât de des.
- **Cache-ul browserelor** e 5 minute (`LOOK_AGAIN`, cerut): deschiderea unui tab sau a unui
  fișier nu întreabă nimic; doar un meniu „Deschide în” sau un modul care cere lista.

**112f, prima parte** (2026-12-04):
- **Bara din colț e o componentă comună:** `ui_components::corner_bar` (`CornerButton`,
  `paint`), desenată și pentru Editor · Split · Preview, deci un singur desen. Are pagina ei
  în `docs/ui/components/corner-bar.md`.
- **`FileCornerContribution`** (`workbench-model`): un modul pune un buton în colțul unui
  fișier text, după extensie (iconiță, tooltip, comandă). Aplicația îl desenează cât tabul n-are
  o vedere a lui, îi dă cursorul de mână și tooltip-ul (cu scurtătura comenzii), iar clicul
  rulează comanda. Nimic din modul nu se face pentru el. Testul aplicației folosește o
  contribuție de probă și nu numește niciun modul.

## Hotărât (2026-12-04)

1. **Scripturile** rulează implicit, cu un buton care le oprește, pe fișier.
2. **Rețeaua** e permisă (CDN-uri, fonturi), la fel fișierele din folderul paginii.
3. **Pagina arată fișierul salvat** și se reîncarcă la salvare.
4. **Nimic nu se face la deschidere:** fișierul se deschide în editor, iar previzualizarea, cu
   tot ce cere ea (modulul, motorul, browserele), pornește doar când o cere utilizatorul.

## Review-ul final (2026-12-04)

Zece găsite, nouă reparate:
1. O pagină cu iframe-uri spre internet deschidea browserul singură la fiecare încărcare.
   Acum o pagină de utilizator merge ca într-un browser (`web_pages::page_allows_navigation`:
   fișierele ei, `http(s)`; alt protocol refuzat), la fel în motorul sistemului și în Chromium.
   Ferestrele noi (`target=_blank`) se deschid în browser.
2. „Previzualizează pagina” din paletă nu făcea nimic: comanda arată pagina; meniul ochiului
   își aduce datele într-un pas generic, `MenuList::prepare(host)`.
3. „Deschide în” fără modulul de browsere: rândurile cu browsere doar cât răspunde cineva
   (`presence`). Altfel, în previzualizare, browserul implicit al sistemului prin aplicație
   (`AppRequest::OpenInBrowser`).
4. În Split, bara din colț stătea peste bara de căutare: acum e în colțul zonei de text, sub ea.
5. O salvare în timp ce pagina adormea nu anunța somnul, iar același motor ales din nou îl
   anunța degeaba: modelul spune când a făcut pagina din nou, vederea anunță doar atunci.
6. Slotul de somn al previzualizării n-avea proiect: îl primește prin `set_data`.
7. Procesele care predau pagina browserului rămâneau „zombie”: sunt așteptate pe worker. Pe
   Linux, browserul e pornit printr-un `sh … &` care iese imediat.
8. Un motor instalat, dar căzut de curând, apărea ca de descărcat: `own_downloadable` ține doar
   de prezența lui pe disc.
10. O pagină dintr-un subfolder care cere `../css/…` rămânea fără stil: în proiect, pagina e
    servită din rădăcina proiectului (tot strict în el), cu intrarea relativă la ea.

**Lăsat (9):** prima dată, meniul „Deschide în ▾” poate arăta „Se caută browserele…” până se
termină căutarea (~0,7 s) și nu se reface singur cât e deschis. Căutarea pornește deja la
clicul pe ochi, iar lista e ținută 5 minute.

## Afișarea, schimbată la cerere (2026-12-04)

Nimic șters, doar ce se vede:
- **Colțul unui `.html`:** browserele, ca iconițe (ca în model), fără ochi. Le pune modulul de
  browsere (`FileCornerContribution::rows`: rândurile unei liste arătate ca butoane, fiecare cu
  iconița și numele în tooltip; un clic deschide pagina în el).
- **Bara unei previzualizări:** Editor · Split · Preview, ↻, scripturile, apoi aceleași
  browsere (butoanele colțului fișierului, puse de aplicație după ale vederii). Dropdown-urile
  motorului și „Deschide în ▾” nu mai apar, dar codul lor rămâne.
- **Previzualizarea internă:** „Deschide în › Previzualizează aici · motorul aplicației /
  sistemului” (meniul tabului și al editorului) și „Previzualizează pagina” din paletă. O
  alegere de motor din meniu e urmată și de o previzualizare deja deschisă.

## Lăsat (după 112g)

- **Reîncărcarea la schimbarea altor fișiere din folder:** hotărât să nu fie automată (cerut):
  butonul ↻ din colț o reîncarcă la nevoie; la salvarea fișierului însuși se reîncarcă singură.
- **Alegerile pe fișier păstrate pe disc**, în proiect: deocamdată doar cât rulează aplicația.

## Lăsat

- Instrumentele de dezvoltator ale motorului (inspector, consolă): într-un plan separat.
- Un server local pentru proiectele care cer `http://` (module ES, `fetch`): de văzut după
  112g, dacă `File` nu ajunge.
- Alte tipuri (`.svg` ca pagină, PHP randat printr-un server): în afara planului.

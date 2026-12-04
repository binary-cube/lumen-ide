# 104 — Fiecare modul cu DDD-ul lui, pe un cadru de lucru comun: stări, reactivitate, lucru pe fire

**Cerut 2026-12-01.** Două cereri, legate:

1. Fiecare modul să aibă propria structură DDD în el: domeniul lui (modelele și regulile, fără
   nimic de desen), aplicația lui (ce face la o cerere, la un eveniment), infrastructura lui
   (disc, rețea, procese) și interfața lui (vederile). De la host să ia doar zona comună:
   componentele de desen și ce e esențial ca să se coordoneze cu celelalte module.
2. Tot sistemul de module să stea pe **un cadru de lucru al nostru**: stări cu reactivitate
   (o valoare urmărită, valori derivate ținute minte, efecte), cu grijă la firele de execuție
   (cozi, nu fire multe: sunt scumpe), optim la memorie, CPU și GPU, cu timpi de răspuns foarte
   mici, și cu loc pentru ce vine după.

**Nimic implementat încă.** Documentul acesta e planul: analiza cu cifre, cadrul propus, regulile,
măsurătorile și pașii `104a`…, fiecare un commit care poate fi întors.

Cuprins: [context și hotărâri](#1-context-și-hotărâri) · [analiza](#2-analiza-măsurat-2026-12-01) ·
[cadrul](#3-cadrul-de-lucru) · [reguli și verificări](#4-reguli-și-verificări) ·
[măsurători](#5-măsurători) · [pașii](#6-pașii) · [riscuri](#7-riscuri) ·
[de hotărât](#8-de-hotărât-de-utilizator).

---

## 1. Context și hotărâri

### Ce înseamnă „un modul cu DDD-ul lui”

Patru straturi în fiecare modul, cu aceleași reguli ca la nivelul aplicației
(`docs/plan/02-arhitectura-ddd.md`):

- **domeniu:** modelele și regulile modulului. Fără disc, fără rețea, fără desen, fără gazdă.
  Testabil singur.
- **aplicație:** ce face modulul la o cerere sau la un eveniment. Folosește domeniul și porturile
  lui (trăsături), nu implementări.
- **infrastructură:** porturile implementate (git, SFTP, un driver SQL, un pty), pe fire de lucru.
- **interfață:** vederile, din componentele host-ului. Citesc modelul, trimit acțiuni, nu țin
  logică.

**Zona comună a host-ului** e singurul lucru pe care un modul îl ia din afara lui:
- **desenul:** `ui-components`, cu `ui-kit`, `render-api`, `text-layout`, `icons`;
- **coordonarea:** `extensions`, `workbench-model` (gazda), `contracts` (cererile), `command-model`,
  `settings-model`, `i18n`, `kernel`, și (nou, din planul acesta) `reactive`;
- **domeniile comune explicite:** ce folosesc mai multe module ale unor familii diferite, cum ar fi
  `languages`, `code-intelligence`, `document`, `workspace`, `syntax-ts`. Ele rămân în
  `crates/domain` / `crates/infra`, pe o listă scrisă, cu motivul fiecăruia.

Orice altceva îl are modulul în el.

### Variantele cântărite

- **A — straturi ca foldere în crate-ul modulului** (`src/domain/`, `src/application/`…), granița
  verificată de `check-deps` pe `use`-uri. Un singur crate pe modul; granița e a noastră, nu a
  compilatorului.
- **B — modulul ca familie de crate-uri:** `crates/modules/<grup>/<modul>/` cu `domain/`, `infra/`
  și crate-ul modulului (aplicația și vederile). Granița o ține compilatorul; un modul scos e un
  folder scos. Mai multe unități de compilare.
- **C — combinate după mărime** (B la cele mari, A la cele mici).

### Hotărât (2026-12-01)

- **Varianta B, peste tot:** fiecare modul e o familie de crate-uri (domeniu, infrastructură,
  modulul cu aplicația și vederile), mai matur și mai ușor de crescut. Nu C.
- **Legătura dintre logică și vederi, reactivă:** modelul spune ce s-a schimbat, iar vederile se
  sincronizează singure. Fără să piardă nimic din ce face azi desenul:
  - un cadru se desenează doar când s-a schimbat ceva (o generație, o versiune comparată);
  - lucrul greu pe fire de lucru, rezultatul venit printr-un poll;
  - niciun lucru făcut pe fiecare cadru dacă poate fi ținut minte.

  Un model cu o generație și un „s-a schimbat” luat la poll (cum fac deja `charts-model`, grila cu
  `GridSource`, modelul de vedere al Task Manager-ului), nu o rețea de abonări pe fiecare câmp,
  care ar costa pe fiecare schimbare.
- **Un cadru de lucru, nu rețete copiate** (cerut tot 2026-12-01): stările, reactivitatea și
  lucrul pe fire au un singur loc, cu sonde și bugete, ca fiecare modul nou să iasă bun la
  memorie, CPU și GPU fără să reinventeze nimic.
- **Totul pe branch-ul `modularity`,** fiecare commit numind pasul lui (`104c: …`), ca un pas să
  poată fi întors cu `git revert`.
- **Când:** după ce se termină ce e deschis acum (lista de la final din `TODO.md`).

---

## 2. Analiza (măsurat 2026-12-01)

**Cum am măsurat.** `grep -E` peste cele 2 132 de fișiere `.rs` din `crates/` și `xtask/`, fără
folderele `tests/`; dependențele din fiecare `Cargo.toml` (`[dependencies]`, fără cele de test).
Cifrele sunt numărări de apariții, nu de execuții: spun câte locuri scriu un lucru, nu cât costă
el la rulare. Ce costă la rulare se măsoară la pasul 104a (secțiunea 5).

### 2.1 Modulele și crate-urile

**Crate-urile.** 176 în `crates/`: 83 de module, 37 de domeniu, 40 de infrastructură, 11 de
interfață, 2 programe, 2 servicii, kernel-ul. `modules.toml` are 82 de intrări.

**Modulele.** Au 232 255 de linii în 951 de fișiere (`src/`). Cele mai mari:

| Modul | Linii | Fișiere | Crate-uri de domeniu / infra folosite |
|---|---|---|---|
| `database-console` | 28 787 | 99 | 11 |
| `database-explorer` | 22 327 | 79 | 13 |
| `vcs-git` | 16 452 | 71 | — |
| `remote-projects` | 14 314 | 57 | 15 |
| `viewer-markdown` | 13 177 | 50 | — |
| `http-client` | 12 456 | 53 | 12 |
| `lang-php` | 10 457 | 32 | 11 |
| `task-manager` | 9 665 | 34 | — |
| `diagram-editor` | 7 285 | 27 | — |
| `language-servers` | 5 703 | 20 | 13 |

(„—”: nemăsurat din nou; coloana numără doar ce e în `crates/domain` și `crates/infra`.)

**Cum arată un modul azi.** Un singur crate, în care stau amestecate vederile (starea, desenul,
input-ul), logica proprie a modulului (cozile de transfer ale proiectelor remote, istoria
consolei, sesiunile terminalului) și uneori citiri de pe disc sau procese. Granița dintre ele e
doar pe fișiere, nu verificată. 40 de module din 83 n-au deloc `ui-components` în dependențe
(n-au vederi: limbaje, framework-uri, contribuții).

**Unde a ajuns deja logica lor.** O parte stă în crate-uri separate, în `crates/domain` și
`crates/infra`:

- **19 sunt folosite de un singur modul și de nimic altceva** (verificat din nou, aceeași listă):

  | Crate | Unde e azi | Modulul care îl folosește |
  |---|---|---|
  | `git` | `infra/vcs/git` | `vcs-git` |
  | `pty` | `infra/system/pty` | `terminal-panel` |
  | `remote-ftp`, `remote-sftp` | `infra/remote/` | `remote-projects` |
  | `http-transport`, `http-scripts` | `infra/http/` | `http-client` |
  | `db-mysql`, `db-postgres`, `db-sqlite`, `db-csv`, `db-protocol` | `infra/database/` | driverele lor (`database-mysql`…, `database-external`) |
  | `acp-client` | `infra/ai/` | `agent-chat` |
  | `mcp-transport` | `infra/ai/` | `mcp-server` |
  | `power-system` | `infra/system/` | `keep-awake` |
  | `profiling-collect` | `infra/system/` | `profiler` |
  | `data-tables` | `domain/viewers/` | `viewer-charts` |
  | `diagram-text`, `tex` | `domain/diagrams/`, `domain/viewers/` | `viewer-markdown` |
  | `web-fetch` | `infra/media/` | `viewer-markdown` |

- **Încă 4 sunt ale unui singur modul printr-un lanț** (le folosește doar infrastructura acelui
  modul): `acp` (prin `acp-client` → `agent-chat`), `power` (prin `power-system` → `keep-awake`),
  `profiling` (prin `profiling-collect` → `profiler`), `app-updates` (prin `self-update` →
  `updates`; `self-update` e folosit și de aplicație, deci rămâne comun deocamdată).
- **5 sunt împărțite de 2–3 module ale aceleiași familii:** `http-requests` și
  `http-environments` (clientul HTTP și limbajul `.http`), `agent-files` (agenții),
  `diagram-model` (editorul de diagrame și fișierele lor), `stylesheet` (CSS, HTML, PHP).

**Ce iau modulele de la host azi** (câte module depind de fiecare):

| Crate | Ce oferă | Module |
|---|---|---|
| `extensions` | contractul de modul | 83 |
| `kernel` | tipurile de bază, lucrul pe fire, cache-urile | 67 |
| `i18n` | textele | 51 |
| `workbench-model` | gazda, contractele ferestrei | 50 |
| `ui-components` | componentele de desen | 43 |
| `languages` | limbajele | 42 |
| `command-model` | comenzile | 41 |
| `render-api`, `ui-kit`, `text-layout`, `icons` | desenul de jos | 29–38 |
| `code-intelligence`, `settings-model`, `syntax-ts`, `workspace`, `document`, `contracts` | serviciile comune ale codului și ale proiectului | 10–35 |

**Contractul gazdei.** `WorkbenchHost` are 53 de metode; `Viewer` are 44 de `fn` în fișierul lui
(39 de metode după planul 102g). `contracts` are cererile dintre module.

### 2.2 Firele și lucrul de azi

**Ce avem bun, de păstrat** (`crates/kernel/src/`):

| Unealtă | Ce face | Folosită (locuri) |
|---|---|---|
| `work::Pool` | grup mărginit de fire cu nume; firele pornesc la lucru, se sting după `IDLE` = 30 s; două cozi (`Priority::Interactive` înaintea `Background`); `Cancel` verificat înainte de pornire; un job care panichează nu ia firul cu el | 30 de `Pool::new` în afara kernel-ului (26 în module) |
| `work::run(nume, job)` | un grup pe nume, făcut la primul job, ținut într-un `static POOLS` | 144 de apeluri în 107 fișiere (108 în module), **65 de nume diferite** |
| `work::Later` | un job după o întârziere, anulat când e scăpat | 6 locuri |
| `queue::Coalescing` / `SharedQueue` | coadă care unește cererile (o cheie o singură dată, „tot” le înghite, `quiet`, `max_wait`, `hold`) | 4, respectiv 6 fișiere |
| `queue::Latest` | ultimul job pe cheie, unul rulat o dată | — |
| `cache::{Memo, SharedMemo, GenerationalCache, OnDemand, Packed, Interner}` | cache-urile, cu `Purge` | `Memo` 50 de locuri / 24 de fișiere; `GenerationalCache` 41 / 16; `SharedMemo` 19 / 7; `OnDemand` 21 / 14; 15 `impl Purge` |
| `probe` | sonde (`count`, `level`, `time`, `trigger`/`asked`), un singur load atomic când nu se înregistrează | **19 apeluri în tot codul** (11 în aplicație, 5 în interfață, 3 în module) |
| `host.spawn(Job)` | un job pe grupul `module-job` al proiectului (`ProjectJobs.modules`, `default_limit()`), cu `Cancel`-ul proiectului; terminarea rulează pe firul interfeței (`poll_jobs`) | 33 de apeluri în 27 de fișiere |
| `ui_components::deferred::Deferred` | acțiunea unei vederi pregătită pe un fir, luată la poll; ultimul click câștigă | 4 module |
| `PerProject<T>` | starea unui modul pe proiect deschis (`Weak<T>` după `ProjectId`) | 6 `static` în 5 module |

**Regula există deja pentru module și pentru domeniu:** `crates/modules/clippy.toml` și
`crates/domain/clippy.toml` refuză `std::thread::spawn`, `Builder::spawn`, `spawn_scoped` și
`thread::scope` (un fir propriu spune de ce, cu `#[allow(clippy::disallowed_methods)]`).
`crates/infra`, `crates/interface`, `crates/programs` și `crates/services` n-au regula.

**Fire făcute direct, în afara grupurilor** (`thread::Builder` / `thread::spawn`): 79 de locuri în
53 de fișiere (2 în kernel: `Pool::start` și `Later::run`).

| Unde | Locuri | Care |
|---|---|---|
| `crates/infra` | 40 | cititoare / scriitoare de conexiuni: `lsp-<nume>` + `-in` / `-out` / `-err` (4 fire pe server de limbaj), `driver-output` / `-errors` / `-exit` / `-input` (driverele externe), `acp-read` / `-write` / `-errors`, `mcp-server` + un `mcp-conn` **pe conexiune**, `web-engine-*` (6), `web-host-*` (4), `pty-wake` / `-resize` / `-end` / `-drain`, `terminal-park`, `<owner>-input` + ieșirea fiecărui proces pornit (`process`), `indexer`, `index-read` (scoped), `syntax`, `tree-watch`, `settings-write`, `log-writer`, `process-registry`, profilul; **un singur `std::thread::spawn` fără nume:** `infra/web/web-engine/src/launch.rs:151` |
| `crates/programs/app` | 18 | `font-loader`, încărcătorul de module, `module-preload` (+ unul pe modul), `module-release`, `peers`, `instance`, `watchdog`, `exit-deadline`, `resources`, `project-leaving`, `app-ending`, `trash-project`, sesiunea, reîncărcarea setărilor, `level-detect` |
| `crates/services` | 3 | `left-behind` (+ `-stop`, `-watch`) |
| `crates/interface` | 1 | pregătirea renderer-ului |
| `crates/modules` | 15 (toate cu `allow` și motiv) | `remote-projects` 7 (`remote-uploads`, `remote-downloads`, lucrătorii lor scoped, `remote-retry`, `remote-sync`, `remote-transfer` scoped, `remote-browse`), `terminal-panel` 2 (`terminal-measure`, `terminal-start`), `lang-php` 1 (detectarea PHP), `indexing` 1 (`index-queue`), `language-servers` 1 (`lsp-download`), `sleep-timer` 1 (`sleep-watch`), `agent-sessions` 1 (`agent-follow`), `task-manager` 1 |

**Fire care trăiesc cât proiectul sau cât fereastra** (din lista de sus): `indexer`, `index-queue`,
`syntax`, `tree-watch`, `remote-sync` + cele două cozi, `task-manager` (cât e o vedere deschisă),
`resources` (doarme cât fereastra e ascunsă), `log-writer`, `settings-write`, `process-registry`,
`watchdog`, `peers`, `instance`, plus firele fiecărui proces pornit (server de limbaj: 4;
terminal: `pty-*`; agent: 3). Câte sunt în viață cu un proiect deschis și nimic făcut **nu e
măsurat încă** (104a).

**Cum se întoarce un rezultat.** Peste tot la fel: un canal, un waker, un `try_recv` la poll.
- 112 `mpsc::channel` / `sync_channel` în 78 de fișiere (70 în module);
- 82 de `try_recv` în 65 de fișiere (63 în module);
- tipul waker-ului, `Arc<dyn Fn() + Send + Sync>`, scris de **234 de ori** în 163 de fișiere, cu
  **38 de aliasuri locale** `type Wake` / `type Waker` (26 în module);
- 134 de `fn poll(` în 130 de fișiere (110 în module); 70 de `fn set_data`; 71 de `impl Viewer`,
  6 `impl ToolPanel`, 19 `impl ProjectService`;
- rețeta e ambalată de trei ori, separat: `Deferred` (`ui-components`), `Pending<T>`
  (`http-client/src/pending.rs`, 16 folosiri în 8 fișiere, doar acolo) și `Runtime`
  (`database-console/src/runtime.rs` și, aproape la fel, `database-explorer/src/runtime.rs`: cum
  rulează joburile și ce oră e, cu joburi rulate de mână în teste). Restul modulelor o scriu de
  mână.
- waker-ul unei vederi vine abia la desen (`ViewerPaint::waker`): un rezultat gata înainte de
  primul desen e luat la următorul poll; un serviciu de proiect îl are de la început
  (`ProjectContext::wake`).

**Anulare și rezultate vechi.** `work::Cancel` e folosit în 13 locuri (8 fișiere); `work::run`
nu ia niciunul. Rezultatele depășite sunt lăsate să cadă cu rețete locale: o generație atomică
comparată în job (`project/tree/src/path_search.rs`), citiri numerotate (diagramele), „ultimul
câștigă” prin înlocuirea canalului (`Deferred`, `Pending`). Cuvântul `generation` apare de 938 de
ori în 232 de fișiere: mecanismul e peste tot, dar fiecare îl scrie pe al lui.

**Risipa găsită:**

1. **Niciun plafon pe proces.** `work::run` face un grup pe nume, fiecare cu `default_limit()`
   fire (nucleele minus unu, între 2 și 8). 65 de nume × până la 8 = **până la 520 de fire** ca
   plafon teoretic, plus cele 30 de grupuri făcute cu `Pool::new` (unele pe proiect, unele pe
   vedere, unele `static`). În practică se sting după 30 s; vârful real nu e măsurat. Nimic nu
   adună grupurile la un loc: nu există o listă a lor, deci nici o sondă.
2. **Totul e „interactiv”.** `work::run` pune mereu `Priority::Interactive` și niciun `Cancel`;
   `Priority::Background` apare în 13 locuri din tot codul. Mărimea unui folder
   (`folder-sizes`), memoria indexului (`index-memory`), folosirea istoriei (`history-usage`) stau
   la aceeași prioritate cu rezultatul unei comenzi.
3. **Fire care dorm.** 83 de `thread::sleep` în 59 de fișiere (27 în module). Trei feluri:
   - un fir de grup ținut ca să aștepte liniștea: `vcs/git/src/status.rs:192`
     (`sleep(QUIET)` pe firul `git-status`), `remote-projects/src/outgoing.rs:131`;
   - bucle de ceas pe fir propriu: `sleep-watch`, `agent-follow`, `terminal-measure`,
     `terminal-start`, `keep-awake` (`watcher.rs:62`), `db-idle`, `db-console-idle`,
     `remote-idle`, `remote-retry`;
   - așteptări cu pas mic (5–50 ms) până se întâmplă ceva: `language-servers`
     (`downloads.rs:489,528`, `install.rs:365,394,398`, `projects/standby.rs:109`),
     `remote-projects/src/session/permissions.rs:143` (100 ms), `viewers/markdown/src/web.rs:145`.
   - `work::Later` pornește **un fir pentru fiecare așteptare** (6 locuri).
4. **Aceeași rețetă scrisă de ~70 de ori** (canal + waker + `try_recv`), cu micile ei greșeli
   posibile de fiecare dată: waker uitat, `Disconnected` neluat în seamă, rezultat vechi aplicat.
5. **Sonde aproape deloc în module** (3 apeluri): un profil arată cadrele și poll-urile, dar nu
   cozile, nu cât lucrează fiecare grup, nu câte rezultate au fost aruncate.
6. **Fire pe element:** un `mcp-conn` pe conexiune, un fir de preîncărcare pe modul, 2 fire pe
   proces pornit, 4 pe server de limbaj. Sunt mărginite de ce le naște (câte servere, câte
   module), nu de un buget.

### 2.3 Starea și cum află vederile că s-a schimbat ceva

**Mecanismele de azi:**

- **Poll la trezire.** `App::on_wake` (`programs/app/src/app/events.rs:484`) rulează, la fiecare
  trezire, ~20 de familii de poll (`poll_syntax`, `poll_index`, `poll_fs`, `poll_viewers`,
  `poll_jobs`, `poll_saves`, `poll_servers`…). `Workbench::poll_viewers`
  (`workbench/viewers.rs:271`) cheamă `poll` pe **fiecare serviciu de proiect** (19) și pe
  **vederea fiecărui tab deschis**, văzut sau nu (un tab ascuns redesenează doar dacă i s-a
  schimbat semnul din bara de taburi). Costul unei treziri crește deci cu numărul de vederi
  deschise; e mic doar dacă poll-ul fiecăreia e ieftin când n-are nimic.
- **Evenimentele proiectului** (`ProjectData.events`, `kernel::EventBus`): livrate sincron, pe
  firul care publică. 36 de tipuri (`workspace` 18, `document` 5, `database` 5, `remote` 2,
  `version-control` 2, `refactor`, `contracts` 2, `settings-model` 1); 81 de `publish` în 39 de
  fișiere, 134 de `subscribe` în 35. Cine ascultă pune de obicei ce a auzit într-un
  `Arc<Mutex<…>>` și îl ia la poll (`IndexUpdates` în `workbench/project/data.rs`).
- **Generații numărate de mână.** `ProjectData` ține `Generations { files, entries }` (atomice);
  `vcs-git` ține `Read.generation` sub un `Mutex`; fiecare vedere compară ce a văzut cu ce e.
- **`set_data`** (70 de implementări): aplicația dă vederii date de un tip pe care îl știe ea.
- **Stare împărțită cu firele:** 102 `Arc<Mutex<…>>` în 69 de fișiere (66 în module) și 20 de
  `Arc<RwLock<…>>`. Firul de lucru ia lacătul și scrie direct în starea pe care o citește desenul
  (`vcs-git`: `Changes { state: Mutex<Read> }`, scris de pe firul `git-status`).
- **Stare a procesului:** 552 de declarații `static` în 305 fișiere (332 în module; multe sunt
  tabele constante), 388 de comentarii `// process-wide:` în 195 de fișiere (207 în module);
  `xtask/data/statics.txt` e goală (planul 102e).

**Unde stă logica: în vederi.** Structurile de stare ale vederilor sunt mari: 24 au cel puțin 30
de câmpuri, 47 cel puțin 20.

| Vedere | Câmpuri | Fișier |
|---|---|---|
| `LogView` | 66 | `vcs/git/src/log_view.rs` |
| `TaskManager` | 62 | `system/task-manager/src/view/mod.rs` |
| `SessionsPanel` | 57 | `ai/agent-sessions/src/panel/mod.rs` |
| `ConnectView` | 57 | `project/remote-projects/src/connect_view.rs` |
| `Studio` | 55 | `appearance/theme-studio/src/studio.rs` |
| `ProfileView` | 55 | `database/console/src/profile/view.rs` |
| `CommitView` | 54 | `vcs/git/src/commit_view.rs` |
| `ProjectSearch` | 52 | `project/indexing/src/search_panel.rs` |
| `DataView` | 52 | `database/explorer/src/view/mod.rs` |
| `Compare` | 52 | `editing/compare/src/model.rs` |
| `TerminalView` | 47 | `terminal/panel/src/view/mod.rs` |

Într-o asemenea structură stau la un loc ce a ales utilizatorul (filtre, selecție), ce a venit de
la fire (rânduri, erori), ce e doar de desen (derulare, hover, animații) și canalele spre fire.
Ce e regulă a domeniului nu se poate testa fără vedere.

**Cum țin starea modulele mari:**

| Modul | Lucru pe fire | Stare | Observații |
|---|---|---|---|
| `database-console` | 3 `Pool::new` (`db-console`, `db-schema-index`, `db-console-idle`), prin `Runtime` | 7 `Arc<Mutex>`, 18 `static`, 10 `poll`, 8 abonări, 10 publicări | `Runtime` e portul bun: joburi și ceas date din afară, testele le rulează de mână |
| `database-explorer` | 2 `Pool::new` (`db`, `db-idle`), `Runtime` aproape identic | 16 `Arc<Mutex>`, 11 `static`, 7 `poll`, 11 abonări, 12 publicări | cel mai mult lacăt împărțit |
| `vcs-git` | 19 `work::run` (`git-commit` ×9, `git-log` ×3…), 3 `Pool::new` (`git-status` 1, `git-read`, `git-blame` 2) | 15 canale, 13 `try_recv`, 2 `PerProject`, 9 `poll` | `Changes`: stare sub `Mutex`, scrisă de fir, cu generație; `sleep(QUIET)` pe firul grupului |
| `remote-projects` | 14 `work::run` (13 nume `remote-*`), 3 `Pool::new`, **9 fire proprii** | 15 canale, 10 `try_recv`, 15 abonări, 6 `sleep` | cozile de transfer sunt logică de domeniu ținută în modul |
| `viewer-markdown` | 4 `Pool::new` (aranjare, web, desen, decodare, câte 2 fire), `static` | 8 canale, 6 `try_recv`, 15 `static` | 7 `set_waker` duse din vedere în părți |
| `http-client` | 3 `work::run`, `Pending<T>` | 8 `Arc<Mutex>`, 9 `poll` | `Pending<T>` e rețeta curată, de ridicat în kernel |
| `task-manager` | 1 fir propriu (`collector/hub.rs`, cât e o vedere deschisă) | 6 `Arc<Mutex>` | `model/view_model.rs`: lista reconstruită doar când se schimbă generația stării sau a aspectului — **exemplul de urmat** |
| `terminal-panel` | 2 fire proprii, 1 `work::run`; restul în `pty` (5 fire) | 18 `static` | starea sesiunii e în `terminal-session` (domeniu), bine |

**Exemple bune deja prezente, pe care se sprijină cadrul:**

- `charts-model`: datele unui grafic pregătite o dată pe versiunea rândurilor (pe un fir când
  sunt multe), niciodată la desen.
- `data_grid::GridSource`: nimic nu blochează; ce lipsește e `RowState::Pending`, cerut cu
  `request`, iar `poll` spune că a venit ceva.
- `task-manager/src/model/view_model.rs`: valoare derivată ținută minte după generațiile din
  care a fost făcută.
- `kernel::cache::Memo`: o valoare pe o cheie care descrie tot ce o schimbă.
- `database-console::Runtime`: firele și ceasul ca port, testele fără timp.

### 2.4 Cadrele: cine cere unul și cât costă

- **Un cadru e cerut doar de:** un poll care a găsit ceva (`on_wake` → `request_redraw` dacă
  `changed`), un input, fereastra, o animație, un termen. Sondele numesc cauza
  (`probe::Cause`: `Poll`, `Animation`, `Deadline`, `Input`, `Wake`, `Window`) și pe cine
  (`probe::asked(nume, cauză, …)` în `poll_viewers`).
- **Cine cere cadre e mers într-un singur loc:** `Workbench::each_frame_asker`
  (`workbench/frame_askers.rs`): doar ce e pe ecran (despărțitoarele, vederile ferestrei de jos,
  panourile laterale, taburile arătate și barele lor, tooltip-urile, ferestrele de peste editor),
  fiecare ca `Asker { name, moving, due }`. 43 de `fn is_animating`, 60 de `fn frame_deadline`,
  45 de `fn is_loading`.
- **Ritmul:** o animație cere cadrul următor imediat cât arată ceva nou; dacă ultimul cadru n-a
  arătat nimic (`last_skipped`), următorul vine după `ANIMATION_FLOOR` = 8,333 ms (cel mult ~120
  pe secundă). Un încărcător: un cadru la 33 ms (~30 pe secundă), doar cât se lucrează.
- **`UnseenMotion`** (`app/unseen_motion.rs`): o parte care zice că se mișcă 2 s fără să se vadă
  nimic nou e numită în log, o dată.
- **Un cadru lent** e scris în log cu fazele lui (`frame.rs:327`).
- **Ce lipsește:** timpul de la o tastă până la cadrul care o arată nu e măsurat (sondele măsoară
  cadrul și poll-ul, nu drumul întreg); costul poll-urilor la o trezire fără nimic nou nu e
  cunoscut pe modul decât într-un profil.

### 2.5 Ce spune analiza, pe scurt

1. Uneltele de bază sunt bune și deja ale noastre: grupuri mărginite cu nume, cozi care unesc,
   cache-uri pe generații, sonde, cadre doar la schimbare. Cadrul nu le înlocuiește: **le leagă și
   le face singurul drum.**
2. Lipsesc: un plafon și o listă a grupurilor, un ceas comun în loc de fire care dorm, o singură
   rețetă pentru „pornește, așteaptă, ia rezultatul”, și un loc pentru starea unui modul care să
   nu fie vederea și nici un `Arc<Mutex>` scris de pe fire.
3. Vederile țin logică: de aici pornește și mutarea pe straturi (varianta B) — modelul scos din
   vedere e chiar domeniul și aplicația modulului.

---

## 3. Cadrul de lucru

Trei piese, fiecare mică:

| Piesă | Unde | Ce e |
|---|---|---|
| **Stări și reactivitate** | crate nou `reactive`, `crates/domain/core/reactive` (strat `domain`, depinde doar de `kernel`, pur: fără fire, fără ceas, fără disc) | valori urmărite, valori derivate ținute minte, efecte la poll, cutia de sosire a rezultatelor |
| **Lucrul și firele** | `kernel::work` (extins), `kernel::queue` (neschimbat) | un singur loc unde se programează lucrul: grupuri listate, priorități, anulare, chei, ceas comun, buget, sonde |
| **Vederile** | `ui-components` (o capabilitate mică) | vederea citește modelul și trimite acțiuni; desenul citește doar valori derivate |

Numele `reactive` e un termen tehnic descriptiv (regula numelor); de confirmat (secțiunea 8).

### 3.1 Stări și reactivitate (`reactive`)

**Principiul.** Starea unui modul e o structură simplă, a lui, cu câmpuri urmărite. O scriere
notează **un număr** (generația). Nimeni nu e chemat la scriere. Cine citește compară numărul pe
care l-a văzut cu cel de acum — la poll sau la desen. Nu există graf de abonări, nu există
ascultători pe câmp, nu există alocări pe drumul scurt.

**Tipurile** (schiță; semnăturile se așază la 104g, cu teste):

```rust
/// A store's clock: bumped once per batch of writes.
pub struct Generation(u64);

/// A value with the generation it was last written at.
pub struct Tracked<T> { value: T, written: Generation }

impl<T> Tracked<T> {
    pub fn get(&self) -> &T;
    /// When it was last written: what a derived value or a view keeps to compare.
    pub fn stamp(&self) -> Generation;
    /// Writes it (inside a batch).
    pub fn set(&mut self, write: &mut Write<'_>, value: T);
    /// Writes it only if it differs: an equal value moves no generation.
    pub fn set_if_changed(&mut self, write: &mut Write<'_>, value: T) where T: PartialEq;
    /// Changes it in place (a list pushed to).
    pub fn update(&mut self, write: &mut Write<'_>, change: impl FnOnce(&mut T));
}

/// A batch of writes: every write in it bears the same, next generation.
pub struct Write<'a> { /* the store's next generation, whether anything was written */ }

/// What a view or an effect saw last.
pub struct Seen(Generation);

/// A value made from others, kept until one of the stamps it was made from moves.
pub struct Derived<S, V> { memo: kernel::Memo<S, V> }   // S: a small Copy tuple of stamps

impl<S: PartialEq + Copy, V> Derived<S, V> {
    /// The value for `stamps`: made again only if they differ from last time's.
    pub fn get(&mut self, stamps: S, make: impl FnOnce() -> V) -> &V;
}

/// A module's model: its state and what it does with what arrives.
pub trait Model: Send + 'static {
    /// What arrives: a view's action, a worker's result, an event heard. Owned data.
    type Message: Send + 'static;
    /// Applies one message (writes only; never I/O, never a call out).
    fn apply(&mut self, message: Self::Message, write: &mut Write<'_>);
    /// After the messages of a poll were applied and something changed: what follows from
    /// the new state (work to start, an event to publish). Compared by stamps, never told
    /// which field changed.
    fn effects(&mut self, run: &mut Effects<'_, Self::Message>) {}
    /// Lets go of what can be made again ("Clear and Rebuild Caches").
    fn purge(&mut self) {}
}

/// A model with its generation and its inbox.
pub struct Store<M: Model> { /* model, generation, inbox, cancel */ }

/// How workers and listeners reach a store: cloned freely, sent to any thread.
pub struct Inbox<Msg> { /* a channel's sender, a "woken" flag, the wake */ }
```

**Cum curge o schimbare:**

1. **O scriere** vine doar ca mesaj: o acțiune a vederii (`store.send(msg)` de pe firul
   interfeței), rezultatul unui fir (`inbox.send(msg)`), un eveniment al proiectului ascultat
   (handler-ul doar pune un mesaj în cutie: scurt, cum cere `EventBus`).
2. **La poll** (`ProjectService::poll` pentru modelul unui proiect, `Viewer::poll` pentru modelul
   unei singure vederi) se cheamă `store.drain()`:
   - verificare ieftină întâi: un steag atomic „a sosit ceva”; fără el, poll-ul se întoarce
     imediat (un load atomic), fără lacăt și fără `try_recv`;
   - toate mesajele sosite se aplică într-**un singur lot**: o singură generație nouă, oricâte
     mesaje;
   - dacă generația s-a mișcat, se rulează `effects`, o dată; ce scriu efectele (rar) se vede la
     trecerea următoare, cel mult `EFFECT_PASSES` (propus: 3) pe poll, apoi restul rămâne pentru
     poll-ul următor și se scrie un `warn` cu numele modelului. **Fără cascade, fără reintrare:**
     un efect nu rulează niciodată în timpul unei scrieri.
   - `drain` întoarce `true` dacă generația s-a mișcat: poll-ul întoarce asta, aplicația cere un
     cadru (ca azi).
3. **O vedere** ține un `Seen` (sau câteva, pe câmpurile care o privesc). La poll:
   `model.rows.stamp() != self.seen` — o comparație de întregi. O vedere ascunsă care nu citește
   un câmp schimbat nu cere cadru.
4. **Desenul** citește doar `Tracked::get` și `Derived::get`: ce e scump (o listă filtrată și
   sortată, texte formate, lățimi de coloane) e o valoare derivată, refăcută doar când s-a mișcat
   una dintre generațiile din care e făcută. Leneș: se face la prima citire după schimbare, nu la
   scriere; nimic pe cadru dacă nu s-a schimbat nimic.
5. **O valoare derivată scumpă** (peste ~1 ms: o diferență, o aranjare de text mare) nu se face
   la desen: efectul pornește un job cu cheia ei (generațiile), rezultatul vine ca mesaj și e
   aruncat dacă cheia nu mai e cea curentă.

**De ce dependențele unei valori derivate se scriu de mână** (tuplul de `stamp()`), nu se urmăresc
singure: urmărirea automată cere o listă ținută pe fir la fiecare citire și alocări la fiecare
recalculare. Tuplul e explicit, verificat de compilator ca tip, zero cost, și e exact ce face
deja modelul de vedere al Task Manager-ului.

**Costuri pe drumul scurt** (de măsurat într-un test de la 104g, cifrele în commit):

| Operație | Ce face | Țintă |
|---|---|---|
| `Tracked::set` | o atribuire + un întreg | fără alocare |
| `stamp() != seen` | o comparație de `u64` | fără alocare |
| `drain` fără mesaje | un load atomic | < 5 ns, fără lacăt |
| `Derived::get` neschimbat | o comparație de tuplu | fără alocare |
| `Inbox::send` | un `send` pe canal + un steag; waker-ul chemat **doar** la trecerea steagului din „nimic” în „a sosit” | cel mult o trezire pe lot, oricâte rezultate |

**Modelul de fire.**
- Un `Store` e al firului interfeței: doar el aplică mesaje și citește starea. Firele de lucru nu
  primesc niciodată starea: primesc date deținute la pornire (o copie a ce le trebuie) și un
  `Inbox` prin care trimit rezultatul. **Niciun lacăt ținut peste I/O**, pentru că firele n-au
  lacătul.
- Un model împărțit de un serviciu de proiect și de vederile lui stă într-un
  `Shared<M>` (`Arc` + un lacăt necontestat, pentru că `Viewer: Send` și `ProjectService: Sync`
  o cer): îl iau doar poll-ul și desenul, pe același fir. În build-urile de test și de depanare,
  `Shared` ține minte firul primului `drain` și verifică (`debug_assert`) că toate scrierile vin
  de pe el: un model scris de pe alt fir e găsit de teste, nu de utilizator.
- Trezirea: `Inbox` are waker-ul de la început pentru modelele de proiect
  (`ProjectContext::wake`); o vedere i-l dă la primul desen (`ViewerPaint::waker`), iar ce a
  sosit înainte e luat la primul poll (comportamentul lui `Pending` de azi).

**Viața și memoria.**
- **Pe proiect:** modelul unui proiect e ținut de abonările întoarse din `ProjectService::attach`
  și găsit prin `PerProject<Shared<M>>` — exact ca azi. Când proiectul se închide: `Store` e
  scăpat, `Cancel`-ul lui anulează tot lucrul pornit de el, cutia se închide (un fir care trimite
  după aceea primește „închis” și se oprește). Nimic nu trece între proiecte.
- **Pe vedere:** modelul unei singure vederi moare cu ea.
- **Cache-urile se pot curăța:** `Derived` implementează `kernel::cache::Purge`; `Model::purge`
  lasă ce se poate reface; „Clear and Rebuild Caches” ajunge la ele pe drumul de azi.
- **Bugete:** un model spune cât ține (`probe::level(nume, "bytes", …)` unde are sens: corpurile
  răspunsurilor HTTP, rândurile unei grile), cum cere deja regula bugetelor pe proiect.
- **Niciun `static` nou:** un `PerProject` rămâne singurul `static` al unui modul pentru starea
  pe proiect, marcat `// process-wide:` ca azi.

**Cum se așază pe cele patru mecanisme dintre module** (`docs/plan/69-comunicare-module.md`):

| Mecanism | Rămâne | Legătura cu un store |
|---|---|---|
| contribuție | neschimbat | modulul contribuie serviciul / vederile care țin store-ul |
| eveniment | neschimbat: busul proiectului, tipuri din `workspace` / `contracts` | un handler pune un mesaj în `Inbox`; un efect publică un eveniment (`run.publish(event)`) |
| cerere | neschimbat: `contracts`, `Answers::of`, `host.ask` | răspunsul se citește din model (din memorie); `None` tratat ca azi |
| gazdă | neschimbat | efectele care au nevoie de gazdă se fac în `ProjectService::poll(host)`, după `drain` |

**Un store e intern unui modul. Niciodată împărțit între module, niciodată într-un contract.**
Ce văd alte module e doar ce spune un contract (un DTO, un eveniment). Tipurile `reactive` nu
apar în `contracts` și nici în `workbench-model` (verificat: 4.3).

**Loc pentru module în afara procesului** (cerința din 2026-11-24 pentru contracte): un `Message`
e date deținute, `Send`, fără referințe la gazdă; unde se poate, și serializabil (`serde`, de
adăugat pe mesaj când va fi nevoie, nu acum). Un model care s-ar muta într-un alt proces ar primi
aceleași mesaje pe un canal între procese, iar vederea ar ține o copie citită la fel. Planul nu
face asta; doar nu o împiedică.

### 3.2 Lucrul și firele (`kernel::work`)

**Un singur loc unde se programează lucrul.** `kernel::work` rămâne acel loc; primește ce-i
lipsește. Nimic din ce există nu-și schimbă comportamentul fără un pas anume.

1. **Lista grupurilor.** Orice `Pool` făcut (`Pool::new`, `work::run`) se trece singur într-un
   registru al procesului (referințe slabe; un grup scăpat iese). `work::pools()` dă, din
   memorie: numele, limita, firele în viață, joburile care așteaptă pe fiecare prioritate,
   joburile făcute, timpul de CPU folosit (`kernel::cpu::thread_time` în jurul fiecărui job),
   cel mai lung job. Un singur `static`, marcat `// process-wide:` (grupurile sunt ale
   procesului), în locul lui `POOLS` de azi.
2. **Sonde pe fiecare grup,** cu numele lui static: `probe::level(nume, "waiting", n)`,
   `probe::count(nume, "jobs", 1)`, `probe::time(nume, "job")`, `probe::count(nume, "dropped", 1)`
   (anulat înainte de pornire). Puse la pornirea și la sfârșitul unui job, nu într-o buclă
   strânsă: când nu se înregistrează, un load atomic.
3. **Lucrul descris printr-un DTO** (regula argumentelor):

   ```rust
   /// A piece of work for a pool.
   pub struct Work {
       /// The pool's name (ours, static): its threads bear it.
       pub pool: &'static str,
       /// Who waits for it.
       pub priority: Priority,
       /// What cancels it (its store's, its project's).
       pub cancel: Option<Cancel>,
   }
   pub fn start(work: Work, job: impl FnOnce() + Send + 'static);
   ```
   `work::run(nume, job)` rămâne, ca prescurtare pentru „interactiv, fără anulare”. Limita unui
   nume se declară o dată (`work::limit(nume, n)` la înregistrarea modulului sau un tabel
   `const` al modulului), nu `default_limit()` pentru toate: cele mai multe nume de azi
   (`git-commit`, `remote-secret`, `lsp-settings`…) fac un job pe click și n-au nevoie de mai
   mult de 1–2 fire.
4. **Un buget pe proces.** `work::Budget`: câte fire de grup pot fi în viață deodată. Propus:
   `2 × nuclee`, între 8 și 32 — **de hotărât după măsurătoarea de la 104a**, nu înainte.
   Un grup care vrea un fir peste buget nu-l pornește; jobul așteaptă firele lui de acum. Ca
   nimic interactiv să nu rămână fără fir: fiecare grup are dreptul la **un** fir oricând
   (bugetul mărginește doar al doilea fir încolo). Întâi doar numărat și scris în log la
   depășire (104d), apoi aplicat (104o).
5. **Un ceas comun în loc de fire care dorm.** Un singur fir `timers` în kernel: ține termenele
   într-o grămadă, doarme până la primul, și la termen **dă jobul unui grup** (nu-l rulează el).
   Trăiește doar cât are termene. Peste el:
   - `work::Later` (API-ul de azi, neschimbat: 6 locuri trec fără nicio modificare);
   - `work::after(întârziere, Work, job)` și `work::every(perioadă, Work, job)`, cu un mâner care
     anulează la scăpare;
   - liniștea dinaintea unui job (`sleep(QUIET)` pe firul grupului) devine „pornește după
     `QUIET`”: firul grupului nu mai e ținut.
6. **Rețeta „pornește, așteaptă, ia” o singură dată.** `kernel::work::Pending<T>` — mutat din
   `http-client/src/pending.rs`, cu ce-i lipsește:
   - `start(Work, job)`, `take()`, `is_busy()`, `set_waker`;
   - ultimul câștigă: un `start` nou anulează (`Cancel`) jobul așteptat, dacă n-a pornit, și îi
     aruncă rezultatul dacă a pornit;
   - `Disconnected` (jobul a murit fără răspuns) încheie așteptarea;
   - `kernel::Wake` = `Arc<dyn Fn() + Send + Sync>`, un singur alias în locul celor 38.

   `ui_components::Deferred` devine un `Pending<Option<ViewerAction>>` (API neschimbat).
   Un `Store` pornește lucrul prin `Effects::start(Work, cheie, job)`: rezultatul vine ca mesaj
   în cutie; cu aceeași cheie încă în lucru, nu se pornește a doua oară (deduplicare); un
   rezultat cu o cheie depășită e aruncat și numărat.
7. **Cozile rămân cozile:** `Coalescing`, `SharedQueue`, `Latest` neschimbate; primesc doar sonde
   din `QueueStats` (primite, unite, loturi).
8. **Fire proprii, doar cu motiv scris.** Un fir care ține o conexiune sau citește o țeavă cât
   trăiește procesul de la capăt e legitim (un grup ar fi ținut la fel de mult). Rămâne, dar pe
   o listă (4.1), cu motivul lui, și numărat de buget ca „fir propriu”.
9. **Portul pentru teste.** `reactive` nu pornește fire (e domeniu): ia un `Runner` (o trăsătură
   mică: „rulează jobul acesta”), implementat în `kernel::work` pentru grupuri și, în teste, de
   un `Manual` care rulează joburile când zice testul și ține un ceas dat de test — generalizarea
   lui `database-console::Runtime`. Testele unui model nu depind de fire și de timp.

**Ce nu facem:** nu aducem un executor asincron general. `tokio` e folosit azi doar în
infrastructură (8 fișiere: driverele MySQL și PostgreSQL, `http-transport`, `remote-sftp`); rămâne
acolo, ascuns după porturi.

### 3.3 Vederile

- **O vedere = citește modelul + trimite acțiuni.** Ține doar ce e al desenului: derulare, hover,
  focus, animații, `Controls`, valorile derivate de afișare și `Seen`-urile ei. Filtrele,
  selecția cu înțeles de domeniu, rândurile, erorile, ce e în lucru stau în model.
- **Input:** un click devine un mesaj (`store.send(Message::…)`). Aplicat la poll-ul imediat
  următor (aplicația face poll după input înaintea cadrului — **de verificat la 104k** că drumul
  input → poll → cadru nu adaugă un cadru de întârziere; dacă adaugă, `send` de pe firul
  interfeței aplică pe loc, în lot propriu, iar efectele rămân la poll).
- **`poll`:** `drain` (dacă vederea e stăpâna modelului) sau comparația `Seen` (dacă modelul e al
  serviciului). Întoarce `true` doar când ce citește ea s-a schimbat.
- **`paint`:** doar `get` și `Derived::get`. Niciun `try_recv`, niciun lacăt așteptat, nicio
  sortare.
- **`is_animating` / `frame_deadline` / `is_loading`: înțeles neschimbat.** `is_loading` se
  citește din model (`model.work.is_busy()`), `frame_deadline` rămâne al vederii (o salvare
  amânată, clipitul unui caret). O mișcare nu e o așteptare: un model în lucru nu face vederea
  „animată”.
- **`each_frame_asker` nu se schimbă:** cadrul nu adaugă părți care cer cadre.
- **`set_data`:** rămâne drumul prin care o vedere își primește proiectul (`ProjectView`); din el
  își ia modelul din `PerProject`.
- **Capabilitatea:** unde ajută, o trăsătură mică în `ui-components` (ca celelalte din
  `capabilities.rs`) care spune „vederea are un model”: `ModelView { fn seen(&mut self) -> bool }`
  — doar dacă la pilot se dovedește că scoate cod repetat; altfel nu se adaugă.
- **Forma în fișiere** (regula din 2026-12-01, neschimbată): `view.rs` / `mod.rs` starea și
  `impl Viewer`, `paint.rs`, `input.rs`, `capabilities.rs`; modelul nu mai stă lângă ele, ci în
  crate-ul de domeniu al modulului.

### 3.4 Cum arată un modul pe varianta B

```
crates/modules/<grup>/<modul>/
├── Cargo.toml            # crate-ul modulului: aplicația + vederile (pachetul de azi, numele lui)
├── src/
│   ├── lib.rs            # doar leagă (≤ 400 de linii, ca azi)
│   ├── application/      # Model-ul (apply, effects), serviciul de proiect, handler-ele
│   └── <vederi>/         # view.rs, paint.rs, input.rs, capabilities.rs
├── locales/{ro,en}.toml
├── tests/unit/…
├── domain/               # crate: modelele și regulile; depinde de kernel, reactive, domeniile comune
│   ├── Cargo.toml
│   ├── clippy.toml       # regulile domeniului (aceleași ca în crates/domain/clippy.toml)
│   └── src/, tests/unit/
└── infra/                # crate: porturile domeniului implementate; fără ui-components
    ├── Cargo.toml
    └── src/, tests/unit/
```

- **Dependențele, ținute de compilator:** `domain` nu are `ui-components`, `workbench-model`,
  infrastructură; `infra` are `domain`-ul modulului și ce-i trebuie din afară, nu vederi;
  crate-ul modulului le are pe amândouă și zona comună.
- **`Model`-ul stă în `application/`** (în crate-ul modulului) când efectele lui ating gazda, sau
  în `domain/` când e pur: starea și `apply` sunt domeniu (testate fără fereastră), pornirea
  lucrului e aplicație.
- **Fiecare modul are toate trei** (hotărât 2026-12-01: „B peste tot”): `domain/`, `infra/` și
  crate-ul modulului, la toate cele 83, ca forma să fie aceeași peste tot. Unde un modul n-are
  încă reguli sau I/O proprii, crate-ul lui e mic (doar ce are), dar există: o regulă sau un I/O
  adăugat mai târziu are deja locul lui și granițele lui. Costul (până la ~+166 de crate-uri,
  unități de compilare și legare) se măsoară la pilot (104j). Dacă trece de pragul de build,
  se spune înainte de a continua.
- **Numele pachetelor mutate rămân** (`git`, `pty`, `remote-sftp`…): se schimbă doar drumul din
  `Cargo.toml`-ul rădăcinii, ca la planul 103. Redenumirea (`vcs-git-infra`) e un pas separat,
  dacă se vrea.
- **Ce e împărțit de 2–3 module ale aceluiași grup** (`http-requests`, `http-environments`,
  `agent-files`, `diagram-model`, `stylesheet`) merge în `crates/modules/<grup>/shared/<crate>/`
  — un folder al grupului, fără `Cargo.toml` propriu, deci nu e luat drept modul.

**Ce atinge mutarea în uneltele noastre** (verificat în sursă):
- `Cargo.toml` (rădăcină): `members` e o listă scrisă, nu un glob; fiecare mutare schimbă drumul
  acolo și în `[workspace.dependencies]`.
- `architecture.toml`: straturile au `paths = ["crates/domain/*/*"]`; trebuie straturi noi
  (`module-domain`: `crates/modules/*/*/domain`, `module-infra`: `crates/modules/*/*/infra`,
  `module-shared`), iar `[module_infra.owned]` se golește pe măsură ce infrastructura intră în
  familia ei.
- `xtask/src/crate_folders.rs` (planul 103): folderul unui crate e numele pachetului; `domain/` și
  `infra/` dintr-un modul sunt excepția de adăugat.
- `xtask/src/module_coupling.rs`: citește sursele unui modul din `crates/modules/<grup>/<modul>/src`;
  trebuie să vadă și `domain/src`, `infra/src` (regula „modulele nu se cunosc” le privește și pe ele).
- **Clippy citește cel mai apropiat `clippy.toml`:** un crate de infrastructură mutat sub
  `crates/modules/` intră sub regula de fire a modulelor (`pty` are 5 fire proprii, `git`,
  `remote-sftp`…): fiecare primește `allow`-ul cu motiv, sau trece pe grupuri. Un crate de
  domeniu mutat **iese** de sub `crates/domain/clippy.toml` (puritatea): primește o copie în
  `domain/clippy.toml`, scrisă de `cargo xtask modules` și verificată identică de `check-deps`.

---

## 4. Reguli și verificări

Toate în `cargo xtask check-deps`, întâi doar afișate (ca la 103), apoi obligatorii. Fiecare cu o
listă a celor dinainte care doar scade, ca `statics.txt` și `long-files.txt`.

### 4.1 Fire

- **Un fir se face doar în `kernel::work`.** `std::thread::spawn`, `Builder::spawn`,
  `spawn_scoped`, `thread::scope` oriunde altundeva în `crates/` sunt pe lista
  `xtask/data/threads.txt` (`drum NUME-FIR`), fiecare cu un comentariu deasupra,
  `// own thread: de ce` (ca `// process-wide:`). Lista pornește cu cele 77 de azi din afara
  kernel-ului și doar scade; unul nou fără motiv e refuzat.
- Regula clippy de azi (module, domeniu) rămâne; se adaugă același `clippy.toml` pentru
  `crates/infra` (40 de locuri primesc motivul scris).
- **Niciun fir fără nume** (unul singur azi: `web-engine/src/launch.rs:151`).
- **`thread::sleep` pe un fir de grup e refuzat în module** (`xtask/data/sleeps.txt`, 27 azi):
  o așteptare e a ceasului comun.
- **Numele grupurilor sunt constante declarate** (un `const` sau tabelul modulului), nu șiruri
  scrise la locul apelului: `check-deps` le adună și le arată (65 azi), iar un nume nou apare în
  diff.

### 4.2 Stare

- **Starea pe care o citește desenul nu e scrisă de pe fire.** În module, un `Arc<Mutex<…>>` sau
  `Arc<RwLock<…>>` nou e refuzat fără `// shared with workers: de ce`
  (`xtask/data/shared-locks.txt`: 68 azi în module). Rezultatele vin prin `Inbox` / `Pending`.
- **`mpsc::channel` în module:** listat (70 azi), doar scade; rețeta e `Pending` sau `Inbox`.
- **Aliasul waker-ului:** `type Wake` / `type Waker` locale refuzate după 104b (38 azi).
- `// process-wide:` rămâne cum e (planul 102e).

### 4.3 Straturi (varianta B)

- **Zona comună e o listă scrisă** în `architecture.toml` (`[host_zone]`): desenul, coordonarea,
  domeniile comune, fiecare cu motivul. Un modul nu ia nimic altceva din afara familiei lui.
- **`domain/` al unui modul:** doar `kernel`, `reactive`, domeniile comune de pe listă; niciun
  crate de interfață, de infrastructură, `workbench-model`.
- **`infra/` al unui modul:** domeniul lui + infrastructura comună (`fs-local`, `storage`…);
  nicio vedere.
- **Tipurile `reactive` nu apar în `contracts` și `workbench-model`** (un store nu trece între
  module): `check-deps` refuză dependența.
- **Un crate de domeniu sau de infrastructură folosit de un singur modul în afara familiei lui e
  refuzat** (19 azi, lista scade la fiecare mutare).

### 4.4 Regulile scrise

La sfârșit (104z), `.claude/rules/`: `performance.md` primește „lucrul se programează într-un
singur loc” și „starea citită de desen e a firului interfeței”; `modules.md` primește forma unui
modul; `code.md` primește `reactive`; `docs/ui/` primește pagina „o vedere și modelul ei” (cu
exemplul pilotului) și `deferred.md` e adusă la zi.

---

## 5. Măsurători

### 5.1 Linia de bază (de înregistrat la 104a, înainte de orice schimbare)

Rulat cu `HOME` izolat și `EDITOR_NEW_INSTANCE=1`, build `release`, pe un proiect de probă ținut
în scratchpad (niciodată pe proiectele utilizatorului). Aceleași trei scene, de fiecare dată:

- **S1 — gol:** aplicația pornită, un proiect mic deschis, niciun tab, 60 s fără input.
- **S2 — lucru obișnuit:** 5 taburi de cod, arborele, Git deschis jos, un terminal, 60 s fără
  input după ce indexarea s-a terminat.
- **S3 — greu:** S2 + o consolă cu un rezultat mare, Task Manager deschis, o cerere HTTP rulată.

| Ce | Cum se măsoară, cu ce avem | S1 | S2 | S3 |
|---|---|---|---|---|
| Fire în viață, pe nume | Task Manager (rândurile vin din `process-stats::threads()`); verificat cu `ps -M <pid>` | ? | ? | ? |
| Vârful firelor la deschiderea proiectului | la fel, urmărit 30 s de la deschidere | ? | ? | ? |
| RAM așezat | `EDITOR_SNAPSHOT_MEMORY=1` (scrie „settled memory”), sau `resources::measure_now` din bara de stare | ? | ? | ? |
| CPU fără input | Task Manager, media pe 60 s | ? | ? | ? |
| Cadre fără input | un profil de 60 s: `Gathered.frames.count` (ținta: 0, în afara clipitului de caret) | ? | ? | ? |
| Cine a cerut cadre | același profil: `Gathered.triggers` pe nume și cauză | — | — | — |
| Treziri și costul lor | profil: `time("app", "poll")` — apeluri, total, cel mai lung; pe vedere: `time(<provider>, "poll")` | ? | ? | ? |
| Durata unui cadru | profil: `Gathered.frames` (medie, cel mai lung); logul „a slow frame” | ? | ? | ? |
| Tastă → cadru | **nu există azi**; sonda se adaugă la 104c (`time("app", "input-to-frame")`, de la evenimentul de input până la sfârșitul cadrului care îl arată) | — | ? | ? |
| Timpul de build | `cargo build --timings` curat și după o schimbare într-un modul mare; `./scripts/check.sh` | ? | | |
| Numărările din sursă | tabelul din 2.2–2.3 (refăcut cu `cargo xtask work-census`, 104a) | | | |

„?” se completează aici, în plan, la 104a. Fără ele nu se alege nimic (regula „măsoară înainte să
alegi”): bugetul de fire, limitele pe nume și `IDLE` se hotărăsc din cifre.

### 5.3 Linia de bază măsurată (104a, 2026-12-01)

**Făcut.** `cargo xtask work-census` numără în cod (nu în comentarii, nu în teste) pe straturi;
fiecare pas al planului își scrie cifrele de dinainte și de după cu el. Azi:

| measure | domain | infra | interface | kernel | modules | programs | services | total |
|---|---|---|---|---|---|---|---|---|
| raw threads (Builder / spawn / scope) | 0 | 42 | 1 | 2 | 19 | 20 | 3 | 87 |
| work::run calls | 0 | 10 | 6 | 0 | 108 | 16 | 2 | 142 |
| Pool::new | 0 | 0 | 1 | 2 | 26 | 2 | 0 | 31 |
| work::Later | 0 | 0 | 0 | 0 | 2 | 2 | 0 | 4 |
| Priority::Background | 0 | 0 | 0 | 2 | 9 | 0 | 2 | 13 |
| Cancel (work's) | 4 | 2 | 0 | 0 | 10 | 4 | 0 | 20 |
| thread::sleep | 0 | 36 | 0 | 0 | 27 | 19 | 1 | 83 |
| channels (mpsc / sync_channel) | 2 | 22 | 5 | 1 | 70 | 12 | 0 | 112 |
| try_recv | 1 | 6 | 4 | 0 | 63 | 7 | 0 | 81 |
| Arc<Mutex / RwLock> | 5 | 28 | 5 | 1 | 69 | 6 | 9 | 123 |
| waker type spelled | 8 | 23 | 14 | 2 | 155 | 28 | 4 | 234 |
| waker aliases (type Wake / Waker) | 1 | 6 | 4 | 0 | 26 | 1 | 0 | 38 |
| probes (kernel::probe) | 0 | 4 | 5 | 0 | 3 | 26 | 0 | 38 |

work::run pool names (64): acp-start, acp-stop, agent-detect, agent-sessions, compare-diff, db-console, db-idle, diagram, diagram-export, diagram-list, diagram-palette, diagram-read, extractors, file-index, file-save, find-in-files, find-usages, folder-sizes, frame-capture, git-commit, git-conflicts, git-log, git-status, graph, history-usage, index-memory, local-history, lsp-chain, lsp-install, lsp-left-behind, lsp-log, lsp-maintain, lsp-purge, lsp-secrets, lsp-settings, mcp-configure, mcp-git, mcp-start, paste, path-marks, peers, quality-look, recent-check, refactor-move, refactor-rename, refactor-signature, remote-apply, remote-changed, remote-check, remote-checksum, remote-download, remote-measure, remote-permissions, remote-plan, remote-properties, remote-save, remote-secret, remote-suggest, screen-mark, settings-search, terminal-park, watch-quiet, web-app, web-engine

(Față de numărătoarea din 2.2–2.3: firele directe sunt 87, pentru că sunt numărate și
`spawn_scoped` / `thread::scope`; `Arc<Mutex / RwLock>` sunt 123, pentru că intră și `RwLock`.)

**S1, la rulare** (build `dist-fast` de dinainte de orice pas 104, `HOME` izolat,
`EDITOR_NEW_INSTANCE=1`, un proiect de probă cu 8 fișiere PHP și git, în scratchpad; Apple M2 Max,
Metal):

| Ce | Măsurat |
|---|---|
| Primul cadru de la pornire | 491 ms (proiectul gata la 9 ms după deschidere) |
| Fire: vârful în primele 30 s | 39 (la 9 s) |
| Fire la 30 s | 37 |
| Fire după 90 s (grupurile stinse după `IDLE`) | 20 |
| RAM așezat (RSS) | ~137 MB (146 MB la 30 s) |
| CPU fără input, 60 s | 0,28 s (~0,5 % dintr-un nucleu) |
| Log | curat: niciun `warn`, niciun `error` |

**Build-ul, incremental** (debug, aplicația întreagă):

| Ce s-a atins | Până la aplicația refăcută |
|---|---|
| o vedere din `vcs-git` (`changes_view.rs`) | 8 s |
| domeniul Git (`version-control`) | 35 s (tot ce depinde de el) |

**Lăsat.**
- S2 și S3 (taburi, Git, terminal, consolă, HTTP) cer input în fereastră: se măsoară la 104c, cu
  sonda `input-to-frame` și un profil.
- Cadrele fără input și cine le-a cerut se măsoară la fel, la 104c.
- Build-ul curat (minute întregi) se măsoară la pilot (104j), înainte și după mutare, pe aceeași
  mașină.

### 5.2 Ținte (față de linia de bază)

| Ce | Țintă |
|---|---|
| Cadre fără input | 0 (neschimbat); niciun `UnseenMotion` nou |
| Fire în viață fără lucru (S1, S2) | nu mai multe ca la bază; minus firele care doar dormeau (ceasul comun) — ținta exactă după 104a |
| Vârful firelor de grup | sub bugetul hotărât la 104d, în orice scenă |
| Costul unei treziri fără nimic nou | sub cel de bază; poll-ul unui model fără mesaje: un load atomic |
| Tastă → cadru | nu mai mare ca la bază, în niciun pas (verificat la fiecare modul mutat) |
| RAM așezat | nu mai mare ca la bază (± zgomotul măsurătorii, de stabilit din trei rulări) |
| Timpul de build | curat: cel mult +5 %; după o schimbare într-o vedere: mai mic (domeniul modulului nu se recompilează) — pragul de confirmat după pilot |
| Rețete de mână | `try_recv` în module: de la 63 spre 0 în afara `Pending` / `Inbox`; aliasuri de waker: 38 → 0; `Arc<Mutex>` în module: 66 → doar cele cu motiv |
| Crate-uri ale unui singur modul în afara lui | 19 → 0 |
| Teste de model fără fereastră | fiecare modul mare are testele domeniului rulate fără `ui-components` |

Fiecare pas care atinge un modul scrie în commit cifrele lui dinainte și de după (măcar: fire,
poll, tastă → cadru în scena care îl folosește).

---

## 6. Pașii

**Convenția de commit.** Titlul începe cu id-ul pasului: `104c: pools listed, probes on every
pool`. Un pas = un commit; unde un pas are mai multe (un modul mare, vedere cu vedere), toate
poartă același id și un sufix de loc: `104r(vcs-git/log): …`. Astfel `git log --grep '^104r'`
dă pasul întreg, iar `git revert` îl întoarce. Înaintea fiecărui commit: `./scripts/check.sh` cu
doar linii `ok`. Fiecare pas terminat primește aici **Făcut** și **Lăsat**.

**Ordinea ține aplicația mereu funcțională:** întâi cadrul cu teste (nimeni nu-l folosește),
apoi verificările doar afișate, apoi firele, apoi un pilot, abia apoi modulele.

### Faza 0 — măsura

| Id | Ce se schimbă | Unde | Test / verificare | Măsoară | Risc și întoarcere |
|---|---|---|---|---|---|
| **104a** | Linia de bază. `cargo xtask work-census`: numărările din 2.2–2.3, tipărite (fire directe, grupuri și numele lor, canale, `try_recv`, lacăte împărțite, `sleep`). Tabelul 5.1 completat în plan. | `xtask/src/work_census.rs` (nou), `docs/plan/104-…md` | test pe un text de probă pentru fiecare numărare | tot tabelul 5.1 | niciunul (nimic din aplicație); revert simplu |

### Faza 1 — lucrul și firele, în kernel

| Id | Ce se schimbă | Unde | Test | Măsoară | Risc și întoarcere |
|---|---|---|---|---|---|
| **104b** | `kernel::Wake` (aliasul unic). `kernel::work::Pending<T>` mutat din `http-client`, cu „ultimul câștigă” prin `Cancel` și `Disconnected` tratat. `Deferred` construit peste el, API neschimbat. `http-client` îl folosește pe cel din kernel. | `kernel/src/work.rs` (sau `work/pending.rs`: `work.rs` are 257 de linii), `ui-components/src/deferred.rs`, `http-client/src/pending.rs` (șters) | testele lui `pending` mutate în `kernel/tests/unit/`; nou: un `start` peste altul aruncă primul rezultat; un job care panichează încheie așteptarea | — | mic: aceeași rețetă, alt loc. Revert: un commit |
| **104c** | Registrul grupurilor (`work::pools()`), sonde pe fiecare grup (așteptare, joburi, timp, aruncate), CPU pe job. Sonda `input-to-frame` în aplicație. | `kernel/src/work.rs`, `programs/app/src/app/{events,frame}.rs` | grupul apare în listă cât trăiește și iese când e scăpat; contoarele cresc; sondele oprite nu alocă | costul unei sonde pe job (ținta: sub 1 % dintr-un job de 1 ms); tastă → cadru de bază (completează 5.1) | un lacăt în plus la pornirea unui job: doar mută numere, niciodată ținut peste job. Revert: un commit |
| **104d** | `work::Work` + `work::start`; limita pe nume declarată; `work::Budget` **doar numărat**: vârful firelor de grup ținut minte, `warn` (o dată pe minut cel mult) la depășire. Nimic refuzat încă. | `kernel/src/work.rs` | priorități: un job interactiv trece înaintea celor de fond; limita unui nume e respectată; numărătoarea vârfului | vârful real în S1–S3 → bugetul se hotărăște din el | niciun comportament schimbat. Revert: un commit |
| **104e** | Ceasul comun: firul `timers`, `work::after` / `every`, `Later` peste el (API neschimbat, cele 6 locuri neatinse). | `kernel/src/work/timers.rs` (nou) | cu ceas dat de test: ordinea termenelor, anularea la scăpare, firul se stinge fără termene, un job de termen rulează pe grup, nu pe `timers` | fire în S2 înainte / după (fiecare `Later` în așteptare era un fir) | un job de termen întârzie dacă grupul e plin: de aceea termenele merg pe un grup al lor (`timers-run`, 2 fire). Revert: `Later` de dinainte e în același commit |
| **104f** | Verificările 4.1 și 4.2 în `check-deps`, **doar afișate**; listele `threads.txt`, `sleeps.txt`, `shared-locks.txt` scrise cu ce e azi; `clippy.toml` pentru `crates/infra` cu motivele scrise la cele 40 de locuri. | `xtask/src/threads.rs` (nou), `xtask/data/*.txt`, `crates/infra/clippy.toml` | fiecare verificare: un caz refuzat, unul primit, unul marcat cu motiv | — | comentarii și `allow`-uri în 40 de fișiere de infrastructură: fără schimbare de cod. Revert: un commit |

**104b — Făcut (2026-12-01).**
- **`kernel::Wake`:** un singur tip pentru cine trezește fereastra (`Arc<dyn Fn() + Send + Sync>`).
  Cele 38 de aliasuri locale trec pe el la 104n.
- **`kernel::work::Pending<T>`** (`kernel/src/work/pending.rs`), mutat din `http-client`, cu:
  - **ultimul câștigă**: un `start` peste altul anulează jobul mai vechi dacă n-a început, iar
    rezultatul lui, dacă vine, e aruncat;
  - **un job care panichează încheie așteptarea** (`Disconnected` → nimic, nu mai e ocupat);
  - **`Pending` scăpat** anulează jobul care n-a început;
  - **waker-ul cel mai nou** (o vedere mutată în altă fereastră o trezește pe aceea); un waker
    aflat după `start` trezește tot.
- **`work::run` și `Pending` iau grupul din același loc** (`work::pool`, privat), ca să poată da
  jobului un `Cancel`.
- **`ui_components::Deferred`** e un `Pending<Option<ViewerAction>>`, cu API-ul neschimbat.
- **`http-client`** folosește `kernel::work::Pending`; `pending.rs` lui și testul lui sunt scoase,
  testul mutat în `kernel/tests/unit/work/pending.rs`, plus două noi: ultimul câștigă, un job
  care panichează încheie așteptarea.
- Măsura (`work-census`, înainte → după): canale 112 → 111, `try_recv` 81 → 80, aliasuri de
  waker 38 → 37, apeluri `work::run` 142 → 140 (rețetele din `Pending` și `Deferred` sunt acum
  una singură, în kernel). Gate: 252 s (tot recompilat, kernel-ul e sub toate), testele rulate
  în 33 s.

**104b — Lăsat.** Rețetele scrise de mână în module (canal + waker + `try_recv`) trec pe
`Pending` la 104n, cum spune planul; aliasurile de waker, tot atunci.

**104c — Făcut (2026-12-01).**
- **Registrul grupurilor** (`kernel/src/work/pools.rs`): orice `Pool` făcut (`Pool::new` sau un
  nume al lui `work::run`) se trece singur, cu o referință slabă; unul scăpat iese. Un singur
  `static` (`REGISTRY`, marcat `// process-wide:`) în locul lui `POOLS`.
- **`work::pools()`** dă, din memorie, pentru fiecare grup: numele, limita, firele în viață,
  joburile care așteaptă (interactive, de fundal), joburile făcute, cele aruncate (anulate
  înainte de pornire), timpul de CPU al joburilor, cel mai lung job.
- **Sonde pe fiecare grup**, cu numele lui: `level(nume, "waiting")` la luarea unui job,
  `time(nume, "job")` în jurul lui, `count(nume, "jobs")` și `count(nume, "dropped")`.
- **`probe::took(owner, what, durată)`**: o durată măsurată între două momente, numărată ca a
  lui `time`. Aplicația o dă pentru `("app", "input-to-frame")`: de la input la cadrul care îl
  arată (aceeași valoare pe care o arată deja overlay-ul de depanare).
- **Costul numărării unui job:** 250 ns (măsurat, `--release`, testul ignorat
  `counting_a_job_costs_little`): 0,025 % dintr-un job de 1 ms (ținta: sub 1 %).
- **Teste:** un grup e listat cât trăiește și iese când e scăpat, cu joburile, cele aruncate,
  timpul lor; un nume al lui `work::run` dă un singur grup; `probe::took`. Testul probelor se
  uită doar la ce a scris el (joburile testelor de alături numără și ele).

**104c — Lăsat.**
- Linia de bază „tastă → cadru” (S2, S3 din 5.1) cere input real în fereastră și un profil
  înregistrat: sonda e gata, se citește în prima înregistrare de profil (Profiler-ul o arată
  sub `app` / `input-to-frame`), înainte de pilot (104j).
- Task Manager-ul nu arată încă `work::pools()`: se adaugă când e nevoie de el (104d citește
  cifrele pentru buget).

**104d — Făcut (2026-12-01).**
- **`work::Work` + `work::start`:** lucrul descris printr-un DTO (grupul, prioritatea, ce îl
  anulează), cu `Work::on(nume)`, `.in_background()`, `.cancelled_by(&cancel)`. `work::run`
  rămâne prescurtarea pentru „interactiv, fără anulare”.
- **Limita pe nume:** `work::limit(nume, fire)`, declarată o dată; un grup cu acel nume deja
  făcut o ia pe loc (limita unui grup e acum atomică).
- **`work::Budget`, doar numărat** (`kernel/src/work/budget.rs`): firele de grup în viață,
  vârful, de câte ori a pornit un fir peste limită. Limita propusă: 2 × nuclee, între 8 și 32
  (24 pe 12 nuclee). Nimic refuzat. Depășirea e spusă celui care a dat `work::when_over` (o
  dată pe minut cel mult, după ce lacătul grupului e lăsat): aplicația o scrie în log
  (`warn`, „the pools' threads past their budget”), iar la închidere scrie vârful
  (`pool_threads_peak`, în rândul „the app ends”). `kernel` rămâne fără log.
- **Teste:** limita declarată a unui nume e respectată; lucrul de fond trece după cel
  interactiv; firele grupurilor sunt numărate și vârful ținut minte.
- **Măsurat (S1, același proiect de probă, build optimizat):** toate firele procesului, vârful
  38 în primele 40 s, 17 după ce grupurile s-au stins: **~21 de fire de grup la vârf** (aproape
  de limita de 24).

**104d — Lăsat.**
- Vârful exact al grupurilor se citește din log la prima închidere normală (`SIGTERM` și
  `SIGINT` opresc aplicația fără drumul ei de închidere); S2 și S3 la fel, din log, înainte de
  104o (unde bugetul se aplică).
- Limitele pe nume pentru module (`git-commit`, `remote-secret`… la 1–2 fire) se declară cu
  modulele lor, la 104n.

**104e — Făcut (2026-12-01).**
- **Ceasul comun** (`kernel/src/work/timers.rs`): un singur fir, `timers`, ține termenele în
  ordine și doarme până la primul. La termen, jobul e dat **grupului lui** (`Work`), nu rulat
  pe `timers`, deci un job lent nu întârzie termenul altuia. Firul trăiește doar cât are
  termene.
- **`work::after(întârziere, Work, job)`** și **`work::every(perioadă, Work, job)`** dau un
  `Deadline`. Scăpat înainte de termen, termenul e anulat, iar unul care se repetă se oprește.
- **`work::Later` peste ceas, cu API-ul neschimbat** (`run`, `due`, `sooner`; cele 3 module care
  îl folosesc, neatinse). Jobul lui rulează pe grupul cu numele lui (`lsp-behind`,
  `index-rest`, al actualizărilor), deci Task Manager-ul arată aceleași nume. Cât așteaptă, nu
  mai ține niciun fir: înainte, fiecare `Later` în așteptare era un fir care dormea.
- **Teste:** termenele vin în ordinea lor, oricum ar fi fost puse, fiecare pe firul grupului lui
  (niciodată pe `timers`); un termen scăpat nu rulează; unul care se repetă se oprește când e
  scăpat; firul ceasului se stinge fără termene. Testele lui `Later` și ale modulelor care îl
  folosesc (indexarea, serverele de limbaj, actualizările) trec neschimbate.

**104e — Lăsat.**
- Testele merg pe ceasul real, cu întârzieri mici și o răbdare mare (30 s), nu pe un ceas dat
  de test: un ceas al testului cere un port de timp în tot `kernel::work`, care vine cu
  `Runner` și `Manual` la 104h.
- Buclele de ceas pe fire proprii din module (`sleep-watch`, `agent-follow`,
  `terminal-measure`…) și liniștea de dinaintea unui job (`sleep(QUIET)` pe firul grupului)
  trec pe ceas la 104o, cum spune planul.
- Firele în S2 înainte și după: S2 cere input în fereastră; diferența se vede din log și din
  Task Manager la prima rulare cu proiectul deschis.

**104f — Făcut (2026-12-01).**
- **`check-deps` arată, fără să pice** (`xtask/src/threads.rs`, rânduri `!` sub cele `✗`):
  - **un fir propriu** în afara `kernel` fără `// own thread: de ce` deasupra lui;
  - **un `thread::sleep` în module** (o așteptare e a ceasului comun);
  - **o stare a unui modul împărțită cu firele** (`Arc<Mutex>` / `Arc<RwLock>`) fără
    `// shared with workers: de ce`.
- **Listele celor dinainte**, pe fișier (`drum număr`), scrise din codul de azi cu
  `cargo xtask work-census --write-lists`:
  - `threads.txt`: 26 de fișiere;
  - `sleeps.txt`: 19;
  - `shared-locks.txt`: 45.

  Ca la `statics.txt` și `long-files.txt`, o listă doar scade: unul în plus e spus, unul în
  minus cere numărul nou.
- **`crates/infra/clippy.toml`:** aceeași regulă ca la module (fire doar prin `kernel::work`).
  - **Cele 42 de locuri din `src/`** au primit `// own thread: <de ce>` și
    `#[allow(clippy::disallowed_methods)]`: țevi și conexiuni ținute cât trăiește programul de
    la capăt, cozi scrise în ordine, cititoarele unei construcții de index (scoped).
  - **Testele infrastructurii** (24 de fișiere, 50 de locuri), care țin locul serverelor, al
    țevilor și al clienților pe fire proprii, au același `allow` pe `mod tests` (și pe testul de
    integrare MySQL).
- **Firul fără nume** (`web-engine/src/launch.rs:151`) e doar al unui test (`#[cfg(test)]`): e
  marcat ca atare.
- **Teste:** pentru fiecare regulă, un caz numărat, unul primit (marcat), unul în afara ei
  (kernel, teste, alt strat); lista care doar scade.

**104f — Lăsat.**
- **„Numele grupurilor sunt constante declarate”** (4.1) vine la 104n, odată cu limitele pe
  nume: atunci se mută și numele în `const`-uri ale modulelor.
- **Aliasurile locale de waker** (4.2) le scoate tot 104n; regula care le refuză vine cu el.
- **Observat:** clippy nu reverifică un crate când se schimbă doar `clippy.toml` (cache-ul). La
  104f, fișierele crate-urilor de infrastructură au fost atinse ca să fie verificate de-a
  binelea. O regulă nouă de clippy cere același lucru.

### Faza 2 — stările

| Id | Ce se schimbă | Unde | Test | Măsoară | Risc și întoarcere |
|---|---|---|---|---|---|
| **104g** | Crate-ul `reactive`: `Generation`, `Tracked`, `Write`, `Seen`, `Derived`, `Model`, `Store`, `Inbox`, `Shared`. Nimeni nu-l folosește încă. | `crates/domain/core/reactive/` (nou), `Cargo.toml`, `architecture.toml` | un lot = o generație; `set_if_changed` egal nu mișcă nimic; `Derived` se reface doar la schimbarea unui stamp; `drain` gol nu ia lacăt; efectele rulează după lot, cel mult `EFFECT_PASSES`; un efect care scrie mereu nu blochează poll-ul; `Shared` scris de pe alt fir pică în test; `purge` | micro-măsurători din 3.1 (ns pe operație, alocări = 0), scrise în commit | API greșit ales: de aceea urmează pilotul înaintea oricărui modul mare. Revert: crate-ul scos |
| **104h** | Legătura cu lucrul: `Runner` (portul), `Effects::start(Work, cheie, job)` cu deduplicare pe cheie și rezultate vechi aruncate, `Effects::publish`, anularea la scăparea store-ului; `Manual` pentru teste (joburi și ceas de mână). | `reactive/src/{effects,runner}.rs`, `kernel/src/work.rs` (`impl Runner`) | aceeași cheie nu pornește de două ori; rezultat cu cheie veche aruncat și numărat; store scăpat → jobul neînceput nu rulează; o trezire pe lot, nu pe mesaj | treziri pe lot (sonda `Cause::Wake`) | — Revert: un commit |

**104g — Făcut (2026-12-01).**
- **Crate-ul `reactive`** (`crates/domain/core/reactive`, domeniu pur, depinde doar de
  `kernel`), câte un fișier pe parte:
  - `Generation` (ceasul unui store), `Write` (un lot: toate scrierile din el poartă aceeași
    generație), `Seen` (ce a văzut o vedere);
  - `Tracked<T>`: valoarea și generația la care a fost scrisă (`get`, `stamp`, `set`,
    `set_if_changed`, `update`);
  - `Derived<S, V>`: peste `kernel::Memo`, refăcută doar când se schimbă tuplul de stamp-uri,
    leneș, cu `Purge`;
  - `Model` (`Message`, `NAME`, `apply`, `effects`, `purge`) și `Effects` (`send`: un mesaj
    aplicat la trecerea următoare);
  - `Store`: mesajele de pe firul interfeței (`send`) și din `Inbox` aplicate într-un singur
    lot la `drain`; efectele după lot, cel mult `EFFECT_PASSES` (3) pe poll, restul la poll-ul
    următor (`Drained::left`, ca apelantul să-l spună cu numele modelului: domeniul n-are log);
  - `Inbox`: din orice fir; fereastra trezită o dată pe lot; „închis” după ce store-ul e scăpat;
  - `Shared<M>`: un store împărțit de un serviciu și vederile lui; firul primului `drain` e
    proprietarul, iar o scriere de pe alt fir pică în teste și în build-urile de depanare.
- **Măsurat** (`--release`, testul ignorat `the_short_path_costs`): `Tracked::set` ~0 ns,
  comparația unei vederi ~0 ns, `drain` fără nimic nou 2 ns (ținta: sub 5), `Derived::get`
  neschimbat 1 ns. **Zero alocări** pe drumul scurt (un alocator de test numără alocările
  firului: scriere, comparație, `drain` gol, `Derived` neschimbat).
- **Teste:** un lot = o generație; un lot care nu scrie nimic nu mișcă nimic și nu rulează
  efecte; efectele după lot, cu generația lor; un efect care scrie mereu se oprește la
  `EFFECT_PASSES`; trezirea o dată pe lot; „închis” după store; `Derived` refăcut doar la un
  stamp mișcat și după `purge`; `Shared` scris de pe alt fir pică.

**104g — Lăsat.**
- `Effects::start` (lucru pornit de model, cu cheie), `Effects::publish` și `Runner` vin la
  104h. Până atunci efectele pot doar trimite mesaje modelului.
- Regula „tipurile `reactive` nu apar în `contracts` și `workbench-model`” (4.3) intră în
  `check-deps` odată cu regulile straturilor (104i).

**104h — Făcut (2026-12-01).**
- **Portul `Runner`** (`kernel/src/work/runner.rs`): `start(Work, job)` și `now()`, cu:
  - `Pools`: grupurile și ceasul procesului;
  - `Manual`: joburi ținute până le rulează testul (`run_all`, cele anulate sărite) și un ceas
    mutat de mână (`advance`).

  **Abatere de la rândul pasului:** planul punea `impl Runner` în `kernel` pentru o trăsătură
  din `reactive`, dar `kernel` stă sub domeniu și nu poate implementa o trăsătură de deasupra.
  Trăsătura stă deci în `kernel::work`, lângă `Work`, iar `reactive` o folosește. Același
  rezultat, fără dependență inversă.
- **`Effects` primește:**
  - `start(Work, (loc, versiune), job)`: jobul rulează pe grupul lui, rezultatul vine ca mesaj;
  - `publish(eveniment)`: publicat pe busul proiectului după efecte, niciodată în timpul unei
    scrieri (`Store::publish_on(bus)`);
  - `now()`: ceasul runner-ului (al testului, în teste).
- **Store-ul ține lucrul pe locuri:**
  - aceeași cheie încă în lucru nu pornește a doua oară;
  - o versiune nouă pentru același loc anulează jobul vechi dacă n-a început, iar rezultatul
    lui, dacă vine, e aruncat și numărat (`Store::stale`, sonda `count(NAME, "stale")`);
  - un store scăpat anulează tot lucrul lui neînceput;
  - rezultatele vin prin aceeași cutie, deci o trezire pe lot.
- `Store::new` rulează pe `Pools`; `Store::run_by(model, runner)` pe altul (al testului).
- **Teste:** rezultatul ca mesaj și evenimentul publicat; aceeași cheie nu pornește de două
  ori; rezultatul unei versiuni vechi e aruncat și numărat (cu un runner al testului ale cărui
  joburi au început deja); un store scăpat nu-și rulează lucrul; un mesaj și un rezultat într-un
  lot: o singură trezire; `Manual` rulează doar când i se spune și își mută ceasul de mână.
- **Măsurat din nou:** drumul scurt rămâne în ținte (`drain` gol 3 ns, restul ~0–1 ns).

**104h — Lăsat.** Cele două `Runtime` ale bazelor de date trec pe `Runner` la 104n, cum spune
planul.

### Faza 3 — forma modulului și pilotul

**Pilotul recomandat: `profiler`.** De ce:
- e **mediu** (3 205 linii, 15 fișiere), nu o jucărie și nu un munte;
- are deja familia întreagă, folosită doar de el: domeniul `profiling` (prin lanț), infrastructura
  `profiling-collect`, modulul — aplicația nu depinde de niciunul;
- are tot ce trebuie încercat: 3 `work::run`, 3 canale + 3 `try_recv`, 3 `poll`, vederi cu liste
  și stare (consimțământ, înregistrare în curs, lista înregistrărilor), un fir propriu în
  infrastructură;
- e folosit rar și nu ține date ale utilizatorului care s-ar pierde: o greșeală se vede și se
  întoarce ușor.

Grija: e unealta cu care măsurăm. De aceea linia de bază se înregistrează înainte (104a), iar
Task Manager-ul rămâne al doilea instrument, neatins până la pilotul terminat.
Al doilea, imediat după, **`keep-awake`** (1 127 de linii; `power` + `power-system`): cea mai mică
familie completă, ca rețeta de mutare să fie făcută de două ori înainte de modulele mari.

| Id | Ce se schimbă | Unde | Test | Măsoară | Risc și întoarcere |
|---|---|---|---|---|---|
| **104i** | Uneltele pentru varianta B, fără nicio mutare: straturile `module-domain` / `module-infra` / `module-shared` și `[host_zone]` în `architecture.toml`; `crate_folders` primește `domain/`, `infra/`, `shared/`; `module_coupling` citește și sursele lor; `cargo xtask modules` scrie `domain/clippy.toml`; verificările 4.3 **doar afișate**. | `architecture.toml`, `xtask/src/{architecture,crate_folders,module_coupling,modules_list}.rs` | fiecare regulă pe un arbore de probă: un domeniu de modul cu `ui-components` refuzat; `clippy.toml` diferit refuzat | — | uneltele greșesc pe un caz: sunt doar afișate. Revert: un commit |
| **104j** | Pilot, mutarea: `profiling` → `modules/system/profiler/domain`, `profiling-collect` → `…/infra` (`git mv`, drumurile din `Cargo.toml`-ul rădăcinii, `include_str!` / `#[path]` căutate, `[module_infra.owned]` scurtat). Doar mutări. | cele trei crate-uri, `Cargo.toml`, `architecture.toml` | gate-ul; testele celor trei neschimbate | **timpul de build** înainte / după (curat și incremental): prima cifră pentru riscul lui B | drumuri uitate: rețeta de la 103. Revert: un commit de mutări |
| **104k** | Pilot, modelul: starea profilerului (consimțământ, înregistrarea, lista) ca `Model` pe `reactive`; vederile citesc și trimit mesaje; cele 3 canale și `try_recv` dispar; `work::run` → `Effects::start`. | `modules/system/profiler/{domain,src}` | modelul testat fără fereastră, cu `Manual`: pornire, oprire la timp, listă reîmprospătată, rezultat vechi aruncat; testele vederilor de azi trec neschimbate | poll și tastă → cadru în vederea profilerului, înainte / după; linii mutate din vederi în model | vederea se poartă altfel: testele de azi și un snapshot **doar dacă utilizatorul îl cere**. Revert: un commit, mutarea (104j) rămâne |
| **104l** | Bilanțul pilotului, scris aici: ce a mers, ce se schimbă în API-ul `reactive` / `work`, cifrele. Pagina din `docs/ui/` („o vedere și modelul ei”). **Poartă:** dacă build-ul curat crește peste prag sau modelul a ieșit mai greu de scris decât vederea de azi, planul se oprește și se rediscută înainte de 104m. | `docs/plan/104-…md`, `docs/ui/` | — | tabelul 5.2 pentru pilot | — |
| **104m** | `keep-awake`: mutarea (`power`, `power-system`) și modelul lui; bucla `sleep(EVERY)` din `watcher.rs` trece pe `work::every`. | `modules/system/keep-awake/` | modelul cu ceas de mână | fire în S1 înainte / după | mic. Revert: un commit |

**104i — Făcut (2026-12-01).** Uneltele pentru varianta B, fără nicio mutare:
- **`architecture.toml`:**
  - straturile `module-domain` (`crates/modules/*/*/domain`, și un nivel mai jos), `module-infra`
    și `module-shared` (`crates/modules/*/shared/*`), puse **înaintea** stratului `module` (a
    cărui cale `crates/modules/*/*/*` le-ar fi prins altfel);
  - `module-domain` are dependențele externe ale domeniului (`externals_of = "domain"`, citit
    de `architecture.rs`) și nu poate folosi interfața, infrastructura sau gazda;
  - stratul `module` le poate folosi pe toate trei;
  - **`[host_zone]`**, scrisă pe liste, fiecare cu motivul: desenul, coordonarea (cu
    `reactive`), domeniile comune, infrastructura comună (cele folosite de module din cel puțin
    două grupuri, măsurat) și `app_too`.
- **`app_too`:** 14 crate-uri pe care le folosește și aplicația (sau alt crate din afara
  modulelor), deci nu pot intra în familia unui singur modul: `extractors`, `embed`, `indexer`,
  `text-search`, `lsp-client`, `history`, `history-fs`, `logging`, `remote`, `sleep`,
  `terminal-session`, `self-update`, `app-updates`, `web-engine`. Rămân comune până când
  aplicația ajunge la ele printr-un contract (de hotărât la 104q, pe rând).
- **`check-deps`:**
  - **arată** (`!`) ce ia un modul din afara familiei lui și a zonei comune
    (`xtask/src/families.rs`): azi **29 de rânduri**, exact lista mutărilor rămase (`profiling`
    și `profiling-collect` pentru pilot, `power` / `power-system` pentru `keep-awake`, `git`,
    `pty`, `remote-ftp` / `remote-sftp`, driverele SQL, `http-transport` / `http-scripts`,
    `agent-files`, `diagram-model`, `stylesheet`…);
  - **refuză** dependența lui `contracts` sau `workbench-model` de `reactive` (un store nu
    trece între module): niciuna azi.
- **`crate_folders`** primește `domain/` și `infra/` sub un modul (numite după rol, oricare le-ar
  fi pachetul); `module_coupling` citește și `domain/src` și `infra/src` ale unui modul.
- **`cargo xtask modules`** scrie în `domain/` al fiecărui modul care îl are `clippy.toml`-ul
  domeniului (aceleași reguli de puritate), iar `check-deps` spune când unul diferă.
- **Teste:** `externals_of` și zona comună citite; familia unui crate (al modulului, al lui
  `domain/` / `infra/`, al grupului `shared/`); ce ia un modul din afară, arătat; un contract
  care ar depinde de `reactive`, refuzat; un `domain/clippy.toml` scris, apoi spus când diferă;
  folderele `domain/` și `infra/` primite.

**104i — Lăsat.** Rândurile `!` devin obligatorii la 104z, când lista e goală.

**104j — Făcut (2026-12-01).** Pilotul, doar mutări:
- **`profiling` → `crates/modules/system/profiler/domain`** și **`profiling-collect` →
  `crates/modules/system/profiler/infra`** (`git mv`, numele pachetelor neschimbate); drumurile
  din `Cargo.toml`-ul rădăcinii; `profiling-collect` scos din `[module_infra.owned]` (e acum al
  familiei). Niciun `include_str!` / `#[path]` nu ieșea din cele două crate-uri.
- **`cargo xtask modules`** a scris singur `profiler/domain/clippy.toml` (regulile domeniului),
  iar `check-deps` îl ține identic.
- **Două reguli de dinainte de B, aduse la zi:**
  - limita de 400 de linii a `lib.rs`-ului unui modul privește doar crate-ul modulului, nu
    `domain/` și `infra/` ale lui (`profiling-collect` are 432);
  - un fișier mutat își mută și intrarea din listele lui 104f (`sleeps.txt`: firul care ia
    probe și doarme între ele, același ca înainte).
- **Rezultat:** rândurile `!` ale Profiler-ului au dispărut (29 → 27); testele celor trei
  crate-uri trec neschimbate.
- **Build-ul** (debug, aceeași mașină):
  - aplicația refăcută după o atingere în domeniul Profiler-ului: **17 s înainte, 16 s după**,
    deci la fel;
  - familia compilată de la zero: 53 s înainte, 4 s după. **Nu se compară:** prima măsurătoare
    a refăcut și unități din afara familiei, deci nu e o cifră a mutării.

  Mutarea nu adaugă crate-uri (le mută pe cele existente), deci nu era de așteptat o schimbare.
  Riscul variantei B, crate-urile noi pentru modulele care n-au încă domeniu sau
  infrastructură, se măsoară când se fac (104z), cu pragul de +5 % la un build curat.

**104k — Făcut (2026-12-01).** Profiler-ul pe `reactive`, pe straturile familiei:
- **domeniu (`profiling`):** `is_recording` (un nume de fișier: pur), cu testul lui;
- **infrastructură (`profiling-collect`):** `recordings::{listed, when_made, Listed, MOST}`
  (citirea folderului), cu testele lor;
- **aplicație (`src/application/`), două modele:**
  - `Recordings` (lista): `List`, `Listed(versiune, rânduri)`, `Copy(fișier)`,
    `Copied(versiune, text)`. Efectele pornesc listarea și citirea rezumatului pe `profiler-read`,
    cu chei `("list", versiune)` / `("copy", versiune)`: o cerere nouă o anulează pe cea veche
    neîncepută.
  - `Reading` (o înregistrare deschisă): `Ask`, `Read(pagina sau de ce nu)`, `FlameTaken`.
    Fișierul e citit o singură dată. Nodurile flame graph-ului sunt date vederii o dată și
    lăsate în model după aceea, deci nu sunt ținute de două ori.
- **Vederile citesc din store și trimit mesaje:** lista copiază rezumatul o singură dată (un
  `Seen` pe `copied`), cere listarea din nou când e scrisă sau ștearsă o înregistrare;
  vizualizarea dă nodurile componentei și face datele cronologiei o dată. **Cele 3 canale și
  `try_recv`-urile lor au dispărut**, ca și cele 3 `work::run`.
- **Teste:** 6 noi pe modele, fără fereastră și fără fire (`Manual`): listarea pe un fir; cerută
  de două ori, doar cea nouă rulează; fără folder, goală pe loc; rezumatul pe un fir (unul
  necitibil nu dă nimic); înregistrarea citită o dată, cu nodurile date și lăsate; una lipsă
  spune de ce. Testele vederilor trec, doar cu rândurile date prin model în loc de un câmp.
- **Măsura** (`work-census`, în module): canale 70 → 67, `try_recv` 63 → 60, `work::run`
  107 → 104.

**104k — Lăsat.**
- **Starea înregistrării în curs** (`recording.rs`: înregistratorul, unul pe aplicație, care
  trezește **toate** ferestrele deschise) rămâne cum e. Un `Store` are un singur waker, iar un
  model împărțit de mai multe ferestre are nevoie de unul pe fereastră. E o lipsă a API-ului,
  găsită de pilot: de hotărât la 104l (de exemplu `Store::add_waker` cu o abonare, cum face azi
  `recording::add_wake`).
- **Poll și tastă → cadru în vederea Profiler-ului**, înainte și după: cer input în fereastră
  și o înregistrare de profil. Sonda e gata (104c); cifrele vin cu bilanțul (104l), dacă
  utilizatorul face o înregistrare.

**104l — Bilanțul pilotului (2026-12-01).**

*Ce a mers:*
- **Vederile s-au subțiat:** în fișierele existente ale Profiler-ului, 235 de linii scoase și
  116 adăugate. Rețetele canal + waker + `try_recv` au dispărut. Starea care așteaptă e într-un
  loc (`src/application/`), cu nume de mesaje care spun ce se întâmplă.
- **Modelele se testează fără fereastră și fără fire** (`Manual`): 6 teste noi, deterministe,
  care nu așteaptă nimic.
- **Drumul scurt e ieftin, cum s-a promis:** `drain` gol 2–3 ns, zero alocări.
- **Straturile familiei sunt păzite de unelte:** `domain/clippy.toml` scris singur, rândurile
  `!` ale Profiler-ului dispărute după mutare.

*Ce a fost incomod, și ce s-a schimbat în API (în pasul acesta, cu teste):*
1. **Un model ținea singur „ultima versiune terminată”**, ca efectele, care rulează din nou la
   orice schimbare, să nu repornească lucrul. **Acum o ține store-ul:** o versiune al cărei
   rezultat a venit nu mai pornește. Modelul listei a pierdut două câmpuri și verificările lor.
2. **Un `Store` avea un singur waker**, iar o stare urmărită de mai multe ferestre are nevoie de
   câte unul. **Acum există `Store::add_waker(wake) -> Subscription`**, scos când abonarea e
   scăpată.
3. **Efectele rulează doar când s-a mișcat generația:** o cerere („listează din nou”) trebuie
   deci să scrie ceva urmărit (o versiune `Tracked`). E corect (nimic nu rulează degeaba), dar
   trebuie știut; e scris în rețetă.
4. **O ieșire „o singură dată”** (un text de copiat, nodurile date unei componente) e un
   `Tracked` urmărit de vedere cu un `Seen`. Merge fără API nou.
5. Mărunt: tipurile ajunse vizibile prin model cer `Debug` (lint-ul). Modulul `application`
   e privat crate-ului, deci problema nu apare.

*Cifrele:* build-ul n-a crescut (mutările nu adaugă crate-uri; aplicația refăcută după o
atingere în domeniul Profiler-ului: 17 s → 16 s). În module, `work-census` dă canale 70 → 67,
`try_recv` 63 → 60, `work::run` 107 → 104.

*Pagina din ghid:* `docs/ui/recipes.md` → „A view and its model” (pașii, cu exemplul
pilotului); `docs/ui/components/deferred.md` spune că e un `Pending`.

*Poarta:* build-ul curat nu a crescut, iar modelul nu a ieșit mai greu de scris decât vederea
de azi: e mai scurt decât rețetele pe care le înlocuiește și se testează singur. **Se trece la
104m.**

*Lăsat:* starea înregistrării în curs (`recording.rs`) trece pe un model cu `add_waker` la
104o, odată cu firele care dorm (înregistratorul are un fir propriu care ia probe și doarme).

**104m — Făcut (2026-12-01).** `keep-awake`, întreg:
- **Familia:** `power` → `keep-awake/domain`, `power-system` → `keep-awake/infra` (`git mv`, numele
  pachetelor neschimbate), scos din `[module_infra.owned]`; `domain/clippy.toml` scris de
  `cargo xtask modules`.
- **Firele:** supravegherea „cât rulează ceva” ținea un fir al grupului `keep-awake` care dormea
  5 s între două priviri, cât timp era ales modul acesta. Acum o privire rulează pe loc și apoi
  la fiecare 5 s pe ceasul comun (`work::every`, păstrat într-un `Deadline` scăpat când se
  schimbă modul). **Corectat:** firul grupului `keep-awake` nu mai doarme într-o buclă, dar
  rămâne în viață între două priviri (un fir de grup se stinge după `IDLE` = 30 s, iar privirile
  vin la 5 s): așteaptă un job, nu doarme, iar firul `timers` e cel comun al procesului.
  Numărul de fire în modul acesta nu scade încă: scade la 104o, când toate buclele de ceas ale
  modulelor trec pe același `timers`, iar privirile pot merge pe un grup comun al termenelor
  (`timers-run`). Comportamentul e același: prima
  privire pe loc, aceeași generație care oprește un mod vechi, același lacăt cu schimbarea
  modului. `sleeps.txt` a scăzut cu o intrare.
- **Model:** nu e nevoie de unul. Vederile modulului (butonul, bara de stare, ecranul) citesc
  ținerea din memorie și nu așteaptă nimic de la un fir. Un `Store` ar fi adăugat cod fără
  niciun câștig; regula „un model unde e stare care așteaptă” e respectată.
- **Teste:** cele de azi trec; nou: o privire a unui mod mai vechi nu face nimic, una a modului
  de acum ia ținerea cât rulează ceva.
- **Măsura:** rândurile `!` 27 → 25. Firele în S1: neschimbate, pentru că modul implicit nu e
  „cât rulează ceva”. Cu modul acela ales, firul grupului `keep-awake` nu mai e blocat într-un
  `sleep`, dar trăiește (vezi mai sus).

### Faza 4 — firele din module, pe un singur drum

Mecanice, pe grup de module, fiecare commit cu id-ul și grupul: `104n(vcs): …`.

| Id | Ce se schimbă | Unde | Test | Măsoară | Risc și întoarcere |
|---|---|---|---|---|---|
| **104n** | Rețetele de mână → `Pending` / `work::start`: canal + waker + `try_recv` scos din modulele care nu trec încă pe un model (63 de `try_recv` în module). Prioritatea potrivită (`Background` unde nu așteaptă nimeni: `folder-sizes`, `index-memory`, `history-usage`…) și `Cancel`-ul proiectului unde lipsește. Aliasurile de waker → `kernel::Wake`. Cele două `Runtime` ale bazelor de date peste `Runner`. | pe grupuri: `vcs`, `project`, `database`, `viewers`, `editing`, `ai`, `system`, `diagrams`, `http`, `terminal` | testele modulelor trec neschimbate; unde lipsea: un test pentru rezultatul vechi aruncat | `work-census` după fiecare grup | un rezultat luat într-un alt moment al poll-ului: comportamentul lui `Pending` e cel de azi. Revert pe grup |
| **104o** | Fire care dorm → ceasul comun: `git-status` (`QUIET`), `remote-pending`, `sleep-watch`, `agent-follow`, `terminal-measure`, `terminal-start`, `db-idle`, `db-console-idle`, `remote-idle`, `remote-retry`; așteptările cu pas mic din `language-servers` → o condiție semnalată (sau un termen), nu un `sleep` în buclă. | modulele numite | fiecare cu ceas de mână: liniștea respectată, ultimul câștigă | fire în S2 / S3 înainte / după; `sleeps.txt` scade | o liniște mai scurtă sau mai lungă schimbă când apare un rezultat: valorile `QUIET` rămân aceleași. Revert pe modul |
| **104p** | Bugetul aplicat: plafonul pe proces pornit, limitele pe nume așezate din cifrele de la 104d. Verificările 4.1 devin obligatorii. | `kernel/src/work.rs`, `xtask` | plafonul ține sub încărcare (multe joburi pe multe nume); fiecare grup își păstrează un fir | vârful firelor în S3; tastă → cadru sub încărcare | un grup înfometat: dreptul la un fir și prioritatea interactivă; bugetul e o constantă, întoarsă într-un rând |

**104n — Făcut, pe grupuri (2026-12-01).** Doar modulele care nu primesc un model al lor
(cele 13 mari îl primesc la 104s–104y: rețetele lor se rescriu atunci o singură dată, nu de
două ori). Unde rețeta are un sens al ei, păstrat:
- **`kernel::work::Pending`** primește `start_work(Work, job)` (grupul, prioritatea, anularea
  celui care îl ține) și `finished()` (rezultatul, sau „s-a oprit fără”, ca o vedere să spună
  de ce, cum spunea).
- **`104n(viewers)`:**
  - `viewer-image`: decodarea pe `Pending` (ultima cerere câștigă; „the decoder stopped” păstrat
    prin `finished`); grupul static propriu `DECODES` scos: grupul cu nume `image-decode`, cu
    limita lui de 2 declarată (`work::limit`). **Salvarea rămâne pe canalul ei:** la închiderea
    vederii, scrierea e așteptată până la capăt (`Drop` cu `SAVE_WAIT`), ca o ieșire să nu
    taie o salvare. `Pending` nu face asta, și nici nu trebuie.
  - `viewer-charts`: pregătirea graficului, exportul și citirea documentului pe `Pending`;
    cele două grupuri statice (`PREPARE`, `READ`, amândouă cu același nume) devin grupul cu
    nume `chart-prepare` cu limita de 2 declarată; waker-ul împărțit printr-un lacăt scos.
  - Măsura (în module): canale 67 → 63, `try_recv` 60 → 56, `Pool::new` 26 → 23.
- **`104n(editing)`:**
  - `refactoring`: cele patru căutări (redenumire, utilizări, semnătură, mutare) și verificarea
    conflictelor unei redenumiri pe `Pending`. O căutare nouă o înlocuiește pe cea veche (care
    se oprește singură, ca înainte), iar una încheiată fără rezultat arată o listă goală, ca
    înainte.
  - `compare`: diferențele pe `Pending`; locul waker-ului împărțit printr-un lacăt (`WakerSlot`) a
    dispărut. **Reparat pe drum:** un diff care s-ar fi oprit (panică) lăsa vederea „în lucru” la
    nesfârșit; acum așteptarea se încheie.
- **`104n(project)`:**
  - `project-tree`: căutarea de fișiere și foldere pe `Pending`; grupul ei propriu (un
    `Pool::new` ținut în vedere, cu generația lui atomică) devine grupul cu nume `tree-search`,
    cu limita de 1 declarată. Un text nou o depășește pe cel care așteaptă, ca înainte.
  - `folder-sizes`: citirea măsurii păstrate și măsurarea pe `Pending`; progresul măsurării (ce
    arată vederea) rămâne lângă ea; „oprit fără rezultat” se poartă ca înainte (măsurat din nou,
    sau „necitibil”).
  - **Rămâne pe canal, cu motiv:** lipirea din arbore (`operations.rs`) trimite un șir de
    evenimente de progres, nu un singur rezultat. Ea e un `Inbox` când arborele primește un
    model, nu un `Pending`.
- **`104n(diagrams, insight, database, ai)`:**
  - `diagrams`: diagrama de clase pe `Pending`. Una oprită fără rezultat se arată „negăsită”,
    ca înainte.
  - `canvas`: graful de dependențe pe `Pending`; locul waker-ului cu lacăt a dispărut. **Reparat
    pe drum:** un graf care nu se putea face (niciunul pentru fișier) lăsa vederea „în lucru” la
    nesfârșit.
  - `structure`: căutarea utilizărilor pe `Pending`; grupul ei, făcut câte unul pe panou, devine
    grupul cu nume `usages` (2 fire, pentru panourile tuturor ferestrelor).
  - `database-diagram`: citirea structurii (cu progresul ei) și aranjarea pe `Pending`.
  - `agent-chat`: pornirea agentului pe `Pending`.
- **Rămân pe canal, cu motivul lor** (nu sunt rețeta „un rezultat”):
  - `diagram-web`: un șir de rezultate (`while let`);
  - `log-viewer`: o conversație cerere / răspuns cu firul de citire, cât e deschis log-ul;
  - `profiler/infra`: canalul de oprire al înregistratorului, în bucla firului lui;
  - `viewer-image`: salvarea, așteptată la închidere;
  - `project-tree`: lipirea, un șir de evenimente de progres.
- **Măsura după 104n** (în module): canale 70 → 50, `try_recv` 63 → 41, `Pool::new` 26 → 21.
  Restul e al celor 13 module mari (104s–104y), și se rescrie odată cu modelele lor.

**104n — Lăsat.** Limitele pe nume pentru grupurile modulelor mari, aliasurile de waker
(`type Wake` locale) și cele două `Runtime` ale bazelor de date pe `Runner` merg odată cu
modelele lor (104s–104y), ca să nu fie scrise de două ori.

**104o — Făcut, pe grupuri (2026-12-01).** Fiecare buclă mutată pe ceasul comun își scoate
termenul la oprirea modulului (`deactivate`), cu un test că după oprire nu mai rămâne niciun
termen (cerut de utilizator: un modul oprit din „Aplică acum” nu mai e chemat).
- **`104o(bucle de ceas)`:** patru fire proprii care dormeau între două priviri au dispărut:
  - `sleep-timer`: privirea la vederile adormibile, o dată pe minut, pe ceas (grupul
    `sleep-watch`, în fond). **N-avea deloc `deactivate`:** firul vechi trăia și după oprirea
    modulului, cât mai era nevoie de el; acum are.
  - `agent-sessions`: citirea listelor agenților la 2 s, cât e ceva urmărit (grupul
    `agent-follow`, în fond); `forget_all` (al lui `deactivate`) scoate termenul.
  - `terminal-panel`: măsurarea a ce ține fiecare sesiune (la 10 s, cât e cerută; arborii de
    procese păstrați între măsuri) și trezirea ferestrelor terminalelor care pornesc (la 1 s,
    cât pornește vreunul); `deactivate` nou le scoate pe amândouă.
  - Listele: `threads.txt` și `sleeps.txt` au scăzut cu câte patru locuri.
- **`104o(liniști și termene)`:**
  - **`kernel`: `Pool::after(întârziere, prioritate, job)`**: un termen pe ceasul comun al cărui
    job merge pe un grup al celui care îl pune (al unui proiect: un proiect nu-l așteaptă pe
    altul), cu testul lui.
  - `vcs-git`: liniștea de dinaintea unei citiri a stării (`QUIET`, 300 ms) nu mai ține firul
    grupului proiectului într-un `sleep`: e un termen pe grup, scăpat cu proiectul.
  - `remote-projects`:
    - liniștea dinaintea recitirii listei de trimis, la fel, iar o cerere venită între timp
      programează următoarea;
    - curățarea sesiunilor inactive: un termen la cea mai veche, pe grupul proiectului, în loc
      de un job care dormea până atunci;
    - reîncercarea trimiterilor: un termen pe grupul `remote-retry` (același nume în Task
      Manager), în locul firului propriu care dormea până la un minut.
  - `viewer-markdown`: o a doua previzualizare a aceleiași imagini nu mai verifică la 50 ms
    dacă descărcarea s-a terminat: așteaptă un semnal. **Reparat pe drum:** o descărcare care
    panica lăsa adresa „în descărcare” pentru totdeauna, iar ceilalți așteptau la nesfârșit;
    acum o gardă o scoate oricum. Test nou: a doua așteaptă, apoi e trezită.
  - Listele: un fir propriu și cinci `sleep` mai puțin.

**104o — Lăsat, cu motiv.**
- **Bazele de date** (`database-console`: verificările și inactivitatea consolelor;
  `database-explorer`: scrierea aranjărilor, inactivitatea sesiunilor): își rulează așteptările
  prin `Runtime`-ul lor, cu un ceas al testelor. Trec pe ceasul comun la 104y, odată cu
  `Runner`, ca harness-ul lor să nu fie rescris de două ori.
- **Reîncercările din mijlocul unei operații remote** (`pool.rs`, `listing.rs`) și așteptarea
  permisiunilor (`permissions.rs`) sunt în interiorul unei operații pe un fir de lucru: le
  rescrie modelul remote (104w).
- **Serverele de limbaj** (`downloads.rs`, `install.rs`, `standby.rs`): așteaptă, în pași mici,
  ca un server să se oprească sau o stare să fie cunoscută. Cer un semnal în `lsp-client`, la
  104x.
- **OAuth** (`http-client/auth.rs`): ascultătorul de pe loopback e citit fără blocare, în pași
  mici, cu anularea verificată între ei; e felul obișnuit de a aștepta pe un socket cu
  anulare. Rămâne, și e privit din nou la 104u.
- **Înregistratorul Profiler-ului** (`profiler/infra`): un fir propriu, marcat, care ia probe la
  interval fix și vede oprirea în 25 ms. E rostul lui. `recording.rs` (starea înregistrării)
  rămâne pe starea lui: e înregistratorul însuși, citit din memorie, iar un model nu ar scoate
  niciun canal (al rezultatului e al infrastructurii), doar și-ar înlocui lista de waker-i.
- `relax`: un `sleep` doar pentru snapshot-uri (`#[cfg(feature = "snapshot")]`), care nu ajunge
  în aplicație.
- **Discuția despre Keep Awake și prioritate** (7b) a dus la treptele și felurile grupurilor
  de la 7c; privirile lui Keep Awake trec pe felul lor acolo.

**104p — Făcut (2026-12-01).** Grupurile, cum s-a cerut la 7c:
- **Cinci trepte de prioritate** (`kernel::work::Priority`: `Now`, `Soon`, `Normal`,
  `Background`, `Idle`), cinci cozi pe grup (`work/priority.rs`). Un job care a așteptat urcă o
  treaptă la fiecare `AGE_STEP` (2 s), deci niciunul nu așteaptă la nesfârșit. `Interactive` de
  azi e `Soon` (28 de locuri), cu aceeași ordine. **Prioritatea o spune modulul** în cerere
  (`Work::on(GRUP).priority(...)`); fără ea, o dă felul grupului.
- **Felul grupului** (`Kind::Operational`: `Soon`, „blocat” după 30 s; `Kind::Long`: `Normal`,
  niciodată „blocat”), declarat o dată (`work::kind(nume, Kind)`, `Pool::set_kind`). Declarate
  `Long` de modulele lor: `file-index`, `lsp-install`, `remote-download` / `remote-checksum` /
  `remote-measure`, `history-usage`, `folder-sizes`, `diagram-export`, `db-console`.
- **Paza grupurilor** (`work/guard.rs`): la 5 s pe ceasul comun, doar cât rulează vreun job (și
  fără să se numere pe ea însăși). Un job peste pragul grupului lui e spus o dată pe episod. Un
  grup ale cărui fire sunt toate blocate, cu joburi la coadă, primește un fir de rezervă (cel
  mult 2, în buget), dat înapoi când nu mai e niciunul blocat.
- **Paza lui `Now`:** un job `Now` peste 300 ms e spus o dată pe grup.
- **Un fir refuzat de sistem** cu grupul fără niciun fir: încercat din nou după 1 s (un termen
  pe grup) și spus.
- **Bugetul aplicat:** peste limită (24 aici) un grup nu mai pornește fire peste primul, iar
  joburile lui așteaptă firele pe care le are (fiecare grup își păstrează unul, deci nimic nu
  așteaptă la nesfârșit).
- **Ce se spune** trece printr-un singur `work::when_told(Told)`: buget depășit, job blocat (cu
  fir de rezervă: `warn`; fără: `info`), `Now` prea lung, fir refuzat. Aplicația le scrie în log.
- **Prioritatea sistemului** (`work/qos.rs`): `Background` / `Idle` pe clasele mai joase ale
  sistemului (QoS utility / background pe macOS, prioritatea firului sub normal pe Windows); pe
  Linux, neschimbat. Celelalte trepte rămân cum erau (implicitul sistemului): ridicarea lor se
  hotărăște din măsurători. Fără afinitate la nuclee.
- **Verificările de fire, `sleep` și stare împărțită (104f) sunt obligatorii:** unul în plus
  față de listă pică `check-deps`.
- **Teste:** cozile (urgența, ordinea, urcarea), clasele (cine e coborât, un fir care își
  urmează jobul), paza (un grup blocat e spus și primește un fir de rezervă, iar jobul din
  spate rulează; unul `Long` nu e niciodată „blocat”; un `Now` lung e spus). Toate testele din
  `kernel` trec de trei ori la rând.

**104p — Lăsat.**
- Task Manager-ul nu arată încă felul grupului și jobul cel mai lung: `work::pools()` le dă
  (`kind`, `running`, `running_for`, `spare`, `waiting` pe trepte), iar vederea le primește odată
  cu modelul ei (104t).
- Ridicarea claselor de sistem pentru `Now` / `Soon` se hotărăște după măsurătorile de
  tastă → cadru.

**104q — Făcut (2026-12-01).** Crate-urile unui singur modul au intrat în familia lui, câte un
commit pe familie (`104q(<familie>): …`, revert pe familie):
- `acp` → `ai/agent-chat/domain`, `acp-client` → `ai/agent-chat/infra`;
- `db-csv`, `db-protocol`, `db-mysql`, `db-postgres`, `db-sqlite` → `infra/` al driverului lor;
- `http-transport`, `http-scripts` → `http/http-client/infra/<crate>`;
- `mcp-transport` → `ai/mcp-server/infra`;
- `remote-ftp`, `remote-sftp` → `project/remote-projects/infra/<crate>`;
- `pty` → `terminal/panel/infra`, `git` → `vcs/git/infra`;
- `data-tables` → `viewers/charts/domain`; `diagram-text`, `tex` → `viewers/markdown/domain/<crate>`,
  `web-fetch` → `viewers/markdown/infra`.

Uneltele primesc și mai multe crate-uri sub `domain/` / `infra/` (folderul cu numele pachetului):
straturile din `architecture.toml`, familia (`families.rs`), numele folderelor, `clippy.toml`
scris de `cargo xtask modules`, regula `lib.rs` (doar crate-ul modulului). Intrările lor din
`module_infra.owned` au plecat: le acoperă familia. Ce aveau adaptoarele mutate de dinainte (5
`sleep`-uri în `pty`, stare împărțită în `pty`, `acp-client`, `db-protocol`, `db-postgres`,
`remote-*`) e trecut în listele 104f (doar scad): până acum nu cădeau sub regula modulelor.
Lista „un singur modul” a lui `check-deps`: 25 → 7 (cele împărțite, 104r).

**104q — Lăsat.**
- Testele lui `database-explorer` și `database-console` rulează pe driverele reale (SQLite, CSV,
  PostgreSQL, MySQL, protocolul) ca dependențe de dezvoltare: rămân (cod de test, niciodată
  livrat); scoaterea unui driver din `modules.toml` nu le atinge.
- Build după fiecare familie: doar pe starea finală (mutările nu depind una de alta; un
  `worktree` cu `target/` al lui ar fi cerut zeci de GB pe un disc aproape plin).

**104r — Făcut (2026-12-01).** Ce împart modulele unui grup e în `<grup>/shared/`, câte un
commit pe crate: `agent-files` → `ai/shared/` (agenții Claude și Cline), `diagram-model` →
`diagrams/shared/` (editorul și fișierele de diagrame; testele editorului citesc diagrama de
probă de acolo), `stylesheet` → `languages/shared/` (CSS, HTML, PHP). `agent-files` a ieșit din
`module_infra.owned`. Lista „un singur modul / din afara familiei” a lui `check-deps` e goală.

**104r — Lăsat.** `http-requests` și `http-environments` rămân în zona gazdei: le folosesc două
grupuri (`languages/http` și `http/http-client`), deci nu sunt ale unui singur grup.

**104s — Făcut (2026-12-01).** `local-history`, primul serviciu de proiect pe `Shared<M>`:
- **Familia:** `history` → `local-history/domain`, `history-fs` → `local-history/infra` (din
  `module_infra.owned` au plecat; aplicația folosește `history-fs` doar în instantaneele ei).
- **Modelul** `application::Versions`, unul pe proiect (`Shared`, ținut în `PerProject` cât e
  deschis proiectul): fișierele arătate de vreo vedere, lista fiecăruia și hash-ul fișierului.
  Vederile trimit `Watch` / `Unwatch` (la `Drop`, prin inbox), iar `Reload` la comanda lor.
  **Evenimente → mesaje → vederi:** serviciul, după ce a păstrat o versiune pe firul lui, trimite
  `Kept` prin inbox; vederile care arată fișierul își recitesc lista singure (înainte trebuia
  apăsat `r`). Toate citirile cerute se fac într-un singur job (`("read", cereri)`: una mai nouă o
  înlocuiește pe cea neîncepută și o aruncă pe cea venită târziu). Un fișier pe care nu-l mai
  arată nicio vedere e eliberat.
- **Vederea** nu mai are canal și waker ale ei: citește lista din model după ștampilă (`Seen`),
  e trezită prin `Shared::add_waker` (nou: mai multe vederi pe același model). Fără proiect
  (instantaneele), își face modelul ei.
- **„Revert” nu mai citește pe firul UI:** versiunea e citită pe `Deferred`, ca o comparație (un
  click nu citește nimic).
- **Teste:** modelul pe `Manual` (citit o dată, recitit la `Kept`, niciun job pentru alt fișier,
  eliberat la ultima vedere; două vederi pe un fișier), drumul întreg (o salvare ajunge la lista
  arătată fără cerere; proiectul închis, modelul plecat), `add_waker` (trezit până la renunțare),
  „Revert” în fundal.

**104s — Lăsat.** Folosirea pe disc din setări (`history-usage`) rămâne un job de o dată pe grupul
ei (`Kind::Long`): nu e stare pe care s-o citească o vedere în timp.

**104t — Făcut (2026-12-01).** `task-manager`, vederea care se schimbă la fiecare secundă:
- **Modelul** `application::Listing` (un `Store` al fiecărei vederi): privirea arătată (`Look`:
  cadrul și numărul lui), ce a ales vederea (`ViewState`: sortare, filtru, grupuri strânse,
  gruparea, părțile deschise) și pauza (în pauză, ultima privire venită așteaptă și e arătată la
  reluare). Vederea nu mai ține `frame`, `generation`, `paused`, `pending`, `state`,
  `state_generation` și `model`: le citește din model (`frame()`, `state()`) și le schimbă prin
  mesaje (`Sort`, `Filter`, `Fold`, `Expand`, `Group`, `Pause`, `Look`, iar scenariile de probă
  prin `State`), luate pe loc (`tell`).
- **Lista pe `Derived`:** `ViewModel` e făcut din ștampilele privirii și ale alegerii, doar când
  una se mișcă (testul vechi „aceeași privire și stare: același model” trece neschimbat). O
  alegere care nu schimbă nimic (același filtru, aceeași grupare) nu mișcă nicio ștampilă.
  `Derived::last()` e nou: citirea din `&self` a ce s-a făcut ultima dată (textul unui rând,
  numărul de potriviri).
- **Grupurile de lucru în Task Manager (lăsat de la 104p):** în detaliul unei părți, rândul unui fir
  care e grupul aplicației spune felul lui (lucru scurt / de lungă durată) și, cât lucrează, câte
  joburi rulează, cel mai lung de câte secunde și câte așteaptă (`work::pools()`, din memorie, o
  dată pe privire, doar cât se vede detaliul).
- **Teste:** modelul (pauza ține ultima privire; o alegere mișcă doar starea; una fără efect nu
  mișcă nimic; sortarea întoarsă; deschis / închis), `Derived::last`, rândul unui grup; toate
  cele 106 ale vederii trec pe model.

**104t — Lăsat.**
- **Familia:** `task-manager` nu are nimic al lui în afara crate-ului (`process-stats` e al mai
  multor module). Modelul listei (`model/`) folosește textele (`i18n`) și filtrul din `ui-kit`,
  deci nu e domeniu pur: rămâne în crate.
- Cele 6 `Arc<Mutex>`: istoria valorilor, scrisă de firul colectorului și citită de vederi (și
  widget). Firul colectorului rămâne (unul pentru toate vederile, cu motiv), deci și ele.

**104u — Făcut (2026-12-01).** `http-client`:
- **Modelul** `application::RunList`: rulările proiectului (numerotate, cele mai vechi peste 50
  lăsate), mediul ales pentru fiecare fișier, rularea abia pornită (de arătat) și **bugetul de
  memorie al răspunsurilor**, aplicat la sfârșitul fiecăreia (`Ended`: corpurile cele mai vechi
  lăsate în fișierele lor peste 64 MB, apoi JSON-ul citit al celor fără fișier). Orice schimbare
  e un mesaj (`Begun`, `Ended`, `Removed`, `ClearedFinished`, `Revealed`, `Environment`); unul
  care nu schimbă nimic nu mișcă generația. Generația pe care o urmează vederile e a magazinului
  (plus ce cere o rulare aplicației).
- **De ce sub lacătul lui `Runs`, nu `Shared`:** o rulare începe și se termină pe workerul ei, iar
  pasul următor dintr-un lanț citește acolo răspunsurile de dinainte (`latest`). Un magazin al
  firului UI le-ar arăta doar după o golire pe firul UI și ar rupe lanțurile. Așa că magazinul
  stă sub lacătul lui `Runs`: mesajul e aplicat pe loc, iar cei care urmăresc sunt treziți după
  ce lacătul e lăsat.
- **Bara** citește numele mediilor pe `Pending` (fără `Arc<Mutex>`, luate la poll).
- **Teste:** modelul (numerotare și cele mai vechi lăsate, bugetul pe corpuri salvate, bugetul pe
  JSON, nimic schimbat → nicio generație). Cele două teste vechi ale bugetului scriau direct
  starea: au trecut pe mesaje, cu aceleași așteptări.

**104u — Lăsat, cu motiv.**
- `collection_view.fresh`, `chain_view.fresh`, `env_view.deleting`: răspunsuri date de închiderea
  unui `WithHost`, rulată de aplicație pe firul UI, nu de un worker. Un loc pe care vederea îl
  citește la poll e forma lor (rămân în listă).
- `auth`: un lacăt pe cheie, ca două rulări care cer același token să nu-l ceară de două ori. E
  pentru joburi, chiar asta e treaba lui.
- Cookie-urile, `client.global` și antetele globale rămân sub lacătele lor: le scriu scripturile
  rulărilor pe workerii lor.

**104v — Făcut (2026-12-01).** `vcs-git`, în trei commit-uri:
- **`104v(changes)`: schimbările din arborele de lucru pe un model** (`application::ChangeSet`,
  un `Shared` pe proiect). Fișierele și operația citite ultima dată, ce cere o citire (salvări,
  `HEAD`, schimbările altora de verificat), loturile care țin citirile, fișierele în rezolvare.
  Totul ajunge ca mesaj prin inbox (evenimentele proiectului vin de unde se întâmplă), iar
  poll-ul serviciului le aplică pe firul UI. **Nu mai e niciun `Mutex` scris de pe fir.**
  `Changes` își păstrează metodele, deci callerii nu se schimbă. Citirea așteaptă liniștea de
  300 ms cu **`Effects::start_after`** (nou în cadru, cu `Later`: întârzierea și lucrarea), apoi
  ia tot ce s-a cerut până atunci: una pe rând, iar una cerută între timp vine după. **Cadrul:**
  magazinul ține termenul unei lucrări în așteptare (înlocuită, nu mai pornește), iar
  `Runner::after` merge pe ceasul procesului pentru grupuri și pe ceasul lui la `Manual` (îl mută
  testul).
- **`104v(log)`:** cele patru citiri ale vederii de log (o pagină, detaliile commit-urilor alese,
  listele filtrelor, căile potrivite) pe `Pending`, în loc de câte un canal, un steag de anulare
  și un waker dat de mână.
- **`104v(views)`:** vederea de commit (starea, Amend, diff-ul, commit-ul) și cele patru
  dialoguri (comutare, stash, referință, conflicte) pe `Pending`. Un dialog nu poate fi închis
  cât lucrează, deci renunțarea la `Pending` la închidere nu oprește o operație pornită.
- **Teste:** modelul pe ceasul de test (cererile apropiate citite o dată după liniște; un lot
  ține citirile, unul neterminat le lasă; fișierele ignorate nu citesc nimic; fără depozit,
  nimic), liniștea magazinului, lucrarea întârziată a lui `Manual`. Testele serviciului fac poll
  ca aplicația. Toate cele 188 ale modulului trec de două ori la rând.

**104v — Lăsat, cu motiv.**
- `act_rx` din vederea de commit rămâne canal. Emițătorul trece prin confirmarea gazdei, iar un
  „nu” îl aruncă: vederea află așa că nu s-a făcut nimic. E forma unui răspuns care poate fi
  refuzat (ca `mcp::Reply`), nu un rezultat de worker.
- **Modelele lui `LogView` (66 de câmpuri) și `CommitView` (54):** starea lor (filtre, pagini,
  selecție) e a firului UI. Niciun worker nu o mai scrie (rezultatele vin prin `Pending`) și nu e
  împărțită cu alte părți. Mutarea ei într-un `Store` e o rearanjare mare a două vederi lungi,
  fără câștig de fire sau de memorie. Se face odată cu împărțirea lor pe fișiere (regula `lib`
  și lungimea fișierelor: `xtask/data/long-files.txt`), nu în pasul acesta. Modulul rămâne
  „în lucru” până atunci.

**104w — Făcut (2026-12-01).** `remote-projects`: cele șapte citiri cu un singur rezultat sunt
pe `Pending`, în loc de un canal și un waker date de mână fiecare:
- fișierele schimbate ale intervalului;
- secretul păstrat;
- salvarea conexiunii editate;
- folderele locale care completează calea tastată (o listă venită pentru un text care nu mai e
  tastat e lăsată, ca înainte);
- descărcarea copiei locale (oprită: anularea ei, iar așteptarea lăsată);
- proprietățile;
- citirea lor (trezește fereastra proiectului).

Testele așteaptă pe `is_busy`. Toate cele 120 trec de două ori la rând.

**104w — Lăsat, cu motiv.**
- **Fluxurile rămân canale:** sesiunea browserului de pe server (cereri și răspunsuri cât e
  deschis pasul), mesajele recenziei, progresul sumelor de control (fișier cu fișier) și al
  aplicării. Fiecare dă mai multe valori pe drum, deci nu e un singur rezultat.
- **Cozile de transfer** sunt deja `kernel::queue::SharedQueue` (pură, unește lucrul repetat).
  `transfers.rs` sunt workerii lor (I/O pe sesiunea modulului), cu firele lor de conexiune,
  păstrate cu motiv. Modelul sesiunii (`ConnectView` cu 57 de câmpuri, `ChangedFiles`) rămâne
  starea firului UI, pe care n-o mai scrie niciun worker: îl mut odată cu împărțirea vederii pe
  fișiere, ca la `vcs-git`.

**104x — Făcut (2026-12-01).** Aceeași rețetă, câte un commit pe modul:
- **`language-servers`:** așteptările prin sondare (o instalare din alt loc, serverele care se
  opresc: bucle de 10–50 ms cu `sleep`) trec pe un **semnal**. Clientul LSP are `Ending` (un
  `Condvar`: `client.ending().wait_until(termen)`, trezit chiar când se termină driverul), iar
  instalările care rulează au `INSTALL_ENDED` lângă `RUNNING`. `projects::wait_stopped` ia
  sfârșiturile sub lacăt și le așteaptă în afara lui. Rămân 2 `sleep`-uri: `wait_known`, al
  instantaneelor.
- **`agent-sessions`:** citirea sesiunilor din panou pe `Pending` (cu câte a cerut).
- **`indexing`:** construirea indexului de căi și căutarea pe `Pending`.
- **`viewer-markdown`:** imaginea exportată a unei diagrame pe `Pending`.
- **`terminal-panel`, `diagram-editor`:** nimic de trecut. Buclele terminalului sunt pe ceas
  (104o), iar `pty` e în `infra/` (104q). Ce are editorul de diagrame sunt fluxuri.

**104x — Lăsat, cu motiv.**
- **Fluxurile rămân canale:** potrivirile exacte ale căutării (vin pe loturi), miniaturile
  paletei, măștile plăcilor, cererile și răspunsurile browserului.
- **Hărțile pe cheie din `viewer-markdown`** (rezultatele joburilor, descărcările web, imaginile
  probate) au fiecare grupul ei, cu limite proprii (de pildă 2 fire de decodare), și tratează
  deja un worker dispărut. Pe `Pending` (grupuri cu nume) li s-ar schimba limitele.
- **Construirea aranjării** ține și ce a cerut, iar un job care a cedat îi lasă cache-urile din
  nou: are deja tratarea lui.
- **Modelele pe `reactive`:** niciunul dintre cele șase nu are o stare scrisă de un worker
  (rezultatele vin la poll), deci nu e nevoie de unul.

**104y — Făcut (2026-12-01).** `database-explorer` și `database-console`: **`Runtime` devine
portul `Runner`** al cadrului (`impl kernel::work::Runner for Runtime`, în ambele). Un model al
modulului pornit pe el (`Store::run_by(model, runtime)`) își rulează lucrul unde îl rulează și
modulul: pe grupul proiectului în aplicație, de mână în teste. Citește aceeași oră. O lucrare
anulată înainte să înceapă nu rulează. Una întârziată așteaptă pe ceasul grupului proiectului
în aplicație; un `Runtime` făcut de mână (testele) n-are ceas al lui, așa că o pune la coadă pe
loc și testul hotărăște când rulează. Teste: cele două roluri ca port (rulat unde spune testul,
cel anulat sărit, cel întârziat pus la coadă, ora).

**104y — Lăsat (și de ce).**
- **Modelele vederilor** (`DataView` cu 52 de câmpuri, `ProfileView` cu 55, `SourcesView`,
  `SchemaView`) și cele 23 de `Arc<Mutex>` ale celor două module (sesiunile, istoria,
  rezultatele, scrise de workerii lor) sunt cel mai mare rest al planului. Fiecare se face vedere
  cu vedere (`104y(console/profile): …`), pe `Runtime`-ul de acum ca `Runner`, deci cu testele lor
  conduse de mână ca până acum. N-au încăput în pasul acesta. Lista lor e cea din secțiunea 3
  (de pornit cu `xtask/data/shared-locks.txt`), iar modulele rămân „în lucru” în lista de la
  secțiunea 9 până atunci.

**104z — Făcut (2026-12-01).** Regulile devin obligatorii, cele scrise sunt la zi:
- **Familiile (4.3) obligatorii:** un modul care ia din afara familiei lui ceva ce nu e în zona
  gazdei pică `check-deps` (lista `!` era goală după 104r).
- **4.2 obligatorii, cu listele lor de pornire, care doar scad:**
  - `mpsc::channel` într-un modul (`xtask/data/channels.txt`, 30 în 23 de fișiere): un flux
    spune asta deasupra (`// a stream: …`), iar un rezultat unic e un `Pending`;
  - tipurile proprii de waker (`type Wake` / `type Waker`: `xtask/data/wake-aliases.txt`, 24):
    rămâne doar `kernel::Wake`.

  Teste pentru amândouă.
- **Regulile scrise (4.4):**
  - `performance.md`: „lucrul se programează într-un singur loc” (grupuri, felul lor, cele cinci
    trepte, ceasul, bugetul, paza; niciun fir, `sleep` sau canal fără motiv; o așteptare e un
    semnal) și „starea citită de desen e a firului interfeței”;
  - `modules.md`: forma unui modul (familia, `domain/` și `infra/` cu unul sau mai multe
    crate-uri, `<grup>/shared/`, zona gazdei);
  - `code.md`: `reactive` (modelul unei vederi, `Shared`, `Manual`; un store nu trece între
    module);
  - `docs/ui/recipes.md` („o vedere și modelul ei”, cu ce au lămurit 104s–104y) și
    `deferred.md` aduse la zi.
- **`README.md` al planurilor:** starea lui 104.

**104z(family) — Făcut (2026-12-01).** „B peste tot” (hotărârea 8.2), care fusese lăsată
greșit la 104z: fiecare dintre cele 82 de crate-uri de modul are acum `domain/` și `infra/`.
- **145 de crate-uri noi** (`<modul>-domain`, `<modul>-infra`), acolo unde lipseau. Fiecare
  spune ce va ține, iar acum e gol. `infra` depinde de domeniul familiei, iar crate-ul
  modulului le ia pe amândouă. `domain/clippy.toml` e scris de `cargo xtask modules`.
- **Obligatoriu în `check-deps`** (`families::incomplete`): un modul fără crate în `domain/`
  sau în `infra/` pică (unul sau mai multe sub ele, ca `infra/<crate>`, contează), cu test.
- **`cargo xtask new-module`** face modulul cu toată familia: cele trei crate-uri, membre și
  dependențe ale workspace-ului, cu test.
- **Build-ul curat** (`cargo build -p app`, debug, fără incremental, target separat),
  măsurat alternat pe HEAD și pe varianta nouă, pe aceeași mașină:

  | Rulare | HEAD (ceas / CPU) | cu familiile (ceas / CPU) |
  |---|---|---|
  | 1 | 124,3 s / 1087 s | 125,1 s / 1089 s (+0,6 %) |
  | 2 | 109,1 s / 1085 s | 110,3 s / 1087 s (+1,2 %) |

  Sub pragul de +5 % (8.6), deci poarta trece. O primă pereche neintercalată (121 s → 132 s)
  ieșise peste prag doar din zgomotul mașinii: CPU-ul era tot +1 %.

**104z(wakes), 104z(small) — Făcut (2026-12-01).** Lista din secțiunea 9, modul cu modul:
- **Tipurile proprii de waker:** 24 din 25 au trecut pe `kernel::Wake`. Rămâne `OnConnect` din
  explorer, care e un apel la deschiderea sesiunii, nu un waker (merge la 104y).
- **`kernel::WakeSlot`** (cu teste): ține waker-ul aflat abia la desen, împărțit cu workerii.
  Waker-ul se ia afară din lacăt, apoi se cheamă (lacătul doar îl mută). Îl folosesc acum
  `Pending` și șapte vederi care țineau un `Arc<Mutex<Option<Wake>>>` al lor. În
  `database-diagram`, trezirea se făcea chiar sub lacăt.
- **`Pending::wait(at_most)`:** o scriere așteptată când vederea se închide. Salvarea imaginii
  a trecut pe ea, de pe canalul ei.
- **`diagram-files`:** listarea și operațiile (diagramă nouă, folder nou, mutări) pe `Pending`;
  scrierile pe `start_kept`.
- **`Reply::channel` → `Reply::waited`** (`mcp`): e răspunsul care poate fi refuzat, nu un canal.
- **Fluxurile și starea împărțită care rămân**, fiecare cu motivul deasupra (`// a stream:`,
  `// shared with workers:`, `// own thread:`) și scoase din liste:
  - cititorul log-ului;
  - inbox-ul lui `diagram-web`;
  - progresul lipirii, ce aud evenimentele arborelui și loturile listării lui;
  - cache-ul mediilor HTTP, notițele Postgres, firul detectării PHP.
- **67 de module trec în `done`** în secțiunea 9, după gate-ul pasului.

**Rămân „în lucru”** (11), cu ce le lipsește:

**104z(mid) — Făcut (2026-12-01).** Modulele de mijloc, după aceeași regulă:
- **`Pending::start_on((&pool, priority), job)`** (cu test): un rezultat pe un pool propriu al
  modulului, care își păstrează limita.
- **`diagram-editor`:** citirea fișierului și exportul pe `Pending` (exportul pe `start_kept`).
  Waker-ul vederii și al plăcilor e pe `WakeSlot`. Plăcile și miniaturile sunt fluxuri marcate.
- **`indexing`:** indexul de căi nu mai împarte cu evenimentele un lacăt pe starea lui:
  - ce spun evenimentele („s-a schimbat”, „de la zero”) sunt două flag-uri, luate la
    următoarea citire;
  - indexul simbolurilor e tipul contractului `ProjectIndex`;
  - coada indexului are un fir propriu, cu motiv.
- **`language-servers`:** „Add a server” pe `Pending` (scrierea pe `start_kept`). Descărcările
  își păstrează firul propriu, acum marcat cu motivul: una durează minute, iar pe un pool ar
  aștepta la coadă după limita lui, ceea ce s-ar vedea. Încercat și întors: sub gate, testele
  descărcărilor așteptau una după alta.
- **`terminal-panel`:**
  - trezirea amânată a ferestrei e pe ceasul procesului (`work::after`, anulată odată cu
    sesiunea), fără fir propriu, canal sau `sleep`;
  - așteptarea rândurilor „pe drum” e un `Condvar`, nu o buclă cu pauze;
  - starea cititorului PTY e marcată.
- **`viewer-markdown`:** rezultatele joburilor, mărimile și pixelii imaginilor, descărcările de
  pe web și scrierile pe `Pending`, pe pool-urile modulului (`start_on`). Sistemele de text
  împărțite sunt marcate.

**Lăsate în liste, cu motiv:**
- `wait_known` din `language-servers`: așteaptă doar pentru instantanee;
- cele 5 pauze ale PTY-ului (citiri cu `WouldBlock`, liniștea după ieșire, perioada de grație
  la închidere, așteptarea unui `ESC[3J` scris separat, încercările copierii): pacing de I/O pe
  firele lui, nu așteptarea unui sfârșit;
- construirea aranjării Markdown: își duce cache-urile cu jobul, iar un job anulat le-ar pierde;
- verificarea imaginilor (o dată la 2 s): trezește doar dacă s-a schimbat ceva, pe când un
  `Pending` ar trezi la fiecare privire;
- `relax` (pauza cârligului de instantaneu), `database-csv` (reîncercarea redenumirii pe
  Windows), `database-mysql` (semnalul `oneshot` al driverului).

**`database-external`, `agent-chat`:**
- ultimele cuvinte ale driverului extern (sfârșitul ieșirii lui de erori, ieșirea procesului)
  sunt așteptate pe un `Condvar` și pe `process::wait_for`, nu în bucle cu `sleep`;
- la `agent-chat`, starea protocolului e corectă cum e: vederea doar golește evenimentele (ca
  dintr-un inbox) și e trezită după ce lacătul e lăsat. E marcată cu motivul.

**104v(log) — Făcut (2026-12-01).** Modelele vederilor lui `vcs-git`:
- **`application::History`:** istoria log-ului e un model ținut în `Store`-ul lui `LogView`. Are
  paginile citite pe rând pe `git-log` (graful dus de la o pagină la alta), „complet” și pagina
  cerută. Una cerută de două ori cât se citește e citită o dată, iar o pagină pentru o sursă de
  dinainte (alt filtru, alt fișier, „Refresh”) e lăsată. Are 3 teste pe `Manual`, iar cele 195
  de teste ale modulului trec neschimbate.
- **`CommitView` nu primește un model:** fiecare așteptare a lui e un singur rezultat pe
  `Pending` (starea fișierelor, diff-ul, mesajul amend-ului, commit-ul). Pe lângă ele e
  răspunsul gazdei la o întrebare, care poate fi refuzat (`act_rx`). Niciun worker nu scrie
  starea pe care o citește desenul. Un `Store` doar le-ar împacheta, fără niciun câștig.
  Regula (`code.md`) cere `Pending` pentru un rezultat singur.
- **`Store::default()`** (cu test), ca o vedere făcută cu `Default` să-și poată ține store-ul.
- **Regula canalelor** primește și semnul `// a reply:`, cu test: un răspuns pe care un „nu” îl
  aruncă e altceva decât un flux. Așa sunt marcate răspunsurile lui `CommitView`.

**104w(threads) — Făcut (2026-12-01).** `remote-projects`, ce rămăsese:
- **Măsurarea folderelor și aplicarea proprietăților:** rezultatul final e pe `Pending`, pe
  `start_kept`, pentru că activitatea lor din Task Manager trebuie încheiată și dacă fereastra
  se închide. Progresul de pe drum rămâne împărțit, marcat.
- **Verificarea permisiunilor** așteaptă să se termine transferurile pe un `Condvar` (contorul
  scade sub lacătul lui, deci nicio terminare nu e ratată), nu într-o buclă cu pauze de 100 ms.
- **Marcate cu motivul:**
  - fluxurile: browserul asistentului, sumele de control, mesajele recenziei, joburile
    sesiunii;
  - răspunsul contractului `fetch` (`// a reply:`);
  - firele de conexiune și ale cozilor;
  - starea scrisă de callback-urile TLS și SSH.
- **`ConnectView` și `ChangedFiles` nu primesc un model:** fiecare citire a lor e un `Pending`
  (104w), iar niciun worker nu scrie ce citește desenul. Același motiv ca la `CommitView`.
- **Rămân în liste:** cele două pauze de reîncercare (`pool.rs`, `listing.rs`), pe un worker,
  între încercările unei conexiuni.

**104y(locks) — Făcut (2026-12-01).** Cele 23 de lacăte ale bazelor de date:
- **`kernel::Slot<T>`** (cu teste): o valoare pusă de cine răspunde (un modal deschis de altă
  vedere, un job, callback-ul gazdei) și luată o singură dată de cine a întrebat, la poll-ul
  lui. Înlocuiește `Once` din consolă și cele cinci `Arc<Mutex<Option<T>>>` de răspuns din
  explorer (previzualizarea, structura, parolele păstrate), apoi exportul profilului și ordinea
  locală a rezultatelor.
- **Waker-ele** ferestrei și ale vederii explorer-ului sunt pe `WakeSlot`.
- **Pe ceasul procesului, nu în bucle cu `sleep`:**
  - închiderea sesiunilor (explorer) și a conexiunilor (consolă) neatinse: un termen pentru
    următoarea, care o stabilește pe cea de după;
  - scrierea aranjărilor grilelor, amânată de fiecare schimbare. Pe runtime-ul condus de test
    (fără ceas) e pusă o singură dată la coadă: scrie ce e cel mai nou.
- **Starea de serviciu, marcată cu motivul:** fișierele și aranjările sesiunilor,
  tranzacțiile consolelor, catalogul, testul conexiunii, numele și fișierul diagramei, lista
  consolelor și scrierile ei, textele căutării, conexiunea schemei.
- **Vederile mari** (`DataView`, `ProfileView`, `SourcesView`, `SchemaView`) nu primesc un
  model: fiecare așteptare a lor e un singur rezultat (`Slot` sau `Pending`, pe `Runtime`-ul
  lor). Același motiv ca la `CommitView` și `ConnectView`.
- **Lăsate în liste:**
  - `OnConnect` din explorer: un apel la deschiderea sesiunii, nu un waker;
  - coada verificărilor din consolă: așteaptă pe ceasul runtime-ului ei. Pe cel condus de
    test, un termen „acum” s-ar învârti la nesfârșit.

**104v(commit) — Făcut (2026-12-01), după regula 7e.** `CommitView` pe modelul lui,
`application::Staging`:
- **Ce ține modelul:** ramura, fișierele, fișierul arătat și diff-ul lui (un `Arc`, desenat fără
  copie), rezultatul ultimei acțiuni, amend-ul, mesajul pe care îl cere câmpul, întrebarea în
  curs.
- **Joburile sunt efectele lui:** starea și diff-ul pe `git-status`; scrierile (stage, unstage,
  hunk, reset, commit) pe `git-commit`, cu `start_kept`.
- **Vederea ține doar ce cere desenul:** dreptunghiurile, hover-ul, scroll-ul, câmpul
  mesajului, selecția multiplă a rândurilor.
- **`Effects::start_kept`** (în `reactive`, cu test): o scriere pe care nici închiderea
  store-ului, nici o versiune mai nouă nu o anulează.
- **`Answer`:** răspunsul gazdei, legat de inbox-ul modelului. „Da” trimite jobul; un „nu” sau
  o fereastră închisă îi spune modelului că nu s-a făcut nimic. Canalul `act_rx` a dispărut.
- **Teste:** 4 ale modelului pe `Manual` (starea și primul fișier, un job și citirea de după,
  „nu”, amend și commit). Testele vederii pornesc prin mesajele modelului (`with_files`,
  `with_diff`, `edit_files`). Toate cele 199 trec.

**104w(connect, review, properties) — Făcut (2026-12-01), după regula 7e.** Trei vederi din
`remote-projects` pe modelul lor, după rețeta din 9b:
- **`ConnectView` → `Wizard`:**
  - în model: pasul, alegerile formularului, starea, amprenta, sesiunea de navigare (pe
    pool-ul `remote-browse`, `Kind::Long`; cererile sunt un flux, răspunsurile vin în inbox),
    arborele și excluderile, conexiunea editată, descărcarea, salvarea, parola păstrată,
    folderele locale;
  - modelul e împărțit pe `form`, `browse`, `steps`, sub limita fișierelor;
  - vederea a rămas cu 21 de câmpuri de desen;
  - 4 teste ale modelului.
- **`TransferReview` → `Review`:**
  - în model: faza, schimbările cu bifele și partea aleasă, contoarele și oprirea;
  - compararea și aplicarea sunt efectele lui (aplicarea pe `start_kept`);
  - 2 teste.
- **`PropertiesView` → `PropertiesEdit`:**
  - în model: ce s-a citit, permisiunile editate, contul ales, măsurarea, aplicarea (o
    operație în Task Manager, scrisă până la capăt), ce spune la final;
  - câmpul octal rămâne controlul vederii și ia textul din model la fiecare schimbare;
  - 2 teste.
- Testele vechi ale vederilor pornesc acum prin mesajele modelelor (`seed`, o sesiune falsă).
  Cele 128 de teste ale modulului trec.

**104w(connect, review, properties) — Lăsat (rezolvat la 104(services), 2026-12-02):** sumele de
control au modelul `ChecksumsRun` (`86b8c56b`); sesiunea publică în `SessionShown`, pe care îl citesc
`PendingList`, `TransferLog` și `ChangedFiles` (`b8c0af66`). Ce se scria atunci:
- **Sumele de control** (partea `Checksums` din tab-ul Checksum) au rămas o parte a vederii, cu
  fluxul lor marcat (un rând pe rând). Sunt candidatul următor pentru propriul model, ca restul
  dialogului.
- **Serviciul sesiunii** (`session::State`, 2886 de linii: motorul de sincronizare) are workeri
  care lucrează în paralel pe manifest, conflicte și cozi.
  - *Hotărât:* rescris pe mesaje, i s-ar schimba comportamentul. Primește deci un model `Shared`
    pe care îl alimentează el: jurnalul, ce e de trimis, ce se trimite, conflictele.
  - Vederile (`PendingList`, `TransferLog`, `ChangedFiles`) citesc acel model, iar motorul își
    păstrează sincronizarea internă, cu motivul scris.
  - Se face după vederile celorlalte module, care nu depind de un serviciu.

**104(views) folder-sizes, indexing — Făcut (2026-12-01), după regula 7e:**
- **`SizesView` → `Sizes`:**
  - în model: folderul, măsurătoarea arătată (cea păstrată, citită întâi, sau măsurată din
    nou), progresul, folderele în care s-a intrat (păstrate după nume la o măsurătoare nouă);
  - citirea și măsurarea sunt efecte; măsurarea e scrisă până la capăt (`start_kept`) și se
    oprește când pleacă modelul;
  - 2 teste ale modelului.
- **`SearchView` → `Search`:**
  - în model: ce a găsit căutarea cea mai nouă (una mai veche e lăsată), locul `nume:linie`,
    toate aparițiile (liniile găsite, starea, potrivirea pentru înlocuire);
  - căutarea și scanarea sunt efecte. Scanarea nu mai are canalul ei: `exact::Scan::run` dă
    loturile prin inbox-ul modelului, iar o cerere nouă o oprește;
  - vederea dă panoului doar ce s-a schimbat (după ștampile);
  - testele vederii rulează joburile pe loc (un `Runner` al testului);
  - 2 teste ale modelului; cele 43 de teste ale modulului trec.

**104(views) folder-sizes, indexing — Lăsat (rezolvat 2026-12-02, vezi mai jos):**
- **`indexing`:** căutările recente, măștile și folderele recente rămân tabele ale procesului,
  după identitatea proiectului (`process_wide.rs`, golite la închidere). Locul lor e
  `PerProject`, ca serviciu `Shared` al proiectului, cu ocazia planului 105.
  *Rezolvat (2026-12-02):* o singură `SearchMemory` per proiect, ținută de indexul lui și găsită
  prin `PerProject` (pleacă odată cu proiectul; `forget` nu mai e nevoie).
- **`ProjectSearch`** (panoul, 52 de câmpuri) e o componentă cu starea ei de desen: câmpurile,
  rândurile arătate, derularea. Rămâne componentă; doar datele vin din model.

**104(views) vcs-git, dialogurile — Făcut (2026-12-01):**
- **`application::write::GitWrite<T>`:** un model comun pentru scrierea unui dialog: una
  odată, pe pool-ul dat, dusă la capăt (`start_kept`), apoi rezultatul (`Done(T)` sau
  `Failed`, cu ce a spus git).
  - Îl țin `RefDialog`, `StashDialog`, `SwitchDialog` (`T` = munca pusă deoparte) și
    `ConflictsList` (acțiunea pe fișier).
  - Vederile au pierdut `Pending`, `failed` și `waker`; arată ce spune modelul și anunță
    rezultatul o singură dată (după ștampilă).
  - 1 test al modelului; cele 200 de teste ale modulului trec.
- **Verificate, fără model nou:**
  - `ChangesList` citește modelul proiectului `ChangeSet` (`Shared`);
  - `PushDialog` și `BranchPicker` sunt formulare fără lucru propriu (cererea vine gata
    citită, push-ul rulează în serviciul de sincronizare).

**104(views) vcs-git, dialogurile — Lăsat, cu motiv (cântărit 2026-12-02: rămâne așa):**
- Bifele și câmpurile dialogurilor (numele unei ramuri, opțiunile unui stash) au rămas
  controalele formularului, ca starea locală a unei componente. Ajung la scriere întregi,
  când se apasă butonul.
- Comparațiile pregătite la un clic (`Deferred`) rămân în vederi, după regula din
  `CLAUDE.md`.

**104(views) refactoring — Făcut (2026-12-01):**
- **`application::finding::Finding<T>`:** căutarea unei refactorizări pe un worker.
  - Cea mai nouă câștigă: cea veche e oprită (prin flag) și răspunsul ei e lăsat.
  - Când pleacă modelul, oprește căutarea care rulează.
  - Una oprită fără răspuns lasă un rezultat gol, nu o căutare care nu se mai termină.
- **Îl folosesc:**
  - `UsagesView` (`Plan`);
  - `RenameView` (`Plan` pentru locuri și `Vec<Conflict>` pentru conflictele numelui; înainte
    erau calculate pe loc când lipsea un waker);
  - `SignatureView` (`Calls`);
  - `MoveView` (`MoveFacts`).
  Vederile au pierdut `Pending`, flagurile de oprire, `Drop` și `waker`.
- **`kernel::work::AtOnce`:** un runner care rulează jobul unde e pornit, pentru testele
  vederilor care așteaptă răspunsul pe loc. Îl folosesc `refactoring` și `indexing` (unde
  înlocuiește runner-ul propriu al testului); are 1 test.
- 1 test al modelului; cele 27 de teste ale modulului trec.

**104(views) refactoring — Lăsat (rezolvat 2026-12-02, vezi mai jos):**
- Planul arătat (bifele locurilor, înlocuirea după nume) e o copie a vederii, luată din model
  la fiecare răspuns nou. Bifele sunt alegerea formularului și ajung la aplicare întregi. Ca
  să intre în model, `Places` ar trebui să trimită alegeri (`Toggle(row)`), nu să modifice
  planul pe loc; o schimbare a componentei `plan_list` lăsată pentru o trecere a ei.
  *Rezolvat (2026-12-02):* `PlanShown` (`src/application/plan_shown.rs`) ține planul arătat;
  lista spune ce s-a ales (`PlanChoice::Toggle(row)`, `All`), modelul schimbă planul, iar
  înlocuirea după nume e tot un mesaj (`Replace`).

**104(views) http-client EnvView — Făcut (2026-12-01):** `application::env_files::EnvFiles`.
- În model: folderul găsit din fișierul cererii, textele celor două fișiere (citite sau
  scrise), tabelele citite (din ele se umple formularul), numele scrise, motivul pentru care o
  salvare n-a mers.
- Formularul îi dă tabelele la fiecare schimbare.
  - Le scrie după `SAVE_AFTER`: o așteptare pe ceasul procesului (`Due`); o schimbare mai
    nouă o înlocuiește.
  - Scrie una pe rând, dusă la capăt (`start_kept`), doar dacă fișierele sunt încă cele
    citite; altfel le citește din nou.
- Vederea a pierdut `folder`, `texts`, cele două `Pending`, `writing` și `frame_deadline`
  (o așteptare făcută cu cadre). Acum spune că lucrează (`is_loading`) cât timp e ceva
  nescris.
- 1 test al modelului; cele 108 teste ale modulului trec.

**104(views) http-client EnvView — Lăsat (rezolvat la 104(services), 2026-12-02):** răspunsul la
ștergere e mesajul `EnvMessage::Delete` al modelului (fără `Arc<Mutex<…>>`). O schimbare salvată cât
rulează o scriere e dată acelei scrieri (`Waiting`), care o scrie după a ei, chiar dacă vederea a
plecat (testul `a_change_saved_at_closing_is_never_lost`). Ce se scria atunci:
- Răspunsul la întrebarea de ștergere vine tot printr-un `Arc<Mutex<Option<String>>>` citit
  la poll. Locul lui e un `Answer` legat de inbox, ca în rețetă.
- O schimbare făcută cât rulează o scriere și închisă imediat după (`SaveNow`) așteaptă
  scrierea în curs. Dacă vederea a plecat între timp, ultima schimbare se pierde. Înainte,
  două scrieri porneau deodată și a doua era refuzată („schimbat din afară”). De întărit cu
  o coadă de scrieri a proiectului (`Shared`).

**104(views) http-client ChainView, PreviewView — Făcut (2026-12-01):**
- **`application::layout::Layout<G>`:** textul unui fișier și ce iese din el după așezare, pe
  un worker. Cel mai nou text câștigă; graful arătat rămâne până e gata cel nou; același text
  din nou nu mai e așezat.
- **`ChainView`:**
  - ține un `Layout<Graph>`;
  - textul găsit schimbat la Play ajunge prin inbox-ul modelului, așa că lacătul
    `fresh: Arc<Mutex<…>>` a dispărut (iese și din `shared-locks.txt`);
  - pool-ul `http-graph` e declarat o singură dată, în model.
- **`PreviewView`:** scrierea paginii pentru browser e o acțiune pregătită pentru clic, deci
  folosește componenta ei (`Deferred`), nu un `Pending` propriu.
- 1 test al modelului; cele 109 teste ale modulului trec.

**104(views) http-client ResponseView — Făcut (2026-12-01):** `application::response::Response`.
- În model: ce arată tab-ul (rulează, ce a venit până acum, eșecul, partea gata și făcută
  lizibilă) și pagina pentru Preview.
- Pregătirea (corpul citit din fișier, formatat) și pagina sunt efectele lui; un răspuns
  mai vechi e lăsat; `Purge` dă drumul la ce a făcut.
- Tipurile de date au trecut lângă model: `Part`, `Lines`, `Body`, `Shown`, `prepare`,
  `part_lines`. Vederea îl reexportă pe `Part` pentru ceilalți.
- Acțiunile meniului (corpul copiat, pagina în browser) sunt pregătite pentru clic, prin
  `Deferred`.
- Vederea a pierdut cele trei `Pending`, `shown` și `page`; citește tot din model.
- 1 test al modelului; cele 110 teste ale modulului trec.

**104(views) http-client RequestEditor — Făcut (2026-12-01):** `application::request_file::RequestFile`.
- În model: textul fișierului și locul cererii (indexul, blocul, eticheta), ciorna citită (din
  ea se umple formularul), mediile oferite de `{{`, motivul pentru care o scriere n-a mers,
  trimiterile.
- Formularul îi dă ciorna la fiecare schimbare. O scrie după `SAVE_AFTER` (o așteptare
  `Due`), una pe rând, dusă la capăt, în blocul ei doar dacă blocul e încă cel citit;
  altfel citește din nou.
- Trimiterea scrie ciorna curentă și, după scriere, spune vederii să ruleze (`sent`).
  Închiderea scrie doar ce a rămas nescris.
- Vederea a pierdut `text`, `index`, `block`, `label`, `save_again`, cele trei `Pending`,
  `changed` și `frame_deadline` (o așteptare făcută cu cadre), `send_after_save`, `error` și
  `environments`.
- 1 test al modelului; cele 111 teste ale modulului trec.

**104(views) http-client — Lăsat (rezolvat la 104(services), 2026-12-02):** `bar.rs` (fișierul parcurs pentru bară,
numele citite) și `request_tree` (listarea) au încă `Pending`-urile lor. Sunt părți ale altor
vederi, nu vederi de sine stătătoare. Urmează la trecerea părților comune.
*Rezolvat la 104(services):* `BarFile` și `RequestListing`.

**104(views) viewers/charts — Făcut (2026-12-01):** `application::tables::ChartTables`.
- În model: tabelele găsite în document (citite pe un worker, până la `MAX_TEXT`) și tabelul
  desenat. O citire mai nouă câștigă; o alegere în afara listei e refuzată.
- Vederea dă panoului tabelul desenat doar când se schimbă el sau tabelele (după ștampile).
- 1 test al modelului; cele 15 teste ale modulului trec.

**Lăsat:**
- `ChartPane` (`pane.rs`: pregătirea graficului, salvarea SVG) are încă `Pending`-urile lui.
  E o parte folosită și de panoul rezultatelor; trece odată cu părțile comune.
  *Rezolvat la 104(services):* `ChartWork`.
- *Rezolvat în același pas:* un job al citirii care cade (panică) spune iar „citit, gol”.
  Pentru asta, `reactive` are `Effects::start_or(work, key, (job, gave))`: dacă jobul cade,
  modelul primește `gave` în loc de nimic (un test în `reactive`).

**104(views) — un job căzut nu mai lasă un model în așteptare (2026-12-01):**
- **Ce s-a găsit:** vederile cu `Pending` încheiau așteptarea când jobul cădea
  (`finished() == Some(None)`). Modelele făcute azi n-aveau încă un echivalent.
- **Ce s-a schimbat:** `reactive` are `start_or` / `start_kept_or (work, key, (job, gave))`.
  Le folosesc:
  - `Finding` (un rezultat gol);
  - `Sizes` (citirea: măsurat din nou; măsurarea: eșecul spus);
  - scanarea din `Search` (încheiată cu ce a găsit);
  - `GitWrite` (`Gone`: așteptarea se încheie, ca înainte);
  - `EnvFiles` și `RequestFile`: o scriere sau o citire căzută e spusă (`http.write_stopped`,
    `http.read_stopped`, în ambele limbi), iar următoarea poate porni.
- **Tot aici:** citirea din `EnvFiles` și `RequestFile` pornește o singură dată (`read_going`),
  nu din nou la fiecare mesaj venit cât rulează.
- **Extins la modelele pașilor de dinainte:**
  - `remote-projects`: citirea, măsurarea și aplicarea proprietăților; compararea și
    transferul din recenzie; descărcarea, salvarea, secretul, folderele și sesiunea de
    navigare din asistent. Un dialog fără închidere cât lucrează nu mai rămâne blocat;
    textul e `remote.work_stopped`.
  - `vcs-git`: citirea stării (`Found::Failed`), verificarea fișierelor rezolvate, starea,
    diff-ul (`FileDiff::none`), acțiunile, commitul, amend-ul, pagina istoricului; textul e
    `git.work_stopped`.
  - `local-history`: versiunile.
  - `profiler`: citirea (`profiler.read_stopped`), lista, copierea.
  - răspunsul HTTP: pagina și partea făcută lizibilă.
  Au rămas fără rezervă doar joburile după care nu așteaptă nimic: graful lanțului (rămâne
  cel arătat) și mediile cererii.
- **Nevoie de verificat la fiecare model nou:** un job care poate cădea are o rezervă.

**104(views) insight — Făcut (2026-12-01):**
- **`canvas`:** `application::graph_build::GraphBuild` ține proiectul, catalogul (păstrat cât nu
  se schimbă fișierele) și graful făcut ultima dată. Construirea e efectul lui, pe pool-ul
  `graph`: o cerere nouă o oprește pe cea veche și îi lasă răspunsul. `graph::Builder`
  rămâne partea vederii, un înveliș cu aceeași interfață, iar graful ajunge la vedere ca `Arc`.
- **`structure`:** `application::usage_search::UsageSearch` ține declarația căutată și ce s-a
  găsit. `usages::Usages` îl învelește, iar căutarea vine ca job de la el.
- Amândouă au rezervă pentru un job căzut. 1 test de model fiecare; cele 11 și 4 teste ale
  modulelor trec.

**104(views) agent-chat — Făcut (2026-12-01):** `application::chat::Chat`.
- În model: cum stă agentul (pornire, lipsă, rulează cu procesul lui, eșuat, mutat într-un
  terminal), id-ul sesiunii, conversația și ce a mers prost ultima dată.
- Pornirea e efectul lui (`acp-start`; una care cade e un eșec spus).
- Ce i se trimite procesului (promptul, oprirea, răspunsul la o permisiune) se hotărăște în
  `apply` și se dă procesului în efecte. Ce spune agentul se ia la poll (`Heard`).
- Vederea păstrează câmpul de scris, rândurile așezate și derularea. Conversația de probă
  (snapshot) și testele o schimbă prin mesaje (`Sample`, `Converse`).
- 1 test al modelului; cele 13 teste ale modulului trec.

- Un prompt apare scris doar după ce procesul l-a primit: efectul îl trimite și, dacă a
  mers, modelul primește `Typed`. E exact cum era înainte.

**104(views) database-console — Făcut (2026-12-02):**
- **`JumpView`:** ține `application::texts::ConsoleTexts`, cu textele consolelor. Cele
  necunoscute se citesc o singură dată, pe pool-ul consolelor proiectului (`Runtime` e deja
  `Runner`), și vin pe rând prin inbox. A dispărut `Arc<Mutex<Vec<…>>>` împărțit cu jobul.
- **Verificate:** `HistoryView` (citește serviciul) și `ParamsView` (formular).
- Cele 277 de teste ale modulului trec.

**Lăsat — serviciile motoare, după vederi:** `Runner` (sesiunea, rezultatele, profilurile,
exportul), `Histories` și `session::State` din remote-projects sunt motoare cu lacăte, pe care
lucrează workeri în paralel. Fiecare va primi un model `Shared` pe care îl hrănește el.
Atunci trec și `ProfileView` și `ResultView` (exportul lor, `Slot` / `ExportState`), plus
`PendingList`, `TransferLog` și `ChangedFiles` din remote. *Făcut la 104(services), mai jos.*

**104(services) — Făcut (2026-12-02):** nicio vedere nu mai desenează din starea pe care un
worker o scrie sub lacăt. Regula: motorul își păstrează lacătele de lucru; fiecare schimbare e
publicată, după ce lacătul e lăsat, în inbox-ul unui model `Shared`; vederile golesc inbox-ul
și citesc modelul (`with_shown`). Commit-urile: `git log --grep '^104(services)'`.
- **database-console:**
  - `ConsoleState` și `HistoryState`, hrănite de `Runner` (`runner/publish.rs`) și de
    `Histories`;
  - `ResultExport`: exportul e un job dat de `Runner::export`; `ExportState` a dispărut;
  - fișierele consolelor în `database-console-infra`.
- **database-explorer:** `ConnectionTest` (cu DTO-ul `TestRequest`); conexiunile testate pe
  rând; stamp, mărime și ștergere în infra.
- **http-client:**
  - `RunsShown` (hrănit de `Runs`) și `runs_query`;
  - portul `HttpFiles` lărgit, implementat de `LocalFiles`; `EnvFiles` nu pierde o schimbare
    salvată la închidere cât rulează o scriere (`Waiting`);
  - `BarFile`: numele mediilor și textul citit, cel mai nou câștigă;
  - `RequestListing`: o citire o dată; scrierile din timpul ei se citesc o dată după.
    Ce a făcut arborele e dat doar de o citire pornită cu el. Vederea colecției cere date
    proaspete după un contor de scrieri, nu după un steag.
- **remote-projects:**
  - `SessionShown`, hrănit de `session::State`;
  - `Walk<T>` pentru `ChangedFiles`;
  - fișierele locale în `remote-local`;
  - `ChecksumsRun`: o conexiune, apoi fișier după fișier, sesiunea dată de la un job la
    următorul.
- **vcs-git:**
  - `RepoRefs` (referințele) și `Decorated` (decorațiile editorului, cu bazele și blame-urile
    citite în loturi);
  - *găsit pe drum:* un document arătat înainte să se știe `HEAD` era pierdut când
    `Sync` și răspunsul privirii veneau în aceeași golire. Testul îl prindea cam o dată în 25
    de rulări sub încărcare. Acum e ținut și aplicat după; 40 de rulări sub încărcare, fără
    eșec.
- **kernel:** `work::OnPools`, pool-urile proiectului, fiecare job pe pool-ul numit de
  `Work`-ul lui.
- **task-manager:** fiecare privire (`Tick`) aduce o copie a istoriei, făcută pe firul
  colectorului. Câteva zeci de KB pe secundă.
- **viewer-charts:** `ChartWork`, pregătirea (cea mai nouă cerere câștigă) și salvarea (dusă
  la capăt).
- **local-history:** `HistoryUsage` în locul hărții de proces scrise de worker. Numărarea și
  ștergerea folderului sunt în `history-fs`.
- **Teste sensibile la timp, reparate** (nu erau ale schimbărilor):
  - copiii unui shell numiți încă `sh` înainte de `exec`;
  - indicațiile din editor, cu a doua trecere a indexului după pauza ei.

**104(views) bazele de date — Făcut (2026-12-02):** ultimele cinci vederi din lista 9b
aveau starea în câmpuri; acum au modelele lor (`git log --grep '^104(views)'`):
- `SourcesView`: `SourcesApply` (parolele păstrate după Apply, eșecul spus o dată);
- `SchemaView`: `SchemaPlan` (planul, structurile, rularea);
- `DatabaseWindow`: `ExplorerFeed` (ce se aude prin inbox, nu prin două cozi cu lacăt; citirile prin
  actorii surselor);
- `DataView`: `TableData` (sursa, tabelele, numărătorile). Amprenta și mărimea fișierului se citeau pe
  firul UI: acum pe `db-files`, cu o cursă nouă închisă (vestea discului înaintea amprentei proprii);
- `ProfileView`: `ProfileRead`. Faptele tabelelor se citeau din lacătul motorului: motorul le
  publică acum în `ConsoleState`.

Vederile exploratorului s-au mutat în `src/views/`, cu testele lor alături. Pe drum: o cursă de test
(limba procesului schimbată de un test în timp ce altul compara texte), închisă cu o încuietoare de
test; un test al motorului fixat care nu admitea setările aplicate între timp.

**104(services) — Lăsat, cu motiv:**
- **Recorder-ul profilerului** (`recording.rs`): o înregistrare e una pe proces, ca sondele.
  Starea lui o scrie doar firul UI. `Looks` e intern firului care înregistrează. Pornirea
  doar lansează firul. Nicio vedere nu citește ce scrie un worker.
- **Motorul indexului** (`paths.rs`, `index.rs`): e un serviciu citit și de workeri (prin
  `ProjectQueries`) și de firul care alimentează indexul. Lacătele lui doar mută date;
  rezultatul unei construiri vine printr-un `Pending`, luat de cine îl cere. Tabela `OPEN`
  trece pe `PerProject` cu planul 105. *Rezolvat (2026-12-02):* `OPEN` e un `PerProject<Shared>`.
- **Serviciul care păstrează versiunile** (`service.rs`): `kept` e al job-urilor păstrătorului,
  care rulează câte unul pe pool-ul lui. `OPEN` e citit doar de raportorul Task Manager-ului,
  din atomice. Nicio vedere nu citește ce scrie un worker.
- **`refactoring`, comutatoarele `Places`:** stare de desen a vederii, nu a unui worker.

**104z — Lăsat.**
- **Ce rămâne din plan** e scris la 104v, 104w și 104y: modelele vederilor mari.

**Review-ul ramurii (2026-12-01, trei agenți separați: grupurile și cadrul, conversiile
modulelor, verificările).** Constatările verificate sunt reparate în `104p(review)`,
`104z(review)`, `104v(review)`, `104u(review)` și `104w(review)`, fiecare cu testul ei. Lăsate,
cu motiv:
- **Crate-urile împărțite ale unui grup** (`<grup>/shared/`) au un singur strat, care primește
  și infrastructură (`agent-files` citește discul; `diagram-model` și `stylesheet` sunt pure).
  Despărțirea lor în „împărțit-domeniu” și „împărțit-infrastructură” se face odată cu primul
  care ar încălca puritatea.
- **Semnele de motiv** (`// own thread:`, `// a stream:`…) sunt căutate ca subșir în cele 4 rânduri
  de deasupra, iar un semn acoperă tot ce urmează în ele. Destul pentru o listă care doar scade;
  le strâng dacă apare un ocoliș.
- **Un job al unui model care cade** eliberează acum slotul, dar modelul nu e anunțat (n-are un
  mesaj generic de eșec): o fază lăsată „citește” rămâne așa până la următoarea cerere. Joburile
  de azi nu cad (I/O cu erori tratate). Un `Model::gave(slot)` se adaugă când îl cere un model.
- **`notify_one` sub lacătul ceasului** la programarea unui termen e felul obișnuit al unui
  `Condvar`. Nu cheamă codul nimănui.

### Faza 5 — modulele, familie cu familie

Întâi **doar mutările** (ca la 103: mecanice, sigure, o familie pe commit), apoi **modelele**, câte
un modul.

| Id | Ce se schimbă | Crate-uri mutate | Măsoară | Risc și întoarcere |
|---|---|---|---|---|
| **104q** | Mutările rămase, câte un commit pe familie (`104q(remote): …`): | `pty` → `terminal/panel/infra`; `git` → `vcs/git/infra`; `remote-ftp`, `remote-sftp` → `project/remote-projects/infra/…`; `http-transport`, `http-scripts` → `http/http-client/infra/…`; `db-*` (5) → driverele lor; `acp-client` + `acp` → `ai/agent-chat/`; `mcp-transport` → `ai/mcp-server/infra`; `data-tables` → `viewers/charts/domain`; `diagram-text`, `tex`, `web-fetch` → `viewers/markdown/` | build după fiecare; lista „un singur modul” scade | `allow`-urile de fire cerute de `crates/modules/clippy.toml` (ex. `pty`: 5); un modul cu **două** crate-uri de infrastructură (`remote-ftp` + `remote-sftp`) le ține ca subfoldere în `infra/`. Revert pe familie |
| **104r** | Ce e împărțit în grup → `crates/modules/<grup>/shared/`: `http-requests`, `http-environments`, `agent-files`, `diagram-model`, `stylesheet`. | cele 5 | — | `http-requests` e folosit și de infrastructura HTTP: merge împreună cu ea. Revert pe crate |

Apoi modelele. Ordinea propusă: de la cel mai ușor la cel mai greu, ca fiecare să prindă ce a
învățat precedentul; cele de baze de date la urmă, fiind cele mai mari și cele mai legate.

| Id | Modul | De ce aici | Ce iese din vederi în model | Fire / lacăte de scos |
|---|---|---|---|---|
| **104s** | `local-history` (1 377 de linii) | primul serviciu de proiect pe `Shared<M>`: evenimente → mesaje → vederi | lista versiunilor, folosirea pe disc | 1 grup, 1 canal |
| **104t** | `task-manager` (9 665) | are deja modelul pe generații: trecerea e aproape o redenumire, și validează `Derived` pe o vedere care bate la secundă | `TaskManager` (62 de câmpuri): starea listei, grupurile, selecția | 6 `Arc<Mutex>`; firul colectorului rămâne (cu motiv) |
| **104u** | `http-client` (12 456) | `Pending` vine de aici; bugetul de memorie al răspunsurilor trece în model | cozile de rulări, răspunsurile, mediile | 8 `Arc<Mutex>` |
| **104v** | `vcs-git` (16 452) | cel mai mult lucru pe fire (19 `work::run`); `Changes` e deja aproape un model | `LogView` (66), `CommitView` (54): filtre, pagini, selecție; `Changes` fără `Mutex` scris de pe fir | 15 canale, 13 `try_recv`, 3 grupuri |
| **104w** | `remote-projects` (14 314) | cozile de transfer sunt domeniu curat, azi în modul | cozile, sesiunea, `ConnectView` (57), `ChangedFiles` (33) | 9 fire proprii (rămân cele de conexiune, cu motiv), 15 canale |
| **104x** | `terminal-panel` (4 233), `viewer-markdown` (13 177), `diagram-editor` (7 285), `agent-sessions` (3 983), `indexing` (4 522), `language-servers` (5 703) | câte un commit pe modul, aceeași rețetă | pe modul, scris la pasul lui | pe modul |
| **104y** | `database-explorer` (22 327), apoi `database-console` (28 787) | cele mai mari; vedere cu vedere (`104y(console/profile): …`) | `DataView` (52), `ProfileView` (55), `SourcesView`, `SchemaView`; sesiunile, istoria, rezultatele | 23 `Arc<Mutex>` în cele două; `Runtime` devine `Runner` |
| **104z** | Modulele mici (limbaje, framework-uri, butoane): `domain/` / `infra/` doar unde au ce ține. Verificările 4.2 și 4.3 devin **obligatorii**. Regulile scrise (4.4). `README.md` al planurilor, **Făcut** / **Lăsat**. | restul de ~60 | — | — |

**Pentru fiecare modul de la 104s încolo, aceiași patru pași, în ordinea asta** (fiecare un
commit cu id-ul modulului):
1. **Lista** scrisă aici, în plan: ce câmp al fiecărei vederi e domeniu, ce e aplicație, ce e doar
   desen; ce fire și lacăte are.
2. **Modelul** în `domain/` cu teste (fără fereastră, cu `Manual`), nefolosit încă.
3. **Vederile** trec pe model una câte una; testele lor de azi trec neschimbate.
4. **Curățenia:** canalele, lacătele și grupurile rămase fără folos ies; cifrele în commit.

---

## 7. Riscuri

| Risc | Ce îl ține |
|---|---|
| **Build-ul** crește cu numărul de crate-uri (B, cu toate trei la fiecare modul, adaugă până la ~166) | măsurat la 104j pe pilot, cu poartă la 104l; build incremental mai bun (domeniul nu se recompilează la o schimbare de vedere) |
| **Mutările** (drumuri, `include_str!`, `#[path]`, `members`) | rețeta de la 103: `git mv`, căutarea drumului vechi, gate-ul; un commit pe familie |
| **Clippy-ul cel mai apropiat** schimbă regulile unui crate mutat | 104i scrie și verifică `clippy.toml`-urile; `allow`-urile de fire cu motiv la mutare |
| **Vederile cu logică:** scoaterea modelului e refactorizare, nu mutare | testele de azi ale vederilor rămân poarta; model întâi, cu teste, apoi vedere cu vedere |
| **Un cadru de întârziere** între input și efectul lui, dacă mesajele se aplică abia la poll | măsurat cu sonda `input-to-frame` la pilot; dacă apare, mesajele de pe firul interfeței se aplică pe loc |
| **Cascade de efecte** | efectele rulează doar la poll, cel mult `EFFECT_PASSES`, cu `warn` numit; test |
| **Un grup înfometat de buget** | un fir garantat pe grup, prioritatea interactivă, buget întâi doar numărat |
| **Ceasul comun întârzie un termen** când grupul lui e plin | grup propriu pentru termene; sondă pe întârziere |
| **Atribuirea CPU-ului în Task Manager** (pe numele firelor) | numele grupurilor și ale firelor nu se schimbă; grupurile nu se contopesc în planul acesta |
| **Un model scris de pe alt fir** | `Shared` verifică firul în teste; regula 4.2 |
| **Domeniile comune** devin iar locul în care ajunge orice | lista `[host_zone]` scurtă, cu motiv, verificată |
| **Branch-ul crește mult** | fiecare pas e întors singur (`git revert` pe id); fazele 0–3 nu ating comportamentul; poarta de la 104l |
| **Unealta de măsură e pilotul** | linia de bază luată înainte; Task Manager-ul neatins până după pilot |

### Ce NU se schimbă pentru utilizator

„Foarte foarte important să nu stricăm nimic din ce avem deja funcțional.” În tot planul:

- nicio funcție scoasă, niciun aspect, nicio scurtătură, niciun text schimbat;
- aceleași momente în care apare un rezultat (aceleași `QUIET`, aceleași întârzieri);
- Task Manager-ul arată aceleași rânduri și aceleași nume de fire;
- modalele, meniurile, barele, tooltip-urile, accesibilitatea: neatinse (cadrul e sub ele);
- fișierele scrise pe disc (setări, sesiuni, `.http`, `.drawio`, istoria): același format;
- un modul pornit / oprit din Setări se poartă la fel (`Module::deactivate` oprește și store-urile);
- funcționează pe Windows: nimic din cadru nu e specific unui sistem.

### Sistemul de module rămâne întreg (cerut 2026-12-01)

Tot ce s-a construit la planul 102 rămâne și e respectat de fiecare pas:

- **Un modul se adaugă sau se scoate din `modules.toml`**, iar `cargo xtask modules` scrie
  partea aplicației (feature-ul ei, înregistrarea). Varianta B schimbă doar ce e în folderul
  modulului: familia lui (`src/`, `domain/`, `infra/`) intră și iese odată cu el.
- **Aplicația se construiește fără niciun modul** (gate-ul o verifică) și **fiecare modul scos pe
  rând nu schimbă nimic în celelalte** (testul de cuplare). Familiile mutate trec prin aceleași
  teste.
- **Pornit / oprit fără repornire** („Aplică acum”, `AppRequest::ReloadModules`, reîncărcarea în
  proces din 102f): ferestrele se închid ca la Quit, încărcarea se oprește
  (`ModuleManager::stop`), una nouă e făcută pe un fir de lucru și fiecare fereastră își
  redeschide proiectul.
- **Ce aduce cadrul nou se oprește odată cu modulul**, ca să poată fi încărcat din nou în același
  proces:
  - store-urile lui (`PerProject` scăpate la `deactivate`);
  - grupurile lui de fire (registrul `work::pools()` nu mai are niciunul al lui);
  - temporizatoarele lui din firul comun (anulate);
  - lucrul lui în curs (anularea lui), iar un rezultat venit după oprire e aruncat, nu aplicat.
- **Testul fiecărui pas care atinge un modul:** modulul e oprit și repornit în proces (ca la
  „Aplică acum”). După oprire nu-i mai rămâne niciun grup, temporizator sau store. După pornire
  funcționează din nou la fel.
- **Ce n-are partener nu se arată** (`presence`), iar modulele se întâlnesc doar prin cele patru
  mecanisme (contribuție, eveniment, cerere, gazdă). Store-ul e intern modulului și nu devine un
  al cincilea mecanism.

---

## 7b. De discutat la 104o (notat 2026-12-01)

- **Keep Awake și prioritatea.** Întrebarea utilizatorului: ar fi mers cu o prioritate mare de
  rulare? Răspunsul de pornire: prioritatea lui `kernel::work` hotărăște doar ordinea joburilor
  care așteaptă la același grup, iar prioritatea firului (QoS) doar cât CPU primește când mașina
  e ocupată. Niciuna nu schimbă cât trăiește un fir de grup (`IDLE` = 30 s, privirile la 5 s).
  Firele scad dacă privirile merg pe grupul comun al termenelor (`timers-run`). Privirea, de
  câteva milisecunde și neașteptată de nimeni, ar sta pe prioritatea de fond. De hotărât
  împreună la 104o.

## 7c. La 104p, cerut 2026-12-01: pool-uri care nu se blochează

Grija utilizatorului: un modul ia un fir din grup, îl lasă când termină, iar grupurile să nu
rămână fără fire și să nu blocheze aplicația. Azi un grup nu poate „rămâne fără”: un job în
plus așteaptă la coadă, nu pornește un fir peste limită și nu crapă. **Riscul real e un grup
blocat:** toate firele lui agățate într-un job care nu se termină (rețea fără timeout, un
proces care nu răspunde), iar joburile din spate așteaptă la nesfârșit („se încarcă” pentru
totdeauna), mai ales la grupurile de un fir. La 104p, odată cu bugetul aplicat:
1. **Paza joburilor lungi:** fiecare fir își scrie momentul de început al jobului (un atomic);
   ceasul comun privește la câteva secunde. Un job peste prag (de hotărât din cifrele lui
   `work::pools()`: cel mai lung job pe grup; propus 30 s pentru unul interactiv, mai mult
   pentru fond) e spus o dată în log, cu numele grupului, și arătat în Task Manager.
2. **Un fir de rezervă pentru un grup blocat:** toate firele lui peste prag și joburi la coadă,
   grupul primește temporar un fir în plus (în buget), ca restul să meargă. Firul agățat nu
   poate fi oprit cu forța (în Rust un fir nu se omoară sigur): doar anularea lui, dacă jobul
   o verifică.
3. **Un fir refuzat de sistem** cu grupul fără niciun fir viu: jobul e luat la următoarea
   încercare și spus în log (azi ar rămâne la coadă).

**Pragul e al fiecărui grup** (adăugat 2026-12-01: unele procese durează legitim mult peste
30 s): declarat ca limita lui (`work::limit`). Grupurile de joburi lungi (indexarea,
descărcările, interogările, transferurile, `git fetch`) au un prag mare sau niciunul; 30 s e
doar pragul implicit al grupurilor interactive scurte (căutări, diff-uri). Firul de rezervă
intră doar când toate firele grupului sunt peste pragul lor **și** joburi așteaptă la coadă:
un job lung singur nu schimbă nimic. Joburile lungi primesc anularea lor unde lipsește (la
închiderea proiectului, la cererea utilizatorului).

**Felul fiecărui grup** (adăugat 2026-12-01): declarat o dată, lângă limita lui, ca să se
știe care e operațional și care e de lungă durată:
- **operațional** (căutări, diff-uri, citiri mici: ce așteaptă utilizatorul acum): prioritatea
  interactivă, pragul implicit de 30 s;
- **de lungă durată** (indexarea, descărcările, interogările, transferurile, `git fetch`):
  prioritatea `Normal` (utilizatorul poate aștepta după el: o interogare, o descărcare; un job
  pe care nu-l așteaptă nimeni spune singur `Background`), fără prag, anularea lui.

**Cinci trepte de prioritate** (cerut 2026-12-01, pentru ambele feluri), cu nume:

| Treaptă | Nume | Pentru ce |
|---|---|---|
| 0 | `Now` | ce așteaptă utilizatorul chiar acum pe ecran (rezultatul unei taste, o completare) |
| 1 | `Soon` | rezultatul unei acțiuni a lui (un click, o comandă, o căutare) |
| 2 | `Normal` | lucru obișnuit, fără grabă (implicit) |
| 3 | `Background` | ce nu așteaptă nimeni acum (indexarea, mărimile folderelor) |
| 4 | `Idle` | doar când nu e nimic altceva (curățări, preîncărcări) |

- Felul grupului dă doar treapta implicită (operațional: `Soon`; de lungă durată: `Normal`); un job își cere alta (`Work::priority`): o interogare pornită de utilizator e
  `Soon`, deși e lungă.
- **Prioritatea o spune modulul, în cerere** (cerut 2026-12-01): doar el știe dacă
  utilizatorul așteaptă acum (`Work::on(GRUP).priority(Priority::Soon)` la un click,
  `Priority::Idle` la o preîncărcare); `Pending`, `Effects::start` și ceasul (`after`,
  `every`) iau toate `Work`, deci se spune peste tot la fel. Treapta implicită a grupului e doar
  pentru cererile care nu spun nimic.
- **Paza lui `Now`:** e pentru ce așteaptă utilizatorul pe ecran în clipa asta; un job `Now`
  peste câteva sute de milisecunde e spus o dată în log, cu grupul lui. Nimic restricționat:
  un modul care o cere pentru tot se vede.
- Ordinea e între joburile care așteaptă la același grup: un fir liber ia treapta cea mai
  urgentă.
- **Fără înfometare:** un job urcă o treaptă după ce a așteptat destul (îmbătrânire; pragul de
  măsurat), ca un șir de joburi urgente să nu-l țină pe loc la nesfârșit.
- **Prioritatea sistemului, legată de trepte** (după măsurare): `Now` / `Soon` pe QoS
  user-interactive / user-initiated (pe Apple Silicon: nucleele de performanță; pe Windows și
  Linux: prioritatea firului mai mare), `Normal` cel implicit, `Background` / `Idle` pe QoS
  utility / background (nucleele eficiente: fereastra are CPU când mașina e ocupată, bateria
  ține). Setată la pornirea fiecărui fir al grupului.
- **Fără afinitate la nuclee** (întrebat 2026-12-01): macOS nu leagă un fir de un nucleu
  (doar QoS), Windows și Linux pot, dar planificatorul sistemului mută firele unde e loc mai
  repede decât am face-o noi: un fir legat de un nucleu ocupat așteaptă, deși altul e liber,
  iar legarea strică economia de energie. „CPU imediat” vine din prioritate, nu din legare.
- Cost: cinci cozi în loc de două, o privire la vârstă la luarea unui job. `Priority` de azi
  (`Interactive`, `Background`) trece pe treptele noi (`Soon`, `Background`) fără să schimbe
  ordinea de azi.

Prioritatea există deja (`Priority`: interactivul înaintea fondului), dar azi aproape totul
pornește interactiv (`work::run` nu întreabă). Cu felul declarat, un job ia singur
prioritatea grupului lui, iar unul anume o poate schimba (`Work::in_background`). Task
Manager-ul arată fiecare grup cu felul lui și cu jobul cel mai lung.

Cost la rulare: un atomic scris pe job și o privire la câteva secunde. Câștig: o funcție care
nu mai rămâne „în lucru” la nesfârșit, iar o agățare apare în log cu grupul ei.

## 7d. Cerut 2026-12-01, după 104: codul comun tot pe familii (planul 105)

Ce a rămas în `crates/domain`, `crates/infra`, `crates/services`, `crates/interface` e
partajat (zona gazdei), dar organizat pe strat, nu pe familie. Utilizatorul vrea aceeași formă
ca la module, chiar pentru ce e intern: o capabilitate cu domeniul și infrastructura ei
alăturate (`crates/core/<grup>/<capabilitate>/{domain,infra}`). De exemplu:
- `system/updates` = `app-updates` + `self-update`;
- `web/engine` = `web-engine-versions` + `web-engine*`, `web-host-core`, `web-pages`;
- `http/environments` = `http-requests` + `http-environments`;
- `code/indexing` = `text-search` + `indexer`, `embed`;
- `files` = `workspace` + `files`, `fs-local`, `storage`.

Ce n-are pereche (`extensions`, `i18n`, `reactive`) e o familie cu un singur crate. Numele
pachetelor rămân, iar regulile (straturi, puritate, zona gazdei) se verifică pe drumurile noi.
Se scrie ca planul 105, cu lista completă, după ce se încheie 104, și se arată utilizatorului
înainte de prima mutare.

## 7e. Regula de proiect, cerută 2026-12-01: componente și reactivitate

Utilizatorul: arhitectura e în stilul unui framework de interfață pe componente, cu
reactivitate și stare. E regulă de proiect (`.claude/rules/code.md`):
- fiecare vedere e o componentă;
- starea ei (ce se citește sau se așteaptă, ce spune domeniul: filtre, pagini, selecția cu
  înțeles) e un model pe `reactive` pe care îl ține vederea, iar ce decurge din el e un
  `Derived`;
- vederea ține doar ce cere desenul.

Un `Pending` e un rezultat în interiorul unui model, nu un motiv ca o vedere să rămână fără
model.

**Ce se schimbă în plan:** deciziile „fără model, fiecare așteptare e un `Pending`” se
anulează, toate: `CommitView` (104v(log)), `ConnectView`, `ChangedFiles` (104w(threads)),
`DataView`, `ProfileView`, `SourcesView`, `SchemaView` (104y(locks)). Cele patru module
(`vcs-git`, `remote-projects`, `database-explorer`, `database-console`) trec înapoi pe
„în lucru”, până când fiecare vedere are modelul ei, cu teste pe `Manual`. Modulele mici
marcate `done` se verifică din nou după aceeași regulă înainte de încheierea planului:
o vedere cu stare de domeniu în câmpuri trece și ea pe modelul ei.

## 7f. Hotărât cu utilizatorul 2026-12-02: modulul e un pachet întreg, pe un cadru ca un framework de interfață

**Cadrul, pe scurt (ideea de la care am plecat, rămâne):** ca un framework de interfață
reactiv:
- fiecare vedere e o componentă care ține un model (`reactive`: stare în `Tracked`,
  schimbată doar de mesaje în `apply`, lucrul în efecte, ce decurge în `Derived`);
- serviciile unui proiect sunt modele `Shared` (ca un store comun);
- componentele afișează doar ce spune modelul și trimit intenții.

Regula „niciun model nu așteaptă la nesfârșit” (`start_or` / `start_kept_or`) face parte din
cadru.

**Ce lipsea (găsit 2026-12-02):** modelele făcute pe ramura asta stau în `src/application/`
al modulului. `domain/` și `infra/` ale familiilor au rămas goale, așa că în modele s-au
amestecat:
- I/O-ul (fișiere, git, scanări);
- regulile pure și DTO-urile.

**Anatomia unui modul (aceeași pentru toate, și pentru capabilitățile comune):**
```
modules/<grup>/<modul>/
  Cargo.toml          crate-ul modulului: legăturile (lib.rs ≤ 400 de rânduri)
  src/application/    cazurile de utilizare = modelele reactive (orchestrează, fără I/O)
  src/views/          componentele: doar desen și controale
  domain/             DTO-uri, reguli pure, porturi (trait-uri pentru disc, rețea, procese)
  infra/              adaptoarele care implementează porturile (fs, git, http, ssh…)
  locales/  tests/
```
- Un model primește porturile, nu face I/O. Testele lui folosesc un port fals pe `Manual`.
- `infra` se leagă doar în `lib.rs`. Niciun modul nu vede alt modul.
- `check-deps` verifică anatomia.

**Rădăcina (planul 105):** patru foldere, fiecare cu un singur sens:
```
crates/
  kernel/     fundația: kernel, reactive, i18n, contractele (ce folosește toată lumea)
  platform/   capabilitățile comune, cu anatomia unui modul, dar mereu încărcate
              (ui, render, workspace, document, text-search, version-control, remote…)
  modules/    funcționalitățile, plug & play (pornite sau oprite din modules.toml)
  app/        programele: editorul, lsp-server
```
- `domain/`, `infra/`, `interface/` și `services/` de azi se strâng în `platform/`, pe
  capabilități. Un crate folosit de un singur modul intră în acel modul.
- `programs/` devine `app/`.
- Ce nu se poate opri (workspace, document, randarea, componentele UI) nu e plug & play, dar
  arată la fel ca un modul.

**Ordinea:**
1. **Acum:** interiorul modulelor atinse pe ramură (`remote-projects`, `vcs-git`,
   `folder-sizes`, `indexing`, `refactoring`, `http-client`, `viewer-charts`, `canvas`,
   `structure`, `agent-chat`, `database-console`, `local-history`, `profiler`, `task-manager`):
   - DTO-urile, regulile și porturile trec în `domain/`;
   - implementările porturilor trec în `infra/`;
   - modelele primesc porturile.

   Câte un commit pe modul (`104(ddd): …`). Vederile rămase (27) se fac direct în forma asta.
2. **Apoi** serviciile motoare (`Runner`, `Histories`, `session::State`), ca modele `Shared`.
3. **Apoi planul 105** (mutarea la rădăcină), scris cu lista completă „crate de acum → loc
   nou” și arătat utilizatorului înainte de prima mutare.

**Lista tuturor modulelor (bifate pe măsură ce se fac; cerut 2026-12-02).** O coloană e
„da” când partea aceea are deja ceva în ea. Un modul se bifează după gate-ul lui, când:
- regulile și DTO-urile lui sunt în `domain/`;
- I/O-ul lui e în `infra/`, în spatele porturilor;
- modelele lui (`src/application/`) primesc porturile;
- vederile lui sunt în `src/views/`.

Un modul fără reguli sau I/O proprii (le are într-un domeniu comun, ori citește prin portul
gazdei) se bifează cu nota asta.

| ✓ | Modul | domain/ | infra/ | application/ | views/ | notă |
|---|---|---|---|---|---|---|
| [x] | `ai/agent-chat` | da | da | da | da | porturile `AgentLink` / `AgentStarter` și `Event` în `acp`; `Processes` în `acp-client`; vederi |
| [x] | `ai/agent-sessions` | — | da | da | — | citirea sesiunilor e modelul `SessionsRead` (`src/application/sessions_read.rs`, cu `gather` și DTO-ul `ReadAsked`; cea mai nouă câștigă; căzută = ce s-a găsit înainte, deci panoul nu rămâne în încărcare); fișierele favoritelor, marcajelor și folderelor citite și scrise întregi în `agent-sessions-infra`; urmărirea (`follow`) e serviciul modulului; panoul ține rândurile, filtrul și meniurile |
| [x] | `ai/mcp-server` | — | da | — | — | pasul de configurare al unui agent (proces) mutat în `mcp-transport` (`run_step`); serverul și uneltele: contribuții |
| [x] | `appearance/decorations` | — | — | — | — | contribuție: decorațiunile ferestrei (desen, particule); fără vederi de tab, fără I/O |
| [x] | `appearance/file-icons` | — | — | — | — | contribuție: iconițele fișierelor după limbaj (date); fără vederi, fără I/O |
| [x] | `appearance/icon-packs` | — | — | — | — | contribuție: pachetele de iconițe (date încorporate); fără vederi, fără I/O |
| [x] | `appearance/theme-studio` | — | — | da | da | modelul `ThemeEdit` (`src/application/theme_edit.rs`): intrarea, temele citite o dată, tema de pornire, ciorna, „global”, decorațiunile date; orice schimbare a ciornei trece prin model (`Edit`: regula rândului, cu tema de pornire alături); `Studio` ține doar desenul și navigarea; `model.rs` (catalogul setărilor, căutarea) rămâne al vederii, fiindcă folosește rândurile ei; fără I/O |
| [x] | `appearance/themes-builtin` | — | — | — | — | contribuție: temele încorporate și cititorul lor (`ThemeProvider`); fără vederi, fără I/O în modul |
| [x] | `database/console` | da | da | da | da | motorul (`Runner`) publică la fiecare schimbare ce arată (starea barei, filele, rezultatele și planurile schimbate, profilurile) în modelul `ConsoleState` (`Shared`, prin inbox; `runner/publish.rs`); bara, fereastra Services, grila unui rezultat și profilul citesc doar modelul, pe firul UI; istoricul (`Histories`) publică la fel în `HistoryState`, citit de fereastra lui; exportul unui rezultat e modelul `ResultExport` al vederii (jobul motorului sau scrierea rândurilor de aici, pe runtime-ul consolei; `ExportState` a dispărut, rămâne doar contorul de rânduri ca progres); fișierele consolelor și JSON-ul unui profil prin `database-console-infra`; fără `std::fs` în modul |
| [x] | `database/csv` | — | da | — | — | driverul e în `infra/` (conexiunea, protocolul); crate-ul modulului doar îl leagă; fără vederi |
| [x] | `database/diagram` | — | — | da | — | modelul `SchemaRead` (`src/application/schema_read.rs`): citirea structurii (oprită de una mai nouă sau la închidere, progresul numărat pe tabele) și așezarea pe firul modulului (cea mai nouă câștigă; căzută = layout-ul arătat rămâne); rezultatele mari predate o dată (`reactive::Handoff`, comun acum și cu `image`); vederea ține ce desenează, filtrul și navigarea |
| [x] | `database/explorer` | — | da | da | da | I/O-ul în `database-explorer-infra`; sursele de date sunt actori (`SessionWorker`, cererile pe rând pe pool-ul `db`), vederile vorbesc cu ei prin `Client`/`Ticket` și iau răspunsurile la poll; arborele e model (fără I/O); proba conexiunii e modelul `ConnectionTest` (`src/application/connection_test.rs`, cea mai nouă câștigă; anulată = uitată); setul surselor eșuate e al ferestrei, veștile de conexiune vin printr-o coadă luată la poll; catalogul, sesiunile și redenumirile sunt serviciile proiectului (stare declarată „shared with workers”, citită de fereastră doar la o schimbare); vederile în `src/views/` (`data`, `window`, `preview`, `schema`, `sources`), fiecare cu modelul ei în `src/application/` (`TableData`, `ExplorerFeed`, `SchemaPlan`, `SourcesApply`, `ConnectionTest`) |
| [x] | `database/external` | — | da | — | — | driverul e în `infra/` (conexiunea, protocolul); crate-ul modulului doar îl leagă; fără vederi |
| [x] | `database/extractors` | — | da | — | da | scrierea exemplelor și citirea șabloanelor unui folder mutate în `data-extractors-infra` (`write_new`, `files_of`); regulile șabloanelor sunt ale comunului `extractors`; vederea formatelor în `src/views/` |
| [x] | `database/mysql` | — | da | — | — | driverul e în `infra/` (conexiunea, protocolul); crate-ul modulului doar îl leagă; fără vederi |
| [x] | `database/postgres` | — | da | — | — | driverul e în `infra/` (conexiunea, protocolul); crate-ul modulului doar îl leagă; fără vederi |
| [x] | `database/sqlite` | — | da | — | — | driverul e în `infra/` (conexiunea, protocolul); crate-ul modulului doar îl leagă; fără vederi |
| [x] | `diagrams/diagram-editor` | da | da | da | — | modelul `DiagramFile` (`src/application/diagram_file.rs`): citirea fișierului (o citire dinaintea unei salvări e lăsată; căzută = eroare spusă) și exporturile (duse la capăt, unul câte unul, în ordine) prin portul `DiagramStore` (domain, cu `Unwired`; `LocalDiagram` în infra); desenarea paginii pentru export în `export::render`; documentul editat (`diagram_model::Diagram`, cu undo) e al domeniului comun; vederea ține pagina, camera, selecția, gesturile |
| [x] | `diagrams/diagram-files` | da | da | da | — | domain: `Entry`, `Job`, `Done`, portul `DiagramDisk` (cu `Unwired`); infra: listarea, crearea (`create`) și coșul (`LocalDiagrams`); modelul `DiagramFiles` listează și face schimbările pe pool, una câte una, în ordine (un singur slot: două pornite deodată s-ar înlocui), duse la capăt și cu panoul închis; panoul ține doar rândurile, plierea, redenumirea și tragerea |
| [x] | `diagrams/diagram-web` | — | da | da | — | I/O-ul în `diagram-web-infra` (pachetul draw.io, fișierul citit mărginit, scris întreg, amprenta); modelul `DiagramDoc` (`src/application/diagram_doc.rs`) ține fișierul, conversația cu pagina (`Session`), citirile (cea mai nouă câștigă), scrierile (una câte una, cea mai nouă așteaptă în locul celei vechi), privirile pe disc, pagina scrisă în instalare și exporturile; evenimentele proiectului intră în inbox-ul lui (canalul vederii a dispărut); ce are de făcut vederea vine printr-o cutie golită la poll; generația se mișcă doar când e de pornit o lucrare (o privire nedatorată nu cere cadru) |
| [x] | `diagrams/diagrams` | — | — | da | — | modelul `ClassBuild` (`src/application/class_build.rs`): tipul centrat, istoricul (← înapoi), diagrama construită prin interogările proiectului pe pool-ul `diagram` (cea mai nouă câștigă; căzută = „nu e indexat”); vederea ține doar layout-ul și desenul |
| [x] | `editing/colors` | — | — | — | da | vederile în `src/views/`; vederea verificată (fără lucru propriu de așteptat); fără I/O în modul |
| [x] | `editing/compare` | — | — | da | da | modelul `Diffing` (`src/application/diffing.rs`) caută diferențele pe pool-ul lui (cel mai nou câștigă; o căutare căzută dă „fără diferențe”, deci vederea nu rămâne în încărcare) în locul `Pending`-ului vederii; alegerile (`picks`, `Resolving`) rămân în `model.rs`, lângă rânduri; fără I/O |
| [x] | `editing/emmet` | da | — | — | — | parserul abrevierilor (`parse`, cu testul lui) în domain; expansiunea e contribuția peste `markup`; fără vederi, fără I/O |
| [x] | `editing/language-levels` | — | — | — | da | vederea alegerii (`PickerView`) scoasă din `lib.rs` în `src/views/picker` |
| [x] | `editing/language-servers` | — | da | — | — | fișierele și folderele lui (serverele utilizatorului, cheia unei licențe citită o dată, folderele serverelor, versiunile instalate, mutarea instalărilor vechi: `move_into`) în `language-servers-infra`; clientul LSP și descărcările erau deja în infra-urile comune; „Add a server” din setări ține un `Pending` (un singur rezultat al unei părți mici, cum permite regula); fără `std::fs` în modul |
| [x] | `editing/quality` | — | da | — | — | rularea programului (stdin cu textul fișierului, limite), scrierea înapoi a fișierului formatat, citirile (lista permisă, versiunea unui pachet), căutarea programelor: în `quality-infra`; planificarea, coada pe țintă și citirea problemelor rămân în serviciul proiectului (`ProjectRuns`), cu rezultatele luate la poll; pagina setărilor e vederea |
| [x] | `editing/refactoring` | — | — | da | da | reguli în `refactor`, porturi în contexte; vederi |
| [x] | `frameworks/htmx` | — | — | — | — | contribuție: suportul framework-ului (rute, servicii, șabloane) peste parserul comun; fără vederi și fără modele |
| [x] | `frameworks/laravel` | — | — | — | — | contribuție: suportul framework-ului (rute, servicii, șabloane) peste parserul comun; fără vederi și fără modele |
| [x] | `frameworks/react` | — | — | — | — | contribuție: suportul framework-ului (rute, servicii, șabloane) peste parserul comun; fără vederi și fără modele |
| [x] | `frameworks/symfony` | — | da | — | — | contribuție: suportul framework-ului (rute, servicii, șabloane) peste parserul comun; fără vederi și fără modele; găsirea PHP-ului, rularea consolei și fișierul referinței mutate în `fw-symfony-infra`, legate în `lib.rs` |
| [x] | `frameworks/vue` | — | — | — | — | contribuție: suportul framework-ului (rute, servicii, șabloane) peste parserul comun; fără vederi și fără modele |
| [x] | `frameworks/yii` | — | — | — | — | contribuție: suportul framework-ului (rute, servicii, șabloane) peste parserul comun; fără vederi și fără modele |
| [x] | `http/http-client` | da | da | da | da | motorul (`Runs`) își ține rulările pe lucrător (pașii lanțurilor citesc acolo răspunsurile dinainte) și publică la fiecare schimbare rulările și mediile în `RunsShown` (`Shared`, prin inbox); bara, editorul, lanțul, Services și răspunsul citesc modelul; interogările (rulează, ultimul răspuns, stări, semne) sunt `runs_query`, folosite și de motor; tot discul prin portul `HttpFiles` (lărgit: listare, citire, mărime, foldere, copiere, mutare, ștergere, scriere privată) și `LocalFiles`; răspunsul la ștergerea unui mediu vine prin inbox-ul `EnvFiles`; o schimbare cerută la închidere cât rulează o scriere e predată acelei scrieri (nu se mai pierde); ce s-a făcut în arbore e pus pe firul UI; `bar` și `request_tree` țin câte un rezultat (`Pending`), părți mici |
| [x] | `insight/canvas` | da | da | da | da | port `Sources` + `LocalSources`; vederi |
| [x] | `insight/structure` | — | — | da | da | reguli în `code_intelligence`; vederi |
| [x] | `languages/bash` | — | — | — | — | contribuție: inteligența limbajului peste parserul comun (`syntax-ts`); fără vederi și fără modele; regulile depind de arbore, așa că nu intră într-un domain pur (de reluat dacă arborele primește o abstracție în domeniul comun) |
| [x] | `languages/blade` | — | — | — | — | contribuție: inteligența limbajului peste parserul comun (`syntax-ts`); fără vederi și fără modele; regulile depind de arbore, așa că nu intră într-un domain pur (de reluat dacă arborele primește o abstracție în domeniul comun) |
| [x] | `languages/cpp` | — | — | — | — | contribuție: inteligența limbajului peste parserul comun (`syntax-ts`); fără vederi și fără modele; regulile depind de arbore, așa că nu intră într-un domain pur (de reluat dacă arborele primește o abstracție în domeniul comun) |
| [x] | `languages/css` | — | — | — | — | contribuție: inteligența limbajului peste parserul comun (`syntax-ts`); fără vederi și fără modele; regulile depind de arbore, așa că nu intră într-un domain pur (de reluat dacă arborele primește o abstracție în domeniul comun) |
| [x] | `languages/dockerfile` | — | — | — | — | contribuție: inteligența limbajului peste parserul comun (`syntax-ts`); fără vederi și fără modele; regulile depind de arbore, așa că nu intră într-un domain pur (de reluat dacă arborele primește o abstracție în domeniul comun) |
| [x] | `languages/dotenv` | — | da | — | — | contribuție: inteligența limbajului peste parserul comun (`syntax-ts`); fără vederi și fără modele; regulile depind de arbore, așa că nu intră într-un domain pur (de reluat dacă arborele primește o abstracție în domeniul comun); parcurgerea proiectului și citirile mutate în `lang-dotenv-infra` (`project_files`, `files_in`, `read_text`), legate în `lib.rs` |
| [x] | `languages/html` | — | — | — | — | contribuție: inteligența limbajului peste parserul comun (`syntax-ts`); fără vederi și fără modele; regulile depind de arbore, așa că nu intră într-un domain pur (de reluat dacă arborele primește o abstracție în domeniul comun) |
| [x] | `languages/http` | — | — | — | — | contribuție: inteligența limbajului peste parserul comun (`syntax-ts`); fără vederi și fără modele; regulile depind de arbore, așa că nu intră într-un domain pur (de reluat dacă arborele primește o abstracție în domeniul comun) |
| [x] | `languages/javascript` | — | — | — | — | contribuție: inteligența limbajului peste parserul comun (`syntax-ts`); fără vederi și fără modele; regulile depind de arbore, așa că nu intră într-un domain pur (de reluat dacă arborele primește o abstracție în domeniul comun) |
| [x] | `languages/json` | — | — | — | — | contribuție: inteligența limbajului peste parserul comun (`syntax-ts`); fără vederi și fără modele; regulile depind de arbore, așa că nu intră într-un domain pur (de reluat dacă arborele primește o abstracție în domeniul comun) |
| [x] | `languages/lua` | — | — | — | — | contribuție: inteligența limbajului peste parserul comun (`syntax-ts`); fără vederi și fără modele; regulile depind de arbore, așa că nu intră într-un domain pur (de reluat dacă arborele primește o abstracție în domeniul comun) |
| [x] | `languages/markdown` | — | — | — | — | contribuție: inteligența limbajului peste parserul comun (`syntax-ts`); fără vederi și fără modele; regulile depind de arbore, așa că nu intră într-un domain pur (de reluat dacă arborele primește o abstracție în domeniul comun) |
| [x] | `languages/php` | — | da | — | — | contribuție: inteligența limbajului peste parserul comun (`syntax-ts`); fără vederi și fără modele; regulile depind de arbore, așa că nu intră într-un domain pur (de reluat dacă arborele primește o abstracție în domeniul comun); găsirea PHP-ului (procese, disc) mutată în `lang-php-infra`, legată în `lib.rs` |
| [x] | `languages/scss` | — | — | — | — | contribuție: inteligența limbajului peste parserul comun (`syntax-ts`); fără vederi și fără modele; regulile depind de arbore, așa că nu intră într-un domain pur (de reluat dacă arborele primește o abstracție în domeniul comun) |
| [x] | `languages/sql` | — | — | — | — | contribuție: inteligența limbajului peste parserul comun (`syntax-ts`); fără vederi și fără modele; regulile depind de arbore, așa că nu intră într-un domain pur (de reluat dacă arborele primește o abstracție în domeniul comun) |
| [x] | `languages/toml` | — | — | — | — | contribuție: inteligența limbajului peste parserul comun (`syntax-ts`); fără vederi și fără modele; regulile depind de arbore, așa că nu intră într-un domain pur (de reluat dacă arborele primește o abstracție în domeniul comun) |
| [x] | `languages/twig` | — | — | — | — | contribuție: inteligența limbajului peste parserul comun (`syntax-ts`); fără vederi și fără modele; regulile depind de arbore, așa că nu intră într-un domain pur (de reluat dacă arborele primește o abstracție în domeniul comun) |
| [x] | `languages/yaml` | — | — | — | — | contribuție: inteligența limbajului peste parserul comun (`syntax-ts`); fără vederi și fără modele; regulile depind de arbore, așa că nu intră într-un domain pur (de reluat dacă arborele primește o abstracție în domeniul comun) |
| [x] | `languages/zig` | — | — | — | — | contribuție: inteligența limbajului peste parserul comun (`syntax-ts`); fără vederi și fără modele; regulile depind de arbore, așa că nu intră într-un domain pur (de reluat dacă arborele primește o abstracție în domeniul comun) |
| [x] | `project/folder-sizes` | da | da | da | da | domain+infra+porturi, vederi |
| [x] | `project/indexing` | da | — | da | da | căutarea în domain; motorul indexului: cântărit la 104(services), rămâne (un serviciu citit de workeri, lacătele lui doar mută date) |
| [x] | `project/local-history` | da | da | da | da | portul nou `WorkingFiles` + `LocalFiles`; datele și modelul pe porturi; vederea în `src/views/`; aplicația nu mai numește `history-fs`; serviciul care păstrează versiunile: cântărit la 104(services), rămâne; cifra din setări: modelul `HistoryUsage` |
| [x] | `project/path-marks` | — | da | — | — | fișierul marcajelor păstrat și citit, plus fișierele parcurse cu mărimea lor, mutate în `path-marks-infra`; regulile (ce ține fiecare folder, sugestiile) rămân în modul |
| [x] | `project/remote-projects` | da | da | da | da | motorul sesiunii (`session::State`) publică în `SessionShown` (`Shared`, prin inbox, după ce lasă lacătul): jurnalul transferurilor, câte rulează, ce trimite utilizatorul, ce e de trimis, comutatorul de urcare automată; jurnalul, „De trimis” și bara unui fișier citesc modelul; „Fișiere schimbate” are modelul `Walk` (parcurgerea copiei locale, cea mai nouă câștigă, evenimentele proiectului o marchează învechită prin inbox); fișierele modulului (conexiunile, aprobările, manifestul, outbox-ul, listarea locală, sumele de control) prin `remote-local`; fără `std::fs` în modul |
| [x] | `project/switcher` | — | — | — | da | vederile în `src/views/`; vederea verificată (fără lucru propriu de așteptat); fără I/O în modul |
| [x] | `project/tree` | — | da | da | — | căutarea de căi e modelul `PathFinding` (`src/application/path_search.rs`, pe firul `tree-search`; cea mai nouă câștigă; căzută = nimic găsit); citirea unui fișier și data schimbării unui folder în `project-tree-infra`; arborele însuși e al `workspace` (comun), panoul ține rândurile, câmpul nou și tragerea |
| [x] | `system/focus-mode` | — | — | — | — | contribuție: butonul și politica de evidențiere (stare atomică marcată); fără vederi, fără I/O |
| [x] | `system/keep-awake` | da | da | — | da | vederile în `src/views/`; vederea verificată (fără lucru propriu de așteptat); fără I/O în modul |
| [x] | `system/log-viewer` | — | da | — | da | fișierul jurnalului (deschis, parcurs pe bucăți, un interval de octeți citit) și fișierele de lângă el trec în `log-viewer-infra` (`LogFile`, `beside`); liniile, filtrul grilei și blocurile rămân în cititorul modulului (firul lui, un flux); sursa grilei (`LogSource`) e starea vederii, hrănită de flux |
| [x] | `system/profiler` | da | da | da | da | portul `RecordingFiles` + `Listed` în `profiling`; `LocalRecordings` în `profiling-collect`; modelele pe port; pagina făcută din înregistrare (`prepared`, `words`, nodurile grafului de flacără, `Cell`) în `application`; vederi; recorder-ul: cântărit la 104(services), rămâne (starea lui o scrie doar firul UI) |
| [x] | `system/relax` | — | — | — | da | vederea verificată: ține doar desenul (scena, ceasul ei, tranzițiile, widget-urile); setările vin din serviciul setărilor; nimic citit sau așteptat, deci fără model |
| [x] | `system/running-work` | — | — | — | da | vederile în `src/views/`; vederea verificată (fără lucru propriu de așteptat); fără I/O în modul |
| [x] | `system/services-panel` | — | — | — | da | vederile în `src/views/`; vederea verificată (fără lucru propriu de așteptat); fără I/O în modul |
| [x] | `system/sleep-timer` | — | — | — | — | serviciul care adoarme vederile grele (temporizator); fără vederi, fără I/O; tabelele procesului marcate |
| [x] | `system/task-manager` | da | — | da | da | cadrul (`Frame`, `Line`, DTO-ul `Part`), istoricul (cu ceasul primit) și grupurile în domain; eșantionul (tipurile procesului) și modelul vederii (filtrul `ui_kit`) rămân în modul; vederile în `src/views/`; hub-ul: fiecare privire (`Tick`) aduce o copie a istoriei, făcută pe firul colectorului, iar vederea principală și widget-ul o țin pe ea (istoria nu mai e împărțită sub lacăt cu firul) |
| [x] | `system/updates` | — | — | — | da | vederile în `src/views/`; vederea verificată (fără lucru propriu de așteptat); fără I/O în modul |
| [x] | `terminal/panel` | — | da | — | — | istoricul descărcat pe disc (`spill`: comprimat, sigilat cu cheia rulării, sub folderul proiectului) mutat în infra (`pty::spill`), cu testul lui; PTY-ul, emularea și parcarea erau deja acolo; sesiunea (`terminal_session`) e modelul procesului pe care vederea îl desenează; fără I/O în modul |
| [x] | `vcs/git` | da | da | da | da | schimbările (`ChangeSet`, `Shared`), istoricul (`History`) și commit-ul (`Staging`) erau deja modele; referințele depozitului sunt modelul `RefsRead` (`Shared`, citirea una câte una, `moved` prin inbox de pe orice fir); decorațiile editorului sunt modelul `Decorated` (`Shared` pe pool-urile proiectului prin noul `kernel::work::OnPools`: textele comise și blame-urile citite pe loturi, HEAD privit, anunțat o dată; diff-ul marginii pe firul lui, cerut prin outbox); toate citirile de pe disc prin portul `WorkingTree` (cu data unui fișier); tabelele procesului (sincronizări, munca pusă deoparte, operațiile, cache-ul `.gitignore`) rămân, cu motivul scris |
| [x] | `viewers/binary-files` | — | — | — | da | mărimea citită prin portul fișierelor (`FileSystem::stamp`), fără `std::fs`; vederea în `src/views/binary_view` |
| [x] | `viewers/charts` | da | da | da | da | port `ChartFiles` + `LocalFiles`; vederi |
| [x] | `viewers/image` | — | da | da | — | modelul `ImageFile` (`src/application/image_file.rs`): decodarea (cea mai nouă câștigă; căzută = „nu se poate citi”) și salvarea (dusă la capăt, așteptată la închidere până la 10 s) pe pool, prin portul `ImageDisk` cu adaptorul `LocalImages`; portul stă în `viewer-image-infra`, nu în domain, fiindcă tipurile lui (`Decoded`, `Transform`) sunt ale decodorului comun (infra); vederea ține doar ce desenează (imaginea pe GPU, zoom, rotire, fundal) |
| [x] | `viewers/markdown` | — | da | da | — | I/O-ul în infra (`web_fetch::local`); modelul `LayoutBuild` (`src/application/layout_build.rs`): cache-urile layout-ului (acasă, plecate cu o construire sau împrumutate pentru una pe loc), construirea pe pool-ul `markdown-layout` (una câte una, căzută = cache-uri noi și nu se reîncearcă la fel, o curățare lasă construirea plecată), layout-ul predat o dată; pool-ul propriu și canalul au dispărut; modelul `DiagramPicture` pentru fereastra diagramei: poza (cea mai nouă câștigă) și scrierile (una câte una, fiecare spusă); cache-urile pe chei (randări, imagini, web) rămân părți mici cu rezultatul lor pe cheie |
| [x] | `web/web-engine-install` | — | — | — | — | contribuție: anunțul și setările motorului web; instalarea e a platformei (`web-engine`); fără vederi |

**Verificat de `check-deps` (2026-12-02):** `xtask/src/anatomy.rs` refuză un fișier din
`src/application/` care numește `crate::views`, `std::fs` sau `std::process`. Când a fost
pusă, regula a prins patru locuri, reparate în același pas:
- `structure`: numele pool-ului, mutat lângă model;
- `indexing`: `ExactState`, mutat în domain;
- `remote-projects`: folderul de date, făcut de `config`;
- `vcs-git`: diff-ul și colorarea lui (`FileDiff`, `read_diff`, `syntax`), mutate în
  `application`. Fișierul de lucru se citește prin `WorkingTree`, care a primit `size`.

**Detaliile modulelor atinse pe ramură (ce s-a mutat):**

| Modul | domain/ (DTO, reguli, porturi) | infra/ (adaptoare) | modele pe porturi | stare |
|---|---|---|---|---|
| `remote-projects` | `paths` (join, parent, folder_key), `suggestions` (folderele locale prin port, cele de pe server), portul `LocalFolders`, `Folders`, `Unwired`; protocoalele, planul și manifestul sunt ale comunului `remote` | crate nou `remote-local` (`LocalDisk`: folderele locale, home); `remote-ftp`, `remote-sftp` ca înainte | descărcarea (`download`, cu DTO-ul `Download`) trecută din vedere în `application`; `Wizard::with_folders`; niciun model nu mai cheamă vederi; cele 8 vederi și părți în `src/views/` | în lucru: motorul sesiunii (`session::State`), `config` (conexiunile și secretele pe disc), `pool`, `transfers`, `outgoing`: la pasul serviciilor |
| `vcs-git` | portul `WorkingTree` (calea reală a unui fișier, textul lui), `Tree`, `Unwired`; regulile git sunt ale comunului `version_control` (portul `Repository`) | `git`: `GitRepository` și acum `LocalTree` | `ChangeSet::new(tree)`, fără `std::fs`; `crate::tree()` în `lib.rs`; cele 13 vederi și părți în `src/views/` | în lucru: serviciile (`status`, `sync`, `refs_store`, `switch`, `stash`, `branches`) la pasul serviciilor; meniurile și decorațiile: contribuții |
| `folder-sizes` | `Node`, `Report`, `Progress`, limitele, `kept` (cele mai mari păstrate, restul adunate), `report_file`, portul `SizesDisk` | `LocalDisk`: parcurgerea discului (cu `Visit`), JSON-ul păstrat | `Sizes::new(disk)`; vederea în `src/views/sizes`, legată în `lib.rs` cu `LocalDisk` | done |
| `indexing` | căutarea: `Asked`, `Searched`, `search` (peste portul gazdei `ProjectQueries`); `exact`: `Files`, `Found`, `Scan`, `replace_plan` (cu DTO-ul `Replace`); `patterns`: tipar de nume de fișier, eroarea citibilă; `fakes` (feature) pentru teste | căutarea n-are I/O al ei (citește prin portul gazdei); motorul indexului (`index`, `feed`, `paths`, `semantic`) trece la pasul serviciilor motoare | `Search` doar orchestrează; vederile în `src/views/` (`search_view`, `search_panel`) | done (căutarea); motorul: la servicii |
| `refactoring` | — regulile sunt ale domeniului comun `refactor` (`plan_rename`, `find_calls`, `scan_for_move`), peste porturile din `RenameContext` / `SignatureContext` / `MoveContext` | — fără I/O al lui (sursele vin prin porturile contextelor) | `Finding<T>` doar orchestrează; vederile și părțile lor (`plan_list`, `page`, `name_field`, `param_fields`) în `src/views/` | done |
| `http-client` | `private_files` (care medii sunt ale utilizatorului, ținute în afara depozitului, cu testul lor); portul `HttpFiles` (citire, scriere întreagă, începutul unui fișier, `.gitignore`), `Files`, `Unwired` | crate nou `http-files`: `LocalFiles` (fostul `gitignore`, scrierea atomică); `http-transport`, `http-scripts` ca înainte | `EnvFiles`, `RequestFile`, `Response` primesc portul, fără `std::fs`; `crate::files()` din `lib.rs` e singurul loc care numește infra; cele 10 vederi și părți în `src/views/` | în lucru: serviciile (`runs`, `job`, `auth`, `importing`, `collections`, `page`) la pasul serviciilor; `format` (pur) de cântărit pentru domain |
| `viewer-charts` | `data-tables` (tabelele din orice document) și portul nou `files::ChartFiles` (salvarea unui grafic), cu `Unwired` | `LocalFiles`: SVG-ul scris, PNG-ul rasterizat (fostul `export.rs`, cu testul lui) | `ChartTables` orchestrează; `ChartPane` și `ChartFileView` primesc portul, legat o dată în `lib.rs` (`LocalFiles`); vederile (`file_view`, `pane`, `panel`) în `src/views/` | done |
| `canvas` | portul `Sources` (sursele proiectului citite de graf), cu `Unwired`; graful e al domeniului comun `code_intelligence` | `LocalSources`: un fișier, până la mărimea maximă a unei surse, numărat pe rândul modulului (cu test) | `GraphBuild::new(sources)`; `Canvas::new` / `Builder::new`, legat în `lib.rs`; vederile și părțile lor în `src/views/` | done |
| `structure` | — regulile sunt ale domeniului comun (`code_intelligence::usages`) | — fără I/O al lui (sursele vin prin portul gazdei `ProjectQueries`) | `UsageSearch` orchestrează; panoul, desenul lui și partea `usages` în `src/views/` | done |
| `agent-chat` | `acp`: conversația, protocolul și acum `agent`: `Event`, porturile `AgentLink` (procesul care rulează) și `AgentStarter` (pornirea, cu DTO-ul `Start`), `Unwired` | `acp-client`: `AgentProcess` implementează `AgentLink`, `Processes` implementează `AgentStarter` | `Chat` ține un `Box<dyn AgentLink>` și primește pornitorul în `Begin`; `ChatView::new(starter)`, legat în `lib.rs`; vederile (`view`, `field`, `layout`) în `src/views/` | done |
| `database-console` | `jump`: filtrul salturilor (cu testele lui), portul `ConsoleFiles`, `Files`, `Unwired` | `LocalFiles` (`read_head`) | `ConsoleTexts::new(files)`; cele 14 vederi și părți în `src/views/`; `JumpProvider { files }` legat în `lib.rs` | în lucru: motoarele (`Runner`, `Histories`, `schema`, `consoles`) la pasul serviciilor; regulile din `checks`, `edit`, `layout`, `results` de cântărit pentru domain |
| `local-history` | `history`: `HistoryStore` și acum `WorkingFiles` (fișierul de lucru citit pentru comparație) | `history-fs`: `DiskHistory` și acum `LocalFiles` (numără pe rândul modulului) | `Versions::new(store, working)`; `HistoryData` / `FollowData` cu porturi (`dyn`), legate în `lib.rs` (`store_in`, `working`, `HistoryData::on_disk` pentru aplicație); vederea în `src/views/` | done (serviciul `service.rs`: la servicii) |
| `profiler` | `profiling`: formatul, sumarul și acum `files`: `Listed`, `MOST`, portul `RecordingFiles`, `Unwired` | `profiling-collect`: colectorul și acum `LocalRecordings` | `Recordings::new(folder, files)`, `Reading::new(path, files)`; `RecordingsView::new(files)`, `ProfileView::new(path, files)`, legate în `lib.rs` (`recordings()`); vederile în `src/views/` | done; pagina făcută din înregistrare (`prepared`, `words`, `flame::nodes`, `Cell`) trecută în `application`, așa că modelul nu mai citește din vederi; recorder-ul: la servicii |
| `task-manager` | `collector::{frame, history}` (`Line::new(Part)`, `History::new(…, now)`: domeniul nu citește ceasul), `model::groups` (`belongs((frame, grouping), …)`) | — I/O-ul e al surselor raportate (platforma); eșantionul citește tipurile `process-stats` și rămâne în modul | `Listing` orchestrează; `sample`, `view_model`, `format` rămân în modul (prezentare); vederile (`view`, `confirm`, `layout`, `widget`) în `src/views/` | done; hub-ul: la servicii |

## 8. Hotărât de utilizator (2026-12-01)

1. **Numele crate-ului** de stări: `reactive`.
2. **B peste tot:** fiecare modul cu toate trei (secțiunea 3.4).
3. **Numele pachetelor mutate rămân** (`git`, `pty`…): mutări mai mici; redenumirea, dacă se
   vrea, e un pas separat.
4. **Pilotul:** `profiler`, apoi `keep-awake`.
5. **Ordinea modulelor mari** (104s–104y): `local-history`, `task-manager`, `http-client`,
   `vcs-git`, `remote-projects`, restul, bazele de date la urmă.
6. **Bugetul de fire** se propune după 104d, din cifre, și se confirmă atunci; la fel pragul de
   build de la poarta 104l (propus: +5 % curat).
7. **Regula de fire se întinde și peste `crates/infra`** (cu motivele scrise).
8. **Grupurile nu se contopesc** în planul acesta (Task Manager-ul arată la fel); se rediscută
   după cifrele de la 104p.
9. **Când:** acum, pe branch-ul `modularity`; fiecare commit cu titlul începând cu pasul
   (`104c: …`), ca un pas să poată fi luat înapoi cu `git revert`.

### Întrebări deschise ale analizei (de lămurit la pasul scris)

- Câte fire sunt în viață cu un proiect deschis și cât e vârful: nemăsurat (104a).
- Dacă platforma unește trezirile apropiate (mai multe `wake()` → un `on_wake`): necitit; se vede
  din sonda `Cause::Wake` (104a).
- Dacă între un input și cadrul lui se face poll: de verificat la 104k (hotărăște când se aplică
  un mesaj trimis de vedere).
- `Viewer` cere `Send`; dacă un `Shared<M>` cu lacăt necontestat e destul de ieftin la desen
  (zeci de citiri pe cadru) sau desenul ia o singură dată lacătul pe cadru: de măsurat la 104g.
- `app-updates` / `self-update` sunt folosite și de aplicație: rămân comune sau intră în familia
  `updates` cu aplicația cerând prin contract? Neatins în planul acesta.

---

## 9b. Lista vederilor (regula 7e: fiecare cu modelul ei)

Inventar făcut din cod (2026-12-01): toate cele 76 de vederi și panouri ale modulelor. Unele țin
doar ce primesc (o întrebare, un text de arătat) și n-au nimic de așteptat; acolo modelul e
proprietățile primite, iar asta se verifică și se scrie la rândul lor. **Stare:** `done` (pe
modelul ei, cu teste pe `Manual`), `de verificat` (doar proprietăți, de confirmat), gol (de
făcut).

| Modul | Vedere | Câmpuri | Așteptări | Model | Stare |
|---|---|---|---|---|---|
| `ai/agent-chat` | `ChatView` | 22 | 0 | `Chat` (faza agentului cu procesul lui, sesiunea, conversația, problema; pornirea și ce i se trimite procesului ca efecte); câmpul și așezarea: ale vederii | done |
| `ai/agent-sessions` | `SessionsPanel` | 57 | 0 | `SessionsRead` (`Store`) | done |
| `appearance/theme-studio` | `Studio` | 56 | 0 | `ThemeEdit` (`Store`) | done |
| `database/console` | `ConfirmView` | 9 | 0 | verificat: dialog peste o cerere dată, fără lucru propriu | done |
| `database/console` | `HistoryView` | 21 | 0 | verificat: citește serviciul `Histories` după generația lui (motorul: la serviciile de după vederi) | done |
| `database/console` | `JumpView` | 17 | 0 | `ConsoleTexts` (textele consolelor, citite o dată, pe rând, prin inbox, pe pool-ul consolei proiectului) | done |
| `database/console` | `ParamsView` | 15 | 0 | verificat: formularul parametrilor peste o cerere dată | done |
| `database/console` | `ProfileView` | 55 | 0 | `ProfileRead` (`Store`, pe runtime-ul consolei): planul arătat, regulile ignorate și constatările arătate, filtrul de severitate, faptele tabelelor (din starea publicată, nu din lacătul motorului), statisticile cerute o dată, exportul JSON dus la capăt | done |
| `database/console` | `RenameView` | 8 | 0 | verificat: dialog; cererea citită înainte de deschidere (`host.spawn`) | done |
| `database/console` | `ResultView` | 17 | 0 | partea de date a consolei, publicată de motor în `ConsoleState` (104(services)) | done |
| `database/console` | `ResultsTab` | 4 | 0 | verificat: container care arată vederea serviciului ales; fără stare proprie | done |
| `database/diagram` | `RelationsView` | 40 | 1 | `SchemaRead` (`Store`) | done |
| `database/explorer` | `DataView` | 52 | 1 | `TableData` (`Store`): sursa deschisă, tabelele listate și numărate, încărcarea, eroarea; amprenta și mărimea fișierului citite pe `db-files` (nu pe firul UI); veștile discului și ale structurii prin inbox; vederea ține tabela arătată, grila și desenul | done |
| `database/explorer` | `DatabaseWindow` | 24 | 0 | `ExplorerFeed` (`Store`): ce se aude (schimbările comasate, veștile de conexiune, prin inbox), sursele eșuate, citirile prin actorii surselor; arborele (`SourceTree`) e modelul pur al ferestrei | done |
| `database/explorer` | `PreviewView` | 8 | 0 | verificat: dialog de confirmare peste o cerere dată | done |
| `database/explorer` | `SchemaView` | 32 | 0 | `SchemaPlan` (`Store`): planul schimbărilor (cel mai nou), structurile indicate de chei, rularea și cum s-a încheiat | done |
| `database/explorer` | `SourcesView` | 34 | 1 | `SourcesApply` (`Store`): parolele păstrate după Apply, eșecul spus o dată, închiderea după păstrare; proba: `ConnectionTest` | done |
| `database/extractors` | `FormatsView` | 10 | 0 | verificat: formular; formatele date trec printr-un tabel al procesului (`process_wide.rs`, marcat): de trecut pe o cerere | done |
| `diagrams/diagram-editor` | `DiagramView` | 39 | 2 | `DiagramFile` (`Store`) | done |
| `diagrams/diagram-files` | `DiagramsPanel` | 24 | 2 | `DiagramFiles` (`Store`) | done |
| `diagrams/diagram-web` | `DiagramWebView` | 31 | 1 | `DiagramDoc` (`Store`) | done |
| `diagrams/diagrams` | `DiagramView` | 13 | 1 | `ClassBuild` (`Store`) | done |
| `editing/colors` | `PickerView` | 6 | 0 | verificat: componenta `ColorPicker`, fără lucru propriu | done |
| `editing/compare` | `Compare` | 51 | 1 | `Diffing` (`Store`) | done |
| `editing/language-levels` | `PickerView` | 5 | 0 | verificat: lista nivelurilor, dată la deschidere | done |
| `editing/language-servers` | `LogView` | 8 | 0 | verificat: citește jurnalul serviciului după generația lui; ține doar derularea | done |
| `editing/refactoring` | `MoveView` | 17 | 0 | `Finding<MoveFacts>` (ce atinge mutarea); destinația: controlul formularului | done |
| `editing/refactoring` | `RenameView` | 18 | 0 | `Finding<Plan>` (locurile) și `Finding<Vec<Conflict>>` (conflictele numelui); numele și bifele: controalele formularului | done |
| `editing/refactoring` | `SignatureView` | 17 | 0 | `Finding<Calls>` (apelurile); parametrii editați: controalele formularului | done |
| `editing/refactoring` | `UsagesView` | 12 | 0 | `Finding<Plan>` (căutarea, cea mai nouă câștigă, oprită la închidere) | done |
| `http/http-client` | `ChainView` | 14 | 0 | `Layout<Graph>` (textul și graful așezat, cel mai nou text câștigă; textul de la Play vine prin inbox, nu printr-un lacăt) | done |
| `http/http-client` | `CollectionView` | 14 | 0 | container: arborele (partea lui) și `RequestEditor` (modelul `RequestFile`); ține doar așezarea. Răspunsul gazdei (interogările proiectului) vine încă printr-un `Arc<Mutex>`: de trecut pe un `Answer` | done |
| `http/http-client` | `EnvView` | 25 | 0 | `EnvFiles` (folderul, textele citite și scrise, tabelele citite, numele scrise, eroarea; citirea, așteptarea și scrierea ca efecte); tabelele editate: formularul | done |
| `http/http-client` | `PreviewView` | 7 | 0 | `Deferred` pentru clicul care scrie pagina și o deschide (componenta acțiunilor pregătite) | done |
| `http/http-client` | `RequestEditor` | 38 | 0 | `RequestFile` (textul fișierului, locul cererii, ciorna citită, mediile, eroarea; citirea, așteptarea, scrierea și trimiterea după scriere ca efecte); formularul: controalele | done |
| `http/http-client` | `ResponseView` | 16 | 0 | `Response` (ce arată tab-ul: rulează, ce a venit, eșuat, partea făcută lizibilă; pagina Preview; pregătirea și pagina ca efecte); acțiunile meniului: `Deferred` | done |
| `insight/canvas` | `Canvas` | 25 | 0 | graful: `GraphBuild` (proiectul, catalogul păstrat, graful făcut; construirea ca efect, cea mai nouă câștigă), prin partea `graph::Builder` | done |
| `insight/structure` | `StructurePanel` | 22 | 0 | utilizările: `UsageSearch` (declarația căutată, ce s-a găsit; căutarea ca efect), prin partea `usages::Usages` | done |
| `project/folder-sizes` | `SizesView` | 12 | 0 | `Sizes` (folderul, măsurătoarea, progresul, drumul; citirea și măsurarea ca efecte) | done |
| `project/indexing` | `SearchView` | 11 | 0 | `Search` (ce a găsit căutarea cea mai nouă, locul `nume:linie`, toate aparițiile: liniile, starea, potrivirea; căutarea și scanarea ca efecte) | done |
| `project/local-history` | `HistoryView` | 19 | 1 | `Versions` | done |
| `project/remote-projects` | `ChangedFiles` | 33 | 1 | `Walk<(Span, Read)>` (`Store`) | done |
| `project/remote-projects` | `ConnectView` | 21 | 0 | `Wizard` (pasul, alegerile, sesiunea, arborele, descărcarea, salvarea) | done |
| `project/remote-projects` | `PendingList` | 12 | 0 | citește `SessionShown`, modelul comun al sesiunii (104(services)) | done |
| `project/remote-projects` | `PropertiesView` | 16 | 0 | `PropertiesEdit` (ce s-a citit, editările, contul ales, măsurarea, aplicarea); sumele de control: partea `Checksums`, cu fluxul ei marcat | done |
| `project/remote-projects` | `TransferLog` | 11 | 0 | citește `SessionShown`, modelul comun al sesiunii (104(services)) | done |
| `project/remote-projects` | `TransferReview` | 12 | 0 | `Review` (faza, schimbările, bifele, progresul; compararea și aplicarea ca efecte) | done |
| `project/switcher` | `SwitcherView` | 10 | 0 | verificat: ferestrele date de gazdă; pozele făcute o dată pe generație | done |
| `project/tree` | `ProjectPanel` | 26 | 0 |  |  |
| `system/keep-awake` | `ScreenView` | 4 | 0 | verificat: animația ecranului, fără lucru de așteptat | done |
| `system/log-viewer` | `LogFileView` | 15 | 0 | verificat: componenta `DataGrid` cu sursa ei (`LogSource`); vederea ține doar detaliile arătate | done |
| `system/profiler` | `ConsentView` | 11 | 0 | verificat: formularul acordului; înregistrarea e a procesului (`recording.rs`, marcată) | done |
| `system/profiler` | `ProfileView` | 17 | 0 | modelele Profiler-ului | done |
| `system/profiler` | `RecordingsView` | 13 | 0 | modelele Profiler-ului | done |
| `system/relax` | `RelaxView` | 20 | 0 |  |  |
| `system/running-work` | `RunningView` | 9 | 0 | verificat: întrebarea dată la închidere, fără lucru propriu | done |
| `system/services-panel` | `Note` | ? | ? |  |  |
| `system/services-panel` | `ServicesPanel` | 38 | 0 | verificat: gazda vederilor serviciilor; rândurile din providerii contribuiți (în memorie), fără lucru de așteptat | done |
| `system/task-manager` | `ConfirmView` | 7 | 0 | verificat: dialog de confirmare peste o întrebare dată | done |
| `system/task-manager` | `TaskManager` | 57 | 0 | `Listing` | done |
| `system/updates` | `NotesView` | 5 | 0 | verificat: notele date la deschidere (`ReadText`) | done |
| `terminal/panel` | `TerminalView` | 47 | 0 |  |  |
| `vcs/git` | `BranchPicker` | 6 | 0 | listă aleasă dintr-o cerere dată la deschidere, fără lucru propriu | done |
| `vcs/git` | `ChangesList` | 14 | 0 | modelul proiectului `ChangeSet` (`Shared`, prin `status::changes`); comparația: `Deferred` al clicului, ca în `CommitView` | done |
| `vcs/git` | `CommitView` | 43 | 1 | `Staging` | done |
| `vcs/git` | `ConflictsList` | 18 | 0 | `GitWrite<()>` pentru acțiunea pe fișier; lista: modelul proiectului `ChangeSet` (`Shared`); versiunile: `Deferred` al clicului | done |
| `vcs/git` | `LogView` | 62 | 2 | `History` | done |
| `vcs/git` | `PushDialog` | 17 | 0 | formular fără lucru propriu: cererea citită înainte de deschidere, push-ul în serviciul de sincronizare | done |
| `vcs/git` | `RefDialog` | 13 | 0 | `GitWrite<()>` (scrierea și ce a ieșit din ea); numele și bifa: controalele formularului | done |
| `vcs/git` | `StashDialog` | 16 | 0 | `GitWrite<()>`; mesajul și bifele: controalele formularului | done |
| `vcs/git` | `SwitchDialog` | 15 | 0 | `GitWrite<Option<String>>` (schimbarea, munca pusă deoparte) | done |
| `viewers/binary-files` | `BinaryView` | 5 | 0 | verificat: mărimea citită la deschidere de provider; fără lucru de așteptat | done |
| `viewers/charts` | `ChartFileView` | 11 | 0 | `ChartTables` (tabelele găsite în document, cel desenat; citirea ca efect, cea mai nouă câștigă); panoul graficului: partea comună `ChartPane`, cu pregătirea ei | done |
| `viewers/image` | `ImageViewer` | 22 | 1 |  |  |
| `viewers/markdown` | `DiagramView` | 11 | 2 |  |  |
| `viewers/markdown` | `MarkdownViewer` | 32 | 0 |  |  |

**Cum se trec vederile mari pe model** (rețeta lui `CommitView`, de urmat la fiecare):
1. **Modelul** în `src/application/<nume>.rs`, ținut de vedere într-un `Store`:
   - ce se citește sau se așteaptă, plus alegerile cu înțeles;
   - mesajele sunt intențiile utilizatorului și rezultatele;
   - joburile sunt efectele, iar scrierile pe `start_kept`.
2. **Răspunsurile gazdei** printr-un `Answer` legat de inbox. Fluxurile de la un fir propriu
   (o sesiune deschisă) vin ca mesaje în inbox.
3. **Vederea** ține doar desenul și controalele: câmpurile de text, focusul, scroll-ul, hover-ul,
   dreptunghiurile. Valorile câmpurilor ajung în model cu mesajul care le folosește. Ce trebuie
   pus înapoi într-un câmp, modelul îl ține într-un `Tracked`, iar vederea îl aplică o dată pe
   schimbare (după `stamp`).
4. **Testele vederii** pornesc prin mesajele modelului; modelul are testele lui pe `Manual`.
5. **Serviciile de proiect** citite de vederi trec pe `Shared` (sesiunea `remote-projects`,
   sesiunile și catalogul bazelor de date, consolele).

**`ConnectView` → `application::Wizard`** (făcut; vederea a rămas cu 21 de câmpuri de desen):
- pasul;
- alegerile: protocol, autentificare, mod, limite, mutările, încărcarea automată, unde se
  păstrează;
- cui îi aparțin fișierele;
- starea și câmpul greșit;
- amprenta necunoscută și cea acceptată;
- sesiunea de navigare: cererile ei sunt un flux, iar răspunsurile intră ca mesaje în inbox;
- folderul curent, listarea, rădăcina, arborele, excluderile, folderele și conturile
  serverului;
- conexiunea editată, parola păstrată;
- descărcarea (cu progresul), salvarea, citirea parolei, folderele locale sugerate, iar la
  final închiderea sau deschiderea proiectului.

## 9. Lista modulelor (cerută 2026-12-01: niciunul uitat)

Toate cele 83 de module, pe grupuri, cu pasul în care se fac. Fiecare are de bifat trei lucruri:
- **familie:** `domain/` și `infra/` lângă crate-ul modulului (varianta B, toate trei), cu ce e
  al lui mutat acolo (din lista `!` a lui `check-deps`);
- **model:** starea pe care o citesc vederile pe `reactive` (unde are stare care așteaptă disc,
  rețea, procese sau fire; „—” unde n-are);
- **fire:** canalele, `try_recv`, `sleep` și firele proprii trecute pe `kernel::work` (104n, 104o).

**Stare:** `done` (toate trei gata și verificate), `în lucru`, gol (neînceput). Un modul primește
`done` doar după gate-ul pasului lui.


### ai

| Modul | Linii | Pas | Familie | Model | Fire | Stare |
|---|---|---|---|---|---|---|
| `agent-chat` | 1325 | 104z | 104q: `domain/` (`acp`), `infra/` (`acp-client`) | — (rezultatele pe `Pending`) | 104n: `Pending` (104o: ceasul); starea protocolului: împărțită cu motiv (vederea doar golește evenimentele, ca dintr-un inbox, trezită după lacăt); liniile trimise: flux marcat | done |
| `agent-claude` | 562 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `agent-cline` | 258 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `agent-planned` | 83 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `agent-sessions` | 3983 | 104x | `domain/`, `infra/` | — (rezultatele pe `Pending`) | citirea panoului pe `Pending` | done |
| `mcp-server` | 1039 | 104z | 104q: `infra/` (`mcp-transport`); `domain/`, `infra/` (104z(family)) | — | `Reply::waited` (răspuns care poate fi refuzat) | done |

### appearance

| Modul | Linii | Pas | Familie | Model | Fire | Stare |
|---|---|---|---|---|---|---|
| `file-icons` | 155 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `icon-packs` | 445 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `theme-decorations` | 5514 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `theme-studio` | 5677 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `themes-builtin` | 700 | 104z | `domain/`, `infra/` | — | nimic rămas | done |

### database

| Modul | Linii | Pas | Familie | Model | Fire | Stare |
|---|---|---|---|---|---|---|
| `data-extractors` | 2027 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `database-console` | 28787 | 104y | `domain/`, `infra/` (104z(family)) | făcut: fiecare vedere cu modelul ei (lista 9b), motoarele publică în modele `Shared` (104(services)) | închiderea conexiunilor neatinse pe ceasul procesului; ordinea locală și exportul profilului pe `Slot`; lista consolelor, textele căutării, conexiunea schemei: marcate; rămâne coada verificărilor (pe ceasul runtime-ului, al testelor și el) | done |
| `database-csv` | 66 | 104z | 104q: `infra/` (`db-csv`); `domain/`, `infra/` (104z(family)) | — | rămâne o pauză de reîncercare la redenumirea fișierului ținut de alt proces (Windows), pe worker | done |
| `database-diagram` | 3129 | 104z | `domain/`, `infra/` | — (rezultatele pe `Pending`) | 104n: `Pending` (104o: ceasul); waker-ul pe `WakeSlot` (trezea sub lacăt) | done |
| `database-explorer` | 22327 | 104y | `domain/`, `infra/` (104z(family)) | făcut: fiecare vedere cu modelul ei (lista 9b), motoarele publică în modele `Shared` (104(services)) | waker-ele pe `WakeSlot`; răspunsurile (previzualizarea, structura, parolele) pe `Slot`; închiderea sesiunilor neatinse și scrierea aranjărilor pe ceasul procesului; sesiunile, catalogul, testul conexiunii, numele diagramei: stare de serviciu marcată; rămâne `OnConnect` (un apel, nu un waker) | done |
| `database-external` | 163 | 104z | 104q: `infra/` (`db-protocol`); `domain/` (104z(family)) | — (rezultatele pe `Pending`) | ultimele cuvinte ale driverului: un `Condvar` și `wait_for` (fără bucle de `sleep`); cererile, rândurile și starea driverului: fluxuri și stare împărțită marcate; rămân 2 pauze în driverul de test (`toy`: o interogare lentă care urmărește anularea) | done |
| `database-mysql` | 46 | 104z | 104q: `infra/` (`db-mysql`); `domain/`, `infra/` (104z(family)) | — | rămâne semnalul `oneshot` de oprire al driverului asincron (tokio), intern | done |
| `database-postgres` | 43 | 104z | 104q: `infra/` (`db-postgres`); `domain/`, `infra/` (104z(family)) | — | notițele serverului: împărțite cu motiv (în driver) | done |
| `database-sqlite` | 69 | 104z | 104q: `infra/` (`db-sqlite`); `domain/`, `infra/` (104z(family)) | — | nimic rămas | done |

### diagrams

| Modul | Linii | Pas | Familie | Model | Fire | Stare |
|---|---|---|---|---|---|---|
| `diagram-editor` | 7285 | 104x | `domain/`, `infra/` | — (rezultatele pe `Pending`) | doar fluxuri (miniaturi, măști): rămân canale; citirea și exportul pe `Pending`, waker-ul pe `WakeSlot`; miniaturile și plăcile: fluxuri marcate | done |
| `diagram-files` | 923 | 104z | `domain/`, `infra/` | — | listarea și operațiile pe `Pending`, waker-ul pe `WakeSlot` | done |
| `diagram-web` | 3353 | 104z | `domain/`, `infra/` | — | inbox-ul: flux marcat; waker-ul pe `WakeSlot` | done |
| `diagrams` | 915 | 104z | `domain/`, `infra/` | — (rezultatele pe `Pending`) | 104n: `Pending` (104o: ceasul) | done |

### editing

| Modul | Linii | Pas | Familie | Model | Fire | Stare |
|---|---|---|---|---|---|---|
| `colors` | 667 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `compare` | 2847 | 104z | `domain/`, `infra/` | — (rezultatele pe `Pending`) | 104n: `Pending` (104o: ceasul) | done |
| `emmet` | 847 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `language-levels` | 263 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `language-servers` | 5703 | 104x | `domain/`, `infra/` | — (rezultatele pe `Pending`) | 6 `sleep` → semnalul `Ending` / `Condvar` (rămân 2, pentru instantanee); „Add a server” pe `Pending`; descărcările: fir propriu, cu motiv (nu așteaptă la coadă); rămân cele 2 `sleep` ale lui `wait_known` (doar instantaneele) | done |
| `quality` | 1594 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `refactoring` | 3296 | 104z | `domain/`, `infra/` | — (rezultatele pe `Pending`) | 104n: `Pending` (104o: ceasul) | done |

### frameworks

| Modul | Linii | Pas | Familie | Model | Fire | Stare |
|---|---|---|---|---|---|---|
| `fw-htmx` | 410 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `fw-laravel` | 561 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `fw-react` | 337 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `fw-symfony` | 2192 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `fw-vue` | 393 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `fw-yii` | 139 | 104z | `domain/`, `infra/` | — | nimic rămas | done |

### http

| Modul | Linii | Pas | Familie | Model | Fire | Stare |
|---|---|---|---|---|---|---|
| `http-client` | 12378 | 104u | 104q: `infra/http-transport`, `infra/http-scripts` | `RunList` (`Store` sub lacătul `Runs`): rulările, mediile, bugetul de memorie | bara pe `Pending`; 3 sloturi pentru răspunsurile gazdei + lacătul token-urilor rămân (cu motiv) | done |

### insight

| Modul | Linii | Pas | Familie | Model | Fire | Stare |
|---|---|---|---|---|---|---|
| `canvas` | 2728 | 104z | `domain/`, `infra/` | — (rezultatele pe `Pending`) | 104n: `Pending` (104o: ceasul) | done |
| `structure` | 1004 | 104z | `domain/`, `infra/` | — (rezultatele pe `Pending`) | 104n: `Pending` (104o: ceasul) | done |

### languages

| Modul | Linii | Pas | Familie | Model | Fire | Stare |
|---|---|---|---|---|---|---|
| `lang-bash` | 90 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `lang-blade` | 283 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `lang-cpp` | 141 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `lang-css` | 1096 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `lang-dockerfile` | 84 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `lang-dotenv` | 2645 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `lang-html` | 698 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `lang-http` | 679 | 104z | `domain/`, `infra/` | — | cache-ul mediilor: împărțit cu motiv | done |
| `lang-javascript` | 2410 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `lang-json` | 149 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `lang-lua` | 79 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `lang-markdown` | 345 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `lang-php` | 10457 | 104z | `domain/`, `infra/` | — | firul detectării: propriu, cu motiv (rândul lui PHP în Task Manager) | done |
| `lang-scss` | 59 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `lang-sql` | 1198 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `lang-toml` | 72 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `lang-twig` | 240 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `lang-yaml` | 67 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `lang-zig` | 78 | 104z | `domain/`, `infra/` | — | nimic rămas | done |

### project

| Modul | Linii | Pas | Familie | Model | Fire | Stare |
|---|---|---|---|---|---|---|
| `folder-sizes` | 1139 | 104z | `domain/`, `infra/` | — (rezultatele pe `Pending`) | 104n: `Pending` (104o: ceasul) | done |
| `indexing` | 4522 | 104x | `domain/`, `infra/` | — (rezultatele pe `Pending`) | indexul și căutarea pe `Pending`; `exact` rămâne flux; starea indexului de căi: semnalele evenimentelor ca flag-uri, fără lacăt împărțit; indexul simbolurilor: tipul contractului; potrivirile exacte: flux marcat; coada indexului: fir propriu, cu motiv | done |
| `local-history` | 1377 | 104s | `domain/` (`history`), `infra/` (`history-fs`) | `Versions` pe proiect (`Shared`, `PerProject`) | canalul vederii scos; citirile prin model, „Revert” pe `Deferred` | done |
| `path-marks` | 523 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `project-switcher` | 865 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `project-tree` | 3531 | 104z | `domain/`, `infra/` | — (rezultatele pe `Pending`) | 104n: `Pending` (104o: ceasul); waker-ul pe `WakeSlot`; ce aud evenimentele și loturile listării: împărțite cu motiv; lipirea: flux marcat | done |
| `remote-projects` | 14314 | 104w | 104q: `infra/remote-ftp`, `infra/remote-sftp`; `domain/` (104z(family)) | făcut: fiecare vedere cu modelul ei (lista 9b), motoarele publică în modele `Shared` (104(services)) | 7 citiri → `Pending`; fluxurile (browser, recenzie, sume, aplicare) rămân canale; măsurarea și aplicarea proprietăților pe `Pending` (`start_kept`), progresul marcat; verificarea permisiunilor așteaptă transferurile pe un `Condvar`; firele de conexiune și cozile: proprii, cu motiv; rămân 2 pauze de reîncercare (pe worker) | done |

### system

| Modul | Linii | Pas | Familie | Model | Fire | Stare |
|---|---|---|---|---|---|---|
| `focus-mode` | 388 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `keep-awake` | 1127 | 104m | done | — (nimic nu așteaptă) | done | done |
| `log-viewer` | 1802 | 104z | `domain/`, `infra/` | — | cititorul: flux marcat | done |
| `profiler` | 3308 | 104j–104l | done | done (lista, citirea; înregistrarea pe starea ei, cu motiv) | done | done |
| `relax` | 2218 | 104z | `domain/`, `infra/` | — | rămâne o pauză doar a cârligului de instantaneu (`snapshot:settled`) | done |
| `running-work` | 829 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `services-panel` | 2229 | 104z | `domain/`, `infra/` | — | waker-ul pe `WakeSlot` | done |
| `sleep-timer` | 334 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `task-manager` | 9665 | 104t | — (nimic al ei în afara crate-ului: vezi 104t Lăsat) | `Listing` (`Store`) + lista pe `Derived` | firul colectorului rămâne (cu motiv) | done |
| `updates` | 1544 | 104z | `domain/`, `infra/` | — | nimic rămas | done |

### terminal

| Modul | Linii | Pas | Familie | Model | Fire | Stare |
|---|---|---|---|---|---|---|
| `terminal-panel` | 4233 | 104x | 104q: `infra/` (`pty`); `domain/` (104z(family)) | — (rezultatele pe `Pending`) | nimic rămas (104o: bucle pe ceas; 104q: `pty` în `infra/`); trezirea amânată pe ceasul procesului (fără fir propriu); rândurile „pe drum” așteptate pe un `Condvar`; starea cititorului PTY: împărțită cu motiv; rămân 5 pauze de citire ale PTY-ului, pe firele lui | done |

### vcs

| Modul | Linii | Pas | Familie | Model | Fire | Stare |
|---|---|---|---|---|---|---|
| `vcs-git` | 16452 | 104v | 104q: `infra/` (`git`); `domain/` (104z(family)) | `ChangeSet` (`Shared` pe proiect), `History` (`LogView`), `Staging` (`CommitView`): fiecare vedere pe modelul ei | 13 canale → `Pending`; răspunsurile gazdei: `Answer` în inbox-ul modelului (un „nu” spune că nu s-a făcut nimic) | done |

### viewers

| Modul | Linii | Pas | Familie | Model | Fire | Stare |
|---|---|---|---|---|---|---|
| `binary-files` | 213 | 104z | `domain/`, `infra/` | — | nimic rămas | done |
| `viewer-charts` | 1789 | 104z | 104q: `domain/` (`data-tables`) | — (rezultatele pe `Pending`) | 104n: `Pending` (104o: ceasul) | done |
| `viewer-image` | 975 | 104z | `domain/`, `infra/` | — (rezultatele pe `Pending`) | 104n: `Pending` (104o: ceasul); salvarea pe `Pending` (cu `wait` la închidere) | done |
| `viewer-markdown` | 13177 | 104x | 104q: `domain/diagram-text`, `domain/tex`, `infra/` (`web-fetch`) | — (rezultatele pe `Pending`) | exportul pe `Pending`; hărțile pe cheie și construirea rămân (cu motiv); joburile, sondajele, decodările, descărcările și scrierile pe `Pending` (pe pool-urile lui, `start_on`); rămân construirea (cache-urile merg cu jobul) și verificarea imaginilor (trezește doar la o schimbare) | done |

### web

| Modul | Linii | Pas | Familie | Model | Fire | Stare |
|---|---|---|---|---|---|---|
| `web-engine-install` | 623 | 104z | `domain/`, `infra/` | — | nimic rămas | done |

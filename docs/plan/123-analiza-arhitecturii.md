# 123 — Analiza arhitecturii: componente, cod, pattern-uri, DDD, organizare, optimizări

Cerut 2026-12-22: o trecere prin tot proiectul, ca să vedem ce se poate îmbunătăți la
componentele de UI, la felul în care e scris codul, la interfețele fluente, la design
patterns, la DDD, la organizare și la optimizări (RAM / CPU / GPU, timpul de compilare,
mărimea binarului). Lucrul e gândit **pe module**: fiecare constatare spune ce module atinge,
iar fiecare reparație se face o dată într-un loc comun (componentă, `kernel`, `platform`) plus o
regulă în `check-deps`, apoi modul cu modul, fiecare cu gate-ul lui.

Planul e doar analiză și pași propuși: **nu s-a schimbat niciun rând de cod**.

## Cum s-a analizat și ce s-a măsurat

Proiectul e prea mare ca să fie citit întreg, așa că s-a mers pe cifre scoase din surse
(`grep`, `wc`, `awk` peste `crates/`), apoi pe citit în adânc acolo unde cifrele arătau ceva:
`kernel`, `i18n`, `extensions`, `ui-components` (cu `ds`), contractele din
`platform/workbench`, crate-ul aplicației (`Workbench`) și modulele `database/console`,
`database/explorer`, `vcs/git`, `http/http-client`, `languages/php`, `viewers/markdown`,
`terminal/panel`, `diagrams/diagram-editor`, `system/services-panel`, `project/path-marks`.
Nu s-a rulat nicio compilare și niciun test. Cifrele sunt numărători statice: unde un tipar
de căutare poate prinde prea mult sau prea puțin, e spus.

| Ce | Cât |
|---|---|
| Fișiere `.rs` (crates, xtask, web-host) | 4 110 |
| Fișiere sub `src/` în `crates/` | 2 625, cu 572 417 rânduri |
| Crate-uri în `crates/` | 341 |
| Module (crate-ul modulului, fără `domain/` / `infra/`) | 88 |
| Cel mai lung fișier din `src/` | 798 de rânduri (limita de 800 ține; 148 de fișiere au ≥ 600, 10 au ≥ 780) |
| Crate-ul aplicației (`crates/app/app/src`) | 56 335 de rânduri, 232 de fișiere |
| `ui-components` | 50 830 de rânduri, 184 de fișiere; 47 de crate-uri depind de el |
| `workbench-model` | 67 de crate-uri depind de el |
| Pachete în `Cargo.lock` | 1 227; 74 de nume apar în două sau mai multe versiuni |

**Ce e deja bine** (ca să nu propunem ce există): limita de 800 de rânduri pe fișier ține
peste tot; lista funcțiilor cu multe argumente e goală (planul 106); niciun `std::fs` /
`std::process` în `domain/` (regulile clippy pe strat); niciun `#[cfg(test)] mod tests {`
în sursă (toate testele sunt în `tests/unit/`); doar 6 raze și 3 culori scrise de mână în
module; `FontFamily::Named(Arc<str>)` face ca `ui_font()` să nu aloce; datele puse în binar
sunt mici (3,4 MB în 381 de fișiere, cel mai mare `php.stubs`, 0,86 MB).

## Constatări

Fiecare: ce, unde, de ce contează, cât de grav (**mare** / **medie** / **mică**).

### 1. Componentele de UI

**C1. `Pen` e desfăcut și refăcut la fiecare apel — 721 de locuri. (medie)**
`ds::Pen` (`crates/platform/ui/components/ui-components/src/ds.rs:601`) e dat ca
`&mut Pen`, dar aproape fiecare funcție începe cu
`let Pen { layer, text, icons, ds: ctx } = pen.lend();` și apoi dă mai departe
`&mut Pen { layer, text, icons, ds: ctx }`: 292 de `.lend()` și 721 de refaceri
(148 în `platform/ui`, 130 în modulele `database`, 100 în aplicație, 93 în `project`, 61 în
`system`, 59 în `vcs`). Exemple: `ds/segmented.rs:36-39`, `ds/controls.rs:41-51`,
`crates/modules/vcs/git/src/views/commit_view/paint.rs:10,19,62,70`. E un rest al trecerii
mecanice pe DTO-uri (planul 106): un `&mut Pen` se împrumută singur mai departe
(`f(pen)`), iar câmpurile se citesc ca `pen.layer`, `pen.ds`. Zgomot pe fiecare funcție de
desen, în 36 de module.

**C2. `ds` are trei feluri de API pentru același lucru. (medie)**
- funcție liberă + `…Spec` (`ds::button` + `ButtonSpec`, `ds::badge` + `BadgeSpec`,
  `ds::dropdown` + `DropdownSpec`);
- valoare cu metode înlănțuite și `paint` (`ds::Badge`, `ProgressBar`, `Meter`, `Avatar`,
  `Radio`, `InfoPill`);
- familii de funcții după sufix: 8 `divider*` (`divider`, `divider_card`, `divider_in`,
  `divider_vertical`, `divider_vertical_in`, `divider_vertical_faded`,
  `divider_horizontal_faded`, `divider_faded_right`), 5 `dropdown*`, 4 `segmented*`,
  6 `ellipsize*`, 5 `section_title*`.

Aceeași insignă se face în două feluri: 38 de `BadgeSpec { … }` și 36 de `Badge::new(…)`
(`ds/badges.rs:13-27`: prima o construiește pe a doua). Regula spune „Every button is
`ds::button`”, dar învelișurile vechi trăiesc: `primary_button` (20 de apeluri),
`secondary_button` (29), `danger_button` (9), `toolbar_button` (15) — lângă 191 de
`ButtonSpec::new`.

**C3. Trei feluri de „cu ce desenez” la intrarea în `ds`. (mică)**
`pen: &mut Pen` (butoane, dropdown), `(layer, ctx): (&mut Layer, &Ctx)` (`ds/toggles.rs:6`,
`:19`, `:39`, `:267`: comutatoarele și radioul) și `(text, ctx)` (lățimile:
`ds/segmented.rs:223`, `ds/dropdown.rs:127`). Cine scrie o vedere trebuie să știe pentru
fiecare control care e forma.

**C4. Jetoanele de mărime există, dar 70% din mărimi sunt numere. (medie)**
`docs/ui/tokens.md` spune „Every size and color comes from here, never a number … written
in a view”. Măsurat: `px(<număr>)` apare de 3 362 de ori (2 151 în module, 645 în
aplicație, 566 în `platform/ui`), față de 1 427 cu jetoane (`px(space::MD)`). Cele mai
dese: `px(8.0)` 374, `px(12.0)` 281, `px(10.0)` 243, `px(16.0)` 230, `px(4.0)` 222 —
adică exact valorile lui `space::*`, scrise ca numere. Scara de text n-are nume deloc:
`ui_font(-1.0)` de 140 de ori, `-0.5` de 129, `-1.5` de 81, `-2.0` de 33 (12 trepte
diferite, 496 de apeluri), deși `tokens.md` le dă sens („secondary text”, „labels”).
Transparențele la fel: `with_alpha(0.x)` de 319 ori în module și aplicație (25 × `0.6`,
14 × `0.7`, 14 × `0.025`). `check-deps` (`xtask/src/ui_conventions.rs`) verifică doar
culorile fixe, nu mărimile. Urmare: o schimbare de densitate sau de scară nu se poate face
dintr-un loc.

**C5. Fundalul de pagină e desenat de mână în 18 vederi. (mică)**
`Quad::filled(b, p.editor_background).rounded(px(radius::CARD))` apare identic în 18
locuri (`vcs/git/src/views/changes_view/paint.rs:16`,
`project/remote-projects/src/views/log_view/paint.rs:14`,
`editing/refactoring/src/views/rename_view/paint.rs:21`,
`viewers/binary-files/src/views/binary_view/paint.rs:14`…). E o parte comună care lipsește
din `ds` (`ds::page_ground`).

**C6. `Viewer` și `ToolPanel` spun aceeași interacțiune în două limbi. (medie)**
`Viewer` (`ui-components/src/viewer/mod.rs:109`, 44 de metode) își ține capabilitățile în
trait-uri mici (`selecting()`, `text_editing()`, `pointing()`, `zoomable()`…);
`ToolPanel` (`tools/panel.rs`, 45 de metode) le are pe toate plate (`selected_text`,
`text_input`, `wants_text`, `tooltip_at`, `cursor_at`, `edit_key`, `takes_keys`…). Doar 12
nume sunt comune. Sunt 72 de `impl Viewer` și 7 `impl ToolPanel` (`database/explorer`,
`diagrams/diagram-files`, `insight/structure`, `project/tree`, `project/notes`,
`system/services-panel`, `ai/agent-sessions`): un panou care ține o vedere traduce de mână
între cele două (`system/services-panel/src/views/panel/tool_panel.rs`). Orice interacțiune
nouă se adaugă de două ori.

**C7. `set_data(&dyn Any)` e un lanț de `if` pe tipuri. (medie)**
72 de implementări, 117 `downcast`-uri. `ServicesPanel::set_data`
(`system/services-panel/src/views/panel/tool_panel.rs:30-56`) încearcă pe rând 7 tipuri
(`ProjectView`, `LoadedData`, `LayoutSizes`, `Reveal`, `PanelCommand`, `TabCommand`,
`PanelMemento`); `database/explorer/src/views/data/viewer.rs` 5; `vcs/git` 16 în total. Pe
același drum trec și date (proiectul), și comenzi (`TabCommand`), și starea salvată. E
tocmai „lanțul de `if`” pe care regulile îl numesc bug (`ui-components.md`, „Code that
routes doesn't name what it routes to”); un tip trimis greșit e ignorat în tăcere.

### 2. Scrierea codului

**S1. Funcții foarte lungi, fără nicio limită verificată. (mare)**
Limita e pe fișier, nu pe funcție, deși regula spune „Small functions”. 286 de funcții au
≥ 100 de rânduri, 112 au ≥ 150, 47 au ≥ 200. Cele mai lungi:
`paint_table` 521 (`ui-components/src/data_grid/paint/table.rs:100` — tot fișierul e o
funcție), `layers` 490 (`platform/appearance/theming/domain/src/decorations/presets.rs:39`),
`EditorApp::render` 463 (`crates/app/app/src/app/frame.rs:12`), `layout` 390
(`viewers/markdown/src/mermaid/sequence.rs:16`), `paint_view` 341
(`database/console/src/views/params/painting.rs:8`), `load` 299
(`crates/app/app/src/modules.rs:224`), `run` 269
(`database/console/src/runner/worker.rs:249`), `contribute` 255
(`vcs/git/src/contributions.rs:7`). 103 din cele 286 sunt funcții de desen. Pe zone:
`modules/database` 59, aplicația 54, `platform/ui` 34, `modules/viewers` 23. Împărțirea
fișierelor (planul 97) a mutat codul în fișiere de sub 800 de rânduri, dar funcțiile au
rămas întregi.

**S2. Tuplurile ocolesc regula celor 3 argumente și ascund ce înseamnă fiecare. (medie)**
424 de funcții iau argumente grupate în tupluri, 112 câte două sau mai multe. La 64 dintre
ele tuplul are același tip de două ori, deci ordinea nu mai e păzită de compilator:
`ui-components/src/decorations.rs:671`
`new((allowed, moves): (bool, bool), (focused, visible): (bool, bool))`,
`ds/toggles.rs:19` `switch_enabled(…, ((on, hovered), enabled): ((bool, bool), bool))`,
`database/console/src/settings.rs:139`
`bits((buffers, timing): (bool, bool), (verbose, statement_stats): (bool, bool))`,
`platform/web/engine/domain/src/choice.rs:83`
`well_formed((version, sha256): (&str, &str), (size, url): (u64, &str))`. La apel se
citește `((true, false), true)`. Regula din `code.md` îngăduie „a few small tuples of what
belongs together”; nu spune nimic despre tupluri de același tip, iar `check-deps` numără
doar argumentele.

**S3. Erorile sunt `String` — 348 de semnături. (medie)**
`Result<_, String>` apare în 348 de semnături (69 în crate-uri `domain`, 22 chiar în
porturi: `SourceStore::load/save` în
`platform/database/sources/domain/database/src/source.rs:230,233`, `history.rs:351-355`,
`console.rs:388,390`, `kernel/src/secret.rs:49-50`,
`editing/code-templates/domain/src/ports.rs:16-26`); `map_err(|e| e.to_string())` de 131 de
ori; doar 37 de tipuri `…Error`. Textul ajunge direct la utilizator:
`database/explorer/src/views/window/sources.rs:31,109,146`
(`Err(why) => self.notify(Notification::error(why))`). Două urmări: cine primește eroarea
nu poate deosebi cazurile (nu e acolo / nu e voie / stricat) și un text scris în engleză în
`infra` poate apărea netradus, împotriva regulii „What a user reads is never in the code”.
De verificat caz cu caz care texte ajung într-adevăr pe ecran.

**S4. Ajutoare copiate. (mică)**
- `hex(Rgba)` de 4 ori, deși există `Rgba::to_hex` (`kernel/src/color.rs:52`):
  `diagrams/diagram-editor/src/export.rs:45`, `…/view/properties.rs:118` (cu litere mari),
  `viewers/markdown/src/mermaid/scene.rs:424` (doar cheamă `to_hex`),
  `platform/appearance/theming/domain/src/decorations/fields.rs:133` (cu alfa);
- `hex(&[u8])` de 4 ori: `platform/database/sources/domain/extractors/src/cell.rs:48`,
  `platform/system/secrets/infra/src/lib.rs:73`,
  `platform/http/environments/domain/src/hash.rs:81`,
  `platform/files/downloads/infra/src/digest.rs:4`;
- calea relativă cu `/` de 5 ori: `project/remote-projects/src/views/upload_bar.rs:45`,
  `editing/code-templates/src/variables.rs:45`, `vcs/git/src/ignored.rs:89`,
  `platform/code/indexing/infra/indexer/src/lib.rs:773`, lângă
  `version_control::relative_path` (folosită de `project/local-history/src/service.rs:102`);
- `read_text(path) -> Option<String>` de 5 ori în `infra/`-urile modulelor (`languages/dotenv`,
  `project/path-marks`, `editing/quality`, `editing/language-servers`,
  `project/remote-projects/infra/remote-local`), fiecare un `std::fs::read_to_string(path).ok()`;
- `word_at` de 8 ori, cu reguli puțin diferite (de verificat care sunt într-adevăr la fel).

**S5. `TempDir` redefinit în 10 fișiere de test. (mică)**
`struct TempDir(kernel::Scratch)` în 5 fișiere din `database/explorer/tests/`, în
`database/sqlite`, `database/csv` (câte două) și `languages/dotenv`. Un înveliș peste
`Scratch` care se poate folosi direct.

### 3. Interfețe fluente

**F1. Două convenții de nume pentru aceeași formă. (mică)**
313 metode de construire iau `mut self` și întorc `Self`; 266 sunt cu nume simplu
(`.tone(…)`, `.icon(…)`), 47 cu `with_` (`.with_icon(…)`). Amestecate în același tip:
`ui-components/src/viewer/menu.rs` (4 cu `with_`, 3 fără),
`tree_table/cells.rs` (7 și 4), `services.rs` (3 și 3). Regula proiectului
(`ButtonSpec`, `Work::on(…).priority(…)`, `Text::of(…)`) e fără prefix.

**F2. `…Spec` scris ca literal acolo unde tipul vecin e fluent. (mică)**
`SegmentedSpec { … }` 26, `ChoiceSpec { … }` 20, `DropdownSpec { … }` 19, `BadgeSpec { … }`
38: fiecare apel scrie toate câmpurile, deci un câmp nou atinge toți chemătorii — tocmai ce
`code.md` cere să nu se întâmple („new fields added without touching the callers”).
`ButtonSpec` a rezolvat-o (`ButtonSpec::new(…)` de 191 de ori, literal de 4).

**F3. Variantele după sufix sunt opțiuni care lipsesc dintr-un constructor. (medie)**
`dropdown` / `dropdown_styled` / `dropdown_with_icon` / `dropdown_width` /
`dropdown_width_with_icon` (`ds/dropdown.rs:111-186`), `segmented` / `segmented_with` /
`segmented_styled`, `switch` / `switch_enabled` / `small_switch`, cele 8 `divider*`: fiecare
combinație nouă cere o funcție nouă. Un singur tip cu pași (`Dropdown::new(value).icon(…)
.look(…)` cu `.width(…)` și `.paint(…)`) le acoperă pe toate, cu valorile implicite de azi.

**F4. `set_data` cere o potrivire fluentă pe tip.** Vezi C7: același lanț scris de mână în
72 de locuri e un pas care lipsește din contract.

### 4. Design patterns

**P1. Singleton „evitat”, dar 399 de statice de proces. (medie)**
`docs/patterns/README.md` spune „Avoided”. Sunt 399 de `// process-wide:` în surse
(77 în aplicație, 37 în `modules/editing`, 30 în `platform/ui`, 27 în `modules/database`,
26 în `modules/ai`, 25 în `modules/system`, 23 în `kernel`): 129 `Mutex`, 56 `RwLock`,
~110 atomice, ~85 `OnceLock` / `LazyLock`. Comentariul e singura condiție, deci regula
legitimează în loc să limiteze. Multe sunt copii ale setărilor ținute global:
`crates/app/app/src/caret.rs` (`OWN`), `floating.rs` (`THEME`), `backdrop.rs` (`OWN`),
`insight.rs` (`HINTS`), `keymaps.rs` (`MODULE_PRESETS`). `kernel::paths` ține trei tabele
de proces despre proiecte (`REGISTERED`, `FOUND`, `LIBRARIES`,
`kernel/src/paths.rs:53,152,268`): cunoștințe despre structura unui proiect, în temelie.

**P2. Lanț pe tipuri în loc de tabel / strategie.** C7 (`set_data`).

**P3. Două contracte paralele în loc de un adaptor.** C6 (`Viewer` / `ToolPanel`).

**P4. Liste de limbaje în cod generic, în loc de registru. (medie)**
Regula: „Nothing generic names a module, a language or a view”. În `platform`:
- `platform/code/intelligence/infra/src/injection.rs:93-108` — `normalize_language`, un
  `match` cu aliasuri (`"js" => "javascript"`, `"pgsql" | "mysql" | … => "sql"`);
- `platform/code/intelligence/domain/src/links.rs:43-44` — `IMPLIED`, extensiile încercate
  la un import fără extensie (`ts`, `vue`, `php`…);
- `platform/code/indexing/infra/indexer/src/search.rs:18-22` — `EXTENSIONS`, 37 de extensii
  căutate.

Un limbaj nou (un modul nou în `modules.toml`) nu intră în aceste liste fără să fie atins
`platform`: e exact „a list that grows by cases is a registry” din `design-patterns.md`.

**P5. Fațade și porturi foarte late. (mică)**
`LanguageIntelligence` 59 de metode, `Window` 58, `Repository` 53
(`platform/vcs/version-control/domain/src/lib.rs`), `ToolPanel` 45, `Viewer` 44, `Dialect`
39, `WorkbenchHost` 37 (deja împărțit în `ViewHost + EditorHost + RefactoringHost +
ServicesHost + SystemHost`). `Repository` cu 53 de metode înseamnă că orice dublură de test
și orice alt sistem de versiuni le scrie pe toate; împărțirea pe roluri (citit starea,
istoric, scrieri, ramuri, stash) ar urma ce s-a făcut la `WorkbenchHost`.

**P6. `Workbench` e un obiect-zeu. (mare)**
`crates/app/app/src/workbench/mod.rs:288`: 152 de câmpuri, 114 blocuri `impl Workbench` în
tot atâtea fișiere, 791 de metode. Planul 36 (pasul 3) l-a găsit la ~125 de câmpuri și ~460
de metode și a scos `EditorGroups`, `Dialogs`, `HomeScreen`, `ToolArea`, `Chrome`; de atunci
a crescut la loc. Planul 97 notează că „structurile au rămas (câmpurile lor sunt citite din
zeci de fișiere vecine)”. Împărțirea în fișiere nu e încapsulare: orice fișier din
`workbench/` poate scrie orice câmp.

### 5. DDD

**D1. `src/application/` e subțire; cazurile de utilizare stau în altă parte. (mare)**
În cele 30 de module care au `src/application/`, el ține puțin din modul:
`database/console` 578 de rânduri din 29 317 (2%), `database/explorer` 1 201 din 23 337,
`system/task-manager` 127 din 9 204, `viewers/markdown` 346 din 13 370,
`diagrams/diagram-editor` 184 din 7 458, `ai/agent-sessions` 139 din 4 147. Restul nu e doar
desen: `database/console/src/runner/` (2 739 de rânduri, cu `runner/worker.rs:249`, o funcție
`run` de 269), `database/explorer/src/sessions.rs` (740), `…/worker.rs` (736),
`http/http-client/src/job.rs` (747), `project/remote-projects/src/session/service.rs` (743)
sunt orchestrare în afara folderului pe care `check-deps` îl păzește
(`xtask/src/anatomy.rs` verifică doar `src/application/`).

**D2. `domain/` gol, cu regulile pure în crate-ul modulului. (mare)**
67 din cele 88 de crate-uri `domain` ale modulelor au 3 rânduri (un comentariu) și 52 din
cele 88 `infra`: 119 crate-uri goale. În același timp:
- `languages/php`: 10 416 rânduri, niciun fișier nu atinge UI-ul (tipuri, PHPDoc, deducere:
  `src/types.rs`, `docblock.rs`, `infer/`), iar `domain/` e gol;
- `viewers/markdown`: ~3 900 de rânduri în fișiere fără UI (`inline.rs`, `walk/`, `blocks.rs`);
- `database/explorer` ~3 800, `http/http-client` ~2 700, `diagrams/diagram-editor` ~2 400,
  `vcs/git` ~1 750, `database/console` ~1 500 (estimare de sus: fișierele care nu numesc
  `ui_components`, `render_api`, `workbench_model` sau `crate::views`).

Planul 104 a notat-o („`domain/` și `infra/` ale familiilor au rămas goale”) și 104z le-a
marcat `done` cu „`domain/`, `infra/`” create. Regulile clippy ale domeniului (fără disc,
ceas, fire) nu se aplică deci regulilor pure ale acestor module: nimic nu le ține pure.

**D3. `infra/` ca sac de funcții, fără port. (medie)**
Din cele 36 de `infra` care țin ceva, 13 n-au nicio implementare de trait, doar `pub fn`:
`project/path-marks/infra/src/lib.rs` (`save`, `read_text`, `files_under`),
`languages/dotenv/infra`, `editing/quality/infra`, `editing/language-servers/infra`,
`frameworks/symfony/infra`, `viewers/markdown/infra`, `diagrams/diagram-web/infra` (11
funcții), `ai/mcp-server/infra`, `ai/agent-sessions/infra`, `system/log-viewer/infra`,
`database/extractors/infra`, `database/explorer/infra`, `languages/php/infra`. Modulul le
cheamă direct, deci I/O-ul nu se poate înlocui într-un test (regula: „a model tested with a
fake port on `Manual`”). Modelul bun există: `project/folder-sizes` (`SizesDisk` în
`domain/`, `LocalDisk` în `infra/`), `project/notes`, `editing/code-templates`.

**D4. Discul e întrebat din crate-ul modulului, pe lângă verificări. (medie)**
`anatomy.rs` refuză numele `std::fs` și `std::process`, și doar în `src/application/`;
`crates/modules/clippy.toml` interzice doar firele. `Path::exists()` / `is_file()` /
`is_dir()` / `metadata()` trec: 30 de locuri în 14 module, unele în vederi, pe firul UI:
`terminal/panel/src/view/selection.rs:153` (`path.is_file()`),
`project/tree/src/panel/entries.rs:77` (`.exists()`),
`editing/refactoring/src/views/move_view.rs:132` (`to.exists()`, ținut minte pe cale).
`std::fs` scris pe față mai e în `project/local-history/src/service.rs:200-270`,
`project/indexing/src/feed.rs:114`, `ai/agents/claude/src/files.rs:25-95`. Unele rulează
pe un lucrător (`project/remote-projects/src/views/connect_view/view.rs:117`), dar tot în
afara portului. De verificat fiecare pe ce fir rulează.

**D5. Desenul nu e doar în `src/views/`. (medie)**
Cel puțin 66 de fișiere (≈ 22 000 de rânduri) care desenează stau în afara lui
`src/views/`, în 18 module: `diagrams/diagram-editor` (10 fișiere, în `src/view/`),
`database/console` (9, în `src/profile/`: `profile/view/paint.rs`, `profile/graph/card.rs`),
`appearance/decorations` (5), `project/tree` (5, `src/panel/`), `terminal/panel` (4,
`src/view/`), `database/diagram` (4), `ai/agent-sessions` (3, `src/panel/`). 10 module au
`src/application/` dar nu au `src/views/`. Anatomia „aceeași pentru orice modul” nu e
verificată decât pentru `application/`.

**D6. Aplicația nu e pe arhitectura reactivă cerută modulelor. (medie)**
`crates/app/app/src` și `ui-workbench` nu folosesc deloc `reactive` (0 apariții) și nici
`Pending`; `Workbench` ține 4 perechi de canale `mpsc` ca câmpuri (`reloads`,
`format_reads`, `words`, `found`) și face 13 canale în total. Regula din `code.md` („every
view is a component, and its state is a model”) se aplică azi doar modulelor; ecranele
aplicației (setările, dialogurile, căutarea) au starea în câmpuri libere.

**D7. 14 module au vederi și niciun model. (mică — de hotărât)**
`database/extractors`, `editing/colors`, `editing/language-levels`,
`editing/language-servers`, `project/switcher`, `system/keep-awake`, `system/log-viewer`,
`system/relax`, `system/running-work`, `system/services-panel`, `system/updates`,
`terminal/panel`, `viewers/binary-files`, `viewers/html-preview`. Planul 104 le are `done`
cu „—” la model („nimic nu așteaptă”). Regula scrisă nu are această excepție: ori regula o
spune, ori vederile trec pe model.

### 6. Organizare

**O1. `ui-components` ține trei lucruri diferite. (medie)**
Contractele (`viewer/`, `capabilities/`, `tools/`, `services.rs`, `editor_toolbar.rs`,
`result_pane/`, `sleep/`), sistemul de design (`ds/`, 6 825 de rânduri) și componentele
grele (`data_grid/` 8 721 de rânduri, folosit de 17 crate-uri; `charts/` 1 901, de 6;
`tree_table/` 1 521, de 4; `icicle` 903, de 2; `changed_files` 1 144, de 2). 56 de fișiere
stau direct în `src/`. Cine schimbă grila de date recompilează toate cele 47 de crate-uri
care depind de `ui-components`.

**O2. Crate-ul `database` (domeniu) are 31 223 de rânduri. (mică)**
`platform/database/sources/domain/database/src`: `profile/` 9 837, `sql/` 7 109,
`completion/` 1 422. 16 crate-uri depind de el; `profile/` e folosit doar de
`database/console` și de `infra`-urile driverelor (`mysql`, `postgres`, `sqlite`,
`external`).

**O3. Foldere de vederi cu trei nume. (mică)** `src/views/` (31 de module), `src/view/`
(`diagrams/diagram-editor`, `terminal/panel`, `database/diagram`), `src/panel/`
(`project/tree`, `ai/agent-sessions`). Vezi D5.

**O4. Cuprinsul planurilor a rămas în urmă. (mică)**
`docs/plan/README.md` nu listează 79 de planuri (11, 12, 14–36, 56–78, 80–99, 110–113, 116,
117, 121) și încă spune că numele de lucru e prefix pentru crate-uri (`lumen-*`), ceea ce
regulile interzic de mult.

**O5. Reguli care se contrazic sau nu spun marginea. (mică)**
- „anatomia e aceeași pentru orice modul” (`modules.md`) față de „`domain/` / `infra/` doar
  unde au ce ține” (planul 104z): azi sunt 119 crate-uri goale;
- „a few small tuples” (`code.md`) fără nimic despre tupluri de același tip (S2);
- „Singleton: avoided” (`design-patterns.md`) față de 399 de statice (P1);
- „every view … its state is a model” față de cele 14 module `done` fără model (D7);
- „never a number … written in a view” (`tokens.md`) fără nicio verificare (C4).

### 7. Optimizări

Respectă `performance.md`: nimic din ce vede utilizatorul nu se scoate și nu se schimbă.
Toate sunt de **măsurat întâi** (sondele `kernel::probe`, o înregistrare de profil,
`cargo build --timings` rulat de utilizator); cifrele de mai jos sunt numărători din surse,
nu timpi.

**X1. Fiecare text tradus e un `String` nou, la fiecare cadru. (medie)**
`i18n::t(key) -> String` (`crates/kernel/i18n/src/lib.rs:216`): un `RwLock` citit, două
căutări în `HashMap` (limba, apoi cheia), un `Arc<Message>` clonat și mesajul formatat
într-un `String` nou (`lookup`, `:154-160`; `tf`, `:232-237`). E chemat de 2 834 de ori în
surse, din care 556 în fișierele de desen (126 de fișiere, 29 267 de rânduri). Cadrele se
desenează doar la schimbări, dar un hover sau o animație redesenează vederea întreagă, cu
toate etichetele ei. Un mesaj fără argumente e mereu același text: poate fi dat ca
`Arc<str>` ținut în `Entry`, fără formatare și fără alocare.

**X2. Ambele limbi sunt citite și copiate la primul text. (mică)**
`REGISTRY` (`i18n/src/lib.rs:104-112`) parcurge la prima folosire cataloagele tuturor
modulelor în ambele limbi și copiază fiecare cheie (`key.into_boxed_str()`), împotriva
regulii „a text embedded in the binary is borrowed, not copied”. Limba nealeasă e folosită
doar ca rezervă (engleza) sau deloc (româna, când interfața e în engleză).

**X3. 119 crate-uri goale se compilează și se leagă. (mică — de măsurat)**
Fiecare e o chemare de `rustc` și un nod în graful de dependențe al modulului (crate-ul
modulului depinde de `…-domain` și `…-infra`). Niciunul n-are teste. Costul real se vede
doar într-un `cargo build --timings`.

**X4. Evantaiul de recompilare. (medie — de măsurat)**
`workbench-model` are 67 de dependenți, `ui-components` 47, `ui-kit` 41: o schimbare într-o
componentă grea folosită de puțini (O1) recompilează toate modulele cu vederi. La fel
`database` (O2). `tracing` e în 71 de crate-uri, `serde_json` în 40 (inclusiv domenii).

**X5. 74 de pachete în mai multe versiuni. (mică)**
Din 1 227 de pachete: `windows-sys` × 5, `syn` × 3, `hashbrown` × 3, `toml_edit` × 3,
`getrandom` × 3, `tiny-skia` × 2, `thiserror` × 2, `sha2` × 2, `rustix` × 2. Fiecare
dublură e cod compilat și legat de două ori. `tokio` e tras de patru `infra`
(`database/postgres`, `database/mysql`, `remote-sftp`, `http-transport`): de verificat că
folosesc aceleași funcții ale lui.

**X6. Date ținute pentru tot procesul de module care se pot opri. (mică)**
41 de `LazyLock` / `OnceLock` cu date în module (expresii regulate, vocabulare, arbori,
configurații: `Vocabulary`, `Mutex<Trees>`, `RwLock<Arc<TerminalConfig>>`), față de 11
module cu `release_idle`, 16 cu `deactivate` și 5 cu `memory()`. Un `OnceLock` nu se poate
goli: un modul oprit din Settings → Modules își lasă datele în memorie până la închidere,
iar Task Manager-ul nu le vede. Doar 9 `impl Purge` în tot proiectul.

**X7. Discul întrebat pe firul UI din vederi.** D4 (cele trei locuri din vederi): un
`exists()` pe un disc de rețea blochează desenul.

**X8. Datorii deja ținute în liste, de continuat (nu sunt ale acestui plan):**
`xtask/data/clock-reads.txt` (125 de rânduri), `sleeps.txt` (16), `threads.txt` (17),
`shared-locks.txt` (4), `channels.txt` (4).

## Pași

Ordinea: întâi ce aduce mult și nu poate strica nimic (verificări, curățenie mecanică),
apoi ce atinge contracte, la urmă ce e mare și riscant. Fiecare pas cu multe module se face
întâi în locul comun, apoi **modul cu modul**, fiecare cu gate-ul lui (`./scripts/check.sh`)
și commit-ul lui (`123b: vcs/git — …`: titlul începe cu pasul, ca `git log --grep '^123b:'` să-l găsească). Niciun pas nu schimbă ce vede utilizatorul; unde e
desen, se verifică egalitatea pixel cu pixel pe instantanee, la cererea utilizatorului.
Modulele rămân independente: nicio reparație nu face un modul să știe de altul.

### 123a — Verificările și listele care doar scad

Înainte de orice reparație, `check-deps` primește câte o listă „de dinainte” (ca
`long-files.txt`: doar scade, nimic nou nu intră), ca nimic din ce reparăm să nu revină:
- `xtask/data/long-functions.txt`: funcțiile de peste 100 de rânduri (286 azi), limita nouă
  80 (S1);
- refacerea lui `Pen` după `.lend()` (C1);
- `px(<număr>)`, `ui_font(<număr>)`, `with_alpha(<număr>)` în module și aplicație (C4);
- tupluri de același tip primitiv ca argument (S2);
- `Result<_, String>` în porturi (`pub trait` din `domain/`) (S3);
- `downcast_ref` în `set_data` (C7);
- desen în afara lui `src/views/` și folderele `src/view/`, `src/panel/` (D5);
- staticele de proces numărate pe crate, cu plafon (P1).

**Atinge:** doar `xtask/` (`file_sizes.rs`, `ui_conventions.rs`, `signatures.rs`,
`anatomy.rs`, `statics.rs`) și `xtask/data/`. **Verificare:** testele lui `xtask`; gate-ul
trece cu listele pline. **Risc:** niciunul pentru aplicație.

**Făcut.** Un singur mecanism pentru listele care doar scad (`xtask/src/ratchets.rs`, `Ratchet { name, applies, count, advice }`), cu o listă pe regulă în `xtask/data/ratchets/`: `long-functions`, `pen-destructured`, `literal-sizes`, `same-type-tuples`, `string-errors-in-ports`, `data-downcasts`, `drawing-outside-views`, `disk-in-module-crate`, `process-wide-statics` și, de la 123m, `wide-structs`. `check-deps` refuză un fișier nou care face lucrul, unul care îl face mai des și unul care îl face mai rar fără să-și scrie noul număr; `cargo xtask work-census --lower-ratchets` coboară listele (niciodată nu urcă). Numărătoarea acoladelor sare literalele de caracter și șirurile (`ratchets::braces`, cu test). (jurnal: [`123-jurnal.md`](123-jurnal.md))

**Lăsat.** Nimic: regulile noi sunt o intrare în `RULES` și o funcție de numărat.

### 123b — `Pen` împrumutat, nu refăcut

`Pen` și `ScenePen` primesc ce le lipsește ca să nu mai fie desfăcute (`pen.px(v)`,
`pen.palette()`, `pen.fade(c)`), apoi cele 721 de refaceri devin `f(pen)`. Întâi
`ui-components` (148) și `ui-workbench`, apoi fiecare modul din tabel.

**Atinge:** `ui-components` (`ds.rs`), aplicația, 36 de module (tabelul). **Verificare:**
compilatorul (nicio schimbare de comportament: aceleași referințe); lista din 123a ajunge
goală și devine interdicție. **Risc:** foarte mic; mecanic.

**Făcut.** Funcțiile care primeau `&mut Pen`, îl desfăceau și îl refăceau pentru fiecare parte citesc acum `pen.layer`, `pen.text` și dau mai departe `pen`: 85 de fișiere, ~230 de desfaceri → 22.

**Lăsat.** 22 de desfaceri, în funcții care își refolosesc numele (`let text = …`, o closure cu un parametru `layer`); lista nu le lasă să crească.

### 123c — Jetoane pentru mărimi, text și transparențe

- `ds::type_scale` cu treptele din `tokens.md` (`BODY` 0.0, `FIELD` −0.5, `SECONDARY` −1.0,
  `LABEL` −1.5, `SMALL` −2.0, `COUNT` −2.5, `TITLE_*`) și `ctx.font(type_scale::LABEL)`;
- `ds::alpha` pentru transparențele care se repetă (lângă `ROW_HOVER`, `BAND_TINT`);
- `px(8.0)` → `px(space::SM)` unde valoarea e un spațiu; o mărime proprie a unei vederi
  devine `const` cu numele și unitatea ei (regula „Constants, never magic numbers”);
- `ds::page_ground(pen, rect)` pentru cele 18 fundaluri de pagină (C5).

**Atinge:** `ui-components` (`ds`), `docs/ui/tokens.md`, apoi fiecare modul cu mărimi scrise
(tabelul: de la 328 în `database/console` la 1 în `diagrams/diagram-files`).
**Verificare:** aceleași valori, deci aceiași pixeli; lista din 123a scade la fiecare modul.
**Risc:** mic; o valoare înlocuită cu jetonul greșit ar muta un pixel — de aceea modul cu
modul, cu instantanee comparate la cerere.

**Făcut.** - `ds::type_scale` dă nume fiecărei trepte de text; toate `ui_font(<număr>)` au devenit `ui_font(type_scale::…)` (170 de fișiere), cu tabelul în `docs/ui/tokens.md`;
- 933 de distanțe adunate la o poziție (`x + px(8.0)`) au devenit `space::*`; razele și fonturile egale cu un jeton au trecut pe el; nouă module nu mai au nicio mărime scrisă ca număr; mărimile repetate dintr-un fișier au devenit constante cu unitatea lor (pe drum, odată cu 123l);
- `literal-sizes`: 3862 → 2484. Aceleași valori, deci aceiași pixeli.

**Lăsat.** 2484 de `px(număr)` și `with_alpha(număr)` (205 fișiere): înălțimi, lățimi, mărimi de iconițe și transparențe al căror nume ține de locul lor (un `px(28.0)` e un rând aici, o coloană dincolo; transparențele au peste 30 de valori). Un nume pus mecanic ar fi doar numărul rescris, iar o scară mai mică ar muta pixeli. Se numesc modul cu modul, când e atins; lista nu le lasă să crească.

### 123d — Un singur fel de API în `ds`, fluent

Fiecare control din `ds` capătă forma lui `Badge` / `ButtonSpec`: un tip cu
`new(ce e obligatoriu)`, pași fără prefix pentru opțiuni, `.width(…)` și `.paint(pen, loc)`.
- `Dropdown`, `Segmented`, `Switch`, `Checkbox`, `Divider`, `SectionTitle` înlocuiesc
  familiile după sufix (F3) și tuplurile de `bool` (`switch_enabled`);
- toate iau `&mut Pen` (C3);
- `BadgeSpec` și învelișurile `primary_button` / `secondary_button` / `danger_button` /
  `toolbar_button` rămân o vreme ca funcții de o linie peste forma nouă, marcate
  `#[deprecated]`, apoi pleacă modul cu modul;
- metodele `with_*` din `ui-components` (47) trec pe nume simplu (F1), cu vechiul nume
  păstrat până trec chemătorii.

Valorile implicite sunt aspectul de azi: nicio opțiune nouă nu mută un pixel.

**Atinge:** `ui-components` (`ds/`, `viewer/menu.rs`, `tree_table/cells.rs`,
`services.rs`), `docs/ui/components/*`, apoi chemătorii din module și aplicație.
**Verificare:** testele componentelor (apasă, hover); `check-deps` refuză o funcție nouă
`ds::<control>_<sufix>` și un `pub fn with_` nou în `ui-components`. **Risc:** mic–mediu
(multe apeluri); de aceea vechile nume rămân până la capăt.

**Făcut.** - `ds::Divider` (fluent: `across` / `down`, `.card()`, `.color(…)`, `.fade(…)`) e singurul fel de a desena un separator: cele 140 de apeluri au trecut pe el, cele 8 funcții `divider*` au fost șterse;
- `Badge` e singurul fel de a desena o insignă: cele 39 de `ds::badge(…, BadgeSpec { … })` au trecut pe el, `BadgeSpec` și `ds::badge` au fost șterse;
- `DropdownLook::icon`: iconița câmpului de alegere e o opțiune a aspectului.

**Lăsat.** `primary_button` / `danger_button` / `secondary_button` / `toolbar_button` (99 de apeluri) au desenul lor (`filled_button`, `busy_label`), nu sunt învelișuri peste `ds::button`. Mutarea lor pe `ButtonSpec` poate schimba pixeli, iar fără comparațiile de instantanee (oprite din 2026-11-03) egalitatea nu se poate dovedi.

### 123e — Tuplurile de același tip devin DTO-uri sau enumerări

Cele 64 de funcții cu `(bool, bool)`, `(&str, &str)`, `(usize, usize)` primesc un struct
numit (`Presence { allowed, moves }`, `Seen { focused, visible }`) sau o enumerare în locul
unui `bool` (`Enabled::Yes`). `code.md` primește marginea: „un tuplu ține lucruri de tipuri
diferite care merg împreună; două de același tip sunt un struct”.

**Atinge:** `ui-components` (`decorations.rs:671`, `ds/toggles.rs`, `form/fold.rs:164`),
`platform/web/engine/domain`, `platform/code/markdown-edit/domain`, module:
`database/console`, `database/mysql`, `database/external`, `languages/php`,
`diagrams/shared/diagram-model`. **Verificare:** `xtask/src/signatures.rs` refuză un tuplu
de același tip primitiv. **Risc:** mic; compilatorul prinde orice apel uitat.

**Făcut.** Regula numără tuplurile de `bool` sau de `&str` ca parametri (o pereche de numere e o coordonată). Toate au devenit structuri cu nume (`AppFacts`, `ProfileFlags`, `Busy`, `Window`, `Moving::free`, `Face`, `PillHover`, `Drawing`…), iar cele 16 perechi de texte la fel. Lista e goală.

**Lăsat.** Nimic.

### 123f — `set_data` cu tipuri

- datele pe care aplicația le dă oricărei vederi devin metode cu valoare implicită pe
  contract, ca `set_text_options` azi: `set_project(&ProjectView)`, `set_loaded(&LoadedData)`,
  `set_sizes(&LayoutSizes)`, `restored(&Restored)`;
- pentru ce e al modulului (cererea lui, comanda lui) rămâne `set_data`, citit cu o potrivire
  fluentă din `ui-components`: `Given::of(data).on::<Reveal>(|r| …).on::<TabCommand>(|c| …)
  .or_log()` — un tip necunoscut e scris în jurnal la `debug`, nu ignorat în tăcere;
- o comandă (`TabCommand`, `PanelCommand`) merge pe `command(id)`, care există deja.

**Atinge:** `ui-components` (`viewer/mod.rs`, `tools/panel.rs`, `control/`), aplicația
(13 apeluri `set_data`), modulele cu `downcast_ref` (tabelul; cele mai multe: `vcs/git` 16,
`database/explorer` 11, `database/console` 10, `system/services-panel` 7). **Verificare:**
un test pe contract (o vedere primește proiectul prin metoda numită); lista din 123a.
**Risc:** mediu — e un contract; metodele noi au implementare implicită care cheamă
`set_data`, deci modulele netrecute merg ca înainte.

**Făcut.** Componenta `ui_components::Given` (`Given::of(data).on(|x: &X| …)`, cu pagina ei): toate lanțurile de `downcast` din `set_data` au trecut pe ea (22 → 0), ramurile lungi au devenit metode cu nume.

**Lăsat.** Metodele cu nume pe contractul `Viewer` (`set_project`, `set_loaded`, `set_sizes`): ar fi un al doilea fel de a face același lucru lângă `set_data` + `Given`, iar regula e „one way of doing a thing”. Se reia dacă un tip dat vederilor ajunge să ceară altceva decât îl citește `Given`.

### 123g — Erori cu tip la porturi

`kernel` primește un tip mic de eșec pentru porturi (`Failure { kind, detail }`, cu
`FailureKind::{Missing, Denied, Invalid, Busy, Other}`), iar modulul traduce `kind` în
textul lui din `locales/`; `detail` (ce a spus sistemul) rămâne pentru jurnal și pentru
rândul „detalii”. Porturile trec pe rând de la `Result<_, String>`: întâi cele 22 din
`domain/`, apoi `infra/`.

**Atinge:** `kernel`, `platform/database/sources/domain/database` (`source.rs`,
`history.rs`, `console.rs`), `platform/appearance/theming/domain` (`catalog.rs`), module:
`database/explorer` (32 de semnături), `http/http-client` (19), `project/remote-projects`
(19), `editing/code-templates` (18), `system/profiler` (13), `editing/language-servers`
(10), `diagrams/diagram-web` (9). **Verificare:** un test pe modul care arată textul în
ambele limbi pentru un eșec al portului fals; `check-deps` refuză `String` ca eroare într-un
`pub trait` din `domain/`. **Risc:** mediu — textele erorilor se pot schimba; fiecare text
arătat azi se păstrează (prin `detail`) până are cheia lui.

**Făcut.** - `kernel::Failure { kind, detail }` (fluent, `FailureKind::{Missing, Denied, Invalid, TooLarge, NotText, Busy, Stopped, Other}`, cu teste);
- `code-templates` întreg pe el, cu textele traduse pe tip (înainte ajungeau netraduse în interfață);
- toate porturile implementate de un adaptor din `infra/` întorc `Failure` (bazele de date, profilerul, browserele, graficele, agenții…), cu același text arătat;
- numărătoarea corectată (număra și `HashMap<String, String>`): 41 → 20 de fișiere, 96 → 39.

**Lăsat.** Cele 39 rămase sunt de două feluri, ambele cu `String` pe drept: contractele aplicație → module din `workbench-model` întorc mesaje deja traduse pentru utilizator; funcțiile pure de citire (`oauth::read_token`, `openapi::yaml_to_json`, `xpath::select`, `env_edit`, `tls::of`, șabloanele extractoarelor, `ThemeProvider::parse`) întorc textul parserului, arătat ca detaliu. Traducerea pe tip (ca la `code-templates`) se adaugă modul cu modul.

### 123h — Ajutoarele copiate, într-un loc

`Rgba::to_hex` (cu varianta cu litere mari și cea cu alfa) în `kernel::color`; `hex(&[u8])`
în `kernel::hash`; calea relativă cu `/` în `kernel::paths::relative`; `read_text` iese din
`infra`-urile modulelor odată cu 123j. `word_at` doar după ce se vede care sunt la fel.
`TempDir` din teste → `kernel::Scratch` direct.

**Atinge:** `kernel`; `diagrams/diagram-editor`, `viewers/markdown`,
`project/remote-projects`, `editing/code-templates`, `vcs/git`, `project/local-history`,
`database/explorer`, `database/sqlite`, `database/csv`, `languages/dotenv`;
`platform/…/extractors`, `secrets`, `environments`, `downloads`, `theming`, `indexer`.
**Verificare:** testele existente ale fiecăruia (aceleași ieșiri). **Risc:** mic; atenție
la litere mari / mici în `hex` (se păstrează prin variante).

**Făcut.** În `kernel`: `hash::hex`, `hash::base64`, `Rgba::to_hex_upper`, `Rgba::to_hex_translucent`, `paths::relative`, fiecare cu testul lui; copiile din 11 locuri au plecat (cele publice rămân ca o linie care dă mai departe). Pe drum, prin 123l: cronometrul testelor de timp (`kernel::cpu::Spent`), cererea de oprire către server din `postgres` (de 3 ori), legătura unei imagini pe placa video (de 2 ori), butoanele panoului de grafice (de 9 ori) și altele, fiecare într-un loc.

**Lăsat.** `TempDir` din testele bazelor de date (învelește deja `kernel::Scratch`) și `relative` din `indexer` (alt sens: întoarce calea și în afara rădăcinii).

### 123i — Anatomia verificată întreagă: vederile și discul

- `xtask/src/anatomy.rs`: desenul (`ViewerPaint`, `Pen`, `Quad`) doar în `src/views/`;
  `src/view/` și `src/panel/` devin `src/views/…` (mutări de fișiere, fără schimbări);
- `crates/modules/clippy.toml` primește `Path::exists`, `is_file`, `is_dir`, `metadata`,
  `canonicalize`, `read_dir` și `std::fs::*` ca metode interzise în crate-ul modulului
  (ca în `clippy-domain.toml`): discul doar prin `infra/`;
- cele trei întrebări puse discului din vederi (`terminal/panel/src/view/selection.rs:153`,
  `project/tree/src/panel/entries.rs:77`, `editing/refactoring/src/views/move_view.rs:132`)
  trec pe `Deferred` / pe modelul vederii, cu același rezultat arătat.

**Atinge:** `xtask`, `crates/modules/clippy.toml`; 18 module cu desen în afara vederilor și
14 cu întrebări către disc (tabelul). **Verificare:** gate-ul (clippy pe module);
`cargo xtask check-deps`. **Risc:** mic la mutări; mediu la cele trei vederi (un răspuns
care azi vine pe loc vine la poll: se păstrează ce se vede, cu un test pe fiecare).

**Făcut.** - componenta `ui_components::asked::Asked` (întrebare pe worker, răspuns ținut pe cheie): terminalul nu mai întreabă discul la fiecare mișcare a mouse-ului, mutarea din refactorizare nici ea; arborele citește din arbore „numele există deja”;
- linkurile din editor la ⌘ + hover: toate căile candidate întrebate deodată, pe un worker; dialogul de ștergere și lipirea din arbore află ce e folder din țintele lui, nu de pe disc;
- folderele de vederi mutate sub `src/views/` în 18 module; `drawing-outside-views` 174 → 8, `disk-in-module-crate` 47 → 4.

**Lăsat.** `drawing-outside-views` 8: 7 linii din `lib.rs` (vederea întoarsă de providerul modulului) și `diagram-editor/texts.rs` (așezarea textelor, folosită de vedere, SVG și PNG: nu e o vedere). `disk-in-module-crate` 4: două sunt deja pe un worker, una e numele unei metode de trait, una un import.

### 123j — Domeniul și porturile modulelor mari

Pe rând, câte un modul pe pas, cu gate-ul lui:
- **reguli pure în `domain/`**: `languages/php` (tipuri, PHPDoc, deducere), apoi
  `viewers/markdown` (`inline`, `walk`, `blocks`), `database/explorer`, `http/http-client`,
  `diagrams/diagram-editor`, `vcs/git`, `database/console`. Ce depinde de
  `tree-sitter` sau de alt crate extern rămâne în modul până e trecut în
  `architecture.toml` cu motivul lui;
- **porturi în loc de funcții libere** pentru cele 13 `infra` din D3, după modelul
  `folder-sizes` (`SizesDisk` / `LocalDisk` / `Unwired`): trait în `domain/`, adaptor în
  `infra/`, legat în `lib.rs`, model testat cu un port fals pe `Manual`;
- **orchestrarea în `src/application/`** (D1): `runner/`, `sessions.rs`, `worker.rs`,
  `job.rs`, `session/service.rs` devin cazuri de utilizare pe porturi, tot modul cu modul.

**Atinge:** modulele numite (tabelul), `architecture.toml` (crate-uri externe îngăduite în
domeniu). **Verificare:** clippy-ul domeniului pe codul mutat; teste noi cu port fals;
`anatomy.rs` extins la tot ce orchestrează. **Risc:** mediu–mare (mutări mari); fiecare
modul separat, fără schimbări de comportament în același commit cu mutarea.

**Făcut.** - reguli pure mutate în domeniu: PHP (`stubs`, `parameters`, `typing`), Markdown (crate nou `markdown-text`: `inline`, `html`);
- porturi (`Outside` în `domain/`, `Local` în `infra/`, ales într-un singur loc) în 9 module generate și 4 scrise de mână (`diagram-web`, `markdown` cu crate nou `markdown-files`, `mcp-server`, `quality` pe tipul neutru `ToolOutput`), plus `local-history`, `indexing`, `claude`, `console`, `git`, `tree`, `remote-projects` trecute pe porturile lor.

**Lăsat.** Restul regulilor PHP (`types`, `phpdoc`, `checks`, `infer`) depind de `tree-sitter`: mutarea lor cere întâi ca tree-sitter să fie îngăduit în domeniu (`architecture.toml`, cu motivul) și separarea indexului de motor — un pas de sine stătător. Orchestrarea din `database/console` și `http-client` mutată în `src/application/` rămâne modul cu modul.

### 123k — Limbajele își spun singure aliasurile și extensiile

Cele trei liste din `platform` (P4) devin câmpuri pe contribuția de limbaj
(`LanguageSupport`): aliasurile numelui (blocuri de cod, heredoc), extensiile încercate la
un import, „se caută în text”. `platform` citește registrul; modulele de limbaj își pun
valorile de azi.

**Atinge:** `platform/code/languages` (contractul), `platform/code/intelligence`
(`injection.rs`, `links.rs`), `platform/code/indexing/infra/indexer` (`search.rs`),
modulele `languages/*` (20) și `frameworks/vue` (pentru `vue`, dacă e al lui).
Extensiile fără modul de limbaj (`py`, `rb`, `go`, `java`, `kt`, `cs`, `txt`, `ini`, `xml`)
nu rămân o listă în `platform`: vin tot dintr-o contribuție (un tip neutru, „fișiere cunoscute
fără limbaj”, contribuit de modulul care le știe); până atunci sunt o excepție numită în plan,
de rezolvat, nu o soluție. **Verificare:** un test al aplicației care
compară lista adunată din contribuții cu cea de azi; `check-deps` refuză un nume de limbaj
în ghilimele în `platform/code`. **Risc:** mic; un test ține lista neschimbată.

**Făcut.** `LanguageDescriptor` a primit `.aliases(…)` și `.import_extensions(…)`; `normalize_language` (17 nume) și `IMPLIED` (12 extensii) au plecat din platformă, iar fiecare modul de limbaj își spune valorile. Un test al aplicației ține aliasurile și ordinea exact ca listele de dinainte.

**Lăsat.** `EXTENSIONS` din `indexer/search.rs` (ce caută căutarea în proiect, inclusiv extensii fără modul de limbaj: `py`, `rb`, `go`, `txt`): indexerul e pornit și de modulul de indexare, și de serverul LSP, deci mutarea cere un tip nou de contribuție citit de amândoi. Hotărât să rămână, cu motivul în jurnal.

### 123l — Funcțiile lungi, împărțite

Cele 47 de peste 200 de rânduri întâi, pe module: o funcție de desen se împarte pe părțile
pe care le desenează (antet, rânduri, subsol), una de orchestrare pe pașii ei.
`data_grid::paint_table` (521), `EditorApp::render` (463) și `modules.rs::load` (299) au
fiecare pasul lor.

**Atinge:** `ui-components` (`data_grid`, `icicle`), aplicația (`app/frame.rs`,
`modules.rs`, `main.rs`), module: `database/console` (29 de funcții ≥ 100),
`viewers/markdown` (21), `database/explorer` (14), `vcs/git` (12), `http/http-client` (9),
`project/remote-projects` (8), restul din tabel. **Verificare:** lista din 123a scade;
testele existente. **Risc:** mic–mediu; fără schimbări de logică în același commit.

**Făcut.** Toate funcțiile cu logică sunt sub 80 de rânduri, împărțite pe pași cu nume, în aceeași ordine: app (`load`, `render`, `main`, ferestrele, evenimentele, setările, meniurile), consola și domeniul bazelor de date, `explorer`, `ui-components`, `ui-workbench`, `markdown`, placa video, fereastra (macOS, Windows, Linux), modulele una câte una (git, terminalul, PHP, serverele de limbaj, `http-client`, `remote-projects`, graficele, arborele, agenții…). Desenele au fost comparate scenă cu scenă cu codul vechi (cazuri care trec prin toate ramurile: lățimi, scări, hover, liste lungi și goale), restul verificat de testele crate-urilor și de clippy pe cele trei sisteme. `long-functions`: 474 → 23.

**Lăsat.** 23 de funcții care sunt date, nu logică: tabelele de culori ale paletei (`dark`, `light_fallback`, `from_theme`), presetările și efectele decorațiunilor, simbolurile TeX, pictogramele meniului, codul generat (`builtin_modules.rs`), literalele `LanguageSupport` din `load` și cele ale constructorului `Workbench`, profilul demonstrativ (`sample.rs`), pașii instantaneelor; plus `paint_group`, din cauza împrumuturilor (lăsat cu motivul în jurnal). Lista nu le lasă să crească.

### 123m — `Workbench` pe părți cu starea lor

Continuă planul 36 (pasul 3), dar cu încapsulare, nu cu fișiere: fiecare parte e un tip cu
câmpuri private și metodele ei, iar `Workbench` o ține și o întreabă. Candidați, din
câmpurile de azi: completarea (`completion*`), indiciile (`hint*`), paginile web
(`page_*`), resursele (`resources*`, `task_*`), legăturile (`link*`), culorile de sintaxă
(`highlighter`, `spans`, `colors`, `scope_colors`), meniurile (`context_menu`,
`choice_menu`, `dropdown_*`, `menu_*`). Cele 4 perechi de canale devin modele `reactive`
sau `Pending` (D6). `check-deps` primește un plafon pentru câmpurile lui `Workbench` și
pentru metodele din `impl Workbench`, care doar scade.

**Atinge:** doar `crates/app/app` (niciun modul). **Verificare:** testele aplicației
(`tests/unit/workbench/…`, `tests/integration/`), plafonul. **Risc:** mare — e inima
aplicației; o parte pe commit, fără schimbări de comportament.

**Făcut.** - `Workbench`: 143 → 56 de câmpuri, grupate în părți cu nume (`parts.rs`, `parts/window.rs`, `parts/editing.rs`: `Completion`, `Toasts`, `Links`, `Resources`, `SettingsWindow`, `Theming`, `SidePanels`, `FocusState`, `StatusBar`, `TabStrip`…);
- metodele care lucrează doar cu o parte au trecut pe ea (istoricul tab-urilor, hint-ul de fișier blocat, arborii de sintaxă, meniurile, pozele paginilor, fixarea resurselor);
- cutiile worker-ilor pe o formă comună din `kernel`, `Returns` (strânge rezultatele, trezește fereastra o dată pe lot), în locul canalelor scrise de mână;
- regula `wide-structs` (câmpurile peste 40 ale fiecărei structuri, o listă care doar scade).

**Lăsat.** Cele 56 de câmpuri rămase sunt miezul ferestrei (tab-urile, paleta, scara, proiectul și datele lui) sau au valori de început calculate în constructor; metodele care ating mai multe părți (tab-urile, focusul, paginile) rămân pe `Workbench`. Căutarea depozitului rămâne pe canalul ei (motivul în jurnal).

### 123n — `ToolPanel` pe capabilitățile lui `Viewer`

`ToolPanel` își ia selecția, textul tastat, indicatorul și sfatul din aceleași trait-uri
mici ca `Viewer` (`Selecting`, `TextEditing`, `Pointing`), iar `ui-components` dă un
adaptor care arată o vedere ca panou. Metodele plate rămân, cu implementare implicită peste
capabilități, până trec cele 7 panouri.

**Atinge:** `ui-components` (`tools/panel.rs`, `capabilities/`), aplicația (zona
uneltelor), `database/explorer`, `diagrams/diagram-files`, `insight/structure`,
`project/tree`, `project/notes`, `system/services-panel`, `ai/agent-sessions`.
**Verificare:** testele panourilor (taste, selecție, copiere). **Risc:** mediu; contract.

**Făcut.** Cântărit: cele 10 implementări de `ToolPanel` și cele 6 care selectează text își iau selecția din câmpurile lor, cu regulile lor; partea comună e deja a componentelor.

**Lăsat.** Nimic schimbat: un trait `Selecting` al panoului ar fi pus același cod în alt `impl`, `Pointing` cere `Viewer`, iar un adaptor „vedere ca panou” n-are azi niciun folositor. Se reia când un panou vrea să găzduiască o vedere întreagă.

### 123o — Textele traduse fără alocare

Măsurat întâi (o sondă `kernel::probe::count("i18n", "texts", 1)` și o înregistrare pe o
vedere încărcată). Apoi: `i18n::text(key) -> Arc<str>` pentru mesajele fără argumente
(textul gata făcut, ținut în `Entry`); `t()` rămâne pentru cine are nevoie de `String`.
Catalogul unei limbi se citește la prima ei folosire, cu cheile împrumutate din binar (X2).
Vederile trec modul cu modul doar în fișierele de desen.

**Atinge:** `kernel/i18n`; apoi fișierele de desen din module și aplicație (556 de apeluri).
**Verificare:** testele `i18n`; schimbarea limbii din setări arată textele noi (generația
limbii golește ce s-a ținut). **Risc:** mic; aceleași texte.

**Făcut.** `i18n::text(key) -> Arc<str>` (mesajul fără argumente făcut o dată pe limbă), cu test. Măsurat în release: `t()` 61 ns, `text()` 38 ns pe apel — ~1 µs pe cadru la ~50 de etichete.

**Lăsat.** Cele 556 de apeluri din desene nu s-au mutat: câștigul e sub orice prag care se vede. Catalogul „citit pe limbă, la prima folosire”: costul e unic și mic, textele sunt deja împrumutate din binar.

### 123p — Evantaiul de recompilare (doar după măsurare)

Utilizatorul rulează `cargo build --timings` (noi nu facem compilări grele). Dacă cifrele o
arată:
- componentele grele cu puțini folositori ies din `ui-components` în crate-uri proprii din
  `platform/ui/components/` (`data-grid`, `charts-view`, `tree-table`, `icicle`), stratul
  `ui` în `architecture.toml`;
- `profile/` iese din crate-ul `database` într-un domeniu al lui
  (`platform/database/sources/domain/sql-profile`);
- pachetele în mai multe versiuni (X5) se aliniază unde ține doar de noi.

**Atinge:** `ui-components`, `platform/database/sources`, `Cargo.toml`,
`architecture.toml`; modulele doar la `use` (cele 17 cu grila, 6 cu grafice…).
**Verificare:** timpii înainte / după, scriși aici. **Risc:** mic (mutări), dar muncă multă:
se face doar dacă măsurarea o cere.

**Făcut.** Măsurat (`cargo build --timings`, dev, 2026-12-24, rulat de utilizator): o
reconstruire a tuturor crate-urilor noastre (201 din 1069, `kernel` schimbat; cele externe
proaspete) ține 102 s pe 12 nuclee, ~1010 s de CPU, deci cel puțin ~84 s chiar cu nucleele
pline. Cele mai grele: `database` 51 s (44 s analiză), `code-intelligence` 39 s, `ui-components`
31 s, `http-requests` 29 s, `lsp-client` 18 s. Drumul critic: `kernel` → `extensions` →
`code-intelligence` → `refactor` → `workbench-model` (pornit la 35 s) → `ui-components` (41 s →
71 s) → modulele (66–88 s) → `app` (91–102 s, cu legarea). `ui-components` și `workbench-model`
așteaptă `code-intelligence` și `refactor` pentru câteva tipuri mici (`CodeStyle`, `Places`,
`FileSymbols`, `Plan`, `RenameContext`, `MoveContext`, `SignatureContext`, `NameStyle`,
`SourceRules`, `LanguageFeature`, `SymbolKind`). Măsurat apoi fiecare crate singur (fără cache): `code-intelligence`
2,1 s, `refactor` 0,8 s, `workbench-model` 0,9 s, `ui-components` 4,2 s — raportul le arăta de ~15
ori mai lungi (12 compilări deodată, mașina încărcată). Ce costă la lucru e numărul de crate-uri
refăcute după o schimbare: `refactor` e acum două crate-uri, `refactor-model` (contractele, pe
care le iau `workbench-model` și `ui-components`) și `refactor` (algoritmii, care dau mai departe
contractele pe aceleași căi): o schimbare într-un algoritm reface 27 de crate-uri în loc de 81.

**Lăsat.** `code-intelligence`: `workbench-model` îi ia miezul (trait-ul limbajelor, indexul de simboluri); desprinderea ar cere împărțirea crate-ului întreg în model și motor, pentru un câștig doar la schimbările din motor (67 de crate-uri refăcute în loc de 110). `kernel` (200 de crate-uri, ~80 s) e temelia tuturor: fără câștig de luat.

### 123q — Staticele de proces, cu plafon

Plafonul din 123a pe crate. Apoi: copiile setărilor din aplicație (`caret.rs`,
`floating.rs`, `backdrop.rs`, `insight.rs`…) într-o singură valoare dată în jos la desen;
datele modulelor din `OnceLock` care pot fi mari (vocabulare, arbori) trec pe
`kernel::cache` cu `Purge`, `release_idle`, `memory()` și `deactivate` (X6); tabelele despre
proiecte din `kernel::paths` trec în `platform/files/workspace`, per proiect.

**Atinge:** aplicația, `kernel`, `platform/files/workspace`, modulele cu date statice (de
listat la început, din cele 41). **Verificare:** plafonul scade; Task Manager-ul arată
memoria modulului. **Risc:** mediu (ordinea de inițializare).

**Făcut.** Plafonul pe staticele de proces (`process-wide-statics`, 387 în 197 de fișiere): unul nou e refuzat chiar cu comentariul.

**Lăsat.** Copiile setărilor din aplicație (cu adevărat ale procesului: aceleași în fiecare fereastră, citite la fiecare cadru fără lock); tabelele din `kernel::paths` (cheiate pe rădăcina proiectului și șterse la închidere, deci per proiect ca înțeles; mutarea în `PerProject` ar cere un context dus prin toate motoarele, fără câștig); datele mari în `OnceLock` trec pe `kernel::cache` modul cu modul.

### 123r — Crate-urile goale: de hotărât

Trei căi, de ales de utilizator după măsurarea din 123p:
1. rămân (anatomia identică, costul acceptat) — și regula o spune;
2. `cargo xtask modules` le face doar când au conținut; `check-deps` cere `domain/` de
   îndată ce modulul are o regulă pură sau un port;
3. se umplu (123j) acolo unde modulul are ce pune și rămân goale doar la limbajele mici.

**Atinge:** `xtask` (`new_module.rs`, `modules_list.rs`), `Cargo.toml`, până la 119
crate-uri. **Verificare:** gate-ul. **Risc:** mic.

**Făcut.** Hotărât: cele 119 crate-uri `domain/` și `infra/` goale rămân (aceeași anatomie din prima zi, le face `cargo xtask new-module`); regula e scrisă în `.claude/rules/modules.md`.

**Lăsat.** Hotărârea se reia dacă `cargo build --timings` (123p) arată că ele costă.

### 123s — Regulile și documentele la zi

- `docs/plan/README.md`: cele 79 de planuri lipsă și rândul despre `lumen-*`;
- `code.md`: marginea tuplurilor (123e); limita pe funcție (123a);
- `modules.md`: ce înseamnă „aceeași anatomie” pentru un modul fără reguli (123r); când o
  vedere n-are nevoie de model (D7) — sau cele 14 trec pe model;
- `design-patterns.md` și `docs/patterns/singleton.md`: plafonul staticelor;
- `docs/ui/tokens.md`: `type_scale`, `alpha`; paginile componentelor schimbate la 123d.

**Atinge:** `docs/`, `.claude/rules/`. **Risc:** niciunul.

**Făcut.** `docs/plan/README.md` are toate planurile (124 din 124); regulile din `.claude/rules/` (`code.md`, `design-patterns.md`, `modules.md`, `ui-components.md`) spun ce a decis 123: tuplurile, limita de 80 de rânduri, `kernel::Failure`, `Asked`, `Given`, `Divider`, `Badge`, scara de text, crate-urile goale; paginile componentelor noi sunt în `docs/ui/components/`.

**Lăsat.** Nimic.

## Părțile atinse (ținute la zi: `done` doar după gate-ul pasului)

### Locurile comune

| Parte | Ce are nevoie | Stare |
|---|---|---|
| `xtask` | 123a (listele), 123e, 123g, 123i, 123k (regulile noi), 123r | done |
| `kernel/kernel` | 123g (`Failure`), 123h (`hex`, `relative`), 123q (`paths`) | done (123q: `paths` cântărit, rămâne) |
| `kernel/i18n` | 123o (`text() -> Arc<str>`, catalog pe limbă) | done (catalogul pe limbă: lăsat, cu motivul) |
| `platform/ui/components/ui-components` | 123b (148 de refaceri), 123c (jetoane, `page_ground`), 123d (`ds` fluent), 123e, 123f (`Given`, metodele numite), 123l (`paint_table`), 123n, 123p | done; rămân: tabelele paletei (date), metodele numite pe `Viewer` (lăsate), 123p (al utilizatorului) |
| `platform/code/intelligence`, `indexing`, `languages` | 123k (listele de limbaje) | done; rămâne: lista `EXTENSIONS` a indexerului (cu motivul) |
| `platform/database/sources/domain/database` | 123g (porturile), 123p (`profile/`) | done (123p al utilizatorului) |
| `platform/appearance/theming/domain` | 123g (`catalog.rs`), 123h (`hex`), 123l (`layers`, 490 de rânduri) | done; rămân: presetările și efectele (date) |
| `platform/files/workspace` | 123q (tabelele despre proiecte) | done (123q: tabelele rămân, cu motivul) |
| `app/app` (`Workbench`, `app/frame.rs`, `modules.rs`) | 123b (100 de refaceri), 123c (645 de mărimi), 123f, 123l, 123m, 123q | done; rămân: 56 de câmpuri (miezul ferestrei), mărimile scrise ca număr (123c) |
| `app/app/ui-workbench` | 123b, 123c, 123d (chemătorii) | done; rămân: mărimile scrise ca număr (123c) |
| `docs/`, `.claude/rules/` | 123s | done |

### Modulele (grup / modul)

Cifrele sunt numărătorile de azi. „Rânduri” = `src/` al crate-ului modulului.

| Modul | Rânduri | Ce are nevoie | Stare |
|---|---|---|---|
| `ai/agent-chat` | 1489 | 123b: 2 refaceri de `Pen`; 123c: 24 mărimi scrise ca număr; 123f: 3 `downcast_ref` în `set_data`; 123g: 5 erori `String`; 123l: 1 funcție ≥ 100 de rânduri | făcut; rămân: 25 mărimi scrise ca număr (123c), 1 eroare `String` în porturi (123g) |
| `ai/agent-sessions` | 4147 | 123b: 8 refaceri de `Pen`; 123c: 5 mărimi scrise ca număr; 123f: 2 `downcast_ref` în `set_data`; 123i: 3 fișiere de desen în afara `src/views/`; 123j: `infra/` ca funcții libere → port; `domain/` gol (123r) | done |
| `ai/agents/claude` | 555 | 123g: 2 erori `String`; 123i: 2 întrebări puse discului din crate-ul modulului; `domain/` și `infra/` goale (123r) | făcut; rămân: 1 întrebare pusă discului din crate (123i) |
| `ai/agents/cline` | 258 | `domain/` și `infra/` goale (123r) | done |
| `ai/agents/planned` | 83 | `domain/` și `infra/` goale (123r) | done |
| `ai/mcp-server` | 1028 | 123g: 1 eroare `String`; 123j: `infra/` ca funcții libere → port; `domain/` gol (123r) | done |
| `appearance/decorations` | 5549 | 123i: 5 fișiere de desen în afara `src/views/`; 123l: 1 funcție ≥ 100 de rânduri; `domain/` și `infra/` goale (123r) | done |
| `appearance/file-icons` | 155 | `domain/` și `infra/` goale (123r) | done |
| `appearance/icon-packs` | 440 | `domain/` și `infra/` goale (123r) | done |
| `appearance/theme-studio` | 5799 | 123b: 37 refaceri de `Pen`; 123c: 155 mărimi scrise ca număr; 123f: 2 `downcast_ref` în `set_data`; 123i: 1 fișier de desen în afara `src/views/`; 123l: 6 funcții ≥ 100 de rânduri; `domain/` și `infra/` goale (123r) | făcut; rămân: 174 mărimi scrise ca număr (123c), 1 desen în afara `src/views/` (123i), 2 `Pen` desfăcut (123b) |
| `appearance/themes-builtin` | 697 | 123g: 1 eroare `String`; 123l: 1 funcție ≥ 100 de rânduri; `domain/` și `infra/` goale (123r) | done |
| `database/console` | 29317 | 123b: 73 refaceri de `Pen`; 123c: 328 mărimi scrise ca număr; 123f: 10 `downcast_ref` în `set_data`; 123g: 5 erori `String`; 123i: 4 întrebări puse discului din crate-ul modulului; 123i: 9 fișiere de desen în afara `src/views/`; 123j: reguli pure de mutat în `domain/`; 123l: 29 funcții ≥ 100 de rânduri | făcut; rămân: 305 mărimi scrise ca număr (123c), 2 funcții lungi (123l) |
| `database/csv` | 66 | 123l: 1 funcție ≥ 100 de rânduri; `domain/` gol (123r) | done |
| `database/diagram` | 3293 | 123b: 17 refaceri de `Pen`; 123c: 54 mărimi scrise ca număr; 123g: 1 eroare `String`; 123i: 4 fișiere de desen în afara `src/views/`; 123l: 7 funcții ≥ 100 de rânduri; `domain/` și `infra/` goale (123r) | făcut; rămân: 43 mărimi scrise ca număr (123c), 2 `Pen` desfăcut (123b) |
| `database/explorer` | 23337 | 123b: 40 refaceri de `Pen`; 123c: 297 mărimi scrise ca număr; 123f: 11 `downcast_ref` în `set_data`; 123g: 32 erori `String`; 123j: reguli pure de mutat în `domain/`; 123j: `infra/` ca funcții libere → port; 123l: 14 funcții ≥ 100 de rânduri; `domain/` gol (123r) | făcut; rămân: 221 mărimi scrise ca număr (123c) |
| `database/external` | 163 | 123g: 7 erori `String`; 123l: 1 funcție ≥ 100 de rânduri; `domain/` gol (123r) | done |
| `database/extractors` | 1975 | 123b: 9 refaceri de `Pen`; 123c: 35 mărimi scrise ca număr; 123i: 1 întrebare pusă discului din crate-ul modulului; 123j: `infra/` ca funcții libere → port; 123l: 1 funcție ≥ 100 de rânduri; 123s: vedere fără model (de hotărât); `domain/` gol (123r) | făcut; rămân: 30 mărimi scrise ca număr (123c) |
| `database/mysql` | 46 | 123l: 1 funcție ≥ 100 de rânduri; `domain/` gol (123r) | done |
| `database/postgres` | 43 | 123l: 3 funcții ≥ 100 de rânduri; `domain/` gol (123r) | done |
| `database/sqlite` | 69 | 123l: 2 funcții ≥ 100 de rânduri; `domain/` gol (123r) | done |
| `diagrams/diagram-editor` | 7458 | 123b: 8 refaceri de `Pen`; 123c: 35 mărimi scrise ca număr; 123g: 4 erori `String`; 123i: 10 fișiere de desen în afara `src/views/`; 123j: reguli pure de mutat în `domain/`; 123l: 3 funcții ≥ 100 de rânduri | făcut; rămân: 32 mărimi scrise ca număr (123c), 1 desen în afara `src/views/` (123i) |
| `diagrams/diagram-files` | 1030 | 123c: 1 mărime scrisă ca număr; 123i: 1 fișier de desen în afara `src/views/` | done |
| `diagrams/diagram-web` | 3200 | 123b: 4 refaceri de `Pen`; 123c: 16 mărimi scrise ca număr; 123g: 9 erori `String`; 123i: 4 fișiere de desen în afara `src/views/`; 123j: `infra/` ca funcții libere → port; `domain/` gol (123r) | făcut; rămân: 19 mărimi scrise ca număr (123c) |
| `diagrams/diagrams` | 1035 | 123b: 3 refaceri de `Pen`; 123c: 9 mărimi scrise ca număr; 123i: 4 fișiere de desen în afara `src/views/`; 123l: 1 funcție ≥ 100 de rânduri; `domain/` și `infra/` goale (123r) | făcut; rămân: 8 mărimi scrise ca număr (123c), 1 desen în afara `src/views/` (123i) |
| `editing/code-templates` | 3879 | 123b: 1 refacere de `Pen`; 123c: 4 mărimi scrise ca număr; 123f: 2 `downcast_ref` în `set_data`; 123g: 18 erori `String`; 123l: 1 funcție ≥ 100 de rânduri | done |
| `editing/colors` | 675 | 123s: vedere fără model (de hotărât); `domain/` și `infra/` goale (123r) | done |
| `editing/compare` | 3329 | 123b: 7 refaceri de `Pen`; 123c: 22 mărimi scrise ca număr; 123f: 3 `downcast_ref` în `set_data`; 123i: 1 fișier de desen în afara `src/views/`; 123l: 3 funcții ≥ 100 de rânduri; `domain/` și `infra/` goale (123r) | făcut; rămân: 28 mărimi scrise ca număr (123c), 1 desen în afara `src/views/` (123i) |
| `editing/emmet` | 619 | 123l: 1 funcție ≥ 100 de rânduri; `infra/` gol (123r) | done |
| `editing/language-levels` | 273 | 123s: vedere fără model (de hotărât); `domain/` și `infra/` goale (123r) | done |
| `editing/language-servers` | 5778 | 123b: 3 refaceri de `Pen`; 123c: 13 mărimi scrise ca număr; 123g: 10 erori `String`; 123i: 4 întrebări puse discului din crate-ul modulului; 123i: 3 fișiere de desen în afara `src/views/`; 123j: `infra/` ca funcții libere → port; 123l: 5 funcții ≥ 100 de rânduri; 123s: vedere fără model (de hotărât); `domain/` gol (123r) | făcut; rămân: 8 mărimi scrise ca număr (123c) |
| `editing/quality` | 1566 | 123g: 4 erori `String`; 123i: 2 întrebări puse discului din crate-ul modulului; 123j: `infra/` ca funcții libere → port; 123l: 1 funcție ≥ 100 de rânduri; `domain/` gol (123r) | done |
| `editing/refactoring` | 3485 | 123b: 27 refaceri de `Pen`; 123c: 87 mărimi scrise ca număr; 123f: 4 `downcast_ref` în `set_data`; 123i: 1 întrebare pusă discului din crate-ul modulului; 123l: 2 funcții ≥ 100 de rânduri; `domain/` și `infra/` goale (123r) | făcut; rămân: 81 mărimi scrise ca număr (123c), 1 întrebare pusă discului din crate (123i), 1 `Pen` desfăcut (123b) |
| `frameworks/htmx` | 410 | `domain/` și `infra/` goale (123r) | done |
| `frameworks/laravel` | 560 | `domain/` și `infra/` goale (123r) | done |
| `frameworks/react` | 340 | `domain/` și `infra/` goale (123r) | done |
| `frameworks/symfony` | 2166 | 123g: 4 erori `String`; 123j: `infra/` ca funcții libere → port; `domain/` gol (123r) | done |
| `frameworks/vue` | 395 | `domain/` și `infra/` goale (123r) | done |
| `frameworks/yii` | 138 | `domain/` și `infra/` goale (123r) | done |
| `http/http-client` | 13931 | 123b: 32 refaceri de `Pen`; 123c: 112 mărimi scrise ca număr; 123f: 5 `downcast_ref` în `set_data`; 123g: 19 erori `String`; 123j: reguli pure de mutat în `domain/`; 123l: 9 funcții ≥ 100 de rânduri | făcut; rămân: 117 mărimi scrise ca număr (123c), 1 `Pen` desfăcut (123b) |
| `insight/canvas` | 2881 | 123b: 6 refaceri de `Pen`; 123c: 29 mărimi scrise ca număr; 123f: 2 `downcast_ref` în `set_data`; 123i: 1 fișier de desen în afara `src/views/`; 123l: 1 funcție ≥ 100 de rânduri | făcut; rămân: 31 mărimi scrise ca număr (123c), 1 desen în afara `src/views/` (123i) |
| `insight/structure` | 1386 | 123b: 9 refaceri de `Pen`; 123c: 30 mărimi scrise ca număr; 123i: 1 fișier de desen în afara `src/views/`; `domain/` și `infra/` goale (123r) | făcut; rămân: 30 mărimi scrise ca număr (123c), 1 desen în afara `src/views/` (123i), 1 `Pen` desfăcut (123b) |
| `languages/bash` | 95 | `domain/` și `infra/` goale (123r) | done |
| `languages/blade` | 312 | `domain/` și `infra/` goale (123r) | done |
| `languages/cpp` | 141 | `domain/` și `infra/` goale (123r) | done |
| `languages/css` | 1166 | `domain/` și `infra/` goale (123r) | done |
| `languages/dockerfile` | 89 | `domain/` și `infra/` goale (123r) | done |
| `languages/dotenv` | 2605 | 123i: 1 întrebare pusă discului din crate-ul modulului; 123j: `infra/` ca funcții libere → port; `domain/` gol (123r) | done |
| `languages/html` | 831 | `domain/` și `infra/` goale (123r) | done |
| `languages/http` | 684 | `domain/` și `infra/` goale (123r) | done |
| `languages/javascript` | 2481 | `domain/` și `infra/` goale (123r) | done |
| `languages/json` | 154 | `domain/` și `infra/` goale (123r) | done |
| `languages/lua` | 79 | `domain/` și `infra/` goale (123r) | done |
| `languages/markdown` | 375 | `domain/` și `infra/` goale (123r) | done |
| `languages/php` | 10416 | 123j: reguli pure de mutat în `domain/`; 123j: `infra/` ca funcții libere → port; 123l: 5 funcții ≥ 100 de rânduri; `domain/` gol (123r) | done |
| `languages/rust` | 82 | `domain/` și `infra/` goale (123r) | done |
| `languages/scss` | 70 | `domain/` și `infra/` goale (123r) | done |
| `languages/sql` | 1222 | `domain/` și `infra/` goale (123r) | done |
| `languages/toml` | 77 | `domain/` și `infra/` goale (123r) | done |
| `languages/twig` | 262 | `domain/` și `infra/` goale (123r) | done |
| `languages/yaml` | 72 | `domain/` și `infra/` goale (123r) | done |
| `languages/zig` | 78 | `domain/` și `infra/` goale (123r) | done |
| `project/folder-sizes` | 1455 | 123b: 6 refaceri de `Pen`; 123c: 17 mărimi scrise ca număr; 123l: 1 funcție ≥ 100 de rânduri | done |
| `project/indexing` | 4448 | 123b: 10 refaceri de `Pen`; 123c: 32 mărimi scrise ca număr; 123i: 3 întrebări puse discului din crate-ul modulului; `infra/` gol (123r) | făcut; rămân: 31 mărimi scrise ca număr (123c) |
| `project/local-history` | 1871 | 123b: 2 refaceri de `Pen`; 123c: 8 mărimi scrise ca număr; 123f: 2 `downcast_ref` în `set_data`; 123i: 1 întrebare pusă discului din crate-ul modulului | făcut; rămân: 7 mărimi scrise ca număr (123c) |
| `project/notes` | 3427 | 123c: 3 mărimi scrise ca număr; 123l: 1 funcție ≥ 100 de rânduri | done |
| `project/path-marks` | 505 | 123j: `infra/` ca funcții libere → port; `domain/` gol (123r) | done |
| `project/remote-projects` | 16233 | 123b: 77 refaceri de `Pen`; 123c: 257 mărimi scrise ca număr; 123f: 7 `downcast_ref` în `set_data`; 123g: 19 erori `String`; 123i: 4 întrebări puse discului din crate-ul modulului; 123l: 8 funcții ≥ 100 de rânduri | făcut; rămân: 199 mărimi scrise ca număr (123c), 1 `Pen` desfăcut (123b) |
| `project/switcher` | 866 | 123b: 5 refaceri de `Pen`; 123c: 11 mărimi scrise ca număr; 123s: vedere fără model (de hotărât); `domain/` și `infra/` goale (123r) | făcut; rămân: 11 mărimi scrise ca număr (123c) |
| `project/tree` | 3703 | 123b: 2 refaceri de `Pen`; 123c: 11 mărimi scrise ca număr; 123f: 2 `downcast_ref` în `set_data`; 123g: 1 eroare `String`; 123i: 3 întrebări puse discului din crate-ul modulului; 123i: 5 fișiere de desen în afara `src/views/`; 123l: 2 funcții ≥ 100 de rânduri; `domain/` și `infra/` goale (123r) | făcut; rămân: 8 mărimi scrise ca număr (123c), 1 întrebare pusă discului din crate (123i) |
| `system/focus-mode` | 388 | `domain/` și `infra/` goale (123r) | done |
| `system/keep-awake` | 1630 | 123b: 1 refacere de `Pen`; 123l: 1 funcție ≥ 100 de rânduri; 123s: vedere fără model (de hotărât) | done |
| `system/log-viewer` | 1786 | 123b: 3 refaceri de `Pen`; 123c: 9 mărimi scrise ca număr; 123g: 4 erori `String`; 123j: `infra/` ca funcții libere → port; 123s: vedere fără model (de hotărât); `domain/` gol (123r) | done |
| `system/profiler` | 3406 | 123b: 14 refaceri de `Pen`; 123c: 37 mărimi scrise ca număr; 123f: 2 `downcast_ref` în `set_data`; 123g: 13 erori `String`; 123l: 3 funcții ≥ 100 de rânduri | făcut; rămân: 32 mărimi scrise ca număr (123c), 1 eroare `String` în porturi (123g) |
| `system/relax` | 2222 | 123c: 2 mărimi scrise ca număr; 123f: 2 `downcast_ref` în `set_data`; 123l: 1 funcție ≥ 100 de rânduri; 123s: vedere fără model (de hotărât); `domain/` și `infra/` goale (123r) | făcut; rămân: 12 mărimi scrise ca număr (123c) |
| `system/running-work` | 834 | 123b: 3 refaceri de `Pen`; 123c: 15 mărimi scrise ca număr; 123i: 1 fișier de desen în afara `src/views/`; 123l: 1 funcție ≥ 100 de rânduri; 123s: vedere fără model (de hotărât); `domain/` și `infra/` goale (123r) | făcut; rămân: 12 mărimi scrise ca număr (123c) |
| `system/services-panel` | 2212 | 123b: 9 refaceri de `Pen`; 123c: 4 mărimi scrise ca număr; 123f: 7 `downcast_ref` în `set_data`; 123l: 1 funcție ≥ 100 de rânduri; 123s: vedere fără model (de hotărât); `domain/` și `infra/` goale (123r) | făcut; rămân: 6 mărimi scrise ca număr (123c), 1 `Pen` desfăcut (123b) |
| `system/sleep-timer` | 355 | `domain/` și `infra/` goale (123r) | done |
| `system/task-manager` | 9204 | 123b: 39 refaceri de `Pen`; 123c: 185 mărimi scrise ca număr; 123f: 3 `downcast_ref` în `set_data`; 123l: 6 funcții ≥ 100 de rânduri; `infra/` gol (123r) | făcut; rămân: 162 mărimi scrise ca număr (123c), 1 `Pen` desfăcut (123b) |
| `system/updates` | 1560 | 123b: 2 refaceri de `Pen`; 123c: 4 mărimi scrise ca număr; 123g: 4 erori `String`; 123s: vedere fără model (de hotărât); `domain/` și `infra/` goale (123r) | done |
| `system/web-browsers` | 370 | 123g: 6 erori `String` | done |
| `terminal/panel` | 4097 | 123b: 1 refacere de `Pen`; 123c: 3 mărimi scrise ca număr; 123f: 2 `downcast_ref` în `set_data`; 123i: 1 întrebare pusă discului din crate-ul modulului; 123i: 4 fișiere de desen în afara `src/views/`; 123l: 4 funcții ≥ 100 de rânduri; 123s: vedere fără model (de hotărât); `domain/` gol (123r) | făcut; rămân: 1 întrebare pusă discului din crate (123i) |
| `vcs/git` | 18217 | 123b: 77 refaceri de `Pen`; 123c: 201 mărimi scrise ca număr; 123f: 16 `downcast_ref` în `set_data`; 123i: 2 întrebări puse discului din crate-ul modulului; 123j: reguli pure de mutat în `domain/`; 123l: 12 funcții ≥ 100 de rânduri | făcut; rămân: 163 mărimi scrise ca număr (123c), 5 `Pen` desfăcut (123b) |
| `viewers/binary-files` | 235 | 123b: 1 refacere de `Pen`; 123c: 2 mărimi scrise ca număr; 123s: vedere fără model (de hotărât); `domain/` și `infra/` goale (123r) | done |
| `viewers/charts` | 2181 | 123b: 6 refaceri de `Pen`; 123c: 19 mărimi scrise ca număr; 123g: 6 erori `String`; 123l: 2 funcții ≥ 100 de rânduri | făcut; rămân: 17 mărimi scrise ca număr (123c) |
| `viewers/html-preview` | 952 | 123s: vedere fără model (de hotărât); `infra/` gol (123r) | done |
| `viewers/image` | 1093 | 123b: 1 refacere de `Pen`; 123c: 7 mărimi scrise ca număr; 123g: 1 eroare `String`; 123i: 4 fișiere de desen în afara `src/views/`; `domain/` gol (123r) | făcut; rămân: 11 mărimi scrise ca număr (123c), 1 desen în afara `src/views/` (123i) |
| `viewers/markdown` | 13370 | 123b: 1 refacere de `Pen`; 123c: 68 mărimi scrise ca număr; 123g: 1 eroare `String`; 123i: 1 întrebare pusă discului din crate-ul modulului; 123i: 5 fișiere de desen în afara `src/views/`; 123j: reguli pure de mutat în `domain/`; 123j: `infra/` ca funcții libere → port; 123l: 21 funcții ≥ 100 de rânduri | făcut; rămân: 108 mărimi scrise ca număr (123c), 1 funcție lungă (123l), 1 desen în afara `src/views/` (123i) |
| `web/web-engine-install` | 630 | `domain/` și `infra/` goale (123r) | done |

## Ce nu propunem

- **Să spargem `ui-components` după contracte / componente „din principiu”.** Modulele au
  nevoie de amândouă; câștigul e doar la compilare și se vede doar măsurat (123p).
- **Visitor, Abstract Factory sau alte pattern-uri în plus.** Arborii sunt parcurși cu
  `match` pe felul nodului, cum spune `docs/patterns/visitor.md`; n-am găsit un loc unde
  operațiile se înmulțesc peste tipuri stabile.
- **Să împărțim `LanguageIntelligence` (59 de metode), `Window` (58), `Dialect` (39).** Sunt
  late pentru că domeniul e lat și au valori implicite; doar `Repository` (53) merită
  împărțit pe roluri, și doar când apare al doilea sistem de versiuni sau o dublură de test
  devine grea. Notat, fără pas.
- **Să scoatem `unwrap_or_default` (1 097) sau `.clone()` (5 389) cu toptanul.** Fără un
  profil care să arate un loc anume, e muncă fără câștig; cele mai multe sunt pe `Arc` sau
  pe valori mici.
- **Să înlocuim `Arc<dyn …>` (1 228) cu generice.** Ar crește timpul de compilare și
  binarul; dispecerizarea dinamică e la granițele modulelor, unde trebuie.
- **Să mutăm toate ecranele aplicației pe `reactive` deodată.** Doar ce atinge 123m, parte
  cu parte.
- **Să schimbăm ceva din ce se vede ca să economisim** (animații, densitate, texte): regula
  „What the user sees stays” rămâne deasupra oricărui pas de aici.
- **Să scoatem fișierele de date din binar** (3,4 MB): sunt mici, iar utilizatorul n-are
  nevoie de PHP sau Docker tocmai pentru că sunt acolo.
- **Un cadru de erori extern sau macrouri de derivare pentru constructori**: un tip mic în
  `kernel` și metode scrise de mână ajung, fără dependențe noi.

## De hotărât pe drum

- crate-urile goale (123r): **hotărât**, rămân (aceeași anatomie din prima zi);
- cele 14 module cu vederi fără model (D7): **încă de hotărât** de utilizator (excepție
  scrisă sau model); nimic schimbat până atunci;
- limita pe funcție: **hotărât**, 80 de rânduri (`.claude/rules/code.md`, păzită de
  `long-functions`);
- 123p: **făcut** după `cargo build --timings` (`refactor` desprins; `code-intelligence` lăsat, cu motivul).

## Făcut

Pașii 123a–123s, fiecare cu secțiunea lui de mai sus și cu ce s-a schimbat, de ce și ce aduce
în [jurnal](123-jurnal.md). Pe scurt, ce numără `check-deps` acum față de începutul planului:

| Lista | La început | Acum |
|---|---|---|
| `long-functions` (peste 80 de rânduri) | 474 | 23 (date, nu logică) |
| `pen-destructured` | ~230 | 22 |
| `literal-sizes` | 3862 | 2484 |
| `same-type-tuples` (`bool` / `&str`, cum numără acum) | 28 | 0 |
| `string-errors-in-ports` (`Result<_, String>`, cum numără acum) | 41 de fișiere | 20 de fișiere, 39 (cu motiv) |
| `data-downcasts` (lanțuri, cum numără acum) | 22 | 0 |
| `drawing-outside-views` | 174 | 8 (cu motiv) |
| `disk-in-module-crate` | 47 | 4 (cu motiv) |
| câmpurile lui `Workbench` | 143 | 56 |

Fiecare listă doar scade: ce s-a reparat nu se mai poate strica la loc fără ca `check-deps` să
oprească gate-ul. La rulare s-au schimbat doar locurile în care firul UI întreba discul
(terminalul, linkurile din editor, mutarea, arborele, dialogul de ștergere) și câteva copii
evitate (lista istoricului la fiecare cadru, alegerea salvată a calității); restul e același
cod, cu aceleași valori și aceiași pixeli, verificat scenă cu scenă unde se desenează. Nimic
nu e măsurat ca timp de cadru sau memorie înainte și după: e pasul unui plan al lui.

## Lăsat

- **123c:** cele 2484 de mărimi scrise ca număr se numesc modul cu modul, după rolul lor;
- **123d:** cele patru funcții vechi de buton (pot muta pixeli; fără comparațiile de
  instantanee nu se poate dovedi egalitatea);
- **123f:** metodele cu nume pe `Viewer` (un al doilea fel de a face același lucru);
- **123j:** regulile PHP care cer tree-sitter în domeniu; orchestrarea din consolă și
  `http-client` în `src/application/`;
- **123k:** lista de extensii a indexerului;
- **123m:** miezul lui `Workbench` și metodele care ating mai multe părți;
- **123n, 123o, 123q:** cântărite și lăsate, cu motivul;
- **123p:** `code-intelligence` (desprinderea lui cere împărțirea crate-ului întreg);
- **D7:** cele 14 module cu vederi fără model, de hotărât.

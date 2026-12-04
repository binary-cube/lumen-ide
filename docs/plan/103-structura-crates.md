# 103 — Structura folderelor din `crates/`

**Ce cere planul:** o organizare a folderelor din `crates/` mai ușor de înțeles și de urmărit, pe
aceeași idee ca modulele: un loc pentru fiecare lucru, numit după ce e. Include și locul și
numele lui `language-server`, plus regula de nume cerută pentru tot proiectul (nu
`tool_windows`, ci `tools/windows`).

**Doar plan.** Nimic nu se mută până nu spune utilizatorul. Toate mutările de la final se fac cu
`git mv`, în commit-uri care doar mută (fără altă schimbare), ca istoricul fiecărui fișier să
rămână urmăribil.

## Unde suntem (măsurat 2026-11-30)

`crates/` are **176 de crate-uri** în 10 foldere de sus:

| Folder | Ce e | Câte |
|---|---|---|
| `app` | aplicația (programul) | 1 |
| `language-server` | motoarele noastre ca server LSP pentru alte editoare (alt program) | 1 |
| `kernel` | baza folosită de toate | 1 |
| `domain/<grup>/` | modele, reguli, porturi (pur) | 34 |
| `infra/<grup>/` | implementările porturilor | 41 |
| `services` | munca de sub fereastră (`editor-services`, `left-behind`) | 2 |
| `modules/<grup>/` | funcționalitățile, câte una pe modul | 86 |
| `platform` | fereastra sistemului (contracte, winit) | 2 |
| `render` | desenul (contracte, wgpu, software, text, iconuri) | 5 |
| `ui` | `ui-kit`, `ui-components`, `ui-workbench`, `vector-tiles` | 4 |

Straturile (`architecture.toml`, verificate de `check-deps`) sunt bune și rămân. Ce încurcă:

1. **Nivelul de sus amestecă trei feluri de lucruri:** două programe (`app`, `language-server`),
   straturile DDD (`kernel`, `domain`, `infra`, `services`, `modules`) și stiva ferestrei
   (`platform`, `render`, `ui`). Un nou venit nu vede din nume ce e program și ce e bibliotecă.
2. **`language-server` stă singur sus și se confundă ușor.** Mai există `modules/editing/lsp`
   (pachetul `language-servers`, care rulează serverele altora) și `infra/code/lsp-client`. Trei
   lucruri „language server” în trei locuri: unul e programul nostru, unul pornește serverele
   altora, unul e clientul protocolului.
3. **Folderul nu spune numele pachetului.** Unde diferă, cauți după un nume și găsești altul.
   Prefixele de grup (`lang-`, `fw-`, `database-`, `db-`, `agent-`) sunt bune: folderul e numele
   fără prefixul grupului lui. Încurcă cele care nu urmează regula:

   | Folder | Pachet |
   |---|---|
   | `domain/code/intelligence` | `code-intelligence` |
   | `domain/code/language` | `languages` |
   | `domain/code/quality` | `code-quality` |
   | `domain/code/search` | `text-search` |
   | `domain/core/commands` | `command-model` |
   | `domain/core/settings` | `settings-model` |
   | `domain/core/workbench` | `workbench-model` |
   | `domain/terminal/terminal` | `terminal-session` |
   | `domain/vcs/vcs` | `version-control` |
   | `infra/code/syntax-treesitter` | `syntax-ts` |
   | `infra/media/image` | `image-decode` |
   | `infra/system/power` | `power-system` |
   | `modules/editing/lsp` | `language-servers` |
   | `modules/database/extractors` | `data-extractors` |
   | `modules/system/services` | `services-panel` |
   | `modules/project/marks` | `path-marks` |
   | `modules/appearance/decorations` | `theme-decorations` |
   | `modules/appearance/themes` | `themes-builtin` |
   | `modules/terminal/terminal` | `terminal-panel` |
   | `modules/viewers/binary` | `binary-files` |
   | `render/text` | `text-layout` |

4. **Câteva crate-uri stau în grupul greșit:**
   - `ui/vector-tiles` (contururi rasterizate în tile-uri) e desen, nu componente: ține de
     `render`;
   - `domain/viewers/diagram-text` (textul diagramelor) ține de `domain/diagrams`, lângă
     `diagram-model`.
5. **Numele de fișiere cu prefix în loc de folder.** În `app/src/workbench/` sunt **84 de
   fișiere** direct în folder și doar 9 subfoldere. Multe sunt grupuri scrise ca prefix:
   `editor_full`, `editor_keys`, `editor_popups`, `editor_toolbars`; `tool_windows`,
   `tool_area`; `project_data`, `project_groups`; `tab_icons`, `tab_tints`; `find_bar`,
   `find_search`; `menu_drawer`, `menu_states`; `window_layout`, `window_menu`; `text_fields`,
   `text_util`. La fel în `ui-components`: `tool_window.rs`, `tool_panel.rs`.

## Regula de nume (pentru tot proiectul, cerută 2026-11-30)

- **Un grup e un folder, nu un prefix.** `tool_windows.rs` devine `tools/windows.rs`,
  `editor_keys.rs` devine `editor/keys.rs`, `project_data.rs` devine `project/data.rs`. Când
  aceleași cuvinte se repetă la începutul a două sau mai multe fișiere, ele sunt un folder.
- **Folderul unui crate e numele pachetului fără prefixul grupului lui:**
  `modules/languages/php` → `lang-php`. Numele pachetului se citește din drum, iar drumul din
  numele pachetului.
- **Același cuvânt înseamnă același lucru peste tot:** `tools` sunt ferestrele de unelte de pe
  marginile ferestrei, oriunde apar (`app`, `ui-components`, un modul).

## Propunerea

### Nivelul de sus: 7 foldere în loc de 10, fiecare un fel de lucru

```
crates/
  programs/     ce se rulează: app/, lsp-server/
  kernel/       baza folosită de toate (rămâne)
  domain/       modele, reguli, porturi (rămâne, pe grupuri)
  infra/        implementări (rămâne, pe grupuri)
  services/     munca de sub fereastră (rămâne)
  modules/      funcționalitățile (rămâne, pe grupuri)
  interface/    stiva ferestrei: platform/, render/, ui/
```

- **`programs/`**: cele două binare, ca să se vadă dintr-o privire ce se rulează. Aici intră
  `app` (stratul `app`) și programul de server (stratul `server`).
- **`interface/`**: drumul de la fereastra sistemului la componente, în ordinea în care se
  sprijină unul pe altul: `platform` (fereastra, input-ul), `render` (desenul, textul,
  iconurile, tile-urile), `ui` (`ui-kit`, `ui-components`, `ui-workbench`). Straturile lor din
  `architecture.toml` rămân aceleași, se schimbă doar drumurile.
- **`kernel`, `domain`, `infra`, `services`, `modules`** rămân cum sunt, cu reparațiile de mai
  jos înăuntru.

### Numele și locul lui `language-server`

**`programs/lsp-server`**, pachetul `lsp-server`. Motivul: spune ce este, adică motoarele
noastre ca server LSP. Se deosebește și de celelalte două „language server”:

| Ce | Unde | Ce face |
|---|---|---|
| `lsp-server` (nou nume) | `programs/` | programul nostru: motoarele, pe stdio, pentru alte editoare |
| `language-servers` | `modules/editing/language-servers` | modulul care pornește serverele altora (intelephense, vtsls…) |
| `lsp-client` | `infra/code/lsp-client` | clientul protocolului, folosit de modulul de mai sus |

Numele binarului rămâne cel dat de brand. Ce se schimbă e doar folderul și pachetul, iar un
nume salvat în setări nu depinde de ele.

### Reparațiile din interiorul grupurilor

1. **Folderul după pachet** (lista de la punctul 3): fiecare folder ia numele pachetului fără
   prefixul grupului. De exemplu `domain/core/workbench` → `domain/core/workbench-model`,
   `modules/editing/lsp` → `modules/editing/language-servers`, `domain/vcs/vcs` →
   `domain/vcs/version-control`, `modules/terminal/terminal` → `modules/terminal/terminal-panel`.
2. **Crate-urile mutate în grupul lor:** `ui/vector-tiles` → `interface/render/vector-tiles`;
   `domain/viewers/diagram-text` → `domain/diagrams/diagram-text`.
3. **Fișierele cu prefix devin foldere** (regula de nume), în `app/src/workbench/`:

   | Azi | Propus |
   |---|---|
   | `editor_full.rs`, `editor_keys.rs`, `editor_popups.rs`, `editor_toolbars.rs` | `editor/{full,keys,popups,toolbars}.rs` |
   | `tool_windows.rs` + `tool_windows/`, `tool_area.rs`, `side_panel.rs` | `tools/{mod,area,side_panel}.rs` + `tools/windows/` |
   | `project_data.rs`, `project_groups.rs` | `project/{data,groups}.rs` |
   | `tab.rs`, `tab_icons.rs`, `tab_tints.rs` | `tab/{mod,icons,tints}.rs` |
   | `find_bar.rs`, `find_search.rs` | `find/{bar,search}.rs` |
   | `menus.rs`, `menu_drawer.rs`, `menu_states.rs` | `menus/{mod,drawer,states}.rs` |
   | `window_layout.rs`, `window_menu.rs` | `window/{layout,menu}.rs` |
   | `text_fields.rs`, `text_util.rs` | `text/{fields,util}.rs` |

   Și în `ui-components`: `tool_window.rs`, `tool_panel.rs` → `tools/{window,panel}.rs`, cu
   reexportările de azi păstrate (`ui_components::tool_window::…`), ca modulele să nu se
   schimbe toate deodată.

**Măsura:** 7 foldere sus; niciun folder de crate al cărui nume să nu fie pachetul fără prefixul
grupului; niciun grup de fișiere scris ca prefix (`app/src/workbench/` sub 50 de fișiere direct
în folder); `check-deps` verifică primele două, ca să nu se strice la loc.

## Pașii, fiecare cu gate-ul lui

Fiecare pas e un commit care doar mută (`git mv`, plus drumurile care trebuie schimbate ca să
compileze), urmat de gate.

1. **`check-deps` învață regula** (înainte de orice mutare, ca să arate ce e de făcut): un
   folder de crate e numele pachetului fără prefixul grupului; grupurile de sus sunt cele 7. La
   început afișează ce nu se potrivește, fără să pice; pică abia după pașii 2–4.
2. **Nivelul de sus:** `programs/` (`app`, `language-server` → `lsp-server`) și `interface/`
   (`platform`, `render`, `ui`). Se schimbă:
   - `members` din `Cargo.toml` și drumurile dependențelor din workspace;
   - `architecture.toml` (doar `paths`);
   - drumurile scrise în `xtask` (`crates/app/...`, `crates/ui/ui-components`), `scripts/`,
     `.github/workflows`;
   - `CLAUDE.md` și `.claude/rules/` (5 și 4 trimiteri);
   - `modules.toml`, dacă scrie drumuri.
3. **Folderele după pachet** (cele ~21 de mai sus), câte un grup de sus pe commit (`domain`,
   `infra`, `modules`, `interface`).
4. **Crate-urile mutate în grupul lor** (`vector-tiles`, `diagram-text`).
5. **Fișierele cu prefix devin foldere**, întâi în `app/src/workbench/`, apoi în `ui-components`.
   Testele din `tests/unit/` se mută în oglindă (`tests/unit/workbench/editor/keys.rs`…), după
   regula testelor.
6. **Indexul CodeGraph** se refăcea după mutări (e decizia utilizatorului când).

## Riscuri și ce le ține

- **Ramuri deschise:** o mutare mare face conflicte cu orice altă ramură. Se face când pe
  `modularity` nu mai e nimic în lucru, iar fiecare pas intră ca un commit separat de mutare,
  ușor de refăcut pe altă ramură cu aceleași comenzi `git mv`.
- **Drumuri scrise în text** (xtask, scripturi, workflow-uri, documentație): după fiecare pas,
  o căutare după drumul vechi nu trebuie să mai găsească nimic. Pașii 2–4 includ căutarea.
- **Build-ul** se face din nou de la zero după mutări (cache-ul `target/` e pe drumuri): se
  socotește timpul la gate.
- **Nimic nu se schimbă pentru utilizator:** binarul, id-urile salvate, textele, comportamentul
  rămân aceleași. E o mutare de foldere, nu o schimbare de cod.

## Făcut (2026-11-30)

- **Pasul 1 — regula în `check-deps`** (`xtask/src/crate_folders.rs`, cu teste): `crates/` are
  doar cele 7 foldere de sus, iar un folder de crate e numele pachetului sau numele fără
  prefixul grupului (al grupului însuși sau cel scurt: `lang-`, `fw-`, `db-`/`data-`,
  `agent-`, `viewer-`, `theme-`/`themes-`). A intrat după mutări, deci pică direct (nu doar
  afișează).
- **Pasul 3 — 20 de foldere după pachet** (un singur commit, nu câte unul pe grup: erau doar
  drumuri în `Cargo.toml`, `architecture.toml`, manifestul LSP din xtask și două
  `include_str!` din testele `lsp-client`): `language` → `languages`, `search` →
  `text-search`, `commands` → `command-model`, `settings` → `settings-model`, `workbench` →
  `workbench-model`, `terminal` (domain) → `session`, `vcs` → `version-control`,
  `syntax-treesitter` → `syntax-ts`, `image` → `image-decode`, `power` → `power-system`,
  `themes` → `themes-builtin`, `lsp` → `language-servers`, `marks` → `path-marks`, `remote`
  → `remote-projects`, `focus` → `focus-mode`, `services` → `services-panel`, `sleep` →
  `sleep-timer`, `terminal` (modul) → `panel`, `binary` → `binary-files`, `render/text` →
  `text-layout`.
- **Pașii 2 și 4 — nivelul de sus** (un commit): `programs/{app, lsp-server}`,
  `interface/{platform, render, ui}`; `vector-tiles` în `interface/render` (stratul `text`
  din `architecture.toml`, lângă text și iconuri), `diagram-text` în `domain/diagrams`.
  Pachetul serverului se cheamă `lsp-server`; binarul a rămas `language-server` (cei care îl
  pornesc din alte editoare nu se schimbă). Drumurile relative cu un nivel în plus reparate
  (`build.rs` al aplicației, testele care citesc locale-urile și folderele modulelor, lista de
  excepții a testului pentru codul generic).
- **Pasul 5 — fișierele cu prefix devin foldere** în `app/src/workbench/`: `editor/`, `tools/`,
  `project/`, `find/`, `window/`, `text/`, iar `tab_icons`/`tab_tints` și
  `menu_drawer`/`menu_states` copii ai lui `tab.rs` și `menus.rs`; testele mutate în oglindă.
  `tab::icons` s-a numit `tab::icon` (se ciocnea cu crate-ul `icons`). În `ui-components`:
  `tools/{window, panel}.rs`, cu `ui_components::tool_window` / `tool_panel` păstrate ca
  reexportări (modulele nu s-au schimbat); pagina `docs/ui/components/tools.md` trimite la
  cele două.

- **Gruparea pe teme a lui `app/src/workbench/`** (72 → 44 de fișiere direct în folder, sub
  măsura de 50): `code/` (ce știu modulele și serverele de cod în editor: asistențe, ce e ascuns,
  acțiunile la cursor, decorațiile, diagnosticele, framework-urile, indentarea, insight,
  inteligența, nivelurile de limbaj, linkurile, navigarea, refactorizările, serverele, selecția
  inteligentă, sintaxa), `overlays/` (stiva, modalul modulelor, dialogurile, hint-urile,
  notificările), `files/` (discul, drop-ul, formatul, listarea, mutarea, fișierele recente,
  urmărirea intrărilor, blocarea). `saving.rs` a rămas pe loc: `files/` are deja un
  `saving.rs` al lui.
- **Drumurile vechi `ui_components::tool_window` / `tool_panel`** au dispărut: modulele folosesc
  `ui_components::tools::{window, panel}`.

## Lăsat

- **Indexul CodeGraph** se reface când decide utilizatorul.

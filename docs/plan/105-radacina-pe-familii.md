# 105 — Rădăcina pe familii: `kernel/`, `platform/`, `modules/`, `app/`

**Ce cere planul** (hotărât cu utilizatorul la 104, §7d și §7f): codul comun capătă aceeași
formă ca modulele. O capabilitate își are domeniul și infrastructura alăturate, nu împrăștiate
pe straturi (`domain/`, `infra/`, `interface/`, `services/`, `programs/`). Rădăcina are patru
foldere, fiecare cu un singur sens:

```
crates/
  kernel/     fundația: ce folosește toată lumea și nu stă pe nimic în afară de kernel
  platform/   capabilitățile comune, cu anatomia unui modul, dar mereu încărcate
  modules/    funcționalitățile, plug & play (neatinse de planul ăsta)
  app/        programele: editorul (cu ce folosește doar el) și serverul LSP
```

**Făcut** (2026-12-02, aprobat de utilizator; vezi Făcut / Lăsat). Numele pachetelor rămân toate la
fel: se schimbă doar folderele. Deci niciun `use`, nicio dependență și niciun id salvat nu se
schimbă.

## Unde suntem (măsurat 2026-12-02)

`crates/` are **325 de pachete**. 257 sunt în `modules/` și rămân acolo. Celelalte 67 (plus
`xtask`, care rămâne la rădăcină) stau în șase foldere organizate pe strat:

| Folder | Câte |
|---|---|
| `kernel` | 1 |
| `domain/<grup>/` | 29 |
| `infra/<grup>/` | 22 |
| `interface/{platform,render,ui}` | 11 |
| `services` | 2 |
| `programs` | 2 |

Ce încurcă: o capabilitate e ruptă în două sau trei locuri. De exemplu:
- actualizările: `domain/system/app-updates` și `infra/system/self-update`;
- motorul web: `domain/web/web-engine-versions` și cinci crate-uri în `infra/web` și
  `infra/system`;
- indexul: `domain/code/text-search` și `infra/code/{indexer,embed}`.

Ca să vezi tot ce ține de un lucru, cauți în trei arbori.

## Forma țintă

**O capabilitate din `platform/`** are anatomia unei familii de module:
```
platform/<grup>/<capabilitate>/
  domain/      crate-ul pur (sau mai multe: domain/<pachet>)
  infra/       adaptorul (sau mai multe: infra/<pachet>)
```
- Folderul e numele pachetului fără prefixul grupului, ca peste tot.
- Grupurile sunt cele ale modulelor (`code`, `files`, `system`, `web`…), plus:
  - `workbench`: contractele dintre aplicație și module;
  - `ui`: stiva ferestrei. Ea are straturi proprii, nu `domain` și `infra`.

**Ce nu intră într-un modul:** regula din 104 („un crate folosit de un singur modul intră în
acel modul”) nu mută nimic acum. Fiecare dintre cele 67 e folosit fie de aplicație, fie de
cel puțin două familii. Cele mai aproape:
- `embed`, `indexer`: indexul și aplicația, respectiv serverul LSP;
- `lsp-client`: serverele de limbaj și aplicația;
- `logging`: vizualizatorul de log și aplicația.

Aplicația nu poate numi interiorul unui modul. Deci rămân în `platform/`, iar
`module_infra.owned` păstrează cine are voie să le folosească.

## Lista completă (crate de acum → loc nou)

Pe pași, fiecare pas cu un commit. „Folosit de” numără familiile de module și numește
celelalte crate-uri. Coloana „Stare” se schimbă în `done` după gate-ul pasului.

**105a**

| Acum | Pachet | Loc nou | Folosit de | Stare |
|---|---|---|---|---|
| `domain/core/extensions` | `extensions` | `kernel/extensions` | 81 module; `app`, `command-model`, `contracts`, `database` … | done |
| `domain/core/i18n` | `i18n` | `kernel/i18n` | 51 module; `app`, `charts-model`, `code-intelligence`, `editor-services` … | done |
| `kernel` | `kernel` | `kernel/kernel` | 71 module; `agents`, `app`, `charts-model`, `code-intelligence` … | done |
| `domain/core/reactive` | `reactive` | `kernel/reactive` | 26 module | done |

**105b**

| Acum | Pachet | Loc nou | Folosit de | Stare |
|---|---|---|---|---|
| `programs/app` | `app` | `app/app` | — | done |
| `services/editor-services` | `editor-services` | `app/app/editor-services` | `app` | done |
| `services/left-behind` | `left-behind` | `app/app/left-behind` | `app` | done |
| `interface/ui/ui-workbench` | `ui-workbench` | `app/app/ui-workbench` | `app` | done |
| `programs/lsp-server` | `lsp-server` | `app/lsp-server` | — | done |

**105c**

| Acum | Pachet | Loc nou | Folosit de | Stare |
|---|---|---|---|---|
| `interface/ui/ui-components` | `ui-components` | `platform/ui/components/ui-components` | 43 module; `ui-workbench` | done |
| `interface/ui/ui-kit` | `ui-kit` | `platform/ui/components/ui-kit` | 37 module; `app`, `ui-components`, `ui-workbench` | done |
| `interface/render/icons` | `icons` | `platform/ui/render/icons` | 29 module; `app`, `ui-components`, `ui-kit`, `ui-workbench` | done |
| `interface/render/render-api` | `render-api` | `platform/ui/render/render-api` | 38 module; `app`, `icons`, `render-software`, `render-wgpu` … | done |
| `interface/render/render-software` | `render-software` | `platform/ui/render/render-software` | `app` | done |
| `interface/render/render-wgpu` | `render-wgpu` | `platform/ui/render/render-wgpu` | `app` | done |
| `interface/render/text-layout` | `text-layout` | `platform/ui/render/text-layout` | 36 module; `app`, `ui-components`, `ui-kit`, `ui-workbench` | done |
| `interface/render/vector-tiles` | `vector-tiles` | `platform/ui/render/vector-tiles` | 2 module; `ui-components` | done |
| `interface/platform/platform-api` | `platform-api` | `platform/ui/window/platform-api` | `app`, `platform-winit`, `ui-kit` | done |
| `interface/platform/platform-winit` | `platform-winit` | `platform/ui/window/platform-winit` | `app` | done |

**105d**

| Acum | Pachet | Loc nou | Folosit de | Stare |
|---|---|---|---|---|
| `infra/files/pinned-downloads` | `pinned-downloads` | `platform/files/downloads/infra` | 2 module; `lsp-client`, `self-update`, `web-engine`, `xtask` | done |
| `domain/core/workspace` | `workspace` | `platform/files/workspace/domain` | 17 module; `app`, `editor-services`, `fs-local`, `indexer` … | done |
| `infra/files/files` | `files` | `platform/files/workspace/infra/files` | 11 module; `app`, `fs-local`, `indexer`, `process-registry` … | done |
| `infra/files/fs-local` | `fs-local` | `platform/files/workspace/infra/fs-local` | 11 module; `app` | done |
| `infra/files/storage` | `storage` | `platform/files/workspace/infra/storage` | 7 module; `app`, `left-behind`, `lsp-server` | done |
| `domain/core/command-model` | `command-model` | `platform/workbench/commands/domain` | 41 module; `app`, `contracts`, `ui-components`, `ui-workbench` … | done |
| `domain/core/contracts` | `contracts` | `platform/workbench/contracts/domain` | 10 module; `app`, `ui-components`, `workbench-model` | done |
| `domain/core/workbench-model` | `workbench-model` | `platform/workbench/model/domain` | 49 module; `app`, `editor-services`, `left-behind`, `lsp-client` … | done |
| `domain/core/settings-model` | `settings-model` | `platform/workbench/settings/domain` | 23 module; `app`, `contracts`, `editor-services`, `fs-local` … | done |

**105e**

| Acum | Pachet | Loc nou | Folosit de | Stare |
|---|---|---|---|---|
| `domain/code/diff` | `diff` | `platform/code/diff/domain` | 5 module; `app`, `contracts`, `ui-components`, `ui-workbench` … | done |
| `domain/code/document` | `document` | `platform/code/document/domain` | 12 module; `app`, `editor-services`, `fs-local`, `lsp-client` … | done |
| `domain/code/text-search` | `text-search` | `platform/code/indexing/domain` | 1 module; `app`, `editor-services`, `embed`, `indexer` … | done |
| `infra/code/embed` | `embed` | `platform/code/indexing/infra/embed` | 1 module; `app` | done |
| `infra/code/indexer` | `indexer` | `platform/code/indexing/infra/indexer` | 1 module; `lsp-server` | done |
| `domain/code/intelligence` | `code-intelligence` | `platform/code/intelligence/domain` | 36 module; `app`, `editor-services`, `indexer`, `lsp-client` … | done |
| `infra/code/syntax-ts` | `syntax-ts` | `platform/code/intelligence/infra` | 22 module; `app`, `lsp-server` | done |
| `domain/code/languages` | `languages` | `platform/code/languages/domain` | 40 module; `app`, `lsp-server`, `syntax-ts`, `ui-workbench` | done |
| `infra/code/lsp-client` | `lsp-client` | `platform/code/lsp/infra/lsp-client` | 1 module; `app` | done |
| `infra/code/lsp-protocol` | `lsp-protocol` | `platform/code/lsp/infra/lsp-protocol` | `lsp-client`, `lsp-server` | done |
| `domain/code/markup` | `markup` | `platform/code/markup/domain` | 6 module; `lsp-client` | done |
| `domain/code/quality` | `code-quality` | `platform/code/quality/domain` | 7 module; `app`, `workbench-model` | done |
| `domain/code/refactor` | `refactor` | `platform/code/refactor/domain` | 6 module; `app`, `editor-services`, `fs-local`, `lsp-server` … | done |

**105f**

| Acum | Pachet | Loc nou | Folosit de | Stare |
|---|---|---|---|---|
| `domain/ai/agents` | `agents` | `platform/ai/agents/domain` | 5 module; `app`, `contracts` | done |
| `domain/ai/mcp` | `mcp` | `platform/ai/mcp/domain` | 2 module; `app` | done |
| `domain/appearance/theming` | `theming` | `platform/appearance/theming/domain` | 5 module; `app`, `ui-components`, `ui-kit`, `ui-workbench` … | done |
| `domain/database/database` | `database` | `platform/database/sources/domain/database` | 9 module; `app`, `storage` | done |
| `domain/database/extractors` | `extractors` | `platform/database/sources/domain/extractors` | 3 module; `app`, `database`, `ui-components` | done |
| `domain/http/http-requests` | `http-requests` | `platform/http/environments/domain` | 2 module; `http-environments` | done |
| `infra/http/http-environments` | `http-environments` | `platform/http/environments/infra` | 2 module | done |
| `infra/media/image-decode` | `image-decode` | `platform/media/image/infra` | 3 module; `app` | done |
| `domain/project/remote` | `remote` | `platform/project/remote/domain` | 1 module; `app`, `fs-local` | done |
| `infra/system/logging` | `logging` | `platform/system/logging/infra` | 1 module; `app` | done |
| `infra/system/process` | `process` | `platform/system/process/infra/process` | 8 module; `app`, `left-behind`, `lsp-client`, `process-registry` | done |
| `infra/system/process-registry` | `process-registry` | `platform/system/process/infra/process-registry` | `app`, `left-behind` | done |
| `infra/system/process-stats` | `process-stats` | `platform/system/process/infra/process-stats` | 3 module; `app` | done |
| `infra/system/secrets` | `secrets` | `platform/system/secrets/infra` | 5 module; `app` | done |
| `domain/core/sleep` | `sleep` | `platform/system/sleep/domain` | 1 module; `contracts`, `ui-components` | done |
| `domain/system/app-updates` | `app-updates` | `platform/system/updates/domain` | 1 module; `self-update` | done |
| `infra/system/self-update` | `self-update` | `platform/system/updates/infra` | 1 module; `app` | done |
| `domain/terminal/session` | `terminal-session` | `platform/terminal/session/domain` | 1 module; `app` | done |
| `domain/vcs/version-control` | `version-control` | `platform/vcs/version-control/domain` | 2 module; `app`, `workbench-model` | done |
| `domain/viewers/charts-model` | `charts-model` | `platform/viewers/charts/domain` | 7 module; `database`, `ui-components` | done |
| `domain/web/web-engine-versions` | `web-engine-versions` | `platform/web/engine/domain` | `web-engine`, `xtask` | done |
| `infra/system/mach-ports` | `mach-ports` | `platform/web/engine/infra/mach-ports` | `web-engine` | done |
| `infra/web/web-engine` | `web-engine` | `platform/web/engine/infra/web-engine` | 1 module; `app` | done |
| `infra/web/web-engine-protocol` | `web-engine-protocol` | `platform/web/engine/infra/web-engine-protocol` | `web-engine`, `web-host-core`, `xtask` | done |
| `infra/web/web-host-core` | `web-host-core` | `platform/web/engine/infra/web-host-core` | `web-engine` | done |
| `infra/web/web-pages` | `web-pages` | `platform/web/engine/infra/web-pages` | `platform-winit` | done |

**Nu se mută:**
- `modules/` (are deja forma);
- `xtask/` și `web-host/` (în afara `crates/`; `web-host` e un proiect Cargo separat, doar
  drumurile lui către `platform/web/engine/infra/*` se schimbă).

## Ce se schimbă pe lângă mutări

Fiecare pas schimbă, în același commit, doar drumurile. Nicio altă modificare:

- **`Cargo.toml` (rădăcina):**
  - `members`;
  - `[workspace.dependencies]`: cele 322 de rânduri `path = "crates/…"`, dintre care se
    schimbă cele ale crate-urilor mutate;
  - crate-urile folosesc `workspace = true`, deci manifestele lor nu se ating.
- **`architecture.toml`:** straturile pe drumurile noi:
  - `kernel` = `crates/kernel/*`;
  - `domain` = `crates/platform/*/*/domain` și `…/domain/*`;
  - `infra` = `crates/platform/*/*/infra` și `…/infra/*`;
  - `infra-shared` rămâne o listă numită, cu drumurile noi;
  - straturile ferestrei (`render-api`, `text`, `render-driver`, `platform-api`,
    `platform-impl`, `ui`) pe `crates/platform/ui/…`;
  - `services` dispare: cele două crate-uri ale lui sunt ale aplicației;
  - `app` = `crates/app/app` și `crates/app/app/*`; `server` = `crates/app/lsp-server`.

  `host_zone`, `module_infra` și `app_screens` merg după numele pachetelor, deci nu se
  schimbă.
- **Regulile clippy pe folder:**
  - Regulile domeniului pur (`crates/domain/clippy.toml`) devin sursa `clippy-domain.toml` de
    la rădăcină. `cargo xtask modules` scrie deja copiile din domeniile modulelor; o va face
    și pentru `platform/*/*/domain` și pentru crate-urile pure din `kernel/` (`reactive`,
    `i18n`, `extensions`).
  - Crate-ul `kernel` păstrează regulile rădăcinii: el face pool-urile, deci are voie la fire.
  - `crates/infra/clippy.toml` devine `crates/platform/clippy.toml`.
  - Stiva ferestrei (`platform/ui/`) păstrează regulile de acum ale lui `interface/`, adică
    pe cele ale rădăcinii; acolo nu e niciun `clippy.toml`. Trebuie verificat că nicio
    copie nu ajunge mai aproape de ea.
- **`xtask`:**
  - constantele cu drumuri: `locales::CORE`, `modules_list::{DOMAIN_CLIPPY, MANIFEST,
    REGISTRATION}`, `ui_conventions` (`ui-components`, `ui-workbench`), `main.rs`
    (`#[path]` către `lsp-client` și `pinned-downloads`, sursa aplicației);
  - două teste din `xtask/tests/unit`.
- **Testele cu drumuri relative** (`include_str!` / `CARGO_MANIFEST_DIR` cu `../`):
  - `theming` (temele);
  - `lsp-client` (datele limbajelor, `target/lsp`);
  - `theme-studio`;
  - `app` (`tests/unit/modules.rs`: locale-urile și folderul modulelor).

  Se numără din nou la fiecare pas, cu `git grep`.
- **Text:**
  - `CLAUDE.md`, `.claude/rules/{code,modules}.md`: drumurile locale-urilor, ale setărilor
    aplicației și ale straturilor;
  - `docs/ui/` unde numește drumuri;
  - comentariile din `brand.toml`, `modules.toml`, `platform-winit`;
  - testul din `workspace` cu drumuri de exemplu, care sunt doar text și pot rămâne.

  Planurile vechi din `docs/plan/` rămân cum au fost scrise: sunt istoria.

## Pașii

Fiecare pas e un commit. Mutările se fac cu `git mv` (git vede redenumirile, istoricul
fiecărui fișier rămâne urmăribil), plus rândurile de drum de mai sus și nimic altceva.
Fiecare pas trece `./scripts/check.sh` înainte de commit, ca toți pașii lui 104.

1. **105a — `kernel/`.** `crates/kernel` intră în `crates/kernel/kernel`. Nu se poate muta
   direct un folder în propriul subfolder, așa că trece printr-un nume temporar, în același
   commit. Apoi `reactive`, `i18n`, `extensions`. Locale-urile aplicației ajung în
   `crates/kernel/i18n/locales`.
2. **105b — `app/`.** `programs/app` → `app/app`, `programs/lsp-server` → `app/lsp-server`.
   Cele trei crate-uri doar ale aplicației (`ui-workbench`, `editor-services`, `left-behind`)
   intră lângă ea, ca familia unui modul. Stratul `services` dispare.
3. **105c — `platform/ui/`:** randarea, fereastra, componentele.
4. **105d — `platform/workbench/` și `platform/files/`:** contractele și discul.
5. **105e — `platform/code/`:** documentul, limbajele, inteligența, calitatea, refactorizarea,
   diff-ul, indexul, LSP.
6. **105f — restul de `platform/`:** `vcs`, `project`, `http`, `database`, `viewers`,
   `terminal`, `appearance`, `ai`, `media`, `system`, `web`. Plus `web-host/Cargo.toml`.
8. **105h — datele modulelor doar prin contribuții:** vezi secțiunea de mai jos (făcut înaintea lui 105f, la cererea utilizatorului).
7. **105g — curățenia:**
   - folderele vechi rămase goale și `clippy.toml`-urile lor;
   - `check-deps` refuză un crate nou pus în afara celor patru foldere;
   - regulile scrise (`CLAUDE.md`, `.claude/rules/`), `docs/ui/`;
   - **Făcut** / **Lăsat** aici.

## 105h — Datele unui modul ajung la ceilalți doar prin contribuții (cerut 2026-12-02)

**Ce s-a găsit la 105e:** testele lui `lsp-client` (platformă) citeau fișierele a 13 module
(descrierile serverelor, lista de descărcări). Două teste ale aplicației umblau prin folderul
`crates/modules`. Testele modulului Dockerfile citeau interogarea modulului Bash. Regula
de până acum (`module_coupling`) vedea doar `include_str!` din sursele modulelor.

**Standardul, cerut de utilizator („un layer standardizat”):**
1. **Regula, în `check-deps`** (`xtask/src/module_files.rs`): niciun fișier din afara familiei
   unui modul (platformă, kernel, aplicație, alt modul; surse sau teste) nu numește un drum în
   folderul lui și nu umblă prin folderul modulelor. Un drum relativ se rezolvă acolo unde
   există pe disc. `<grup>/shared` e al modulelor grupului. Doar `xtask` citește arborele.
2. **Contractul își aduce parserul și verificarea:** descrierea unui server (`ServerSpec`,
   `parse`, felurile de sugestii) trece din `lsp-client` (infra) în
   `code_intelligence::servers::{described, kinds}`, lângă `ServerData`. Pornirea rămâne a
   clientului (trăsătura `spec::Launching`). Un fel de contribuție cu date are
   `extensions::Checked` și se declară cu `extensions::checked!`. Testul aplicației
   `every_checked_contribution_passes_its_rules` le verifică pe toate, fără să numească vreunul.
3. **Un modul își testează datele:** fiecare modul de limbaj își contribuie descrierea dintr-o
   constantă (`SERVERS`) și o verifică în testele lui, cu parserul contractului (9 module).
   Lista de descărcări e a modulului `language-servers`: testele ei sunt acolo.
4. **Unde se întâlnesc modulele:** testele aplicației. Serverele reale
   (`tests/unit/modules/real_servers.rs`) iau descrierile din încărcare (`described`). Bash
   injectat în Dockerfile se verifică pe o mostră scrisă în test, cu toate modulele încărcate.
5. **Platforma își testează codul cu date scrise pentru test** (serverul instalat: o descriere
   în test).

Aplicația nu mai umblă prin folderul modulelor: grupurile vin din rapoartele încărcării, iar
textele, din înregistrare și din catalogurile legate.

## Făcut (2026-12-02)

Câte un commit pe pas (`git log --grep '^105'`), fiecare trecut prin `./scripts/check.sh`.
- **105a:** `kernel/` (`kernel`, `reactive`, `i18n`, `extensions`). `kernel` a trecut printr-un
  nume temporar, ca să intre în propriul subfolder.
- **105b:** `app/` (`app`, `lsp-server`). `ui-workbench`, `editor-services` și `left-behind`
  stau lângă editor, ca familia unui modul.
- **105c:** `platform/ui/` (randarea, fereastra, componentele).
- **105d:** `platform/workbench/` (contractele) și `platform/files/`.
- **105e:** `platform/code/`.
- **105h** (înaintea lui 105f, cerut de utilizator): datele unui modul ajung la ceilalți doar
  prin contribuții (secțiunea de mai sus).
- **105f:** restul capabilităților, plus manifestul lui `web-host`. Verificarea „nucleul nu
  numește un limbaj al unui modul” citea doar `domain/core`, deci după mutări nu mai verifica
  nimic. Acum are lista ei (`conventions::CORE`).
- **105g:**
  - sursele regulilor clippy sunt la rădăcină (`clippy-domain.toml`, `clippy-infra.toml`);
    `cargo xtask modules` scrie copiile în fiecare `domain/` și `infra/` al platformei și în
    crate-urile pure din `kernel/`, iar `check-deps` refuză o copie care nu e la zi;
  - `crates/` are doar cele patru foldere (`crate_folders::TOP`), iar straturile nu mai
    numesc drumuri vechi;
  - regulile scrise sunt la zi (`CLAUDE.md`, `.claude/rules/{code,modules}.md`).

**Măsurat:** 325 de pachete înainte și după. Niciun nume de pachet schimbat, niciun `use`
atins de mutări.

**Găsit pe drum, reparat:** trei teste sensibile la timp (bara de derulare a sugestiilor, a
doua trecere a indexului, copiii unui shell), plus verificarea nucleului de mai sus.

## Lăsat

- ~~**Numele stratului `services`**~~ *Rezolvat:* stratul se numește `editor-work` (munca
  editorului de sub fereastră: `editor-services`, `left-behind`, din `app/app/`), cu aceleași
  reguli.
- ~~**Câteva descrieri de servere scrise pentru teste**~~ *Rezolvat:* sunt într-un singur loc,
  `code_intelligence::servers::samples` (testele crate-ului, și ale clientului prin
  funcționalitatea `samples`).
- **Planurile vechi** (`docs/plan/` până la 104) numesc drumurile de atunci: sunt istoria.

## Cost și măsurători

- **La rulare: nimic.** Aceleași pachete, același cod, același binar.
- **La compilare:** Cargo ține amprenta după drum, deci fiecare crate mutat se compilează o
  dată din nou (o compilare întreagă după 105a, care mută `kernel`, de care depinde tot).
  Artefactele vechi din `target/` rămân și ocupă loc. După 105g se poate șterge `target/`,
  dacă vrei, ca să nu-l dublăm.
- **Riscul:** un drum uitat face gate-ul să pice: un `include_str!`, un `#[path]` sau un
  glob din `architecture.toml`. Nimic nu trece de gate stricat.

## De hotărât înainte de primul pas

1. **Contractele în `kernel/` sau în `platform/workbench/`?** Schița din 104 punea
   „contractele” în `kernel/`. Dar `contracts` și `workbench-model` stau pe domenii de
   capabilități (`agents`, `diff`, `document`, `theming`, `version-control`, `workspace`…).
   În `kernel/` ar trage capabilitățile după ele. Propun `kernel/` doar cu ce stă numai pe
   kernel (`kernel`, `reactive`, `i18n`, `extensions`), iar contractele în
   `platform/workbench/`.
2. **Folderul editorului: `app/app`?** Pachetul se numește `app`, iar regula „folderul e
   numele pachetului” dă `crates/app/app`. Ar merge și `crates/app/editor`, dar atunci
   folderul nu mai spune numele pachetului.
3. **Crate-urile cu un singur crate în capabilitate:** propun ca `domain/` să fie chiar
   crate-ul (`platform/vcs/version-control/domain`), ca la module. Altfel ar fi
   `domain/version-control`, cu numele repetat.

# 109. Aplicația nu numește niciun modul

Cerut 2026-12-03 („trebuie să fim agnostici și să respectăm ideea de module”, „mă refer la
tot”). Aplicația (codul și testele ei) încă numea direct crate-urile modulelor în **217 linii
din 30 de fișiere**: pașii de snapshot și testele aplicației.

## Hotărât

- **Ce se poate, agnostic:** un test al aplicației ia lucrurile după ce declară (comenzi după
  `Requires` / `When`, ferestre după `ToolContent`, teme după ce a încărcat aplicația), ca în
  108.
- **Testele de integrare** (un modul anume verificat prin aplicație: serverele de limbaj,
  consola bazei de date, Task Manager, terminalul…) se strâng în `tests/integration/`, în
  aceeași structură ca `tests/unit/`: un fișier numai de integrare se mută întreg (sursa îl
  include de acolo), iar unul mixt își ține testele agnostice și primește un
  `mod integration` alături, cu ajutoarele părintelui la îndemână. Nu se pierde nicio
  verificare.
- **Pașii de snapshot** rămân în `src/snapshot/` (doar în build-ul `--snapshot`).
- **Regula** (`check-deps`): în `crates/app/app`, numele unui crate de modul apare doar în
  `src/builtin_modules.rs` (generat), `src/snapshot/**` și `tests/integration/**`.
  Varianta cu un crate separat a fost cântărită: aplicația e doar un program, iar testele
  folosesc părți private ale `Workbench`; ar fi cerut ca aplicația să devină bibliotecă, cu
  interioarele deschise.

## Fișierele

| Fișier | Ce numește | Cum | Stare |
|---|---|---|---|
| `tests/unit/themes.rs`, `theme_options.rs`, `workbench/{emphasis,theme_decorations}.rs` | temele încorporate | temele încărcate de aplicație | făcut, necomis |
| `tests/unit/modules.rs` | comanda unui modul (terminalul) | integrare (testul unui modul ascuns care tot răspunde) | făcut, necomis |
| `tests/unit/keymaps.rs` | consola (un modul oprit) | integrare (locurile păstrate la o încărcare fără consolă) | făcut, necomis |
| `tests/unit/workbench/code/context_actions.rs` | Task Manager | integrare | făcut, necomis |
| `tests/unit/workbench/{everywhere,idle}.rs`, `theme_decorations.rs` (relax) | relax | integrare | făcut, necomis |
| `tests/unit/workbench/code/{servers,intelligence,insight}.rs`, `workbench/files.rs` | serverele de limbaj | integrare | făcut, necomis |
| `tests/unit/workbench/code/frameworks.rs`, `overlays/hints.rs` | terminalul | integrare | făcut, necomis |
| `tests/unit/workbench/editor/toolbars.rs`, `menus.rs`, `workbench.rs` (console) | consola, exploratorul | integrare | făcut, necomis |
| `tests/unit/workbench/viewers.rs` | Task Manager, istoricul local, terminalul, sleep-timer, MCP | integrare | făcut, necomis |
| `tests/unit/workbench.rs` (diagrame, servicii, teme) | diagrame, servicii | agnostic / integrare | făcut, necomis |
| `tests/unit/app/web_engine/mod.rs` | diagram-web | integrare | făcut, necomis |
| `src/snapshot/**` | multe | rămân (build-ul de snapshot) | — |
| `check-deps` | regula | `xtask` | făcut, necomis |

## Făcut (necomis)

- temele: testele iau temele încărcate de la module (`themes::loaded_providers`,
  `loaded_themes`, doar în teste);
- 5 fișiere mutate întregi în `tests/integration/` (serverele de limbaj, `insight`, bara
  consolei, vederile peste toate ferestrele, indiciile), `menus.rs` întreg; 13 fișiere
  împărțite (testele lor de integrare alături, în `mod integration`);
- **testele aplicației rămân 613, toate trec**: niciunul pierdut;
- `check-deps` (`app_sources::test_violations`): un test al aplicației care numește un modul
  în afara `tests/integration/` e refuzat (textele dintre ghilimele nu contează); a prins două
  locuri pe care căutarea de mână le ratase (`refactoring`, un text `profiling::`);
- testul tastelor vederilor verifică doar tastele de caractere ale vederilor (cum era
  intenția): o tastă cu nume (F6) e împărțită cu comenzile aplicației, iar care câștigă
  depinde de ordinea încărcării, pe care alte teste o schimbă în paralel;
- regula e scrisă în `.claude/rules/code.md`.

**Lăsat:** pașii de snapshot rămân în `src/snapshot/` (doar build-ul `--snapshot`, exceptat
și înainte).

**Code review (2026-12-03), verificat și reparat:**
- regula din `check-deps` citește acum tot fișierul ca să lase deoparte ce nu e cod: textele
  (și cele pe mai multe rânduri sau brute), caracterele (`'"'`), comentariile; `code_of` nu
  mai taie rândul la un `//` dintr-un text (`"http://…"`), și pentru sursele aplicației;
- testul tastelor vederilor verifică din nou și tastele cu nume (F6, Backspace), pe un keymap
  al încărcării lui (`keymaps::keymap_of`: schema implicită, fără tastele utilizatorului).
  Cauza eșecurilor rare era schema de taste activă, schimbată de alt test în paralel;
  8 rulări complete la rând, fără eșec;
- temele din teste se încarcă o dată pe proces (`OnceLock`), nu cu o încărcare a tuturor
  modulelor la fiecare temă;
- testele care cer datele unui modul printr-un text (`"lang.php"`, `"lang.zig"`, tema
  `"matrix"`) au trecut în integrare; regula scrisă spune ce nu prinde verificarea (textele);
- tabelul: `modules.rs` și `keymaps.rs` sunt de integrare (mutate), nu agnostice.

# 108 — Meniurile de context după ce s-a ales

**Ce cere planul** (cerut 2026-12-03): la click dreapta, meniul trebuie să țină cont de ce s-a
ales. Exemplul utilizatorului: pe tab-ul unei vederi (`dist · Sizes`), submeniul Git oferă
Commit, Pull, Push, Fetch și Show Git Log, adică acțiuni ale depozitului, nu ale lucrului
ales. Utilizatorul vrea ceva „super smart și flexibil” și crede că mai sunt zone de felul
acesta pe care încă nu le știm.

**Doar plan.** Se arată utilizatorului înainte de primul pas. Nu se scoate nicio funcție: ce
dispare dintr-un meniu de context rămâne în locul lui firesc (meniul principal, fereastra
modulului, butonul ei).

## 1. Cum funcționează azi

- **Rândurile modulelor** sunt `ContextMenuItem`, fiecare cu:
  - locurile unde apare (`MenuPlace`: editorul, un fișier sau un folder din arbore, butonul din
    bara de unelte, tab-ul);
  - o secțiune (`MenuSection`);
  - o condiție opțională (`MenuWhen`: un limbaj sau o capacitate a limbajului).

  Pe lângă acestea, un rând apare doar dacă comanda lui e `enabled`.
- **Submeniurile modulelor** (`MenuContribution`: `Git ›`, `Local History ›`) au rânduri
  `MenuRow::Command(id, locuri)`. Git își declară comenzile globale cu `EVERYWHERE` (editorul,
  fișierul, folderul și bara de unelte).
- **Meniul unui tab** (`app/menus.rs`) îi spune host-ului ținta (`set_menu_target`) și adaugă
  submeniurile modulelor ca pentru un fișier din arbore (`MenuPlace::TreeFile`) **dacă tab-ul
  are o cale în proiect**. Tab-ul unei vederi are și el o cale (virtuală), deci primește
  submeniurile unui fișier.
- **Contextul unei acțiuni** (`ActionContext`) are locul, țintele (cale și dacă e folder) și
  câteva fapte (`context::facts`, de pildă `ABSENT`).
- **Verificarea:** `context_menus.golden` ține meniurile pentru câteva locuri, fiecare cu o
  singură țintă tipică (un fișier). Nu acoperă tab-urile de vederi, rădăcina proiectului, un
  fișier în afara depozitului sau un editor fără selecție.

## 2. Ce propune

### 108a — Ce s-a ales, descris o dată

`ActionContext` primește **felul țintei** și **faptele ei**, calculate o dată, din memorie,
când se deschide meniul:
- felul: un fișier, un folder, rădăcina proiectului, **vederea unui modul** (un tab fără
  fișier: Sizes, Git log, o consolă), textul din editor (cu sau fără selecție);
- faptele: în proiect, în depozitul git, deschis într-un tab, limbajul, ignorat de git,
  modificat, are istoric local.

Tab-ul unei vederi nu mai e luat drept fișier: vederea își dă ea ținta (`Viewer::menu_target`,
implicit niciuna), iar host-ul nu mai ghicește din cale.

### 108b — Fiecare rând spune de ce are nevoie

În locul listelor de locuri, un rând declară **ce cere** (`Needs`), compus din puțini termeni:
- `Needs::File` / `Folder` / `Root` / `Text` / `Selection` / `View(id)`;
- `Needs::Fact(...)`: în depozit, are istoric etc.;
- `Needs::Global(domeniu)`: o acțiune a întregului depozit sau proiect (Pull, Push, Commit,
  Fetch, Show Git Log). Apare **doar** într-un loc care e chiar al acelui domeniu: fereastra
  Git, butonul ei, rădăcina proiectului; niciodată pe un fișier, un folder oarecare sau tab-ul
  altei vederi.

Meniul arată un rând doar dacă ținta îi îndeplinește cerința și comanda e `enabled`. Locurile
(`MenuPlace`) rămân doar ca „unde s-a dat click”, nu ca filtru scris de mână în fiecare modul.
Un submeniu fără niciun rând potrivit nu apare deloc.

### 108c — Matricea tuturor meniurilor, verificată

Un test generează **toate** meniurile de context pentru **toate** locurile și pentru un set de
ținte reprezentative:
- fișier în depozit, fișier în afara lui, fișier ignorat;
- folder, rădăcina proiectului;
- tab de fișier, tab de vedere (Sizes, Git log, consolă);
- editor cu selecție și fără.

Rezultatul merge într-un fișier golden (`context_menus.golden`, extins), pe care utilizatorul îl
citește o dată. Orice rând în plus sau lipsă face testul să pice, iar diff-ul spune unde. Asta
găsește și zonele „aiurea” pe care nu le știm încă: lista lor iese din matrice, nu din
întâmplare.

### 108d — Curățenia, pe baza matricei

- Git: comenzile globale trec pe `Needs::Global(Git)`; cele de fișier cer un fișier în
  depozit.
- Fiecare modul cu rânduri sau submeniuri de context e trecut prin noua cerință, într-un tabel
  cu starea fiecăruia (regula planurilor cu multe părți).
- Ce se scoate dintr-un meniu de context rămâne accesibil în meniul principal, în paleta de
  comenzi și în fereastra modulului.

### Ca să fie scalabil pentru orice (întrebat 2026-12-03)

- **Felurile de ținte și faptele sunt deschise, nu o listă fixă a aplicației.** Felurile de
  bază sunt ale aplicației (fișier, folder, rădăcină, text). Modulele își declară propriile
  feluri și fapte prin nume, în contractele lor: `db.table`, `db.row`, `git.commit`,
  `diagram.node`, `http.request`. Un rând cere un fel sau un fapt după nume; aplicația doar le
  potrivește, fără să știe ce înseamnă. Un lucru nou nu atinge aplicația, iar modulele nu se
  cunosc între ele.
- **Meniurile din interiorul vederilor intră în același mecanism.** O vedere (grila de date,
  log-ul Git, diagrama, arborele) își descrie ținta prin același context. Meniul ei e compus
  din rândurile ei plus ce contribuie alte module pentru acel fel de țintă: un modul poate
  adăuga „Export as…” la orice tabel fără ca grila să-l știe.
- **Matricea se construiește singură.** Cine declară un fel de țintă dă și un exemplu de țintă,
  pentru teste. Testul trece prin toate locurile × toate exemplele, fără o listă scrisă de mână,
  deci un modul nou intră automat în verificare.
- **Costul:** contextul se face o dată, la deschiderea meniului, din memorie; potrivirea înseamnă
  câteva comparații de nume, fără disk și fără git pe firul interfeței (faptele care cer git sunt
  cele deja ținute de modul, de pildă starea fișierelor).

## 3. Ghid pentru cine implementează

Citește întâi regulile: `CLAUDE.md`, `.claude/rules/modules.md` (cele patru căi prin care
vorbesc modulele, „modulele nu se cunosc”), `ui-components.md` (meniurile sunt ale aplicației:
`ViewMenuEntry`, `RowLook`), `performance.md` (nimic de pe disk pe firul interfeței), `code.md`
(DTO-uri, teste în `tests/unit/`), `workflow.md` (gate, commit-uri `108x: …`).

### Ce există deja și se refolosește (nu se dublează)

| Piesă | Unde | Ce face azi |
|---|---|---|
| `ActionContext { place, targets }` | `workbench-model/src/context.rs` | ce s-a ales: locul și țintele |
| `Target { path, is_dir, facts }` | același fișier | o țintă, cu fapte ca nume (`&'static str`) |
| `context::facts::*` | același fișier | faptele de transfer (`entry.absent`, `entry.changed`…) |
| `context_providers` → `add_facts` | `app/src/workbench/menus.rs` (`with_facts`) | modulele adaugă fapte țintelor: **mecanismul deschis există deja** |
| `ContextMenuItem { places, section, order, when, … }` | `workbench-model/src/menus.rs` | un rând contribuit; `MenuWhen` = limbaj sau capacitate |
| `MenuContribution { places, rows: Vec<MenuRow> }`, `MenuRow::Command(id, places)` | același fișier | submeniurile modulelor (`Git ›`) |
| `arrange(items, place, enabled)` | același fișier | rândurile pe secțiuni, separatoare între ele |
| `Workbench::context_menu(place)` | `app/src/workbench/menus.rs` | meniul: secțiunile, submeniurile, apoi `MenuSection::Disk` |
| meniul unui tab | `app/src/app/menus.rs` (`set_menu_target`, `contributed_menus(TreeFile)` dacă tab-ul e „în proiect”) | aici apare Git pe tab-ul unei vederi |
| `entry_context(path)` | `app/src/workbench/menus.rs` | ținta unei căi; **atenție: întreabă disk-ul** (`exists`, `is_dir`) pe firul interfeței când calea nu e în arbore: de scos în 108a |
| meniurile vederilor | `Viewer::context_menu`, `Viewer::take_menu`, `Viewer::tab_menu` → `ViewMenuEntry` | fiecare vedere își face meniul de mână |
| matricea de azi | `app/tests/unit/context_menus.golden`, testul din `tests/unit/keymaps.rs` (~r. 183–215) | câteva locuri, câte o țintă fiecare |

### Contractele noi (în `workbench-model`, lângă cele de mai sus)

- **Felul țintei, deschis, după nume:** `pub struct TargetKind(pub &'static str)`, cu felurile de
  bază ale aplicației într-un modul `kinds`: `FILE` (`"file"`), `FOLDER`, `ROOT`, `TEXT` (textul
  din editor), `VIEW` (un tab fără fișier). `Target` primește `kind: TargetKind`, iar
  `Target::new(path, is_dir)` îl deduce (FILE / FOLDER); `is_dir` rămâne pentru cine îl citește
  azi.
- **Felurile modulelor:** un modul își declară felurile cu o contribuție
  `TargetKindSpec { kind, label_key, sample }`. `sample` dă o țintă de probă, pentru matrice. Un
  fel folosit și de alte module (de pildă `git.commit`, pe care un alt modul vrea să-l
  extindă) își are constanta în `contracts` sau `workbench-model`, niciodată în crate-ul
  modulului.
- **Faptele:** rămân nume (`&'static str`). Cele ale aplicației se adaugă în `facts`:
  `IN_PROJECT`, `OPEN` (deschis într-un tab), `SELECTION` (text selectat). Cele ale unui modul
  sunt ale lui și se adaugă prin `context_providers`, deja existent: Git dă `git.tracked`,
  `git.modified`, `git.ignored`, din starea pe care o ține deja în memorie. Niciun fapt nu se
  află citind disk-ul sau rulând git când se deschide meniul.
- **Ce cere un rând:** `pub struct Needs` constructibil în `const`, fiecare câmp opțional:
  - `kinds: &'static [TargetKind]`: unul dintre ele (gol: oricare);
  - `facts: &'static [&'static str]`: toate;
  - `not: &'static [&'static str]`: niciunul;
  - `global: Option<&'static str>`: o acțiune a întregului domeniu (`"git"`).

  Are `Needs::ANY` și un builder `const` (`Needs::kind(FILE).fact("git.tracked")`).
  `ContextMenuItem` primește `.needs(…)`, iar `MenuRow` o variantă cu `Needs`. Implicit e
  `Needs::ANY`, deci tot ce merge azi merge la fel până e trecut.
- **Unde apar acțiunile globale:** un rând cu `global: Some(d)` apare doar dacă locul e al
  domeniului `d`:
  - butonul domeniului din bara de unelte (`ToolStrip`, contribuția cu id-ul `d`);
  - o vedere a domeniului (vederea își spune domeniul, vezi mai jos);
  - rădăcina proiectului (felul `ROOT`).

  Niciodată pe un fișier, un folder oarecare, textul din editor sau tab-ul altei vederi.
- **Ținta unui tab:** `Viewer::menu_target(&self) -> Option<Target>`, cu implementare
  implicită: o vedere `FileView` dă fișierul ei, alta dă un `Target` de fel `VIEW` (cu id-ul
  vederii și domeniul ei), fără cale. Meniul tab-ului folosește ținta asta în loc să ghicească
  din cale (`app/src/app/menus.rs`).

### Potrivirea (în aplicație, `menus.rs`)

Pentru fiecare rând: comanda e `enabled`, `when` se potrivește, iar ținta îndeplinește `needs`
(fel, fapte, ce nu trebuie, domeniu). Un submeniu fără niciun rând potrivit nu apare.
Potrivirea e o funcție pură în `workbench-model` (`Needs::met_by(&ActionContext)`), testată
acolo, separat de aplicație.

### Matricea (108c)

- Testul trece prin toate locurile × toate exemplele de ținte: cele ale aplicației plus
  `TargetKindSpec::sample` de la module. Nicio listă de module scrisă în test; un modul nou
  intră singur.
- Fiecare exemplu își aduce starea: un proiect de probă, un depozit fals (`version_control`
  are deja un dublu de test, `FakeRepository`), un editor cu sau fără selecție.
- Formatul golden-ului: `# <loc> · <fel> [fapte]`, apoi rândurile ca azi
  (`id | etichetă | tastă | iconiță`, `›` pentru submeniuri). Diff-ul la o schimbare arată exact
  meniul afectat.
- Utilizatorul citește golden-ul **înainte** de 108d: ce rânduri nu au sens unde apar e lista
  de lucru pentru 108d.

### Meniurile vederilor (108e)

O vedere care are meniu propriu își descrie și ținta de sub mouse
(`Viewer::menu_target_at(p)`): un rând de grilă, un commit din log, un nod. Aplicația compune
meniul din rândurile vederii plus rândurile contribuite pentru acel fel (un nou loc,
`MenuPlace::View`, filtrat de `needs`). Vederea nu știe cine contribuie; cine contribuie nu știe
vederea.

### Ce se trece, modul cu modul (108d / 108e)

| Modul | Ce contribuie azi | Ce cere | Stare |
|---|---|---|---|
| app (editor, clipboard, navigare) | `ContextMenuItem` | `TEXT`, navigarea cu capacitatea limbajului | făcut: locul și limbajul (`MenuWhen`) ajung; Copy Path / Reference… cere un singur lucru; meniul tab-ului compus în `Workbench` (`tab_menu.rs`), în matrice |
| vcs/git | `MenuContribution` (`Git ›`), meniuri în vederi | globalele `global("git")`; cele de fișier `FILE` + fapte | făcut: globale pe rădăcină și pe buton; fișierul cu istoric (`not(untracked)`, `one`); faptele prin provider; vederile (schimbări, conflicte, commit, log) își dau țintele și domeniul; commit-ul e felul `git.commit`, declarat cu exemplu |
| project/tree | rânduri pe fișier / folder | `FILE` / `FOLDER` / `ROOT` | făcut: rădăcina marcată; Cut / Delete / Move niciodată pe ea, nici printre altele; Reveal pe una; Reload pe toate |
| project/local-history | `Local History ›` | `FILE` + `IN_PROJECT` | făcut: `FILE`, `one` (în proiect: `enabled`-ul lui, deja) |
| project/folder-sizes | Analyze Size; meniu în vedere | `FILE` / `FOLDER` / `ROOT`; vederea pe 108e | făcut: `one`; vederea își dă ținta |
| project/path-marks | `Indexing ›` | `FOLDER` / `FILE` în proiect | făcut: neschimbat (merge pe mai multe; rădăcina deja exclusă de `enabled`) |
| project/indexing | Find / Replace in Folder | `FOLDER` | făcut: `FOLDER` / `ROOT`, `one` |
| project/remote-projects | submeniu, meniuri în vederi | fapte de transfer (există) | făcut: Pull / Push / Sync al proiectului `global`; vederile (schimbate, în așteptare) își dau țintele |
| project/switcher | submeniu | de văzut: probabil global | făcut: doar pe butonul lui (nimic de schimbat) |
| editing/compare | rând de comparație | `FILE` / `TEXT` | făcut: comparațiile unui fișier `FILE` + `one` |
| editing/refactoring | Rename, Move… | `TEXT` / `FILE` / `FOLDER` | făcut: Move… `FILE` / `FOLDER` (niciodată rădăcina) |
| database/console, explorer, diagram | rânduri, submeniuri, meniuri în vederi | felurile lor (`db.*`) | făcut: meniul exploratorului doar pe buton; vederile nu primesc rânduri de la alții (un fel `data.*` se declară când un modul vrea să ofere ceva acolo: contractul și matricea sunt gata) |
| languages/sql | rânduri în editor | `TEXT` + limbajul | făcut: neschimbat (editor + limbaj) |
| diagrams (diagrams, diagram-web, diagram-editor) | rânduri, meniu în vedere | felurile lor | făcut: Edit pe un fișier `FILE` + `one`; Show Diagram în editor, după limbaj |
| viewers (charts, markdown) | rânduri, meniuri în vederi | felurile lor | făcut: „Open As › Chart” (secțiune nouă), doar pe date |
| http/http-client | meniuri în vederi | `http.request` | făcut: nu contribuie rânduri altora și nimeni nu contribuie la ale lui (un fel se declară odată cu primul) |
| terminal/panel | submeniu | de văzut | făcut: doar pe butonul lui |
| system (keep-awake, profiler, services-panel, task-manager, log-viewer, updates) | submeniuri, meniuri în vederi | de văzut: majoritatea globale sau ale vederii lor | făcut: meniurile doar pe butoanele lor; vederile, ale lor |
| appearance/theme-studio | meniu în vedere | al vederii | făcut: al vederii |
| ui-components | meniurile componentelor (grila de date…) | felurile componentelor | făcut: `Viewer::menu_targets` / `menu_domain`; panoul de sub grilă trece deja prin `result_pane` |

Un modul e marcat `done` în tabel doar după gate-ul pasului lui.

### Capcane

- Nicio funcție nu dispare: un rând scos dintr-un meniu de context rămâne în meniul principal,
  în paleta de comenzi și în fereastra modulului. Matricea o arată.
- Fără disk sau git pe firul interfeței când se deschide meniul: faptele sunt din memorie.
  `entry_context` își pierde citirile de pe disk.
- Modulele nu se cunosc: un fel sau un fapt al altui modul se citește după numele lui din
  contracte, niciodată din crate-ul acelui modul.
- Fiecare etichetă nouă în ambele limbi (`ro`, `en`); fiecare rând nou cu iconiță (un test o
  cere).
- `presence`: un rând care are nevoie de un partener (comparația) apare doar dacă partenerul
  există, ca azi.

### Gata înseamnă (pentru fiecare pas)

`./scripts/check.sh` doar cu `ok`; teste noi pentru ce s-a adăugat (`Needs::met_by`, ținta
tab-ului, matricea); golden-urile actualizate cu un diff citit; planul cu **Făcut** / **Lăsat**;
un commit `108x: …`. Înainte de 108d, utilizatorul a citit matricea.

## 4. Pașii

| Pas | Ce | Stare |
|---|---|---|
| 108a | felul țintei și faptele ei în `ActionContext`; vederile își dau ținta | făcut, necomis (vederile: 108e) |
| 108b | `Needs` pe rânduri și pe submeniuri; meniurile filtrate după ele | făcut, necomis (Git trecut) |
| 108c | matricea tuturor meniurilor, în golden; exemplele de ținte de la cine le declară | făcut, necomis |
| 108e | meniurile vederilor pe același context, cu rânduri contribuite de alte module: `Viewer::menu_targets` / `menu_domain` (mărimi, schimbări și conflicte Git, commit, log, proiecte la distanță); **felurile modulelor**: `TargetKindSpec { kind, sample }` + `Target::thing` + locul `MenuPlace::View`, `git.commit` declarat, matricea le parcurge singură; domeniul unei vederi: în tab, meniul domeniului ei | făcut, necomis |
| 108d | modulele trecute pe `Needs` (tabelul de mai sus, fiecare cu starea lui); `Needs.one` și `Needs.places`, toate țintele verificate; **faptele aplicației** (`IN_PROJECT`, `OPEN`, `SELECTION`): niciun rând nu le cere (`enabled`-ul fiecăruia le acoperă), deci nu se adaugă; un modul care are nevoie de un fapt îl dă prin `ContextProvider`, ca Git | făcut, necomis |

Fiecare pas: `./scripts/check.sh`, teste pentru regula nouă, iar matricea citită de
utilizator înainte de 108d.

## 5. Făcut până acum (necomis, pentru code review)

**108a, în parte:**
- `workbench-model/src/needs.rs`: `TargetKind`, `kinds::{FILE, FOLDER, ROOT, VIEW}`;
  `Target.kind` (dedus din `is_dir`, `of_kind`); `ActionContext.domain` (`about(domain)`).
- `entry_context` (aplicația): o cale internă (`view-*`) e o țintă `VIEW` pe locul `Tab`,
  rădăcina proiectului e `ROOT`; ce nu e în arbore e luat drept fișier, fără `stat` pe disk.
- Meniul unui tab nu mai adaugă submeniurile fișierelor (Git ›, Local History ›) când tab-ul e
  al unei vederi (`tab_shows_module_view`).

**108b:**
- `Needs { kinds, facts, not, global }` cu `met_by`, testat în `tests/unit/needs.rs`;
  `ContextMenuItem.needs` (`.needs(…)`), `MenuRow::Needs(id, needs)`, `MenuRow::command()`.
- `MenuContribution::rows_in` primește contextul; aplicația filtrează după `needs` și rândurile
  contribuite, și pe cele ale submeniurilor. Meniul butonului din bara de unelte e despre
  domeniul lui (`domain = id`, fără ținte).
- **Git:** comenzile depozitului (Show Git Log, conflictele, Commit, ramurile, etichetele, Pull,
  Push, Push to, Fetch) cer `global("git")`: apar în meniul butonului Git și pe rădăcina
  proiectului, nu pe fișiere, foldere sau alte vederi. Cele de fișier (Compare with HEAD /
  Revision / Branch, Show History) cer un fișier; Annotate, Revert, Rollback rămân ale
  editorului. Teste: `vcs-git` (rândurile pe folder, rădăcină, fișier, buton) și aplicația
  (`what_was_chosen_decides_the_rows_it_gets`: felul țintei, rândurile Git, tab-ul de vedere).

**108a, continuat:**
- **Faptele Git** (`vcs/git/src/facts.rs`, un `ContextProvider`): `git.changed`,
  `git.untracked`, din starea pe care modulul o ține deja (ultimul `git status`), potrivite cu
  `Path::ends_with` (căile depozitului pot porni de deasupra proiectului). Până la prima citire
  nu se spune niciun fapt. Rândurile de fișier (Compare with HEAD / Revision / Branch, Show
  History) cer un fișier care nu e `git.untracked`: un fișier nou n-are istoric. Testat pe
  funcția pură `fact_of`.

**108c, început:** generatorul golden-ului (`tests/unit/workbench.rs`,
`context_menus_in_a_repository`) adaugă un depozit git de probă (folder temporar, `git init`,
fișierul adăugat și comis, ca meniurile să fie aceleași oricând se citește starea): un fișier,
un folder, rădăcina proiectului, tab-ul unei vederi. Stabil la rulări repetate.

**Găsit de matrice și reparat (108d):** pe rădăcina proiectului apăreau **Cut, Move… și
Delete…** (proiectul întreg tăiat, mutat sau șters dintr-un click dreapta). Cut și Delete nu mai
sunt `enabled` pe rădăcină (nici din taste), Move… cere un fișier sau un folder
(`Needs::kinds(FILE, FOLDER)`).

**Lăsat, cu motiv:**
- faptele aplicației (`IN_PROJECT`, `OPEN`, `SELECTION`) și `TargetKindSpec` (felurile
  modulelor, cu exemplu): adăugate odată cu primul rând sau primul modul care le cere, ca să nu
  rămână contracte nefolosite;
- `Viewer::menu_target` / domeniul unei vederi: tab-urile vederilor sunt recunoscute după calea
  lor internă (`view-*`); domeniul unei vederi (acțiunile Git în tab-ul log-ului Git) vine cu
  108e;
- matricea pentru toate locurile și felurile (editorul cu și fără selecție, tab-ul de fișier,
  vederile modulelor) și restul modulelor din tabel: 108c–108e.

**108c, completat:** matricea are acum, în depozitul de probă:
- un fișier urmărit și unul nou (după ce Git i-a citit starea);
- un folder, rădăcina proiectului;
- editorul fără selecție și cu text selectat;
- meniurile butoanelor din bara de unelte;
- tab-ul unei vederi.

Pe lângă rădăcină, a mai găsit o zonă ciudată: **cu text selectat într-un fișier de cod**, editorul
oferea „Compare With › Open as Chart”. Reparat în modulul graficelor:
- „Open as Chart” apare pe o selecție doar dacă arată a date
  (`application/data_shape.rs`: JSON, sau câteva rânduri cu același număr de separatori, primii
  4 KB, testat);
- în editor stă în secțiunea de navigare, nu la Compare.

Pe tab rămâne în „Compare With ›”: meniul unui tab citește azi doar secțiunea Compare a
modulelor; de dat secțiuni și meniului tab-ului (108d).

**108e, început:**
- `Viewer::menu_target()` (`ui-components`): ce era sub ultimul meniu al unei vederi, când e un
  lucru pe care îl știu și alte module (un fișier, un folder). Implicit, `None`: meniul vederii
  rămâne doar al ei.
- Aplicația (`Workbench::with_target_menus`, pentru tab-uri și pentru fereastra de jos): sub
  rândurile vederii pune, după o linie, meniurile modulelor pentru acel lucru (Git ›, Local
  History ›), cu contextul meniului setat pe el. Vederea nu știe cine contribuie, iar cine
  contribuie nu știe vederea. Contextul se șterge la închiderea meniului, ca în arbore.
- **Primul care o folosește:** vederea de mărimi a folderelor. La click dreapta pe un rând
  (fișier sau folder), sub Locate / Open / Reveal apar Git › (istoricul, comparațiile) și
  Local History ›.
- Teste: `folder-sizes` (ținta rândului) și aplicația
  (`a_views_menu_on_a_file_gets_the_modules_menus_for_it`).

**Rămas din 108e:**
- celelalte vederi ale căror rânduri sunt fișiere: rezultatele căutării, lista de schimbări
  Git, comparația; fiecare dă doar `menu_target`;
- felurile proprii ale modulelor (`TargetKindSpec`, `db.table`, `git.commit`…), odată cu primul
  modul care vrea să contribuie la meniul altei vederi, cu exemplul lor în matrice;
- domeniul unei vederi (acțiunile Git în tab-ul log-ului Git).

**Code review (agent separat, 2026-12-03), verificat și reparat:**
- Rădăcina din arbore era marcată folder simplu (doar calea tab-ului o marca rădăcină): Git ›
  Pull / Commit / Log nu apăreau nicăieri la click dreapta, iar Move… apărea pe rădăcină.
  `ProjectPanel::context_of` marchează acum rândul de sus `kinds::ROOT` (testat prin
  `context_at`).
- „Analyze Size” din paletă, cu un fișier deschis, măsura folderul fișierului. Folderul
  fișierului e folosit acum doar din meniul unui fișier din arbore (`measured_in`, testat).
- Faptele Git se potriveau după sfârșitul căii (un fișier cu aceeași coadă, în alt loc, primea
  faptul altuia), cu o scanare liniară a statusului la fiecare meniu. Acum folosesc o hartă pe
  căi relative la rădăcina depozitului (`facts::Lookup`, ca restul modulului), făcută o dată pe
  citire (`SharedMemo` după numărul citirii).
- Change Case: două cursoare în același cuvânt dădeau editări suprapuse, iar cursoarele de
  după ele se deplasau greșit; o selecție făcută înapoi se întorcea. Intervalele suprapuse se
  unesc acum, iar fiecare capăt se mută printr-o singură funcție (`moved`). Testat cu `ŉ` →
  `ʼN` (textul crește); testele pică pe vechiul cod.
- „Open as Chart” încă apărea pe cod care arăta a JSON sau a CSV (`[$a, $b] = f();`, două
  apeluri cu virgule). Acum după `{` / `[` trebuie să urmeze ce pune JSON acolo, iar rândurile
  terminate ca în cod (`;`, `{`, `}`, `(`, `)`) nu contează ca tabel.
- `entry_context` întoarce mereu un context (doc corectat): tab-ul unui fișier șters rămâne
  fișier (istoricul și comparațiile lui au sens).
- Testul matricei: git fără configurația mașinii (`GIT_CONFIG_NOSYSTEM`, `GIT_CONFIG_GLOBAL`),
  folder cu UUID nou.

**Cântărit, lăsat așa:** acțiunile întregului depozit (Commit, Pull, Push, Fetch, Show Log)
nu mai apar în meniul editorului și nici pe un fișier sau folder. E chiar cererea care a pornit
108 (acțiunile globale Git nu au ce căuta pe ce nu e al lor). Rămân pe butonul Git din bară, pe
rădăcina proiectului, în meniul principal și la tastele lor (⌥9, ⌘T, ⌘⇧K).

**108d, continuat (după review):**
- `Needs.places` (gol: oriunde): un rând poate cere și un loc, și o țintă. Annotate, Revert
  Change și Rollback (Git) cer editorul **și** un fișier cu istoric: pe un fișier nou, încă
  neadăugat, nu mai apar.
- Rândurile luate pe secțiuni (`section_items`, meniul tab-ului) verifică și ele `needs`, ca
  meniul întreg; meniul tab-ului își stabilește ținta **înainte** să le ceară.
- Meniul tab-ului primește rândurile de deschidere ale modulelor (secțiunea Navigate): „Open as
  Chart” stă ca rând propriu, nu în „Compare With ›”.
- Matricea: editorul pe un fișier text (fără rândurile limbajului, fără Git pe un fișier nou) și
  pe un JSON („Open as Chart” la deschidere).

**108e, continuat:** vederea fișierelor schimbate a unui proiect la distanță dă `menu_target`
(fișierul din copia locală): sub rândurile ei apar Git › și Local History ›.

**Rămas:**
- vederile Git (schimbări, commit, conflicte, log): întâi domeniul vederii (`ActionContext.domain`
  din vedere), ca propriul meniu Git să nu apară dublat sub rândurile lor; apoi acțiunile
  depozitului în tab-ul log-ului;
- vederea fișierelor în așteptare (proiecte la distanță): mai multe rânduri alese odată (`targets`
  cu mai multe intrări);
- felurile modulelor (`TargetKindSpec`) și faptele aplicației, cu primul rând care le cere;
- meniul tab-ului în matrice (azi e construit de fereastră, nu de `Workbench`).

**108, încheiat (2026-12-03, necomis până la review):** listele „Rămas” de mai sus sunt
acoperite:
- **mai multe ținte:** `Viewer::menu_targets` (o listă); `Needs.one` pentru ce merge pe un
  singur lucru; tipurile și faptele verificate pe toate țintele;
- **vederile Git:** schimbările și conflictele (fișierul), commit-ul (fișierele marcate), log-ul
  (commit-urile, ca `git.commit`, sau un fișier al commit-ului), toate cu domeniul Git: meniul
  propriu Git nu se dublează sub rândurile lor;
- **tab-ul unei vederi cu domeniu:** meniul domeniului ei (acțiunile întregului depozit);
- **felurile modulelor:** `TargetKindSpec`, `Target::thing`, `MenuPlace::View`; matricea le
  parcurge singură, fără să numească modulul;
- **meniul tab-ului** e compus în `Workbench::tab_menu` și e în matrice;
- **„Open As ›”** (`MenuSection::OpenAs`), cerut pe drum: ce arată fișierul sau selecția altfel
  (graficul: „Chart”) nu mai stă sub „Compare With ›”, nici în editor, nici pe tab;
- **agnostic:** codul și testele aplicației adăugate aici nu numesc niciun modul (matricea
  așteaptă faptele oricui; testele aleg rândurile după ce cer); locurile mai vechi care încă
  numesc module sunt în `TODO.md`.

**Al doilea code review (2026-12-03), verificat:**
- **Reparate:**
  - meniul tab-ului ia mereu fișierul tab-ului ca țintă, și în afara proiectului (înainte rămânea
    contextul tastaturii: ce era ales în arbore); un tab fără fișier nu acționează pe nimic;
  - `ActionContext::path` / `file` / `folder` / `paths` dau doar intrările discului (fișier,
    folder, rădăcină): tab-ul unei vederi și un commit nu mai sunt luați drept fișiere (nici
    citiți de pe disc de meniu);
  - rădăcina depozitului e dată în forma căilor aplicației (`kernel::paths::simplified`, mutat
    din aplicație: o singură regulă): pe Windows, `\\?\C:\…` nu se mai potrivea cu `C:\…` din
    arbore, deci faptele Git nu ajungeau;
  - harta faptelor Git e făcută de citirea statusului, pe worker-ul ei, nu la primul meniu de pe
    firul interfeței;
  - documentația `Needs`: „fiecare țintă”.
- **Nu erau probleme:**
  - scurtăturile Ctrl+Alt pe Windows: ce scrie AltGr (Ł, €) aduce text și rămâne text
    (`chords::altgr_text`), ca la celelalte scurtături Ctrl+Alt;
  - „Analyze Size” din paletă cu un fișier ales în arbore măsoară folderul lui, cum măsoară un
    folder ales acolo (documentația spune asta acum).

## 108f: restul modulelor, ca Git (cerut 2026-12-03)

Ce face Git, pentru fiecare modul unde are sens: vederile spun ce e sub mouse
(`menu_targets`) și al cui domeniu sunt (`menu_domain`); lucrurile proprii au un fel declarat
cu un exemplu (`TargetKindSpec`), numit cu prefixul modulului; acțiunile întregului domeniu
ajung pe rădăcină **doar pentru domeniile proiectului** (Git, proiectele la distanță). Ale
aplicației întregi (keep-awake, profiler, terminal, servicii) rămân pe butonul lor: pe
rădăcina unui proiect ar fi zgomot.

| Modul | Vederea | Ce e sub mouse | Fel / domeniu | Stare |
|---|---|---|---|---|
| project/remote-projects | log-ul transferurilor | un fișier al copiei locale | `FILE`; domeniul `remote` | făcut, necomis |
| project/remote-projects | schimbate, în așteptare | fișierele (date deja) | domeniul `remote` | făcut, necomis |
| system/profiler | înregistrările | o înregistrare | `profiler.recording`; domeniul meniului lui | făcut, necomis |
| database/explorer | sursele (dialogul), datele | o sursă, un tabel | `database.source`, `database.table`; domeniul meniului lui | făcut, necomis |
| database/diagram | diagrama schemei | un tabel | `db-diagram.table` | făcut, necomis |
| database/console | istoricul, alegerea consolei | o interogare, o consolă | `console.query`, `console.console` | făcut, necomis |
| diagrams/diagram-editor | diagrama | o formă | `diagram.shape` | făcut, necomis |
| http/http-client | colecția, mediile | o cerere, un mediu | `http.request`, `http.environment` | făcut, necomis |
| system/task-manager | lista | o parte (un fir, un modul) | `task.part` | făcut, necomis |
| viewers/markdown | previzualizarea | o diagramă din text | `markdown.diagram` | făcut, necomis |
| appearance/theme-studio | efectele | un efect | `theme.effect` | făcut, necomis |
| system/log-viewer, system/updates, http (răspunsul), database/console (rezultatele) | text de citit, grila | doar meniul componentei | — (nimic propriu) | nu e cazul |

**108f, făcut (necomis):**
- fiecare vedere din tabel dă ce e sub mouse (`menu_targets`); cele cu un meniu al domeniului
  lor (proiectele la distanță, profiler-ul, bazele de date) dau și `menu_domain`;
- 12 feluri declarate cu exemplu (`database.table`, `database.source`,
  `database-diagram.table`, `console.query`, `console.console`, `diagram.shape`,
  `http.request`, `http.environment`, `task.part`, `profiler.recording`, `markdown.diagram`,
  `theme.effect`): matricea le parcurge singură și arată că niciun alt modul nu pune rânduri
  pe ele;
- **teste:** profiler, theme studio, Task Manager, mediile HTTP, editorul de diagrame, log-ul
  transferurilor, Markdown (ținta și felul ei); exploratorul, diagrama schemei și consola:
  prin compilare și matrice (vederile lor cer o sursă deschisă: un test al lor ar avea nevoie
  de o bază de probă);
- proiectele la distanță: un singur loc pentru fișierele copiei locale
  (`views::local_targets`), folosit de cele trei vederi.

**Code review după 108f și graficele din Markdown (2026-12-03), toate reparate:**
- un tabel cu bare e acum o singură regulă, folosită și de detectare, și de meniu
  (`pipes::holds_table`): un rând de separare **între două rânduri cu bare**. YAML-ul care
  începe cu `---`, sublinierea unui titlu sau un comentariu SQL nu mai sunt luate drept tabele;
- într-un `.md`: un CSV sau YAML selectat rămâne ce e; fișierul întreg cu un tabel e citit ca
  tabele, oricum ar începe (`[![…]`, `<p>`, front matter);
- limitele se aplică în timpul citirii: rândurile peste limită sunt doar numărate, iar
  celulele peste numărul de coloane nu mai sunt despărțite (un fișier mare sau ostil nu mai
  e copiat întreg în memorie);
- tabelele HTML dintr-un `.md` sunt numerotate după cele cu bare;
- documentație pusă înapoi pe metodele ei, un comentariu mutat la locul lui, identitatea de
  exemplu într-o singură constantă pe crate, pasul `tool-menu-at` mută întâi mouse-ul (ca
  înainte).

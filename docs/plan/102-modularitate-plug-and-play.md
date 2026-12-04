# 102 — Modularitate și decuplare: analiza întregului proiect, plug & play

Cerut 2026-11-29: o analiză amănunțită a organizării (structură, fișiere, cod), cu întrebarea
„suntem cu adevărat modulari, decuplați, plug & play?” și propunerile într-un plan.

**Unde suntem:** analiza făcută, cu cifrele de mai jos; pe branch-ul `modularity`: 102j, 102c, 102b, 102a, 102l, 102i, 102h și 102e făcute; 102d, 102g și 102k începute. Pașii 102a–102l
sunt independenți unul de altul, dacă nu se spune altfel; ordinea propusă e la final.

## Cum am măsurat

Scripturi pe tot workspace-ul (Cargo.toml-uri, surse, teste), nu impresii; liniile sunt ale
`src/` (testele numărate separat). Cifrele sunt din 2026-11-29 (beta.35) și devin la fiecare pas
**măsura de reușită**: un pas e făcut când cifra lui s-a mișcat cât spune.

| Ce | Azi |
|---|---|
| Crate-uri | 176 (83 module) |
| Linii `src/` în `app` | 54 029 (din care `workbench/` 29 671, `app/` 8 905, `snapshot/` 4 298) |
| Linii în `ui-components` / `ui-workbench` | 42 990 / 21 483 |
| Module care depind de alt modul | **0** |
| Module de care `app` depinde direct (Cargo + `modules.rs`) | 83 / 83 |
| Puncte de extensie citite de `app` (`take::<…>`) | 31 |
| Metode în `WorkbenchHost` + capabilitățile lui | ~109 |
| Metode în `Viewer` | 98 |
| `static` mutabile (Mutex / RwLock / Lazy / Once / Atomic) | 379 (75 în `app`, 29 în `lsp`) |
| Fișiere `src/` peste 1 000 de linii | 35 |
| Texte: `locales/{ro,en}.toml` | 6 169 linii fiecare, 142 de secțiuni, toate în nucleu |
| Repetări de `lock().unwrap_or_else(PoisonError::into_inner)` | 678 |
| Module fără teste | 1 (`ai/agents`) |
| Teste inline în `src/` | 0 |

## Ce e deja bine (de păstrat așa)

- **Nicio dependență modul → modul.** Cele 83 de module se întâlnesc doar prin contribuții,
  evenimente, cereri și gazdă. Regula e verificată de `cargo xtask check-deps`
  (`architecture.toml`), iar testul `the_app_works_without_any_one_module` scoate fiecare modul pe
  rând și pornește restul. E fundația pe care se clădește tot ce urmează.
- **Straturile DDD se țin**: domeniul e pur, infra implementează porturi, modulele nu ating
  `ui-workbench` (doar `app` îl folosește).
- **Fiecare proiect are bus-ul lui**, `PerProject`, `presence`: decuplarea între proiecte e reală.
- **Testele stau separat** (0 module inline), un singur modul fără teste.
- **Codul generic nu numește modulele** (în afară de cele câteva scăpări de la 102c): `"php"`,
  `"terminal"`, `"database"` apar în nucleu aproape doar în teste, ca exemple.

Concluzia scurtă: **suntem decuplați la nivelul dependențelor, dar nu încă plug & play.** Un modul
nu știe de alt modul, dar **aplicația știe de toate**: îl compilează, îl înregistrează de mână, îi
ține textele, îi pornește scenele de snapshot și ține în ea motorul editorului, de care depind
majoritatea modulelor. Scoaterea unui modul nu strică nimic, dar **adăugarea** sau **scoaterea** lui
atinge încă 3–5 locuri din afara lui. Pașii de mai jos duc la: un modul = un folder; îl adaugi sau
îl scoți dintr-o listă, și atât.

## Constatări și propuneri

### 102a — Un modul se adaugă dintr-un singur loc (registrul generat)

**Azi:** un modul nou cere (1) un rând în `Cargo.toml`-ul workspace-ului, (2) un rând în
`crates/app/Cargo.toml`, (3) un `add(…, "<crate>")` în `crates/app/src/modules.rs` (cu ordinea
contând, vezi comentariile „Before the code quality's…”), (4) eventual un layer în
`architecture.toml`, (5) secțiunea lui în cele două fișiere de texte. Ordinea dintre module e
implicită (poziția în fișier), nu declarată.

**Propunere:**
- Un fișier `modules.toml` la rădăcină: lista modulelor construite, fiecare cu crate-ul, grupul
  și, unde contează, `after = ["…"]` (ordinea declarată, nu poziția). `cargo xtask modules`
  generează din el dependențele lui `app` și `crates/app/src/modules/generated.rs`
  (`builtin()`), iar `check.sh` verifică că sunt la zi (ca la stubs).
- Un **feature Cargo pe modul** în `app` (`module-<id>`, toate pornite implicit): un build fără un
  modul nu-l mai compilează deloc. E testul de scoatere dus la compilare (prinde ce testul de la
  rulare nu poate: un `use` rămas în app sau în snapshot).
- `ModuleManifest` capătă `after` (ordinea) și o verificare: un ciclu sau un `after` spre un modul
  absent e raportat la pornire, ca `depends_on`.

**Măsura:** un modul nou atinge doar folderul lui și un rând în `modules.toml`; `modules.rs` scris de
mână dispare (rămâne doar `load`). Se adaugă la CI un build cu `--no-default-features` plus câte un
modul (sau câteva combinații alese), ca să nu crească timpul cu 83 de build-uri.

**Făcut:**
- `modules.toml` la rădăcină: cele 82 de module înregistrate, în ordinea de azi, fiecare cu
  `package`, `entry` (sau `entries`: `icon-packs` aduce mai multe) și `note` (de ce stă unde stă;
  comentariile de lângă `add` de dinainte).
- `cargo xtask modules` (`xtask/src/modules_list.rs`, cu teste) scrie partea aplicației:
  - în `crates/app/Cargo.toml`, fiecare modul o dependență opțională (deci un feature cu
    numele lui) și `default` cu toate;
  - `crates/app/src/builtin_modules.rs`, înregistrarea, fiecare sub feature-ul lui.
  `check-deps` o face în memorie și refuză diferența de pe disc.
- `modules.rs` nu mai are lista scrisă de mână (`builtin` cheamă registrul generat).
- Ultima legătură directă a aplicației cu un modul, programul Node al uneltelor
  (`language_servers::node_program`), a trecut în modulul serverelor de limbaj, la `activate`.
- Aplicația se construiește **fără niciun modul** și fără oricare dintre ele (încercat: fără
  niciunul, fără PHP), curat cu `-D warnings`. Gate-ul (`scripts/check.sh`) face și build-ul
  fără niciun modul, așa că aplicația nu mai poate numi unul pe nicio cale.
- Feature-urile de snapshot ale modulelor (`x?/snapshot`) nu mai aduc modulul singure.
- Regulile (`modules.md`, `logging.md`) spun unde se adaugă un modul.

**Lăsat:** ordinea e încă poziția în listă, nu un `after` declarat în manifest (o listă scrisă într-un
singur loc o face vizibilă; un `after` ar ajuta doar modulelor din alte depozite). `agent-chat` rămâne
o dependență obișnuită a aplicației, folosită doar de snapshot-uri (nu e înregistrat).

### 102b — Textele modulului stau în modul

**Azi:** toate textele (6 169 de linii pe limbă, 142 de secțiuni) sunt în
`crates/domain/core/i18n/locales/`. Un modul scos își lasă textele în nucleu; un modul nou atinge
nucleul și recompilează `i18n`, de care depind 57 de crate-uri. Un modul care ar trăi într-un alt
depozit (regula „contractele stau în nucleu, gata pentru module care trăiesc separat”) n-ar avea
unde să-și pună textele.

**Propunere:**
- Fiecare modul are `locales/{ro,en}.toml` cu secțiunile lui și le dă cu o contribuție
  (`i18n::Bundle { texts: [(lang, include_str!(…))] }`, borrowed, fără copie); `i18n` le
  îmbină la pornire, iar nucleul păstrează doar ce e al aplicației.
- `cargo xtask i18n check`: fiecare cheie există în ambele limbi, nicio cheie folosită fără text
  (`t("…")` literal căutat în crate-ul care o folosește), nicio cheie orfană, nicio secțiune
  definită de două crate-uri.
- Mutarea se face cu un script (secțiune → modulul care o folosește), verificat de `check`.

**Măsura:** `locales/` din nucleu scade la secțiunile aplicației (estimat sub 1 500 de linii);
`grep` după secțiunea unui modul o găsește doar în folderul lui.

**Făcut:**
- `i18n::module_texts!()` în `lib.rs`-ul unui modul îi construiește în binar `locales/ro.toml` și
  `locales/en.toml`, adunate la linkare (`linkme`, o listă umplută de linker: `i18n::CATALOGS`),
  fără niciun apel la pornire. Un modul scos își ia textele cu el, iar testele lui le au.
  Încercat întâi pe un prototip: debug, release cu LTO și testele modulului găsesc textele;
  compilează și pentru Windows (nerulat acolo). `linkme` e adăugat în `architecture.toml` cu motiv.
- Mutate cu un script: **3 204 chei** folosite (ca text) de un singur modul, plus **210 etichete
  de comenzi** (`command.<id>`, construite dinamic de aplicație, dar id-ul e scris în modulul care
  aduce comanda), în **49 de module**. Nucleul: de la 6 169 la **2 702 linii** pe limbă.
- `check-deps` citește toate cataloagele (`xtask/src/locales.rs`, cu teste): o cheie numită în cod
  e într-unul din ele, fiecare cheie e într-unul singur, ro și en au aceleași chei, iar un modul cu
  `locales/` le construiește în binar. Testele care citeau fișierul nucleului direct întreabă acum
  `i18n::has` sau citesc și catalogul modulului.
- Un test al aplicației numără cataloagele construite (două pe modul) și găsește un text doar al
  modulului git.
- `CLAUDE.md` și `.claude/rules/code.md` spun unde stau textele unui modul.

**Lăsat:** cele ~2 700 de linii rămase sunt ale aplicației (809 chei folosite doar de crate-uri
care nu sunt module), comune (167 de chei folosite de mai multe crate-uri) sau construite
dinamic (`settings.*`, `module.*`, formate cu `format!`), al căror proprietar nu se vede din
text. Se mută pe rând, cu proprietarul găsit de mână, când pasul care le atinge le are în față.
Ținta „sub 1 500” nu e atinsă.

**Făcut (restul):** mutate încă **793** de chei, construite dinamic de un singur modul:
- 739 prin prefixul din codul lui (`format!("profile.finding.{…}")` în consola SQL,
  `"studio.field_{…}"` în Theme Studio, formele diagramei, cauzele profilerului…), în 13 module;
- 54 prin numele secțiunii dat de modul unei funcții comune (`tag_items(…, "jsdoc")`: JavaScript
  și CSS, care au primit astfel cataloage proprii).

Nucleul: **1 871 de linii** pe limbă (de la 6 169). Ce a rămas e al aplicației și al crate-urilor
comune (`ui-components`, `workbench-model`), folosit ca text sau construit de ele (1 349 de chei),
ori comun mai multor crate-uri (266 de chei: un vocabular împărțit, care nu poate sta în
catalogul unui singur modul, pentru că o cheie stă într-un singur catalog).

### 102c — Nucleul nu numește limbaje, meniuri sau module

**Azi**, câteva scăpări în `workbench-model` (nucleul pe care îl văd toate modulele):
- `settings_page.rs:270` `FIRST_LANGUAGES`: 13 limbaje numite (`php`, `vue`, `sql`…), ordinea din
  pagina Limbaje;
- `settings_page.rs:189` `SettingsGroup::Tools => "terminal"`, `:249` o pagină `"database"`;
- `host.rs:370` `SHOW_TYPE_DIAGRAM` (`"diagram.show"`), comanda unui modul (`insight/diagrams`)
  declarată în nucleu, iar `app/workbench/navigation.rs:332` o caută după id;
- `menus.rs:272` `GIT` printre meniurile de sus ale aplicației;
- `resources.rs:292` `Query => "database"`, `:575` `TERMINALS`.

**Propunere:** fiecare devine o proprietate a contribuției celui care o are:
- limbajul spune `rank` în `SettingsLanguage`; nucleul doar sortează;
- „Show Diagram” devine un `NavigationAction` contribuit (rândul din ierarhia tipurilor), pe care
  navigația îl listează fără să-l numească;
- meniul VCS e un `MenuContribution` al modulului git, cu locul lui declarat (`after = "code"`);
- grupurile de setări și resursele primesc id-ul de la cine le declară.

**Măsura:** `cargo xtask check-deps` capătă o regulă: niciun literal din lista de id-uri de module
sau limbaje (citită din `modules.toml` și din manifestele limbajelor) în `src/` din
`crates/domain/core`, `crates/ui`, `crates/app` (testele exceptate).

**Făcut:**
- **Meniul Git** e al modulului: `command_model::TopMenuSpec` (id, după ce meniu, titlu, icon),
  contribuit de `vcs-git` după Refactor; bara de meniu pune meniurile modulelor după cel numit
  (`menu_bar::top_menus`), iar un modul ascuns își pierde meniul ca pe celelalte contribuții.
  `bar::GIT` a ieșit din nucleu.
- **„Show Diagram” din ierarhia tipurilor** e un `workbench_model::HierarchyRow(CommandId)`
  contribuit de modulul diagramelor; navigarea listează rândurile contribuite, cu eticheta și
  iconul comenzii. `SHOW_TYPE_DIAGRAM` a ieșit din nucleu, iar textul dublat
  `navigation.show_diagram` a fost șters (rămâne `command.diagram_show`, același text).
- **Ordinea limbajelor** din pagina Limbaje: `languages::LanguageRank` contribuit de modulul
  fiecărui limbaj (PHP 10, JavaScript 20, … Markdown 130, `vue` / `less` de la modulele care le
  folosesc); `merge_languages` primește rangul, nu mai are lista. Un test verifică că ordinea e
  aceeași ca înainte.
- `check-deps` refuză un id de limbaj adus de un modul scris ca text în `crates/domain/core`
  (`conventions::core_language_names`, cu test).

**Lăsat**, după verificare: `SettingsGroup::Tools => "terminal"` și `Query => "database"` sunt
nume de **iconuri**, nu de module; `SettingsPage::DATABASE` e o pagină pe care o împart mai multe
module (explorer, console, extractors), deci stă bine în nucleu; `resources::TERMINALS` e un grup
al Task Manager-ului, nu un modul. Regula de `check-deps` e doar pentru nucleu: în `ui` și `app`
aceleași cuvinte apar cu alte sensuri (un format `json`, o extensie `toml`), iar o listă de excepții
ar costa mai mult decât prinde.

Tot aici, găsit de gate: copiile de poze care așteaptă (101) erau o listă a procesului, iar un
renderer lua și copiile altuia (două ferestre, două teste în paralel), care așteptau astfel un cadru
în plus; testul GPU pica uneori. Acum fiecare renderer ia doar copiile paginilor lui
(`take_pending_copies(owns)`, cu test).

### 102d — Editorul devine al lui, aplicația doar leagă

**Azi** `app` are 54 de mii de linii, cel mai mare crate. Regula spune că `app` doar leagă, dar
`app/src/workbench/` ține **motorul editorului**: completarea și navigarea
(`intelligence.rs` 938), serverele de limbaj (`servers.rs` 927), refactorizarea aplicată pe
fișiere (`refactorings.rs` 703, `refactor_ports.rs` 453), inlay hints și code lens (`insight.rs`
737), cadrul proiectului (`frameworks.rs` 495 + `app/frameworks.rs` 447), linkurile și hover-ul
(`links.rs`), formatul fișierului, simbolurile. Consecințe:
- orice schimbare a uneia recompilează aplicația întreagă (cel mai lung link al proiectului);
- modulele de limbaj și de cod (45 depind de `code-intelligence`) nu pot fi testate cu editorul
  fără aplicație;
- editorul nu e un „modul” cum spune regula „fiecare funcționalitate e un modul”, ci excepția.

**Propunere**, în trepte, fără nicio schimbare vizibilă:
1. Un crate `editor-services` (stratul `app-services`, nou în `architecture.toml`, sub `app`,
   peste domeniu și `ui-components`): orchestrarea inteligenței (completare, definiție, hover,
   inlay, lens, framework-uri, serverele), refactorizarea aplicată, simbolurile în fundal. Primește
   ce-i trebuie prin porturi (tabele deschise, disc, index) pe care `app` le implementează — exact
   ce face azi `refactor_ports.rs`, generalizat.
2. `app/workbench/` păstrează doar fereastra: tab-urile, grupurile, suprapunerile, input-ul,
   pictura, bara de stare, ferestrele de unelte.
3. `snapshot/` (4 298 de linii) iese în crate-ul `app-snapshot` (doar sub feature-ul `snapshot`),
   iar scenele care numesc module (`console_steps.rs` numește `database_console` de 18 ori,
   `setup.rs` pe `language_servers` de 16 ori) devin `contracts::scenes` contribuite de module
   (contractul există deja; terminarea migrării).

**Măsura:** `app/src` sub 25 000 de linii; o schimbare în completare nu mai recompilează
`app` (se măsoară timpul unui build incremental înainte și după și se scrie aici); nicio cale
`snapshot/` nu mai numește un crate de modul.

**Făcut (prima treaptă):** crate-ul `editor-services` (`crates/services/`, layer-ul nou
`services` din `architecture.toml`: domeniu și infra, fără UI, nefolosit de module) a primit
fișierele din `app` care nu ating fereastra: simbolurile documentului extrase în fundal
(`symbols`), framework-urile proiectului (`frameworks`), proiectul citit de pe disc pentru
inteligența codului (`project_disk`), întrebările proiectului (`queries`) și porturile
refactorizării (`refactor_ports`), cu testele lor (mutate cu `git mv`). Aplicația le folosește
prin `editor_services::…`; o schimbare în ele nu mai recompilează `app`. `app/src`: de la 54 029
la 52 772 de linii.

**Lăsat**, pentru treptele următoare:
- orchestrarea din `app/src/workbench/` (`intelligence.rs`, `servers.rs`, `insight.rs`,
  `refactorings.rs`, `links.rs`) e scrisă ca metode ale `Workbench`, care țin tab-urile, documentele
  și cererile în curs. Scoasă de acolo, ar cere întâi porturile prin care primește ce ține fereastra
  (documentul activ, tab-urile deschise, trezirea ferestrei), apoi mutarea pe rând, cu testele
  aplicației ca plasă. E o muncă de mai multe zile, nu una mecanică;
- `snapshot/` (4 298 de linii) folosește interiorul `Workbench`. Ca să iasă într-un crate, `app`
  ar trebui întâi să devină bibliotecă plus un binar subțire; scenele care numesc module trec
  apoi pe `contracts::scenes`;
- măsurătoarea build-ului incremental, de făcut odată cu treapta a doua, când câștigul se vede.

**Făcut (a doua treaptă):**
- `split_tree` (arborele grupurilor de editoare împărțite, stare de layout fără desen) a trecut în
  `workbench-model`, care exact asta descrie;
- `left_behind` (programele unei rulări anterioare, întrebate după o cădere și listate în Task
  Manager) e acum crate-ul `left-behind`, în layer-ul `services`;
- `app/src`: **52 121** de linii.

**Măsurat** (testele construite din nou după o linie schimbată, pe M-series, build incremental):
o schimbare în `editor-services` cere **0,7 s** (doar crate-ul și testele lui); aceeași schimbare
făcută când fișierul era în `app` cere **3,8 s** (aplicația și testele ei). Câștigul e mic acum,
pentru că bucățile mutate sunt mici; crește cu fiecare parte a orchestrării scoasă din `Workbench`.

**Făcut (a treia treaptă, prima parte: indiciile și lentilele):** motorul lor de lucru a trecut în
`editor_services::insight`:
- pauzele (după tastare, imediat după un scroll) și cererile în curs, cu cheile lor;
- răspunsul serverului de limbaj cât e așteptat;
- joburile motorului nostru, pe un worker;
- numărarea utilizărilor în celelalte fișiere, păstrată pe generația fișierelor;
- termenul pauzei, doar pentru documentul din față.

Portul e mic, ca date: fereastra spune cheia (documentul, versiunea, liniile văzute) și dă ce
citește jobul (`HintsInput`, `LensInput`), plus unde rulează (`Runner`: pool-ul proiectului,
anularea, trezirea ferestrei). Primește înapoi răspunsuri (`Answer`), pe care le pune în tab-ul
documentului lor. În `app` rămâne doar ce e al ferestrei: indiciile și lentilele fiecărui tab,
mutate prin modificările documentului, și clicul pe o lentilă. `workbench/insight.rs`: de la 737
la 366 de linii. Testele serviciului (pauza, termenul doar pentru tab-ul din față, mutarea prin
modificări) rulează fără aplicație.

**Făcut (a doua parte: cererile către servere):** `editor_services::served` ține ce a cerut
fereastra serverelor de limbaj și răspunsurile lor (`ServedRequests`, `CompletionCache`,
`Suggested`, perioadele de grație). Tot acolo e polling-ul fiecărui `Reply` (`poll` întoarce
`Came`: ceva de redesenat și dacă au venit linkurile, ca aplicația să caute din nou linkul de
sub mouse), termenul următor și așteptarea cardului de hover. Navigarea cerută, care are tipuri
ale ferestrei, a trecut din struct direct în `ProjectData`. `workbench/servers.rs`: de la 649 la
422 de linii. Testele serviciului (o completare goală păstrată pentru versiunea ei, un răspuns
pierdut, linkurile venite, o cerere încă așteptată) rulează fără aplicație.

**Făcut (a treia parte: Change Signature):** `editor_services::signature` află ce schimbă
refactorizarea pornind de la simbolul găsit și de la index: funcția sau metoda ale cărei apeluri
se schimbă, constructorul unei clase (pe clasă sau pe `new X`), cum arată apelurile și lista de
parametri a declarației, citită cu sintaxa limbajului. În aplicație rămân găsirea simbolului
și citirea textului declarației, din tab-ul deschis sau de pe disc.

`app/src`: **51 710** de linii (de la 52 121).

**Lăsat (inițial):** restul din `refactorings.rs` (aplicarea planului pe tab-urile deschise și pe
disc, anularea, reindexarea), `links.rs` (linkurile și hover-ul sub mouse) și `intelligence/`
(completarea și navigarea).

**Făcut (portul ferestrei pentru refactorizări):** `editor_services::refactoring` aplică planul și
îl anulează:
- ca un singur lot de modificări anunțat;
- cu mesajul celor făcute și sărite;
- cu indexul anunțat de fișierele schimbate și declarațiile fișierelor deschise scoase pe loc.

Fereastra îl atinge prin portul `RefactorWindow`: fișierele (`ProjectFiles`, care exista deja),
bus-ul proiectului, notificările, dacă un drum e folder, indexul, inteligența limbajelor și
„declarațiile documentelor deschise trebuie citite din nou”. `WorkbenchFiles` îl implementează.
Anularea anterioară e înlocuită doar de o refactorizare care a făcut ceva, ca înainte.
`refactorings.rs`: de la 668 la 589 de linii; `app/src`: 51 607.

**Lăsat (după ce le-am citit):** `links.rs` și `intelligence/` rămân ale ferestrei. Fac exact ce e
al ei: deschid lista de completare și cardul de parametri, mută cursorul, sar la o definiție
(alt tab), fac cardul de hover (`ui_workbench::HoverCard`) și linkul de sub mouse din ce e
desenat. Ce e motor în ele e deja în domeniu (`code_intelligence::hover`, `complete`,
`definition`) sau în `editor-services` (cererile către servere, indiciile). Un port ar trece doar
aceleași date dintr-o parte în alta. Ținta „sub 25 000 de linii” nu se atinge pe drumul ăsta:
restul din `app` e fereastra (tab-urile, grupurile, suprapunerile, pictura, input-ul, bara de
stare, setările), iar planul 103 (structura) o împarte pe foldere, nu pe crate-uri.

### 102e — Starea globală trece în proprietari

**Azi:** 379 de `static` mutabile, toate globale pe proces. Fiecare e o legătură ascunsă:
- două proiecte deschise în același proces împart ce nu trebuie (regula „nimic nu trece între
  proiecte” se ține azi doar prin disciplină, nu prin tip);
- testele se calcă (cursa din registrul de adormire la 101; testul de scoatere a modulelor
  rulează în proces separat „pentru că încărcarea modulelor stabilește ce știe tot procesul”);
- un modul nu poate fi oprit fără repornire (102f), pentru că nu se știe ce a lăsat în static.

**Propunere:**
- Fiecare `static` se încadrează în una din trei: **tabelă pe proiect** (devine `PerProject<T>`
  sau stă în `ProjectData`), **starea modulului** (devine un câmp al structurii modulului, dat
  contribuțiilor prin `Arc`, eliberat la dezactivare), **cu adevărat a procesului** (un cache de
  text static, numele firelor): rămâne, cu un comentariu `// process-wide: …`.
- `check-deps` numără static-urile pe crate și refuză unul nou fără comentariul `process-wide`
  (o listă cu ce există azi, care doar scade).
- Ordinea: `lsp` (29), `app` (75), `database/console` (16), `terminal` (14), `agent-sessions`
  (13), `mcp-server` (12), `php` (12), `markdown` (12) — 183 din 379.

**Măsura:** sub 120 de static-uri, toate marcate; testul de scoatere a modulelor rulează în
același proces cu celelalte.

**Făcut (limita):**
- `check-deps` găsește fiecare `static` care ține un lock, o valoare leneșă sau un atomic
  (`xtask/src/statics.rs`, cu teste). Unul nou trece doar marcat (`// process-wide: de ce`, chiar
  deasupra lui); cele de dinainte sunt în `xtask/data/statics.txt`. Unul șters dar rămas în listă e
  refuzat și el, deci lista doar scade.
- Numărate: **404** (cu atomicele, pe care analiza de la început nu le prindea toate).
  **25** sunt cu adevărat ale procesului: log-ul, versiunea binarului, numărătoarele de id-uri,
  memoria, probele, pool-urile de lucru, GPU-ul, fonturile. Au fost marcate cu motivul și scoase din
  listă, care are acum **379**.
- Regula e scrisă în `.claude/rules/modules.md`.

**Lăsat:** mutarea celorlalte 379 în proprietari, modul cu modul, în ordinea din listă:
`lsp` (30), `ui-components` (22), `database/console` (16), `terminal` (15), `agent-sessions` (13).
Fiecare cere să știi cine ține starea (un proiect, o fereastră, modulul) și să o duci acolo, cu
testele lui. Fără ea nu se poate face 102f (modul oprit fără repornire).

**Făcut (a doua trecere):**
- Marcate cu motivul, după ce am citit fiecare fel: **85** care chiar sunt ale procesului. Sunt:
  - expresii regulate compilate și date încorporate, făcute o dată și doar citite;
  - pool-urile de lucru pe care le împart toate proiectele;
  - clientul HTTP;
  - ceasurile de bază;
  - numărătoarele de id-uri;
  - căile găsite pe mașină;
  - setările utilizatorului, proiectele recente, sesiunile;
  - programele pornite, aserțiunea de energie a sistemului;
  - modelul de embeddings.

  Am încercat și o regulă după comentariul „setting”, dar prindea și ce nu e setare („not a
  setting”, numărători de istoric). Am scos-o: un marcaj se pune doar cu un motiv citit.
- Fișierele din lista de fișiere lungi nu primesc marcaje (ar crește): stările lor rămân în listă
  până când fișierul e împărțit.
- **Mutată la proprietar**, ca model pentru celelalte: starea modului Focus. Era o variabilă
  globală, plus o copie pe fir pentru teste; acum e un `FocusState` al modulului, împărțit
  butonului, comenzii și emfazei (`Arc`). Testele lucrează pe starea lor, fără trucul pe fir, iar
  testul modulului își comută starea prin modul. Intrarea lui din `modules.toml` e acum
  `FocusModule::default()`.
- Lista: de la 379 la **314**.

**Lăsat:** cele 314: 211 cu lock-uri, ~100 de atomice și câteva leneșe cu stare. Mai ales:
- tabele pe proiect ținute global, cheie după rădăcină (`kernel::paths`);
- stări ale serverelor de limbaj (30), ale consolei SQL, ale terminalului și ale sesiunilor de
  agenți.
Fiecare se mută ca modul Focus: o valoare a modulului (sau `PerProject`), dată contribuțiilor lui.

**Făcut (a treia trecere, citite una câte una):** lista a scăzut de la 314 la **68**. Ce am găsit,
citind fiecare stare cu documentația ei:
- **Setările aplicate** ale unui modul (41), verificate în cod ca fiind scrise de `apply`, nu după
  nume. Patru pe care `apply` le atinge fără să fie setări (portul ascultat de MCP, un token de
  mutat, un lock, urmăritorii unui proiect) au rămas în listă.
- **Ale aplicației** (59): setările utilizatorului, ce au contribuit modulele la încărcare, proiectele
  recente, celelalte instanțe, watchdog-ul, resursele ferestrelor, procesul motorului web.
- **Registre umplute la pornire** cu ce au contribuit modulele (în `ui-components`, inteligența
  codului, driverele de baze de date, agenții, uneltele MCP): ale aplicației, prin construcție.
- **Servicii unice ale aplicației**: shell-urile (procese ale aplicației), urmăritorul sesiunilor de
  agenți, serverul MCP, instalările de pe mașină (motorul web, draw.io, serverele de limbaj),
  actualizarea, înregistrarea profilerului, aserțiunea de energie, timer-ul de adormire, bucla de
  evenimente.
- **Tabelele pe proiect** (cheie după identitatea proiectului, sau ținute slab): se curăță când
  proiectul se închide (`forget`, sfârșitul abonamentului, `Weak`). E regula din `modules.md`, nu o
  scurgere.
- `check-deps` nu mai numără un `thread_local!`: e al fiecărui fir, nu al procesului (cu test).

**Lăsat (68):**
- **39** stau în fișiere din lista de fișiere lungi: un marcaj le-ar crește. Ies odată cu
  împărțirea fișierului.
- **29** cer o decizie de proprietar, nu un marcaj:
  - tabelele pe proiect la care n-am văzut curățarea: `kernel::paths` (`FOUND`, `LIBRARIES`),
    favoritele sesiunilor, istoria locală, sesiunile remote și reconectările, ciornele și
    operațiile git pe depozit, uneltele găsite de calitatea codului;
  - câteva al căror rost nu reiese din cod (`pictures`, `calls`, `code_style`, arborii de
    documentație PHP, căsuțele workerului de baze de date).
  Acestea se mută ca modul Focus, sau în `PerProject`, cu testele lor.

102f (module oprite fără repornire) depinde mai ales de felul **serviciilor unice**: fiecare modul
care ține unul (un server, un fir, o instalare) trebuie să-l oprească la `deactivate`. Lista de mai
sus spune care sunt.

**Făcut (încheiat):** lista e **goală**: fiecare `static` care ține stare spune chiar deasupra lui de
ce e al procesului, iar `check-deps` refuză unul nou fără motiv.
- **O scurgere reală reparată:** folderele de dependențe găsite ale unui proiect
  (`kernel::paths::FOUND`) rămâneau după închiderea lui. Acum fiecare intrare are un proprietar
  (workerul indexatorului, `set_found_by`), care o uită când se oprește (`forget_found`). Ce a spus
  între timp un worker nou pentru același folder (proiectul redeschis) rămâne; e testat. Ca fișierul
  indexatorului să nu crească, `walk` a trecut în `walk.rs`.
- Celelalte 29 citite una câte una, cu curățarea lor găsită în cod: tabelele pe proiect (`release`,
  `forget`, `on_end`, `Weak`), ciornele și operațiile git pe depozit, un singur watcher pentru
  folderul de configurare, cache-uri limitate sau golite cu „Clear Caches”, registre umplute de
  module, id-uri.
- Cele 39 din fișierele lungi au ieșit din ele într-un submodul `process_wide.rs` (19 fișiere), unde
  sunt marcate. Fișierul lung scade astfel cu declarațiile lui, iar unde un import l-ar fi crescut,
  folosirea scrie calea întreagă (`process_wide::X`). Lungimile noi, mai mici, sunt trecute în
  `long-files.txt`.

**Lăsat:** mutarea în module a stării care e a lor, ca la Focus, rămâne de făcut acolo unde 102f o
cere: un modul oprit trebuie să-și oprească serviciile unice (serverul MCP, urmăritorul
sesiunilor, instalările, firele de măsurare). Marcajele spun acum, pentru fiecare, ce este.

### 102f — Un modul pornit și oprit fără repornire

**Azi:** oprirea sau pornirea unui modul se aplică „la următoarea pornire” (`module_at_restart`).
Un modul „ascuns” rulează în continuare, cu contribuțiile lui fără butoane
(`hide_contributions` scoate 17 tipuri de mână, o listă care trebuie ținută la zi cu fiecare tip
nou de contribuție).

**Propunere** (după 102e, fără de care nu se poate):
- `Module::deactivate(&self)` (implicit: nimic) și `Contributions` grupate pe modul, cu un
  `Subscription` pentru fiecare: oprit, i se scot toate contribuțiile odată, ascultătorii de pe
  bus-uri se dezabonează, firele lui se opresc (`ModuleThreads` există deja), memoria lui pleacă.
- Fiecare tip de contribuție spune dacă se vede (`Contribution::shows`), în loc de lista din
  `hide_contributions`: un tip nou nu mai poate fi uitat.
- Ce cere un partener (`presence`) se recalculează când un modul vine sau pleacă.
- Testul de scoatere capătă varianta la rulare: pornește tot, oprește fiecare modul pe rând,
  verifică că nu i-a rămas nimic (comenzi, meniuri, fire, static-uri), îl pornește înapoi.

**Măsura:** butonul din Setări → Module se aplică imediat; „la următoarea pornire” rămâne doar
pentru modulele care o cer explicit (de ex. un tip de randare).

**Design (scris după 102e, înainte de cod):** ce am găsit citind încărcarea (`app/src/modules.rs`):
- ~**25 de registre globale** sunt umplute la încărcare și doar se adaugă la ele: driverele de baze de
  date, uneltele MCP, agenții, panourile de rezultate, editoarele de valori, serviciile, sursele
  profilerului, folderele de dependențe, stilurile de cod, comenzile, meniurile, tastele
  presetărilor…;
- **75 de tipuri de contribuții** intră în `LanguageSupport`, pe care fiecare fereastră îl ține ca
  `Arc` și din care își derivă ferestrele de unelte, comenzile, meniurile, view-urile.

De aceea un modul oprit azi lasă totul în urmă. Treptele, fiecare cu gate-ul și testele ei:

1. **Registre ale încărcării, nu globale.** Golirea și umplerea din nou a unui registru global nu
   merge: testele aplicației încarcă modulele în paralel, pe mai multe fire, iar un registru golit de
   un test cât altul îl citește le face instabile. De aceea registrele de azi doar adaugă (o spune un
   comentariu din `menu_bar`: „only added to, whichever modules load”). Registrele trec deci în
   `LanguageSupport`, cu o încărcare care le ține pe toate, iar fiecare cititor le primește de acolo
   (prin gazdă sau prin contextul proiectului), nu dintr-un `static`. E munca cea mai mare din 102f
   și se face registru cu registru, fiecare cu testul lui: două încărcări, a doua fără un modul, nu
   lasă nimic al lui.
2. **`Module::deactivate(&self)`** (implicit: nimic), chemat pentru un modul oprit. Îl implementează
   serviciile unice găsite la 102e: serverul MCP, urmăritorul sesiunilor de agenți, timer-ul de
   adormire, firele de măsurare ale terminalului, instalările care rulează, aserțiunea de energie.
   Firele lui, numite în `ModuleThreads`, trebuie să se fi oprit când `deactivate` se întoarce.
3. **`modules::reload(selection)`**: oprește modulele scoase, activează modulele noi, face un
   `LanguageSupport` nou și îl dă fiecărei ferestre (`Workbench::replace_support`). Fereastra își
   refăcea ce a derivat (ferestre de unelte, comenzi, meniuri, lista de view-uri). Un tab al cărui
   view a dispărut întreabă dacă are ceva nesalvat, apoi se închide, sau rămâne ca text, dacă e un
   fișier.
4. **Butonul din Setări → Module** cheamă `reload`. „La următoarea pornire” rămâne doar pentru
   un modul care o cere (`ModuleInfo::restart_only`: un tip de randare, motorul web).
5. **Testul de scoatere la rulare:** pornește tot, oprește fiecare modul pe rând și verifică că nu i-a
   rămas nimic (comenzi, meniuri, ferestre de unelte, fire, texte), apoi îl pornește înapoi.

**Făcut (treapta 1, primul registru: sursele profiler-ului):**
- `contracts::profiling` nu mai are `static`: `by_owner` păstrează sursele unei încărcări, una
  pe proprietar;
- încărcarea le ține în `LanguageSupport::profile_sources`;
- fereastra le dă mai departe prin gazda pe care profiler-ul o avea deja
  (`ResourceSource::profile_sources`, implicit niciuna; `AppResources` le ia la construire,
  printr-un `ResourceParts`).

Recorder-ul nu numește niciun modul și nu citește nimic global. Testul aplicației face două
încărcări, a doua fără clientul HTTP, care are o sursă: a doua nu are sursa lui, iar celelalte
rămân. Aceasta e rețeta pentru celelalte registre: câmpul în `LanguageSupport`, cititorul îl
primește prin gazda sau datele pe care le are deja, testul cu două încărcări.

**Făcut (al doilea registru: furnizorii panoului Services), cu un mecanism comun:**
`contracts::loaded::Loaded` ține contribuțiile unei încărcări după tip (`keep::<T>`,
`all::<T>()`, goală pentru un tip neadus de nimeni). Încărcarea o face o dată
(`LanguageSupport::loaded`), iar fereastra o dă fiecărui panou și fiecărui view peste editor pe
care îl face (`LoadedData`, prin `set_data`, lângă `ResourceData`).

Panoul Services nu mai citește `ui_components::services::providers()`: își ia furnizorii din
`LoadedData`. Static-ul a dispărut; în locul lui, `by_order` păstrează unul pe id, în ordinea lor.
Snapshot-ul care arată un furnizor de probă i-l dă la fel, printr-un `LoadedData`, nu
înregistrându-l global. Testul cu două încărcări, a doua fără clientul HTTP, a fost adăugat ca și
la profiler.

**Făcut (al treilea registru: panourile peste un rezultat):** și view-urile din tab-uri primesc
acum `LoadedData`, odată cu mărimile proiectului (`give_sizes`, chemat pentru fiecare view
făcut). Cine ține alte view-uri îl dă mai departe, cum dădea mărimile: panoul Services, tab-ul
de rezultate al consolei. `PaneHost::new` primește panourile oferite de la view-ul care îl ține:
rezultatul unei console, tabelul unui explorer. Static-ul a dispărut; `by_id` păstrează câte unul
pe id. Testul cu două încărcări, a doua fără grafice, a fost adăugat.

**Făcut (al patrulea: widget-urile ecranelor calme):** semnul aplicației intră în listă alături
de widget-urile modulelor (`screen_mark::widget`), iar `by_order` păstrează câte unul pe id, în
ordinea lor. View-ul modului Relax își ia lista din `LoadedData`;
`ScreenWidgets::open_from(offered, …)` e acum singura cale. Testul cu două încărcări (fără
Task Manager) verifică și că semnul aplicației rămâne.

**Registrele rămase, după cine le citește și cine le umple** (citite în cod, după primele patru):

1. **Citite în adâncul domeniului**, din cod fără view și fără gazdă: mediul limbajelor
   (`code_intelligence::env`: secțiunile, citirile, ordinea), apelurile (`calls`), datele
   serverelor de limbaj (`servers::register_data`), stilurile de cod (`code_style`), decorațiile
   liniilor (`decorations`). Le citesc motoarele limbajelor chiar în timpul unei completări sau al
   unei formatări. Ar trebui să treacă în `LanguageSupport` (cum sunt deja limbajele și
   gramaticile) și să ajungă la motor prin `Project` sau prin contextul cererii. Fiecare cere
   schimbarea semnăturilor până la cititor.
2. **Citite de firele unui modul:** uneltele MCP (le citește serverul MCP, pe firul lui) și
   agenții (îi citesc urmăritorul sesiunilor, panoul și chat-ul). Calea e ca `ModuleContext` să
   primească `Loaded` după încărcare, pentru că modulul își face firele la `activate`.
3. **Umplute la rulare de un modul, nu doar la încărcare:** driverele de baze de date și
   editoarele lor de valori (driverele externe instalate le adaugă când se instalează), folderele
   de dependențe găsite (`kernel::paths`, deja pe proprietar de la 102e), catalogul de extractoare.
   Pentru ele, `Loaded` nu se potrivește: sunt starea unui modul. Rămân registre, dar fiecare
   intrare știe al cui modul e, iar `deactivate` (treapta 2) scoate tot ce a pus modulul.
4. **Tabelele aplicației:** comenzile, meniurile, tastele presetărilor
   (`crate::commands::set_*`, `crate::keymaps::set_*`). Sunt ale `app`, se refac din
   `LanguageSupport` la treapta 3 (`reload`) și nu se mută.

Ordinea: grupa 2, apoi grupa 3 împreună cu `deactivate`, apoi grupa 1 (cea mai adâncă).

**Făcut (grupa 2, primul: uneltele MCP):**
- `Loaded` a trecut în `extensions`, crate-ul modulelor; `contracts` îl reexportă.
- `Module` are o metodă nouă, `joined(&Arc<Loaded>)` (implicit: nimic). Aplicația o cheamă o
  dată pe încărcare, după ce au contribuit toate modulele, doar pentru cele active
  (`ModuleRegistry::joined`).
- Modulul serverului MCP ține încărcarea în instanța lui (`McpModule { joined }`, după modelul de
  la 102e). Setările lui o primesc la `activate`.
- Pornit, serverul primește lista de unelte (`server::start(port, token, tools)`). Handler-ul
  ei și apelurile caută unealta în lista aceea, nu într-un `static`. `mcp::by_name` păstrează
  câte una pe nume.

Teste: `joined` ajunge doar la modulele active (un modul scos din selecție nici nu dă, nici nu
aude nimic), iar serverul vede uneltele încărcării abia după ce a fost anunțat.
Grupa 4 vine la treapta 3.

**Făcut (grupa 2, al doilea: agenții):** `agents` nu mai are `static`. `by_id` și
`planned(planned, providers)` păstrează listele unei încărcări, iar `detect_all(providers)` caută
agenții pe care îi primește. Cine îi citește:
- panoul sesiunilor și chat-ul: din `LoadedData`;
- butonul panoului (`available`) și serverul MCP (configurarea agenților, rândul din setări):
  din `joined` (`SessionsModule { joined }`, `McpModule` și-l avea deja);
- aplicația, la căutarea de la pornire: din lista încărcării.

Urmăritorul sesiunilor e un fir comun tuturor ferestrelor. El nu mai caută deloc agentul:
fiecare sesiune urmărită ține agentul cu care i-a fost pornit tab-ul (`follow::Agent`, comparat
după id), iar listarea, redenumirea și reluarea se fac prin el. Testul cu încărcări scoate pe rând
fiecare modul activ până găsește unul fără care lipsește un agent, apoi verifică că restul a rămas
neschimbat.

**De făcut bine (cerut 2026-11-30): încărcarea nu numește ce nu folosește ea.**

*Problema.* `app/src/modules.rs` are câte un bloc pentru fiecare tip de contribuție: agenții (și
cei planificați), uneltele MCP, furnizorii Services, panourile de rezultate, widget-urile
ecranelor calme, sursele profiler-ului. Așa era și cu registrele globale (`agents::register(…)`),
iar primii pași de la 102f au păstrat forma și au schimbat doar destinația. Aplicația tot
cunoaște fiecare tip, iar un tip nou de contribuție cere o linie nouă în `app`. Mai mult, căutarea
agenților instalați la pornire (`agents::detect_all`) e logica agenților, scrisă în aplicație.
Asta contrazice regula: aplicația doar leagă, modulele nu se cunosc, nimic generic nu numește un
modul.

*Cum se face:*
1. **`Loaded` din tot ce rămâne.** Contribuțiile sunt deja ținute după tip (`Contributions`).
   Aplicația ia tipurile pe care le folosește ea: limbajele, gramaticile, ferestrele de unelte,
   comenzile, meniurile, ce intră în `LanguageSupport`. Restul devine `Loaded` întreg
   (`Loaded::from(contributions)`), fără nicio linie pe tip. `Loaded::all::<T>()` le găsește după
   tip ca până acum.
2. **Regulile unui tip sunt ale cititorului sau ale contractului, nu ale aplicației:**
   - câte unul pe id (`by_id`, `by_name`, `by_owner`);
   - ordinea furnizorilor Services și a widget-urilor (`by_order`);
   - agenții planificați fără furnizor (`agents::planned`).

   Le aplică cel care citește lista: panoul, serverul MCP, recorder-ul. Funcțiile rămân în
   crate-ul contractului.
3. **Ce face un tip la pornire e al modulului lui.** Căutarea agenților instalați o face modulul
   sesiunilor, pe un worker, la `joined`, pentru lista pe care o primește.
4. **Ce contribuie aplicația însăși** (semnul ei pe ecranele calme) intră ca o contribuție
   oarecare, adăugată în `Loaded` înainte de a-l închide, nu printr-o linie specială pentru tipul
   ei.
5. **Sursele profiler-ului** trec și ele prin `Loaded`: recorder-ul le ia din `LoadedData`, ca
   celelalte. `LanguageSupport::profile_sources` și `ResourceSource::profile_sources` dispar.
6. **Regula scrisă** în `.claude/rules/modules.md`: încărcarea aplicației nu numește tipurile de
   contribuții pe care nu le folosește ea. Un tip nou de contribuție nu atinge `app`.
7. **Verificat:** un test (sau `check-deps`) arată că `app/src/modules.rs` nu numește crate-urile
   contractelor modulelor (`agents::`, `mcp::`, `services::`, `result_pane::`,
   `screen_widgets::`, `profiling::`).

*Măsura:* în `modules.rs` nu mai rămâne nicio mențiune a agenților, MCP, Services, panourilor sau
widget-urilor; un modul cu un tip nou de contribuție se adaugă fără nicio linie în `app`.

*Făcut:* toate cele 7 puncte.
- `Loaded` se face din ce rămâne (`Loaded::from(contributions)`) și ține și modulul fiecărei
  contribuții. Aplicația își adaugă semnul pe ecranele calme cu `add`, sub id-ul ei
  (`screen_mark::OWNER`).
- Regulile tipurilor (`by_id`, `by_name`, `by_order`, `by_owner`, `planned`) le aplică cititorii:
  panoul Services, Relax, consola și explorer-ul, serverul MCP, modulul și panoul sesiunilor,
  chat-ul, recorder-ul.
- Recorder-ul își ia sursele din `LoadedData`. `LanguageSupport::profile_sources`,
  `ResourceSource::profile_sources` și câmpul lor din `AppResources` au dispărut.
- Căutarea agenților instalați e acum a modulelor lor (Claude, Cline), pe un worker, la
  activare; `agents::detect_all` a dispărut.
- Regula e scrisă în `.claude/rules/modules.md`. Un test al aplicației
  (`the_load_names_no_kind_it_does_not_use`) pică dacă `modules.rs` numește contractele
  modulelor.

*Făcut și „fiecare tip spune dacă se vede”:* lista din `hide_contributions` a dispărut.
- Fiecare tip care arată ceva al modulului lui (un buton, un rând, o tastă, un semn) se
  declară lângă definiția lui cu `extensions::shows!(Tip)`. Sunt 18 tipuri, în `ui-components`,
  `workbench-model`, `command-model` și `contracts`.
- `Contributions::drop_shown` scoate tipurile declarate ale unui modul ascuns, aplicația
  nenumind niciunul. Lista e adunată la legare (`linkme`, ca textele modulelor).
- Un tip nou de contribuție vizibilă se declară lângă el. Nu mai e o listă în `app` de ținut
  la zi.
- Testul de integrare din `extensions` (`tests/it/`) verifică că un tip declarat al unui modul
  ascuns pleacă, iar unul nedeclarat rămâne. Testul de gardă al aplicației interzice acum și
  `result_pane::`.

**Design pentru grupa 3 (scris 2026-11-30, înainte de cod): și ea trece prin `Loaded`, nu prin
registre cu proprietar.** Am scris mai sus că driverele, editoarele de valori și extractoarele
rămân registre ale căror intrări știu al cui modul sunt. Regula nouă (încărcarea nu numește ce
nu folosește) schimbă asta: azi aplicația le înregistrează numindu-le
(`database::drivers::register`, `value_editor::register`, `extractors::catalog().register`), deci
trebuie scoase de acolo oricum. Odată scoase, nu mai rămâne nimic global de golit la
`deactivate`: o încărcare nouă fără modul nu le mai are.

1. **Driverele.** `database::drivers` devine o valoare, `Drivers` (driverele, fișierele pe care
   le deschid, sursele lor), făcută din `Loaded` de cine o citește:
   - modulul explorer ține încărcarea, ca serverul MCP (`joined`), și o dă furnizorilor lui
     de view-uri, serviciului sesiunilor și ferestrei;
   - consola, la fel;
   - funcțiile libere de azi (`engine_icon`, meniurile, lista surselor, `for_file`) primesc
     `&Drivers`.

   Driverele externe nu se mai adaugă într-un registru global la prima cerere. Modulul lor
   contribuie o sursă (`Arc<dyn DriverSource>`) care le găsește la prima cerere și le ține
   minte. Snapshot-urile își dau driverele de probă tot printr-un `Loaded`.
2. **Editoarele de valori.** Grila (`DataGrid`) nu mai citește un `static`: primește editoarele
   de la view-ul ei (`set_value_editors`), pe cele încorporate plus cele din `Loaded`. View-urile
   cu grile editabile le iau din `LoadedData`. Editoarele driverelor externe vin din sursa lor
   de drivere.
3. **Extractoarele** (copiere și export ca CSV, JSON, SQL…). Catalogul ține și extractoarele
   proiectului (ale utilizatorului), așa că rămâne al proiectului. Cele contribuite de module
   vin în grilă tot din `Loaded`, ca editoarele, iar catalogul le primește la construire.
4. **Folderele de dependențe** (`kernel::paths`, citite de `kernel::in_dependencies` peste tot)
   țin de grupa 1 (citite în adânc) și se fac acolo.

Testul pentru fiecare: două încărcări, a doua fără modulul care dă un driver sau un editor, iar
testul de gardă al aplicației interzice apoi și `drivers::`, `value_editor::`, `extractors::`.
Ordinea: driverele (cel mai multe locuri, dar toate în modulele de baze de date), apoi
editoarele și extractoarele (amândouă în grilă, într-un singur pas). La final, treapta 2
(`deactivate`) rămâne doar pentru serviciile unice ale proceselor (serverul MCP, urmăritorul
sesiunilor, timer-ul de adormire, firele terminalului).

**Făcut (grupa 3, primul pas: driverele):**
- `database::drivers` nu mai are `static`. `Drivers` e o valoare: driverele modulelor, fișierele
  pe care le deschid și sursele lor, făcută din `Loaded` (`Drivers::of`). Câte unul pe id, iar
  un driver găsit la rulare nu ia niciodată locul unuia al modulelor.
- Modulul explorer ține încărcarea (`joined`). Fiecare `Sessions` de proiect primește driverele
  de la serviciul care o face (`set_load_drivers`); fereastra, meniul `+`, modalul surselor,
  iconul unui driver și numele lui le iau de acolo. Furnizorul fișierelor de date le ia din
  modul, iar view-ul unui fișier deschis în afara unui proiect din `LoadedData`.
- Consola nu mai caută driverul: `SourceBrief` îi aduce numele (`driver_name`).
- Driverele externe vin dintr-o `DriverSource` contribuită de modulul lor, care citește
  manifestele la prima cerere și le ține minte; `register_discovery` a dispărut.
- Snapshot-urile își fac bazele cu SQLite-ul încărcării și își dau driverele inventate
  sesiunilor proiectului.
- Testele explorer-ului (vreo 30 de locuri) dau driverele sesiunilor lor în loc de un registru
  global. Testul aplicației face două încărcări (fără SQLite: nici driverul, nici fișierele
  lui), iar cel de gardă interzice `drivers::`.

**Făcut (grupa 3, al doilea pas: editoarele de valori și extractoarele):**
- `value_editor` nu mai are `static`. `ValueEditors` ține editoarele contribuite (câte unul pe
  id) și sursele care găsesc altele la rulare (`ValueEditorSource`, întrebate abia când se
  editează o celulă). Grila îl primește de la view-ul ei (`set_value_editors`): explorer-ul
  și rezultatul consolei îl iau din `LoadedData`.
- Modulul driverelor externe contribuie aceeași sursă (`Installed`) și ca sursă de drivere, și
  ca sursă de editoare: manifestele se citesc o dată, la prima cerere a oricăreia.
- Catalogul extractoarelor rămâne al aplicației, pentru că ține alegerile utilizatorului, iar
  șabloanele și formatele lui le dă deja modulul de extractoare. Extractoarele contribuite i le
  dă tot modulul, la `joined` (`set_contributed`, cu înlocuire); aplicația nu le mai numește.
  Azi nu contribuie niciun modul, dar punctul de extensie rămâne.
- Testul de gardă interzice `value_editor::` și `extractors::`.

**Făcut (grupa 1, primii doi):**
- **Datele serverelor de limbaj** (`servers::register_data` a dispărut). Modulul LSP le ia
  din încărcare la `joined` (`catalog::use_data`) și citește catalogul din nou doar dacă s-au
  schimbat. Catalogul rămâne al procesului: serverele sunt aceleași pentru toate ferestrele și
  catalogul citește și fișierul utilizatorului.
- **Decorațiile temelor** (`decorations::register` și `provider()` au dispărut). Aplicația le
  folosește ea însăși (din `LanguageSupport`) și le pune și în `Loaded`, fiecare sub modulul ei.
  Studio-ul temelor le ia de acolo (`LoadedData`).

**Design pentru restul grupei 1 (scris înainte de cod):**
- **Stilurile de cod** (`code_style::register` / `for_extension`). Le citește `draw_code`,
  colorarea de cod fără parser, chemată din vreo 15 view-uri (consola, clientul HTTP, Markdown,
  jurnalul, hover-ul). Ele vin din `LanguageIntelligence::code_style`, pe care aplicația le are
  deja. Propunere: o valoare `CodeStyles` (stilurile încărcării, după extensie), pusă de aplicație
  în `Loaded`. `CodeLine` și `runs` o primesc ca referință, iar fiecare view o ia din
  `LoadedData`, ca editoarele de valori. Hover-ul aplicației o ia din `LanguageSupport`.
- **Mediul limbajelor** (`code_intelligence::env`: secțiunile, citirile, ordinea), citit de
  modulul dotenv, contribuit de Laravel, Symfony, Bash, Dockerfile, JavaScript. Dotenv ține
  încărcarea în instanța lui (`joined`), iar obiectele lui (inteligența, serviciul,
  navigarea) o primesc la `activate`, ca serverul MCP.
- **Apelurile** (`code_intelligence::calls`), citite de deducția de tipuri a PHP, contribuite
  de Symfony: la fel, prin `joined` în modulul PHP, date inteligenței lui.
- **Folderele de dependențe** (`kernel::paths::register`), citite de `kernel::in_dependencies`
  peste tot (indexarea, căutarea, arborele) și de serverul de limbaj din linia de comandă.
  E nucleul (`kernel`), nu un modul, și e al procesului. Propunere: rămâne în `kernel`, dar o
  umple modulul care le adună (indexarea), la `joined`, nu aplicația. Ce înseamnă „dependență”
  e o regulă a proiectului, nu a ferestrei.

**Făcut (restul grupei 1):**
- **Mediul limbajelor:** registrul din `code_intelligence::env` a dispărut. Modulul dotenv ține
  încărcarea (`Joined`: secțiunile, citirile pe limbaj, ordinile de încărcare), iar inteligența,
  plierile, navigarea, redenumirea, serviciul și catalogul fiecărui proiect o primesc la
  `activate`. `DocumentAssist::languages` ia acum lista din instanță (`&[&'static str]`, legată de
  `self`), deci navigarea nu mai are nevoie de un `static`. Testele își fac o încărcare a lor
  (`fixture::joined`).
- **Apelurile:** `calls::class_argument(calls, …)` caută într-o listă primită. Modulul PHP ține
  încărcarea, iar `PhpIntelligence` dă regulile deducției de tipuri (`Infer::with_calls`) și
  verificărilor. Serverul de limbaj din linia de comandă face și el `joined`, deci acum are și
  apelurile Symfony, pe care înainte nu le avea deloc.
- **Folderele de dependențe** și **stilurile de cod:** le citesc locuri fără context
  (`kernel::in_dependencies`, `draw_code`, chemate din 144 de contexte de desen), așa că rămân
  tabele ale procesului. Le declară însă fiecare modul care le cunoaște, sub id-ul lui, la
  activare (`paths::register_by`, `code_style::register_by`), cu `forget(modul)` pentru
  dezactivare. Aplicația și serverul de limbaj nu le mai înregistrează. `register(…)` fără
  proprietar rămâne pentru teste.

Testul de gardă interzice acum și `env::register`, `calls::register`, `code_style::register`,
`paths::register`. Grupa 1 e gata: `app/src/modules.rs` nu mai umple niciun registru global al
modulelor. Treapta 2 (`deactivate`) va chema `forget` pentru folderele și stilurile unui modul.

Grupa 3 e gata. Din 102f rămân: grupa 1 (registrele citite în adâncul motoarelor de limbaj:
mediul limbajelor, apelurile, datele serverelor, stilurile de cod, decorațiile, folderele de
dependențe), treapta 2 (`deactivate` pentru serviciile unice), treapta 3 (reîncărcarea), treapta 4
(butonul din Setări) și treapta 5 (testul la rulare).

**Făcut (treptele 2, 4, 5; treapta 3 aleasă altfel):**
- **Treapta 2, `Module::deactivate`** (implicit: nimic) și `ModuleRegistry::deactivate(ids)`, în
  ordinea inversă a înregistrării. Îl implementează ce are ceva al întregului proces:
  - serverul MCP: se oprește;
  - urmăritorul sesiunilor: uită tot, iar firul lui se termină singur;
  - limbajele și framework-urile cu foldere de dependențe sau stil de cod:
    `paths::forget`, `code_style::forget`.

  Timer-ul de adormire și firele de măsurare ale terminalului se opresc singure când nu mai
  au ferestre sau proiecte de urmărit, așa că n-au nevoie de el.
- **Treapta 3, aleasă altfel.** O reîncărcare în proces ar trebui să refacă tot ce își face o
  fereastră din `LanguageSupport` la construire: ferestrele de unelte, comenzile, meniurile,
  view-urile, tabelele aplicației (`crate::commands::set_*`), plus toate tab-urile deschise. O
  derivare uitată lasă un buton fără partener, iar asta nu se vede în teste, doar în aplicație.
  De aceea, „se aplică imediat” e făcut cu repornirea pe care o are deja actualizarea:
  `AppRequest::RestartToApply` închide ca Quit (întreabă de ce e nesalvat și de ce rulează) și
  pornește aplicația din nou, redeschizând sesiunea (`self_update::install::relaunch`,
  `updating::Restart::{Update, Again}`). Tot ce e al încărcării se face din nou, fără nimic
  derivat de ținut la zi.
- **Treapta 4:** pe pagina Setări → Module apare butonul „Repornește acum” când un modul așteaptă
  pornirea (`ModuleRow::waits_for_a_start`, `SettingsAction::ApplyModules`). Testul: aplicarea
  închide ca Quit, iar aplicația ține o pornire din nou fără nimic de pus în loc.
- **Treapta 5:** testul aplicației scoate pe rând fiecare modul activ. O încărcare fără el nu are
  nicio contribuție a lui (`Loaded::has_module`, contribuțiile își știu modulul). Oprite,
  folderele Zig și stilul SQL pleacă din tabelele procesului (`paths::owners`,
  `code_style::owners`), iar pornite din nou se întorc.

**Lăsat:** reîncărcarea în proces, fără repornire. Totul e pregătit: contribuțiile sunt ale
încărcării, `joined` dă încărcarea modulelor, iar `deactivate` le oprește ce au al procesului.
Lipsește `Workbench::replace_support`, care să refacă ce derivă o fereastră, cu un test care
compară o fereastră reîncărcată cu una nouă. Se face doar dacă repornirea se dovedește prea
lentă sau prea bruscă.

**Făcut (treapta 3, reîncărcarea în proces, 2026-11-30):** „Aplică acum” nu mai repornește
procesul. Riscul de mai sus (o derivare uitată) e ocolit altfel decât prin
`Workbench::replace_support`: nicio fereastră nu e reparată pe bucăți, fiecare e făcută din nou,
ca la pornire.
- `AppRequest::ReloadModules` închide ca Quit (întreabă de ce e nesalvat și de ce rulează), iar
  `AppWindows` (`windows/reloading.rs`), în loc să iasă, lasă aplicațiile ferestrelor (cu
  proiectele și ce rula în ele), dar ține ferestrele sistemului.
- `ModuleManager::stop` oprește modulele încărcării vechi (`deactivate`, o singură dată) și
  firul ei de eliberare (ține managerul doar slab).
- `crate::reload` face încărcarea nouă pe firul `module-loader`, cu temele ei; cât vine,
  ferestrele nu primesc input.
- Când vine: `reload::settle` (gramaticile pentru codul din afara documentelor, nivelurile
  limbajelor), `Shared::take_load` (temele, gramaticile), `manager.start()`; apoi fiecare
  fereastră primește o aplicație nouă din ea, meniul ei nou, și își redeschide proiectul cu
  tab-urile (`open_initial_paths`, ca la pornire).
- O încărcare care pică închide aplicația ca Quit (sesiunea rămâne).
- Pe pagina Setări → Module, textele spun „Neaplicat încă” și „Aplică acum”.
- Măsurat: o încărcare durează sub 0,1 s (în teste, debug: două încărcări și pornirea
  procesului de test, 0,21 s), deci ferestrele stau goale doar o clipă.
- Testele: încărcarea refăcută după oprire are aceleași ferestre de unelte, limbaje, viewer-e
  și module ca una nouă, iar ce țin modulele pentru proces revine; oprirea lasă modulele o
  singură dată; `Reloading` spune când a venit încărcarea; `AppWindows` oprește încărcarea veche
  și o pune pe cea nouă.

**Lăsat:** testul cu ferestre de sistem adevărate. Un `EditorApp` cu fereastră pornește GPU-ul,
deci se verifică în aplicație, nu în teste.

**Făcut după:** întrebarea despre ce rulează spune acum că se aplică o schimbare
(`Closing::Restart`: „Aplicarea schimbării îl oprește”, „Oprește și continuă”), nu că aplicația
iese (`EditorApp::quit_as`). Testul: aplicarea cu ceva care rulează întreabă așa, iar Stop
merge mai departe la închidere.

**Riscul principal** e treapta 3: tot ce o fereastră derivă din `LanguageSupport` trebuie refăcut,
iar o derivare uitată lasă un buton fără partener. Testul de la treapta 5 e plasa pentru asta.

### 102g — Contracte mici în loc de interfețe uriașe

**Azi:** `Viewer` are 98 de metode, `WorkbenchHost` cu capabilitățile lui ~109. Majoritatea au
implementări implicite, deci nu doare la scriere, dar:
- un view nu poate spune ce **nu** face (o metodă implicită care întoarce `None` arată la fel ca
  una care chiar răspunde `None`); aplicația le întreabă pe toate, la fiecare cadru, pe fiecare
  view;
- o schimbare în `Viewer` recompilează toate cele 48 + 17 de crate-uri care îl implementează;
- adormirea, pagina web, bara de jos, starea salvată sunt capabilități, nu metode ale oricărui
  view.

**Propunere:**
- `Viewer` păstrează miezul (desen, input, titlu, poll, salvare); capabilitățile devin trăsături
  separate, cerute prin `fn part(&self) -> Parts<'_>` (o structură de `Option<&dyn …>`: `web`,
  `sleep`, `footer`, `toolbar`, `find`, `menu`), ca `WorkbenchHost`, care a făcut deja pasul cu
  `ViewHost`, `EditorHost`, `RefactoringHost`.
- Aplicația întreabă doar capabilitățile pe care un view spune că le are (o dată pe view, nu pe
  cadru).
- Se face pe rând, câte o capabilitate pe pas, cu metodele vechi lăsate ca implicite care
  deleagă, până nu le mai folosește nimeni.

**Măsura:** `Viewer` sub 40 de metode; aplicația nu mai cheamă pe cadru metode pe care view-ul nu
le are (măsurat cu `kernel::probe`).

**Făcut (primele trei capabilități):** `ui_components::capabilities`, cu pagina ei în ghidul UI:
- `BesideText` (5 metode): view-ul arătat lângă textul fișierului (preview-ul Markdown, grila
  unui CSV);
- `WebView` (3): pagina web pe care o arată (draw.io, răspunsul, preview-ul, editorul și colecția
  clientului HTTP);
- `ModalView` (8): ce cere ramei de modal (mărimea, iconul, footer-ul desenat de el, butoanele,
  starea), în 20 de dialoguri; `as_modal()` pe `dyn Viewer` dă valorile ramei unde view-ul nu
  spune nimic.

`Viewer` le cere prin `beside_text`, `web`, `modal` (`None`: nu le are). Metodele s-au mutat cu un
script din fiecare `impl Viewer` într-un `impl` al capabilității; în fișierele lungi, acel `impl`
stă într-un submodul (`history_view/modal.rs`), ca limita de la 102k să nu fie depășită.
`Viewer`: de la **98 la 83** de metode. `accent` și `may_close` rămân în `Viewer`: le folosesc și
taburile, și barele.

**Lăsat:** ținta „sub 40”. Grupurile următoare, cu aceeași rețetă:
- tabul (`tab_menu`, `tab_icon`, `live_title`, `subtitle`, `renamable`, `rename`, `closable`,
  `closed`, `lockable`, `set_locked`, `restorable`, `panel_key`, `memento`: ~13);
- editarea de text (`wants_text`, `text_input`, `edit_key`…, `paste`, selecția: ~9);
- fișierul (`reads_file`, `file_changed`, `set_unsaved`, `moved`, `is_dirty`, `save`, `crumbs`:
  ~7).
Ele ating zeci de view-uri fiecare. Măsurătoarea apelurilor pe cadru rămâne și ea pentru atunci.

**Făcut (încă trei):**
- `InTab` (`tab_menu`, `renamable`, `tab_icon`, `live_title`): ce spune un view despre tabul lui
  (terminalul, draw.io, conversația cu agentul);
- `Lockable` (`lockable`, `set_locked`): editorul de diagrame;
- `ReadsFile` (`reads_file`, `set_unsaved`): grila unui CSV, care își citește singură fișierul.

Pe `dyn Viewer` stau metode cu aceleași nume (`tab_icon()`, `reads_file()`, `tell_unsaved()`…), care
întorc valorile implicite când view-ul nu are capabilitatea. Așa apelurile aplicației rămân scurte,
iar fișierele ei lungi nu cresc. Unde un `impl` nou ar fi crescut un fișier lung, a mers într-un
submodul (`view/tab.rs`, `view/lock.rs`); pentru `agent-chat` a ieșit și mostra de conversație a
snapshot-urilor (`view/sample.rs`).

`Viewer`: **80** de metode. Fiecare capabilitate scoate metodele ei, dar adaugă unul sau doi
accesori (`in_tab`, `lock` / `lock_mut`…), deci câștigul la număr e mic. Câștigul real e altul: o
metodă a unei capabilități nu mai e o metodă pe care o au toate view-urile.

**Făcut (editarea de text):** `TextEditing` (`takes_keyboard`, `key_press`, `wants_text`,
`field_takes_lines`, `text_input`, `edit_key`, `edit_key_with`, `paste`), cerută prin
`text_editing` / `text_editing_mut`. Metodele s-au mutat cu același script din 64 de view-uri,
inclusiv cele din teste. Pe `dyn Viewer` (acum `impl dyn Viewer + '_`, ca să meargă și pe un view
împrumutat, cum îl ține `control::Embedded`) stau metode cu aceleași nume, care întorc `false`
unde view-ul nu are capabilitatea. Așa apelurile aplicației și ale gazdelor de view-uri nu s-au
schimbat. Comportamentul rămâne același: un view fără capabilitate răspundea oricum `false` la
toate. Unde un view își cheamă singur metodele (sau un test le cheamă), s-a adăugat
`use ui_components::TextEditing`. `Viewer`: de la **80 la 74** de metode.

**Lăsat:**
- Selecția (`selected_text`, `select_all`, `clear_selection`) rămâne în `Viewer`. O au și
  view-urile care doar se citesc (orice `ReadText`), deci nu e a editării. Poate deveni
  capabilitatea ei, dar câștigul e mic.
- Grupul tabului (`subtitle`, `rename`, `closable`, `closed`, `restorable`, `panel_key`,
  `memento`) și al fișierului (`file_changed`, `moved`, `is_dirty`, `save`, `crumbs`).
- Ținta „sub 40” și măsurătoarea pe cadru.

**Făcut (2026-12-01): `Viewer` are 39 de metode** (de la 74). Ce face doar o parte din view-uri
a devenit capabilitatea lui, cu metode de același nume pe `dyn Viewer` care răspund ca vechile
implicite, deci apelurile aplicației și ale gazdelor de view-uri nu s-au schimbat:
- `InTab` (și `in_tab_mut`) ia tot ce ține de tab: rândurile meniului, redenumirea, închiderea
  și „s-a terminat singur”, redeschiderea (cheia, memento-ul), breadcrumb-ul, accentul, ce
  primește o oglindă, rândul din bara de stare, felul view-ului pentru tastele acțiunilor;
- `ModalView` (și `modal_mut`) ia subtitlul, tastele din footer, dacă × îl poate închide, dacă
  acoperă fereastra, dacă ia rotița;
- `FileView` (nou, cu `ReadsFile` unit în el): textul dat, deschiderea singur, mutarea și
  schimbarea fișierului, nesalvatul, salvarea, previzualizarea care își citește fișierul;
- `Upkeep` (nou): memoria și eliberarea ei, lucrul în curs, animațiile și cadrele lor, ce ia
  nevăzut;
- `Placed` (nou): arătat sau ascuns, activ, fereastra cu tastatura, opțiunile textului;
- `Zoomable` (nou), `Selecting` (nou: selecția, Copy, ⌘A), `Pointing` (nou: cursorul,
  tooltip-urile, apăsarea cu modificatori, link-urile sub ⌘ / Ctrl).

Mutarea s-a făcut cu un script, pe toate view-urile (și cele din teste); unde un view avea deja
o implementare a capabilității în alt fișier, metodele s-au unit în ea. Impl-urile noi care au
dus un fișier peste 800 de linii stau în copilul lui `capabilities.rs`; `ui-components` are
`capabilities/{mod, answers}.rs`. Ghidul UI (`docs/ui/components/capabilities.md`) și regulile
spun noile nume.

### 102h — Contractele stau grupate pe domeniu

**Azi:** `contracts` are 337 de linii în 7 fișiere, iar `workbench-model` 5 598 în 32 de fișiere:
acesta din urmă amestecă ce e al ferestrei (gazda, tab-urile) cu contracte de domeniu (resurse,
indicii, meniuri, formatare, rulare, setări, prezență). Regula spune „contractele în `contracts`
sau `workbench-model`, pe domenii”, dar nimic nu spune unde merge unul nou, și ajung în
`workbench-model` din obișnuință.

**Propunere:**
- `workbench-model` rămâne gazda și view-urile: `host`, capabilitățile, `presence`, `PerProject`,
  bus-ul proiectului.
- Restul se împarte pe domeniu, în `contracts` (cu module pe domeniu: `menus`, `resources`,
  `hints`, `settings`, `running`, `formatting`, `sleep`, `terminal`, `agents`), reexportate din
  `workbench-model` cât timp mai sunt folosite.
- O regulă scrisă în `.claude/rules/modules.md`: unde merge un contract nou (un tabel scurt).

**Măsura:** `workbench-model` sub 2 500 de linii; un modul care cere doar un contract de domeniu
nu mai depinde de `workbench-model`.

**Făcut:** cele 13 fișiere din `workbench-model` care nu depindeau de restul lui au trecut în
`contracts` (`git mv`, cu testele lor): resursele și munca în curs, notificările, indiciile,
diagnosticele, emfaza regiunilor, sesiunea salvată și mărimile, acțiunile de inactivitate, semnele
din bara de stare, ferestrele, ascunderea, nuanța tabului. `workbench-model` le reexportă
(`pub use contracts::{…}`), deci toate căile de azi merg; `contracts` a primit `command-model` și
`settings-model`. `workbench-model`: de la **5 990 la 3 064** de linii. Listele `check-deps` au
căile noi.

**Lăsat:**
- `settings_page` și `menus` cer gazda (o întrebare răspunsă „da” rulează pe `WorkbenchHost`), deci
  rămân lângă ea; ținta „sub 2 500” nu e atinsă. Ar ieși numai dacă întrebarea ar purta o comandă,
  nu o funcție pe gazdă, ceea ce ar schimba contractul pentru toate modulele;
- `decorations` rămâne: `contracts` are deja un `decorations` (cererile de decorații ale editorului),
  cu alt înțeles;
- modulele încă importă aceste tipuri prin `workbench_model::…`; trecerea lor pe `contracts::…` se
  face când un modul are nevoie doar de un contract de domeniu.

### 102i — Grupurile de module, regândite

**Azi:** `modules/tools` are 18 module foarte diferite: trei de diagrame (`diagram-editor`,
`diagram-files`, `diagram-web`, plus `insight/diagrams` în alt grup), clientul HTTP, terminalul,
serverele de limbaj, Task Manager, profilerul, adormirea, `keep-awake`, `relax`, `focus`,
actualizările, instalarea motorului web, log-ul, comparația, serviciile, munca în curs. La fel,
`domain/tools` (6) și `infra/system` (14, din care 5 ale motorului web).

**Propunere** (doar mutări de foldere, crate-urile își păstrează numele):

| Grup nou | Ce intră |
|---|---|
| `modules/diagrams` | `diagram-editor`, `diagram-files`, `diagram-web`, `insight/diagrams`, `database/diagram` rămâne la bază |
| `modules/system` | `task-manager`, `profiler`, `sleep`, `keep-awake`, `relax`, `focus`, `running-work`, `updates`, `log-viewer` |
| `modules/web` | `web-engine-install` (și ce vine la 99) |
| `modules/http` | `http-client` |
| `modules/terminal` | `terminal` |
| `modules/code` | `lsp`, `services` (dacă rămâne despre serverele proiectului), `compare` la `editing` |
| `infra/web` | `web-engine`, `web-engine-protocol`, `web-host-core`, `web-pages` |
| `domain/diagrams`, `domain/system` | `diagram-model`, `diagram-text` / `power`, `profiling`, `app-updates` |

Regula de grup trecută în `.claude/rules/code.md`: un grup e un domeniu al utilizatorului, nu
„altele”; un grup cu peste 10 module se împarte.

**Măsura:** niciun grup peste 10 module; `tools` dispare.

**Făcut** (doar `git mv`, la aceeași adâncime, deci căile relative dintre crate-uri au rămas bune;
crate-urile își păstrează numele):
- `modules/tools` (18) a dispărut: `diagrams` (diagram-editor, diagram-files, diagram-web și
  `insight/diagrams`), `system` (task-manager, profiler, sleep, keep-awake, relax, focus,
  running-work, updates, log-viewer, services: 10), `web` (web-engine-install), `http`
  (http-client), `terminal` (terminal), iar `compare` și `lsp` la `editing` (7);
- `infra/system` a dat motorul web la `infra/web` (web-engine, web-engine-protocol,
  web-host-core, web-pages); `domain/tools` a dispărut: `diagrams` (diagram-model), `system`
  (power, profiling, app-updates), `terminal`, `web` (web-engine-versions);
- actualizate: `Cargo.toml`-ul rădăcinii, `architecture.toml`, `web-host/Cargo.toml`, două căi din
  xtask, cinci `include_str!` din teste; regula grupurilor scrisă în `.claude/rules/code.md`.

**Lăsat:** `languages` (19) și `frameworks` (6) sunt familii de același fel: regula de 10 nu e
pentru ele. `diagram-text` (Mermaid) rămâne la `viewers`, lângă vizualizatorul Markdown care îl
folosește. Planurile vechi (`docs/plan/`) păstrează căile de atunci: sunt istorie.

### 102j — Cod comun scris o singură dată

**Azi, repetat:**
- `lock().unwrap_or_else(PoisonError::into_inner)`: de 678 de ori; `fn lock<T>(m: &Mutex<T>)` scris
  în 8 crate-uri;
- `fn save<T: settings_model::SettingType>`: în 7 module;
- `fn now() -> i64`: în 5 locuri.

**Propunere:**
- `kernel::sync::Locked` (o trăsătură pe `Mutex`/`RwLock`: `.locked()`, `.read_locked()`,
  `.write_locked()`, otrăvirea tratată ca azi);
- `settings_model::save(setting, value)` pentru module;
- `kernel::clock::unix_now()`.
- Un `disallowed-methods` în `clippy.toml` pentru `Mutex::lock` urmat de `unwrap_or_else` nu se
  poate scrie exact; în schimb, `check-deps` caută tiparul și cere `Locked`.

**Măsura:** 0 repetări ale tiparului; 0 copii ale helper-elor.

**Făcut:** `kernel::sync` (`Locked::locked`, `RwLocked::read_locked` / `write_locked`, testate
pe un lock otrăvit) și `kernel::clock::unix_now`. 684 de luări de lock scrise de mână, în 225 de
fișiere din 68 de crate-uri, trecute pe ele (înlocuire mecanică, apoi importurile curățate);
cele 8 funcții `lock(&m)` locale și cele 5 `now()` șterse. `check-deps` refuză acum un lock luat
de mână (`conventions::poisoned_locks`, cu test). Rămân scrise de mână, cu motiv: așteptările pe
`Condvar` (`wait`, `wait_timeout…`, 16) și `get_mut` (2), alt tipar; `kernel::sync` însuși și
gazda motorului web (`web-host`, `web-host-core`), construite fără `kernel`.

**Lăsat:** `fn save<T: SettingType>` din 7 module: fiecare loghează cu mesajul lui când nu poate
salva, iar `settings-model` e domeniu (fără `tracing`); un helper comun ar cere ori log în domeniu,
ori o eroare înghițită. Rămâne cum e.

### 102k — Fișiere mici, `lib.rs`-ul modulului doar leagă

**Azi:** 35 de fișiere `src/` peste 1 000 de linii (cel mai mare `app/workbench/viewers.rs`,
1 230); 11 module au `lib.rs` peste 500 de linii (`compare` 883, `structure` 875, `git` 832,
`viewer-image` 777), deci logica stă lângă înregistrare.

**Propunere:**
- `lib.rs`-ul unui modul conține doar manifestul și `activate` (contribuțiile); restul se mută în
  fișiere după ce fac (`commands.rs`, `menus.rs`, `view/`).
- Prag: 800 de linii pe fișier `src/`, verificat de `check-deps` cu o listă a celor de azi care
  doar scade (fără excepții noi).
- Primele de împărțit: cele care se schimbă des (după `git log`): `viewers.rs`, `paint.rs`,
  `overlay_stack.rs`, `tool_windows.rs` din app; `data_grid/grid.rs`, `viewer.rs`,
  `changed_files.rs` din `ui-components`.

**Măsura:** niciun fișier nou peste 800; lista celor vechi scade la fiecare pas care le atinge.

**Făcut (limita):** `check-deps` (`xtask/src/file_sizes.rs`, cu test) refuză un fișier `src/` nou
peste 800 de linii, unul din listă care a crescut și unul din listă ajuns sub limită (sau șters),
dar rămas în listă. Lista de azi, `xtask/data/long-files.txt`, are **97** de fișiere cu lungimile
lor; numărătoarea de la început (35) era doar a celor peste 1 000. Regula e în
`.claude/rules/code.md`.

**Lăsat:** împărțirea lor, câte una la fiecare pas care atinge un fișier din listă (cum spune pasul).

**Făcut (primele 7, cele care se schimbă des)**, pe subiecte, fără nicio schimbare de comportament:
- `ui-components/viewer.rs` (1 110) → folderul `viewer/`: contractul, acțiunile, modalul, tastele,
  meniurile, paginile web;
- `ui-components/changed_files.rs` (1 172) → 631 + `input.rs` + `paint.rs`;
- `ui-components/data_grid/grid.rs` (1 118) → 757 + `toolbar.rs`, `layout.rs`, `rows.rs`;
- în `app/workbench/`: `viewers.rs` (1 230) → 663 + `pages.rs`, `actions.rs`; `overlay_stack.rs`
  (1 114) → 299 + `menus.rs`, `dialogs.rs`; `paint.rs` (1 126) → 345 + `groups.rs`, `marks.rs`,
  `panels.rs`; `tool_windows.rs` (1 070) → 737 + `views.rs`, `layout.rs`.

**Al doilea lot (8):** efectele din Theme Studio, tipărirea formulelor în Markdown, desenul
schemei din explorer, consolele SQL (fișierele lor și cele atașate), desenul relațiilor, Task
Manager (coloanele, mouse-ul și desenul), editorul HTTP (tastele, mouse-ul, rularea), revizuirea
transferurilor remote; fiecare sub 740 de linii. Lista: **82**.

**Al treilea lot (8):** workerul indexatorului (construirea), driverul clientului LSP (documentele,
întrebările: `client/asking.rs`), sesiunile explorer-ului (layout-urile, fișierele de date),
jurnalul (desenul), rezultatul unei interogări (exportul, panourile), picker-ul (tastele și
mouse-ul, desenul), alegerea unui interval de date, comparația profilurilor. Lista: **76**
(`client.rs` și `log_view.rs` au scăzut, dar au rămas peste 800, cu lungimea nouă trecută).

**Al patrulea lot (6):** fișierele schimbate de pe remote (desenul), rularea din consolă
(tranzacția, rulările), panoul Theme Studio (controalele, secțiunile), fereastra bazelor de date
(datele arborelui, ce face un rând), bara de stare (popover-ele, resursele), conectarea remote
(folderul, footer-ul). Lista: **71**.

**Al cincilea lot (9, cu un script):** din fiecare `impl` mare, desenul (`paint*`, `draw*`) și
input-ul (tastele, apăsarea, tragerea, rotița, hover-ul, tooltip-ul) trec în `paint.rs` /
`input.rs`, acolo unde mută destul: editorul de diagrame, arborele proiectului, tabela Task
Manager-ului, drawer-ul GPU, graficele, color picker-ul, icicle-ul, modalul. Trei rezultate
n-aveau sens (fișiere care sunt deja desenul: totul ar fi trecut într-un `paint/paint.rs`), iar la
`dialog.rs` numărătoarea acoladelor a greșit; toate patru au fost date înapoi. Lista: **63**.

**Al șaselea lot (4, din domeniu):** comenzile documentului (selecția și cursoarele; liniile și
clipboard-ul), exportul unui profil (JSON-ul), parsarea (injecțiile; folding-ul), tipurile
inteligenței codului (hover-ul, rândurile de completare, culorile, constatările). Ce era public e
reexportat din fișierul de unde a plecat, deci nicio cale nu s-a schimbat. Lista: **59**.

**Al șaptelea lot (7, bazele de date):** nodurile unui profil (măsurătorile), schimbarea unui tabel
în SQLite (reconstruirea, tokenii), planurile MySQL (JSON-ul, arborele) și PostgreSQL (nodurile),
sesiunea driverului de test, catalogul SQLite (structura, definițiile), consola (instrucțiunile,
fișierele). Câmpurile private ale unui `struct` mutat devin `pub(super)`, iar ce era `pub(crate)`
e reexportat `pub(crate)`. Lista: **52**.

**Al optulea lot (4, la limită):** ascunderea barei de derulare, stilul iconurilor, arborele listei de
proiecte, comenzile SSH ale SFTP-ului. `import.rs` din `render-wgpu` a fost dat înapoi: scriptul nu
cunoștea modulele scrise în fișier (`mod platform { … }`) și le-ar fi mutat cu elementul de dinainte;
acum le cunoaște. Lista: **48**.

**Al nouălea lot (7):**
- specificația butonului;
- desenul insignei;
- inteligența editorului în `app`: completarea, definițiile, simbolurile (939 → 179 de linii);
- oferta de instalare a draw.io;
- formularele: cardurile pliabile, navigarea, galeria;
- API-ul platformei: paginile web, meniurile, tastele;
- citirea ieșirii git.

Lista: **43** (insigna și git au scăzut, dar au rămas peste 800).

**Al zecelea lot (16):**
- în `app`: răspunsurile serverelor de limbaj (completarea, celelalte răspunsuri), fișierele
  (proiectul, salvarea);
- serverele unui proiect (documentele, așteptarea);
- regulile profilurilor (ce citesc, ce sfătuiesc);
- editarea rezultatelor;
- comparația (layout-ul);
- parametrii unui hover;
- blocurile Markdown;
- citirile unei surse de tabel;
- pornirea unei vederi de date;
- terminalul parcat (readucerea, scrierea pe disc);
- listele drawer-ului de meniuri;
- fișierele indexului de simboluri;
- SQL-ul formularului de schemă;
- acțiunile căutării;
- rândul ca înregistrare din grilă.

Lista: **28**.

**Al unsprezecelea lot (6):**
- shell-ul și grila terminalului;
- scripturile și ce păstrează o rulare HTTP;
- graficele Mermaid (fluxurile, cele pe axe);
- liniile și bara unei diagrame;
- avatarele și tastele dintre insigne;
- liniile detaliilor unui nod de plan.

Lista: **22**.

**Lăsat (22):** mai multe sunt view-uri modale al căror `impl Viewer` are sute de linii (parametrii,
istoria, formatele CSV, saltul la consolă), iar implementarea unei trăsături nu se poate împărți pe
fișiere. Întâi trebuie scoasă logica în metode proprii ale view-ului, adică o refactorizare, nu o
mutare. Alte șase sunt o singură funcție lungă (desenul editorului HTTP, `greet` al conexiunii cu
motorul web, `Workbench`-ul cu câmpurile lui, scopul SQL), care trebuie despărțită în pași.
`dialog.rs` și `import.rs` cer o împărțire de mână: scriptul a greșit acolo. Rămân în listă, cu
lungimile lor, și nu pot crește.

Pe drum, o greșeală a mea: scriptul care mută metodele nu verifica dacă fișierul de destinație
există și a suprascris un `client/requests.rs` existent. Compilarea a prins-o (metodele lipsă),
fișierul a fost refăcut din git, iar scriptul refuză acum un fișier existent.

Metodele unui `impl` mare au trecut în blocuri `impl` din submodule (Rust le permite pe același
tip), cu vizibilitatea de dinainte păstrată: o metodă privată devine `pub(super)`, una care era
`pub(super)` devine `pub(in crate::workbench)` (sau `data_grid`). Lista: de la 97 la **90**.

Găsite de gate pe drum: o depășire reală în Task Manager (suma octeților citiți și scriși de pe
disc, acum saturată) și testul de curățare al motorului web, care pica atunci când procesul altui
test ținea, între `fork` și `exec`, o copie a lock-ului (acum așteaptă să fie eliberat).

**Făcut (restul de 20, 2026-11-30): lista e goală.** Niciun fișier din `src/` nu mai trece de 800 de
linii.
- **View-urile cu un `impl Viewer` lung** (parametrii, istoria, saltul, formatele CSV, mediile
  HTTP, jurnalul Git): corpul metodei mari (`paint`, `pointer_down`) a trecut într-o metodă
  proprie a view-ului, într-un submodul (`painting.rs`, `pressing.rs`). Metoda din trăsătură
  doar o cheamă.
- **La fel `activate`** al modulelor Git și Compare (`contributions.rs`) și `log` al depozitului
  Git (`history_log.rs`).
- **Metode proprii mutate întregi:** `Dialog::paint` / `paint_list` (de mână, de data asta fără
  greșeala de numărare), `Connection::greet`, `Driver::handle` al clientului LSP, desenul panoului
  Structure, parcurgerea declarațiilor din JavaScript.
- **Date și tipuri:** listele de cuvinte ale PHP (`intelligence/words.rs`), liniile jurnalului
  (`log_view/lines.rs`), funcția `scope` din SQL (`scope/tables.rs`, reexportată), tipurile mici
  ale ferestrei (`workbench/state.rs`: tab-ul, panoul lateral, tragerea, clipboard-ul).
- **Codul pe sistem din `import.rs`:** modulele `platform` de macOS și Windows au fișiere proprii
  (`import/macos.rs`, `import/windows.rs`, sub `#[path]` și același `#[cfg]`), verificate de
  ambele clippy-uri.

**Lăsat:** `paint_editor` al editorului HTTP e tot o singură funcție de 734 de linii, acum în
fișierul ei (`editor/paint/whole.rs`). Fișierul respectă limita, dar funcția trebuie împărțită în
pași (rândul de sus, tab-urile, ce ține tab-ul, răspunsul, linia dintre ele, lista deschisă), cu
starea comună (stratul, textul, zonele de clic, tooltip-urile, formularul) trecută printr-o
structură. E o refactorizare, notată în TODO.

**Făcut după (2026-11-30):** fiecare tab al editorului are metoda lui (`paint_params`,
`paint_headers`, `paint_body`, `paint_auth`, `paint_scripts`, `paint_settings`, `paint_docs`, în
`editor/paint/whole/tabs.rs`, între 56 și 115 linii). Toate desenează cu un `TabPen`: scena, textul,
iconurile, `ds`, zonele de clic și tooltip-urile, ancora unei liste deschise, dreptunghiurile și
fonturile. Corpul fiecărei ramuri a rămas același. Locul unde desenează e stratul de sus al scenei
(`Scene::top_layer`, nou în `render-api`), pentru că o ramură care desenează o componentă pe scenă
pune apoi un strat nou deasupra, ca înainte. `paint_editor` are acum 275 de linii: rândul de sus,
bara de tab-uri, răspunsul, linia dintre ele și lista deschisă. Se pot face pași și din ele,
dar nu mai sunt o singură funcție uriașă.

### 102l — Un modul e o cutie cu aceeași formă

**Azi** modulele se aseamănă, dar nu au aceeași formă: unele au `settings.rs`, altele țin
setările în `lib.rs`; testele sunt în `tests/unit/`, dar `ai/agents` n-are deloc; scenele de
snapshot sunt la unele în modul, la altele în app.

**Propunere:** un șablon scris în `docs/ui/` sau în `.claude/rules/modules.md` și creat de
`cargo xtask new-module <grup> <nume>`:

```
crates/modules/<grup>/<nume>/
  Cargo.toml            # feature `snapshot` dacă are scene
  locales/{ro,en}.toml  # textele lui (102b)
  src/lib.rs            # manifest + activate, nimic altceva
  src/settings.rs       # Setting<T> + SettingsContribution, dacă are
  src/commands.rs       # comenzile și meniurile lui
  src/view/             # view-urile lui
  src/scenes.rs         # scenele de snapshot (contracts::scenes), sub feature
  tests/unit/…          # oglinda lui src/
```

Comanda adaugă și rândul în `modules.toml` (102a) și layer-ul în `architecture.toml`.

**Măsura:** un modul nou se face cu o comandă și trece gate-ul neatins; `check-deps` verifică
forma (un `lib.rs` peste 300 de linii, un modul fără teste, setări citite cu chei text).

**Făcut:** `cargo xtask new-module <grup> <nume>` (`xtask/src/new_module.rs`, cu teste) face
modulul în forma de mai sus (`Cargo.toml`, `src/lib.rs` cu manifestul și `activate`,
`locales/{ro,en}.toml` construite în binar, `tests/unit/lib.rs` care îl activează) și îi pune locul
peste tot: membru și dependență în `Cargo.toml`-ul rădăcinii, la sfârșitul `modules.toml`, apoi
partea aplicației scrisă (102a). Încercat: un modul făcut așa trece clippy, fmt, testul lui și
`check-deps`, apoi a fost șters. Layer-ul nu trebuie adăugat: `architecture.toml` acoperă orice folder
din `crates/modules`.

**Lăsat:** verificarea formei (un `lib.rs` prea mare, un modul fără teste) ține de 102k: azi
11 module au `lib.rs` peste 500 de linii, iar o regulă nouă ar pica pe ele de la început.

**Făcut (2026-12-01):** `lib.rs`-ul unui modul doar îl leagă. Cele 15 module cu `lib.rs` peste
400 de linii au ce fac în fișiere ale lor, mutate fără nicio schimbare de comportament:
- `image` → `view.rs`; `compare` → `model.rs`; `themes-builtin` → `file.rs`;
- `theme-studio` → `studio.rs`; `structure` → `panel.rs`; `symfony` → `support.rs`;
- `remote-projects`, `git` → `handlers.rs`; `indexing` → `index.rs`; `emmet` → `expand.rs`;
- `canvas` → `board.rs`; `terminal-panel` → `shells.rs`; `viewer-markdown` → `state.rs`;
- `icon-packs` → `data.rs`; `web-engine-install` → `announce.rs`.

Ce a fost public rămâne public (`pub use x::*`), iar restul e al crate-ului. `check-deps` refuză
acum un `lib.rs` de modul peste 400 de linii (`file_sizes::MODULE_LIB_LIMIT`, cu test). Cel mai
mare are acum 293.

## Ordinea propusă

1. **102j** (helper-e comune) și **102c** (nucleul fără nume): mici, fără risc, curăță terenul.
2. **102b** (texte în module) și **102a** (registrul generat): fac adăugarea / scoaterea dintr-un
   singur loc; împreună cu **102l** (șablonul) închid „plug” din plug & play.
3. **102i** (grupurile): doar mutări, după ce 102a generează căile (o mutare atinge un singur fișier).
4. **102d** (editorul și snapshot-ul ies din app): cel mai mare, în trepte; câștigul de compilare
   se măsoară la fiecare.
5. **102h** (contractele pe domeniu), apoi **102g** (Viewer pe capabilități).
6. **102e** (starea globală în proprietari), apoi **102f** (pornit / oprit la rulare): „play” din
   plug & play.
7. **102k** merge în paralel, la fiecare pas care atinge un fișier mare.

Fiecare pas: gate-ul, testul de scoatere a modulelor, nicio schimbare vizibilă pentru utilizator,
cifra lui din tabelul de sus actualizată aici la **Făcut**.

## Ce nu facem

- **Module încărcate dinamic** (`.dylib` / `.dll` la rulare): ABI-ul Rust nu e stabil, iar costul
  (versiuni, semnare, Windows) e mare față de câștig. Plug & play înseamnă aici: la compilare dintr-o
  listă, la rulare pornit / oprit fără repornire. Contractele rămân „doar date” (regula existentă),
  ca un modul să poată ieși mai târziu din proces dacă va fi nevoie.
- **Rescrieri**: fiecare pas mută sau taie cod existent, nu-l scrie din nou; comportamentul se ține
  de testele de azi.
- **Schimbări vizibile**: niciuna; „foarte foarte important să nu stricăm nimic din ce avem deja
  funcțional”.

## Riscuri

- **102d și 102e sunt mari** și ating codul cel mai circulat: în trepte mici, fiecare cu gate-ul
  verde, niciodată un branch lung.
- **Mutările de foldere (102i)** strică istoria `git blame` per fișier: se fac cu `git mv`, într-un
  commit care doar mută (fără altă schimbare), ca `--follow` să-l urmeze.
- **Feature-urile pe modul (102a)** pot înmulți build-urile: CI construiește doar câteva combinații
  (fără niciun modul opțional, cu toate), nu fiecare modul singur.

# 123 — Jurnalul lucrului

Ce s-a schimbat în planul 123 ([analiza](123-analiza-arhitecturii.md)), de ce și ce câștigăm.
Câte o intrare pe schimbare, în ordinea în care s-au făcut. Fără commit-uri până nu cere
utilizatorul; testele rulate rar (crate-ul atins la fiecare pas, gate-ul întreg la sfârșit).

## 2026-12-22

### Planul, corectat în două locuri

- **Ce:** la 123k, extensiile fără modul de limbaj (`py`, `rb`, `go`…) nu mai rămân o listă în
  `platform/files/workspace`; vin și ele dintr-o contribuție (sau rămân o excepție numită, de
  rezolvat). Titlul commit-urilor unui pas pe mai multe module: `123b: vcs/git — …`.
- **De ce:** regula „nimic generic nu numește un limbaj” ar fi fost încălcată chiar de plan; iar
  `123b(vcs/git):` nu ar fi fost găsit de `git log --grep '^123b:'`.
- **Câștig:** planul nu mai propune nimic contrar regulilor proiectului.

### 123a — Liste care doar scad (`xtask/src/ratchets.rs`)

- **Ce:** un singur mecanism, `Ratchet { name, applies, count, advice }`, cu o listă per regulă
  în `xtask/data/ratchets/<nume>.txt` (`cale număr`). `check-deps` refuză un fișier nou care
  face lucrul, unul listat care îl face mai des, și unul listat care îl face mai rar dar n-a
  fost scris cu noul număr (lista coboară odată cu codul). `cargo xtask work-census
  --write-ratchets` scrie listele din cod. Regulile de azi, cu ce găsesc acum:

  | Regula | Fișiere | Total |
  |---|---|---|
  | `long-functions` (corp peste 80 de rânduri) | 387 | 474 |
  | `pen-destructured` (`let Pen {…} = pen.lend();`) | — | ~230 |
  | `literal-sizes` (`px(8.0)`, `ui_font(-1.0)`, `with_alpha(0.4)` în module și aplicație) | 220 | 3862 |
  | `same-type-tuples` (`(bool, bool)` ca parametru) | 121 | 185 |
  | `string-errors-in-ports` (`Result<_, String>` în `domain/`) | 41 | 96 |
  | `data-downcasts` (`downcast_ref` unde se primește `set_data`) | 67 | 91 |
  | `drawing-outside-views` (desen în crate-ul modulului, afară din `src/views/`) | 58 | 174 |
  | `disk-in-module-crate` (`exists()`, `std::fs::`… în crate-ul modulului) | 23 | 47 |
  | `process-wide-statics` (statice marcate `// process-wide:`) | 197 | 387 |

- **De ce:** fără o barieră, ce reparăm se strică din nou în următorul pas; iar opt verificări
  separate ar fi fost opt copii ale aceluiași cod (citit lista, comparat, scris mesajul).
  `statics.rs` și `file_sizes.rs` aveau deja forma asta, dar fiecare pe a lui.
- **Câștig:** fiecare pas de mai jos coboară o cifră care nu mai poate urca; o regulă nouă e
  o intrare în `RULES` și o funcție de numărat (strategie), fără alt cod în `main.rs`.
  Staticele marcate „process-wide” nu mai pot crește doar cu un comentariu.

### 123b — `Pen` folosit direct, nu desfăcut și refăcut

- **Ce s-a văzut:** cele „721 de refaceri” din analiză sunt în mare parte construcții reale
  (un `Pen` pe un strat nou, unul făcut din contextul de desen) — acelea rămân. Zgomotul
  adevărat sunt funcțiile care primesc `&mut Pen`, îl desfac
  (`let Pen { layer, text, icons, ds } = pen.lend();`) și îl refac pentru fiecare parte dată
  mai departe (`&mut Pen { layer, text, icons, ds }`). Regula din 123a numără acum asta.
- **Ce:** o transformare mecanică: părțile mutabile se citesc prin pen (`pen.layer`,
  `pen.text`), cele împărțite rămân variabile locale copiate (`let (icons, ds) = (pen.icons,
  pen.ds);`), iar o refacere a acelorași părți devine `pen`. O funcție care își refolosește
  numele (`let text = …`) e lăsată cum e.
- **De ce:** fiecare funcție de desen începea cu o linie de ceremonie și repeta
  `&mut Pen { layer, text, icons, ds }` la fiecare apel; un câmp nou pe `Pen` (planul 120 a
  adăugat deja lucruri pe lângă el) ar fi cerut schimbarea a sute de locuri.
- **Câștig:** mai puțin zgomot în fiecare fișier de desen; un câmp nou pe `Pen` nu mai atinge
  apelanții; același comportament (aceleași referințe, compilatorul o garantează).
- **Făcut:** 85 de fișiere, din ~230 de desfaceri au rămas 23 (cele care își refolosesc
  numele: `let text = …`, un parametru `layer` al unei closure). `cargo check --workspace`
  curat, fără avertismente; `check-deps` trece. Lista `pen-destructured` e la 23 și nu mai
  poate urca. Două locuri reparate de mână (`ui-workbench/editor_view/text.rs`: un `'}'` într-un
  literal încurcase scriptul; `code-templates/.../manager/paint.rs`: pen-ul se numea `layer`,
  acum `band_pen`, ca `band_pen.layer` să se citească).
- **Unealtă nouă:** `cargo xtask work-census --lower-ratchets` coboară listele la cod (niciodată
  nu adaugă, niciodată nu urcă), ca fiecare pas să-și scrie progresul fără să poată ascunde o
  regresie.

### 123h — Ajutoarele copiate, într-un singur loc (`kernel`)

- **Ce:** în `kernel` au intrat `hash::hex(bytes)` (hexazecimal cu litere mici),
  `hash::base64(bytes)` (alfabetul standard, cu `=`), `Rgba::to_hex_upper()` (`#AB12CD`),
  `Rgba::to_hex_translucent()` (`#rrggbbaa` doar când culoarea e translucidă) și
  `paths::relative(root, path)` (calea sub proiect, cu `/` pe orice sistem), fiecare cu testul
  lui. Copiile au plecat:
  - `hex` pe octeți: `extractors/cell.rs`, `secrets/infra`, `environments/hash.rs`,
    `downloads/digest.rs`;
  - `hex` pe culori: `theming/decorations/fields.rs`, `diagram-editor/export.rs` și
    `view/properties.rs`, `markdown/mermaid/scene.rs`;
  - `base64`: `environments/curl.rs`, `downloads/digest.rs` (erau identice, linie cu linie);
  - calea relativă: `version-control::relative_path`, `remote-projects/views/upload_bar.rs`.
  
  Funcțiile publice ale crate-urilor (`extractors::hex`, `curl::base64`,
  `version_control::relative_path`) au rămas, ca o linie care dă mai departe la `kernel`, ca
  apelanții lor să nu se schimbe; cele private au fost înlocuite direct cu apelul la `kernel`.
- **De ce:** același cod în 2–4 locuri: o greșeală reparată într-unul rămânea în celelalte. La
  culori, aceeași idee era scrisă în trei feluri (litere mici, litere mari, cu alfa), fără
  nume care să le deosebească.
- **Câștig:** o singură implementare de verificat și de testat; numele spune varianta
  (`to_hex_upper`, `to_hex_translucent`). Aceleași ieșiri, byte cu byte.
- **Lăsat:** `TempDir` din testele bazelor de date și din `dotenv` învelește deja
  `kernel::Scratch` și adaugă helperi proprii testelor (scrie un fișier, listează): nu e o
  copie. `read_text` din `infra`-uri pleacă odată cu porturile de la 123j. `relative` din
  `indexer` întoarce calea chiar și în afara rădăcinii (alt sens), deci rămâne.

### 123k — Limbajele își spun singure aliasurile și extensiile de import

- **Ce:** `LanguageDescriptor` (contractul unui limbaj, builder fluent) a primit
  `.aliases(&["js"])` (celelalte nume sub care codul își numește limbajul: un bloc de cod
  ```` ```sh ````, un heredoc `<<<PGSQL`, un marcaj `language=…`) și
  `.import_extensions(ordine, &["ts"])` (extensiile încercate la un import fără extensie,
  cu locul lor printre ale tuturor). `Grammars` ține aliasurile (`alias`, `named`), iar
  `LanguageRegistry::import_extensions()` lista ordonată, făcută la `register`. Aplicația și
  serverul LSP dau aliasurile din registru la gramatici, la încărcare.
  - au plecat din platformă `normalize_language` (`intelligence/infra/injection.rs`, un
    `match` cu 17 nume de limbaje) și `IMPLIED` (`intelligence/domain/links.rs`, 12 extensii);
  - modulele și-au pus valorile: `javascript` (`js`; `js jsx mjs cjs`), `typescript` (`ts`),
    `tsx`, `yaml` (`yml`), `html` (`htm`; `vue svelte`), `bash` (`sh shell zsh console`),
    `markdown` (`md`), `json` (`jsonc json5`; `json`), `sql` (`pgsql psql postgres postgresql
    plpgsql mysql sqlite`), `scss`, `css`, `php`.
- **De ce:** regula „nimic generic nu numește un limbaj”: un limbaj nou (un modul nou în
  `modules.toml`) trebuia să atingă platforma ca să fie găsit într-un heredoc sau la un import;
  „o listă care crește pe cazuri e un registru” (`design-patterns.md`).
- **Câștig:** un limbaj e un modul întreg: își aduce aliasurile și importurile cu el, iar
  scos din `modules.toml` pleacă și ele. Același comportament: un test al aplicației
  (`the_languages_say_their_other_names_and_import_extensions`) ține aliasurile și ordinea
  extensiilor exact ca listele de dinainte; testele platformei își dau singure aliasurile.
- **Lăsat:** `EXTENSIONS` din `indexer/search.rs` (ce fișiere caută căutarea în proiect, 37 de
  extensii, și unele fără modul de limbaj: `py`, `rb`, `go`, `txt`). Indexerul e pornit și de
  modulul de indexare, și de serverul LSP: mutarea cere un tip nou de contribuție citit de
  amândoi și lista dată în `ProjectIndexer::start_*`. Rămâne pas următor (scris și în plan).
  Fără verificarea „nume de limbaj în ghilimele în `platform/code`” până nu pleacă și lista asta.

### 123c — Scara de text cu nume (`ds::type_scale`)

- **Ce:** `ds::type_scale` dă nume fiecărei trepte folosite (`BODY`, `FIELD`, `SECONDARY`,
  `LABEL`, `SMALL`, `COUNT`, `TINY`, `HEADING_XS…XL`, `DISPLAY_SM…XL`), cu rolul ei; toate
  `ui_font(<număr>)` din surse au devenit `ui_font(type_scale::…)` (170 de fișiere, în module,
  aplicație și componente). `docs/ui/tokens.md` are tabelul treptelor.
  Lista `literal-sizes` a coborât de la 3862 la 3491. O funcție din `vcs/git`
  (`ref_dialog/paint.rs`) trecuse de 80 de rânduri prin formatare: rândul „check out după
  creare” e acum `paint_checkout`, cu aceleași valori.
- **De ce:** `ui_font(-1.5)` nu spune ce e; aceeași treaptă era scrisă ca număr în 520 de
  locuri, iar o schimbare a scării (un pas în plus între etichete și text) ar fi cerut căutarea
  după numere.
- **Câștig:** codul spune rolul textului (`LABEL`, `COUNT`); scara se schimbă într-un loc;
  aceleași valori, deci aceiași pixeli.
- **Lăsat (de făcut modul cu modul):** `px(<număr>)` și `with_alpha(<număr>)`. Aici înlocuirea
  nu e mecanică: un `px(8.0)` poate fi un spațiu (`space::SM`) sau mărimea unei iconițe, iar
  transparențele au zeci de valori, fiecare cu sensul locului ei (0.6, 0.025, 0.12…). Le
  numește cine lucrează pe modul, ca `const` cu unitatea și motivul; lista din 123a le ține
  să nu crească.

### 123i — Anatomia: discul niciodată pe firul UI, desenul în `src/views/`

- **Ce:**
  - **componentă nouă, `ui_components::asked::Asked<K, V>`** (proxy cu memorie): o întrebare
    pusă unui worker, răspunsul ținut pe cheie (limitat, cel mai vechi lăsat), luat la
    următorul desen; fără fereastră de trezit (teste, instantanee) răspunde pe loc. Pagina ei:
    `docs/ui/components/asked.md`; rândul ei în `.claude/rules/ui-components.md`.
  - **terminalul** (`terminal/panel`): o cale din textul lui devine link doar după ce discul a
    spus, pe un worker (`terminal-links`), că e fișier. Înainte, `link_under` chema
    `is_file()` la fiecare mișcare a mouse-ului cu ⌘ ținut. Răspunsul venit recalculează
    linkul la ultima poziție a mouse-ului (`poll_link_files`), deci apare fără altă mișcare.
  - **mutarea (refactoring)**: „destinația e luată” se întreabă pe worker
    (`refactor-destination`) când se schimbă ce e tastat, nu în `problem()`. Până vine
    răspunsul, Apply așteaptă (`taken_known`) și nu se arată nicio problemă: nimic ghicit.
  - **arborele proiectului**: „numele există deja” se citește din arbore
    (`FileTree::has_child_like`), nu de pe disc; literele mari și mici se compară ca discul
    sistemului (`kernel::paths::same_name`: fără majuscule pe macOS și Windows, exact pe
    celelalte).
  - **folderele de vederi**: `src/view/` și `src/panel/` au devenit `src/views/view/`,
    `src/views/panel/` în `terminal/panel`, `database/diagram`, `diagrams/diagram-editor`,
    `diagrams/diagram-web`, `diagrams/diagrams`, `viewers/markdown`, `viewers/image`,
    `project/tree`, `ai/agent-sessions`; testele lor au mers în `tests/unit/views/` (oglinda lui
    `src/`). Modulul păstrează numele de dinainte (`use views::view;`), deci restul codului
    nu s-a schimbat. Lista `drawing-outside-views` a coborât de la 174 la 96.
- **De ce:** regula „un click, un hover, o tastă nu citesc discul” era încălcată tocmai în cele
  mai dese evenimente (mouse-ul peste terminal). Iar `check-deps` păzea doar `src/application/`:
  desenul putea sta oriunde, deci anatomia unui modul nu se vedea din foldere.
- **Câștig:** zero acces la disc pe firul UI în cele trei vederi; un singur fel de a pune astfel
  de întrebări (componenta), refolosit, documentat și testat. Folderele spun ce e vedere;
  `disk-in-module-crate` și `drawing-outside-views` nu mai pot crește.
- **Lăsat:** restul de 96 de rânduri de desen din afara `src/views/` sunt în fișiere mici
  dintr-un `lib.rs` sau în folderul `profile/` din `database/console`. Se mută modul cu modul,
  pentru că o mutare dintr-un `lib.rs` cere și împărțirea fișierului. Interdicția în
  `clippy.toml` pentru modulele întregi n-am pus-o: ar fi oprit cele 44 de locuri de azi
  deodată; lista din 123a face același lucru și coboară.

### 123g — Erori cu tip la porturi (`kernel::Failure`), primul modul: `editing/code-templates`

- **Ce:** `kernel::Failure { kind, detail }`, construit fluent
  (`Failure::new(FailureKind::Invalid).detail(…)`, `Failure::from(io_error)`), cu
  `FailureKind::{Missing, Denied, Invalid, TooLarge, NotText, Busy, Stopped, Other}`; testele
  lui sunt în `kernel/tests/unit/failure.rs`. Primul modul trecut întreg pe el este
  `code-templates`:
  - porturile (`TemplateStore` din `domain/ports.rs`) nu mai întorc `String`;
  - adaptorul de disc (`infra`) spune tipul;
  - cazurile de utilizare (`editing.rs`, `exchange.rs`) îl duc mai departe;
  - vederea traduce tipul în textul ei (`failure_text`, chei `failure_*` în `ro.toml` și
    `en.toml`).
- **De ce:** analiza găsise, iar aici s-a confirmat: textele scrise în cod de infra
  („not a template file's name”, „no such place”, „longer than … bytes”, „the write stopped”)
  ajungeau așa cum erau în interfață („Nesalvat: no such place”), deci netraduse, contrar
  regulii „ce citește utilizatorul trece prin i18n”.
- **Câștig:** utilizatorul citește motivul în limba lui („Nesalvat: locul nu există”), iar ce a
  spus sistemul rămâne în `detail` pentru jurnal și pentru cazurile în care doar asta spune ce
  e greșit (o eroare de citire a șablonului). Lista `string-errors-in-ports` a coborât cu cele
  4 porturi; un port nou cu `String` e refuzat.
- **Lăsat:** celelalte 40 de fișiere din listă (theming, database, http/environments,
  workbench-model…) trec pe rând, modul cu modul, la fel. Fiecare are textul lui de tradus,
  deci nu se pot face mecanic.

### 123f — Datele primite, citite pe tip (`ui_components::Given`)

- **Ce:** componentă nouă, `Given::of(data).on(|x: &X| …).on(|y: &Y| …)`: fiecare tip pe care îl
  ia o vedere e un rând, iar primul care se potrivește rulează. Are pagina ei
  (`docs/ui/components/given.md`) și rândul ei în reguli. Au trecut pe ea `ServicesPanel`
  (7 tipuri), `DataView` din `database/explorer` (5), `LogView`, `CommitView` și
  `ChangesList` din `vcs/git`, `Compare` din `editing/compare`. Ramurile lungi au devenit metode
  cu nume (`restore`, `show_log`, `show_commit`, `show_changes`, `take_compare`,
  `open_source`), iar `CommitView` și `ChangesList` își refolosesc acum `show_*` din `restore`
  în loc să se cheme pe ele însele prin `set_data`.
- **Regula din 123a, mai dreaptă:** `data-downcasts` numără doar ce trece de primul
  `downcast_ref` dintr-un `set_data`. O singură citire cu tip
  (`let Some(x) = data.downcast_ref::<X>() else { return };`) e simplă și rămâne; lanțul e ce
  înlocuiește `Given`. Lista a coborât de la 22 la 11.
- **De ce:** 72 de implementări de `set_data` și lanțuri de `if let … else if let …` de până la
  7 ramuri: un tip nou dat vederilor cerea încă o ramură în fiecare, iar ordinea și ce face
  fiecare ramură se pierdeau în corpuri de 40 de rânduri.
- **Câștig:** un `set_data` se citește ca o listă (tipul → ce face); corpurile au nume și se
  testează singure. Același comportament: testele modulelor trec (git 217, explorer 265,
  compare 39, services 22).
- **Lăsat:** metodele cu nume pe contract (`set_project`, `set_loaded`, `set_sizes`), propuse în
  plan, cer schimbarea contractului `Viewer` și a celor 13 locuri din aplicație care trimit
  datele: e pasul următor al lui 123f, după ce trec și cele 11 lanțuri rămase.

### 123e — Două flaguri nu mai sunt un tuplu

- **Ce:** regula din 123a numără acum doar tuplurile de `bool` sau de `&str` ca parametri:
  acolo apelul arată `(true, false)` și ordinea trebuie ținută minte. O pereche de numere
  (`(x, mid)`, `(x0, x1)`) e o coordonată, numită în tiparul ei, și nu se mai numără; ar fi fost
  zgomot în 150 de locuri. Cele cu `bool` au devenit structuri cu nume:
  - `ui-components`: `Moving::free()` în loc de `Moving::new((true, true), (true, true))`;
    `form::CardState { hovered, dragging }`;
  - aplicația: `Window { visible, focused }` (ce i se spune fiecărui tab);
  - `database/console`: `ProfileFlags { buffers, timing, verbose, statement_stats }`, cu
    `bits()` al lui (patru `bool` dați pe rând în două tupluri);
  - `database/mysql` (infra): `Measured { runs, writes }`;
  - `project/remote-projects`: `Busy { all, chosen }`, cu `of(button)` (era `busy.0` / `busy.1`);
  - `system/web-browsers`: `AppFacts { browses, default }` (testele scriau `(true, false)`);
  - `vcs/git`: `PillHover { body, clear }`;
  - `viewers/markdown` (formulele): `Face { italic, bold }`. Al treilea `bool` („ui”) nu era
    citit de nimeni, deci a plecat.
  
  Regula e scrisă în `.claude/rules/code.md`, împreună cu limita de 80 de rânduri pe funcție.
  Lista a coborât de la 28 la 16.
- **De ce:** `offered(path, (true, false))` nu spune nimic la citire, iar două `bool` inversate
  compilează fără greș.
- **Câștig:** fiecare apel își numește valorile (`AppFacts { browses: true, default: false }`);
  o inversare nu mai e posibilă. Același comportament: testele modulelor trec (console 281,
  remote 136, markdown 102, ui-components 626, theme-studio 34).
- **Lăsat:** cele 16 perechi de texte (`(old, new)`, `(file, text)`, `(name, value)`), numite
  în tiparul lor. Se fac când e atins modulul; lista nu le lasă să crească.

### 123o — Textele traduse: măsurat, apoi hotărât

- **Ce:** `i18n::text(key) -> Arc<str>`, mesajul fără argumente făcut o dată pe limbă și
  împărțit după aceea (ținut în intrarea lui din catalog, deci o schimbare de limbă citește
  alt catalog, fără nimic de golit). Are testul lui: e făcut o dată, urmează limba, iar o
  cheie lipsă se întoarce ca atare.
- **Măsurat** (release, 1 000 000 de apeluri, același mesaj): `t()` 61 ns pe apel, `text()`
  38 ns pe apel. Câștigul e de 23 ns pe etichetă: la ~50 de etichete pe cadru, ~1 µs pe cadru.
- **Hotărât:** cele 556 de apeluri din fișierele de desen **nu** se mută în bloc. Câștigul e
  sub orice prag care se vede, iar ar fi atins sute de fișiere. `text()` rămâne la îndemână
  pentru o listă lungă desenată la fiecare cadru (rânduri cu aceeași etichetă). Planul cerea
  întâi măsurarea, iar cifrele de mai sus decid.
- **Lăsat:** catalogul „citit pe limbă, la prima folosire” (X2 din analiză). Azi amândouă
  limbile se citesc o dată, la primul text, iar textele sunt deja împrumutate din binar
  (`Cow::Borrowed`). Costul e unic și mic, nu pe cadru; nu merită o schimbare de structură.
- **Notă:** `cargo clean` rulat la cererea utilizatorului (discul ajunsese la 16 GB liberi);
  `target/` avea 70,5 GB.

### 123s — Regulile și documentele la zi

- **Ce:**
  - `docs/plan/README.md` avea 49 de planuri din 124: au intrat cele 75 lipsă, în ordine, cu
    titlul și primul paragraf al fiecăruia. Nota despre prefixul `lumen-*` a fost corectată:
    numele stă în `brand.toml` și crate-urile n-au prefix. Rândul planului 123 duce la jurnal.
  - `.claude/rules/code.md`: tuplurile (doar lucruri de feluri diferite), limita de 80 de
    rânduri pe funcție, eșecurile porturilor ca `kernel::Failure`.
  - `.claude/rules/design-patterns.md`: staticele de proces nu mai pot crește; `Asked` ca
    exemplu de proxy.
  - `.claude/rules/ui-components.md`: componentele noi `asked::Asked` și `Given`; paginile lor
    în `docs/ui/components/`; scara de text în `docs/ui/tokens.md`.
- **De ce:** regulile sunt citite înainte de lucru (de oameni și de agenți): o regulă
  nescrisă se încalcă din nou, iar un index care lipsește ascunde planurile.
- **Câștig:** ce a decis 123 se găsește unde se caută; fiecare regulă nouă își numește
  verificarea din `check-deps`.

### 123d — O singură formă pentru separatoare și pentru câmpul de alegere

- **Ce:**
  - **`ds::Divider`** (builder fluent): `Divider::across((x0, x1), y)` / `Divider::down(x,
    (y0, y1))`, apoi `.card()`, `.color(…)`, `.fade(Fade::BothEnds | Fade::ToEnd)` și
    `.paint((layer, ctx))`. Cele 8 funcții `divider*` aveau fiecare desenul ei (trei copii ale
    dreptunghiului, trei ale liniei estompate); acum sunt scurtături de o linie peste
    `Divider`, deci există o singură implementare. Un test arată aceleași dreptunghiuri.
  - **`DropdownLook::icon`**: iconița câmpului e o opțiune a aspectului ca celelalte;
    `dropdown_with_icon` și `dropdown_width_with_icon` dau mai departe la ea, iar desenul și
    lățimea nu mai poartă un `Option<&str>` separat prin trei funcții.
  - Documentate în `docs/ui/components/surfaces.md` și `dropdown.md`.
- **De ce:** analiza găsise în `ds` trei forme pentru același lucru (funcții cu sufix,
  `Spec`, valori fluente). Fiecare variantă nouă de separator însemna încă o funcție
  `divider_<ceva>` și încă o copie a desenului.
- **Câștig:** o variantă nouă e o opțiune pe `Divider`, nu o funcție; un bug al desenului se
  repară într-un loc. Cei 140 de apelanți nu s-au schimbat (aceleași pixeli, aceleași nume).
- **Lăsat:** mutarea apelanților de la scurtături la `Divider` (140 de locuri, același
  rezultat) și unificarea `BadgeSpec` (39) / `Badge` (131). Ambele sunt doar curățenie de
  nume, fără câștig la rulare; se fac când e atins modulul.

### 123q — Staticele de proces: plafonul pus, mutările cântărite

- **Făcut:** plafonul din 123a (`process-wide-statics`, 387 de statice în 197 de fișiere).
  Unul nou e refuzat chiar dacă are comentariul; până acum, comentariul ajungea ca să treacă.
- **Cântărit și lăsat, cu motivul:**
  - copiile setărilor din aplicație (`caret.rs`, `floating.rs`, `backdrop.rs`, `insight.rs`)
    sunt cu adevărat ale procesului: setările utilizatorului, aceleași în fiecare fereastră,
    citite la fiecare cadru fără lock-ul serviciului de setări. Să le dăm „în jos la desen” ar
    însemna să le cărăm prin `Workbench` până la fiecare desen, fără câștig de memorie sau
    de timp;
  - tabelele per proiect din `kernel::paths` (`FOUND`, `LIBRARIES`) sunt curățate la
    închiderea proiectului. Mutarea lor în `PerProject` cere ca `in_dependencies(path)` să
    primească proiectul: 17 fișiere, din mai multe module, deci o schimbare de contract de
    făcut separat, cu planul ei;
  - datele mari ale modulelor ținute în `OnceLock` (X6 din analiză) trec pe `kernel::cache`
    (`Purge`, `release_idle`) modul cu modul: fiecare are alt cost de reconstruit.

### 123r — Crate-urile goale rămân: aceeași anatomie peste tot

- **Hotărât:** varianta 1 din plan. Cele 119 crate-uri `domain/` și `infra/` goale rămân: un
  modul are aceeași formă din prima zi (le face `cargo xtask new-module`), iar prima regulă
  pură sau primul port își are deja locul. Regula e scrisă în `.claude/rules/modules.md`.
- **De ce:** să le facem doar la nevoie (varianta 2) ar fi însemnat module cu forme diferite
  și o tentație de a pune „deocamdată” discul în crate-ul modulului. Costul lor e un crate mic
  la compilare, care se vede doar în `cargo build --timings` (123p, rulat de utilizator); dacă
  cifrele arată altceva, hotărârea se reia.
- **Câștig:** zero mutări; o singură formă de modul, păzită de listele din 123a
  (`disk-in-module-crate`, `drawing-outside-views`).

### 123n — `ToolPanel` lângă `Viewer`: cântărit, lăsat cu motiv

- **Ce s-a citit:** cele 10 implementări de `ToolPanel` și cele 6 care selectează text
  (explorer, diagram-files, tree, notes, services, agent-sessions). Fiecare își ia selecția
  din câmpurile ei, cu regulile ei: filtrul doar cât se tastează, câmpul de redenumire, vederea
  din tab-ul activ. Partea comună e deja a componentelor (`Controls::selected_text_with`,
  `SearchField`, `TreeView`).
- **Hotărât:** nu s-a schimbat nimic.
  - Mutarea lui `selected_text` într-un trait `Selecting` al panoului ar fi pus același cod
    în alt `impl`, fără nimic refolosit.
  - `Pointing` cere `Viewer` (`trait Pointing: Viewer`), deci nu se poate împărți cu un panou
    fără să se rupă contractul vederilor.
  - Un adaptor „vedere ca panou” nu are azi niciun folositor: „no layer of indirection a
    case doesn't need” (`design-patterns.md`).
- **Ce rămâne adevărat din constatare:** cele două contracte diferă și din motive bune:
  acțiunile panoului (`ToolPanelAction::Move`, `Rename`, `RefreshProject`), `update` la
  fiecare cadru, butoanele antetului. Pasul se reia când un panou chiar vrea să găzduiască o
  vedere întreagă; atunci adaptorul are primul folositor.

### 123j — Domeniul modulelor: primele reguli pure mutate

- **Ce:**
  - **`languages/php`**: `stubs` (modelul stub-urilor PHP pe versiuni și datele lor, citite la
    cerere și lăsate când nu se folosesc), `parameters` (ce clase numește o semnătură) și
    `typing` (`<?` devenit `<?php` cât se tastează) au trecut în `lang-php-domain`, care până
    acum era gol, împreună cu testele lor (5). Crate-ul modulului le folosește prin
    `use lang_php_domain::{stubs, parameters, typing}`, deci căile `crate::stubs::…` au rămas;
    testele modulului trec (116).
  - **`viewers/markdown`**: un crate nou de domeniu, `domain/markdown-text`, lângă
    `diagram-text` și `tex`. În el au intrat `inline` (linkurile goale, `:shortcodes:` și
    ancorele titlurilor, ca la GitHub) și `html` (HTML-ul din document citit ca tokeni, fără
    nimic rulat sau adus), cu testele lor (6). Testele vederii trec (96).
- **De ce:** în crate-ul modulului, regulile pure stăteau amestecate cu vederile și cu
  tree-sitter, deci clippy-ul domeniului (fără disc, fără procese) nu le păzea, iar testele
  lor compilau tot UI-ul.
- **Câștig:** regulile acestea se compilează și se testează singure, sub regulile domeniului;
  un alt crate (serverul LSP, un alt modul al familiei) le poate lua fără UI.
- **Lăsat:** restul regulilor PHP (`types`, `phpdoc`, `checks`, `infer`…) depind de
  `tree-sitter` sau de `crate::intelligence`. Mutarea lor cere întâi ca `tree-sitter` să fie
  îngăduit în domeniu (`architecture.toml`, cu motivul), plus separarea indexului de motor; e un
  pas al lui de sine stătător. Porturile pentru cele 13 `infra` făcute din funcții libere și
  orchestrarea din `src/application/` (database/console, http-client) rămân modul cu modul,
  fiecare cu gate-ul lui.

### 123l — Funcțiile lungi: cele mai grele, împărțite pe pași

- **Lista:** 61 de funcții trec de 200 de rânduri (`python3` peste surse, același număr ca
  `check-deps`). Unele nu sunt cod de împărțit, ci tabele: `builtin_modules.rs::register` e
  generat de `cargo xtask modules`, iar `presets.rs::layers`, `faker.rs::fake`, `symfony::slot`
  și pașii instantaneelor sunt liste de date. Acestea rămân în lista care doar scade.
- **Făcut:**
  - **`app/modules.rs::load`** (303 → 154 de rânduri): pașii au nume, într-un fișier al lor
    (`modules/steps.rs`): `tell_reports`, `languages` (limbajele și sintaxa), `tool_windows`,
    `settings` (blocurile, cu valorile aplicate), `answers` (cine răspunde și ce se oferă).
    Ce rămâne în `load` e ordinea pașilor și literalul `LanguageSupport` (~70 de câmpuri).
  - **`app/frame.rs::render`** (463 → 178): `begin_frame` (ce vine înainte de cadru, `None`
    când nu e cadru), `paint_workbench` (workbench-ul și paginile, cu un DTO `WorkbenchFrame`
    al câmpurilor împrumutate cât timp `renderer` e ținut), `make_page` (o pagină făcută de
    motorul aplicației sau al sistemului), `ask_motion_frames`, `frame_shown` (statisticile,
    primul cadru), `after_frame` (caretul pentru metodele de intrare, cadrele cerute).
    Ordinea lor e cea de dinainte.
  - **`data_grid::paint_table`** (521 → 487): pregătirea tabelului (`lay_out` → `Laid`:
    unde se termină pagina, derularea, marginile și coloanele arătate) e separată de desen.
- **Verificat:** testele aplicației (710) și ale `ui-components` (627), clippy curat.
- **Lăsat:** restul celor 472 de funcții de peste 80 de rânduri. Fiecare se împarte cu mâna,
  pe părțile pe care le face; lista din 123a nu le lasă să crească și le numără pe măsură ce
  scad.

### 123m — `Workbench` pe părți

- **Ce:** 9 grupuri de câmpuri care se schimbau mereu împreună au devenit părți cu nume, în
  `workbench/parts.rs` și `overlays/hints.rs`:
  - `ShownHint` (indiciul, tab-ul lui, cardul, tastatura), cu `clear()`;
  - `OpenDropdown` (lista, câmpul de sub care atârnă, id-urile rândurilor);
  - `Completion` (lista, textul înlocuit, asistentul cerut);
  - `Links` (modul ⌘, linkul arătat, ce a spus discul de fișierele candidate);
  - `Toasts` (stiva, ceasul, locul);
  - `Resources` (eșantionul, urma, fixarea, fereastra cu pastile);
  - `PagePictures` (pozele paginilor acoperite, popup-urile, arborii pentru cititorul de
    ecran, găurile);
  - `MenuAsked` (contextul unui meniu și ce s-a citit pentru el);
  - `Painted` (ultimul cadru: când, ce a cerut).
  
  Câmpurile din `Workbench` au scăzut de la 143 la 124. Folosirile, rescrise într-o singură
  trecere (`self.completion_replace` → `self.completion.replace`), sunt în 50 de fișiere.
  Un nume care se ciocnea (`EditorApp::resources`) a fost readus cum era.
- **Regulă nouă:** `wide-structs` (`check-deps`) numără câmpurile de peste 40 ale fiecărei
  structuri: `Workbench`, `Palette`, starea instantaneelor, vederile mari (git log,
  task-manager, terminalul). Lista doar scade, deci un câmp nou pus de-a dreptul în
  `Workbench` e refuzat.
- **Verificat:** cele 710 teste ale aplicației trec, clippy e curat.
- **Lăsat:** canalele `mpsc` din `Workbench` trecute pe `reactive` / `Pending`, și metodele
  trecute pe părți (azi părțile țin starea, iar logica e încă în `impl Workbench`, în
  fișierele ei: `overlays/hints.rs` are deja `clear()`). Planul 36 a început pe fișiere, iar
  123m a pus starea pe părți; mutarea metodelor e următorul pas, parte cu parte.

### 123l + 123m — runda a doua

- **123m:** încă 8 grupuri au devenit părți, în `workbench/parts.rs`:
  - `SettingsWindow` (vederea, modelul, limba aleasă);
  - `Theming` (tema rezolvată și generația ei, temele, tema proiectului);
  - `GoingTo` (locul la care merge cursorul după ce fișierul se arată);
  - `SidePanels` (acțiunile panourilor, locul unde ar cădea fișierele trase);
  - `TaskData`;
  - `FileExchange` (clipboard-ul de fișiere, verificarea stampilelor, fișierele trase peste
    fereastră);
  - `EditorFrame` (editorul pe toată fereastra, zona lui, mărimea textului);
  - `FocusState` (cine are tastele, de câte ori s-a mutat focusul).
  
  `Workbench` a scăzut de la 124 la 111 câmpuri. Metodele care lucrau doar cu o parte au trecut
  pe ea: `MenuAsked::clear`, `PagePictures::clear_access` și `describe` (arborele unei pagini
  pentru cititorul de ecran), `Resources::is_pinned` și `pin`. Metodele lui `Workbench` au
  rămas ca o linie care dă mai departe, așa că apelanții nu s-au schimbat. Celelalte metode
  ating mai multe părți (tab-urile, focusul, paginile) și rămân pe `Workbench`.
- **Găsit pe drum:** `Links.files` e un loc unde aplicația întreabă discul pe firul UI, la ⌘ +
  hover peste cuvintele unui document (fiecare cale candidată a unui link). Răspunsul e ținut
  pentru o versiune a documentului, dar prima întrebare tot pe firul UI e. Nu se poate trece pe
  `Asked` ca în terminal: un hover încearcă mai multe căi la rând, care s-ar înlocui una pe
  alta. E un pas de sine stătător: întrebarea tuturor candidaților deodată, pe un worker.
- **123l:**
  - **`app/main.rs::main`** (258 → 136 de rânduri): `start_log`, `raise_open_files`,
    `read_start_args` (→ `StartArgs`), `gpu_options`, `load_fonts`, `finish`;
  - **`workbench/tools/side_panel.rs`**: antetul declarației cu culorile lui a ieșit în
    `declaration_header`, cu un DTO `Coloring` al părților împrumutate;
  - **`database/console` `runner/worker.rs::run`** (269 → 161): `session_failed`, `follow_tx`,
    `statement_ran` (cu DTO-ul `Ran`), `schema_touched`, într-un fișier al lor
    (`runner/worker/statement.rs`), ca `worker.rs` să rămână sub 800 de rânduri.
- **Numărătoarea, corectată:** `check-deps` lua drept bloc o acoladă dintr-un literal de
  caracter sau dintr-un șir (`raw.find(['{', ';'])`), deci unele funcții ieșeau mai lungi sau
  mai scurte decât sunt. Acum le sare (`ratchets::braces`, cu testul lui). O funcție care
  ieșea scurtă din greșeală (`document/application/commands.rs`) a intrat în listă: e o
  măsurare corectată, nu o regresie.
- **Cifrele:** funcții de peste 80 de rânduri: 472 → 443. Câmpuri peste 40 în structuri: 362.
  Testele aplicației (710) și ale consolei (281) trec, clippy e curat.

## 2026-12-23 — „le facem pe toate”

### Linkurile din editor: discul nu mai e întrebat pe firul UI

- **Ce:** la ⌘ + hover peste cuvintele unui document, fiecare cale candidată a unui link
  (`require 'lib/Cart.php'`, un import fără extensie încercat cu fiecare extensie) era
  întrebată pe firul UI (`disk.kind`), o dată pe versiunea documentului. Acum căutarea
  folosește doar ce se știe. Căile necunoscute ale unui hover se strâng și se întreabă
  **toate deodată** pe un worker (`editor-links`, `Links::asking`), iar până vine răspunsul nu
  se arată niciun link, ca un candidat de mai târziu să nu-l bată pe unul de mai devreme încă
  nerăspuns. Răspunsul e ținut pentru versiunea documentului (`poll_link_files`, în
  `poll_viewers`), iar linkul de sub mouse se caută din nou la următorul desen
  (`follow_link_answers`). Fără fereastră de trezit (teste, instantanee), răspunsul vine pe loc,
  ca înainte.
- **De ce:** regula „UI thread-ul doar desenează și răspunde”: un disc lent (rețea, un volum
  adormit) bloca fereastra cât timp ⌘ era ținut.
- **Câștig:** niciun acces la disc la hover; un singur job pentru toate căile unui cuvânt.
  Testul `a_link_s_files_are_asked_off_the_ui_thread` arată că nu se ghicește nimic până la
  răspuns și că linkul apare după.

### 123k — lista indexerului: hotărât să rămână, cu motivul

`indexer/search.rs::EXTENSIONS` nu e cunoaștere despre limbaje, ci politica căutării în
proiect: ce fișiere text citește (jumătate fără modul de limbaj: `py`, `rb`, `go`, `txt`,
`ini`). Luată din extensiile limbajelor, căutarea ar începe să citească fișiere noi (`mdx`,
`ksh`, `zon`…), deci s-ar schimba ce vede utilizatorul. Mutată într-un modul, n-ar mai ajunge
la serverul LSP, care pornește indexerul fără acel modul. Rămâne în platformă, cu
documentația ei.

### 123f — terminat: niciun lanț de `downcast` în `set_data`

Ultimele 11 lanțuri au trecut pe `Given`: în `ai/agent-chat` (și ramura de instantanee, după
`#[cfg]`), `database/console` (profilul, tab-ul de rezultate), `database/explorer` (panoul),
`editing/code-templates`, `insight/canvas`, `project/local-history`, `project/tree`,
`project/remote-projects`, `terminal/panel`, `vcs/git` (conflictele). Ramurile lungi au devenit
metode cu nume: `ChangedFiles::watch`, `TerminalView::start_as`. Lista `data-downcasts` e
goală, deci un lanț nou e refuzat. Testele celor 11 module trec.

Metodele cu nume pe contract (`set_project`, `set_sizes`), propuse în plan, **nu** se fac:
cu `Given`, citirea pe tip e deja un rând pe tip, iar al doilea fel de a da datele unei vederi
ar încălca „one way of doing a thing”.

### 123e — terminat: niciun tuplu de flaguri sau de texte ca parametru

Cele 16 perechi de texte au devenit structuri cu nume, fiecare lângă funcția ei:
- `markdown-edit::LinkTo { label, target }` și `notes::Moved { old, new }` (pagina mutată);
- `git::Named { name, label }` (rândul unei ramuri);
- `web_engine_versions::Package { version, sha256, size, url }` (nume luat: exista deja
  `Listed`, lista întreagă);
- `path_marks_infra::MarksFile { name, let_through }`;
- `agent-claude::Named { id, title }`;
- `toy::At { sql, token }` (driverul de probă al bazelor de date);
- `diagram_web::page::Look { ui, dark }`, întors acum de `Theme::look()`;
- `diagram_model::ops::CellText { id, value }`;
- `code_templates_domain::TemplateFile { name, text }` (portul `TemplateStore::write`);
- `lang-php::InType { text, ty }` (un tip scris într-un comentariu, trei funcții);
- `math::layout::Fences { left, right }` (delimitatorii unei formule);
- `gantt::TaskLine { name, data }`.

Apelurile din teste, din `xtask` și din aplicație scriu acum ce dau
(`Package { version: "156.0.0.1-1", … }`), nu `(a, b)`. Lista `same-type-tuples` e goală;
testele celor 16 crate-uri atinse trec.

### 123d — terminat: separatoarele și insignele, într-un singur fel

- **Separatoarele:** toate cele 140 de apeluri `ds::divider*` (în 93 de fișiere: module,
  aplicație, componente, testele lor) au trecut pe `Divider::across(…)` / `Divider::down(…)`
  cu `.card()`, `.color(…)`, `.fade(…)`, `.paint(…)`, printr-un script care desface
  argumentele după paranteze, nu după virgule. Cele 8 funcții vechi au fost șterse, deci
  `Divider` e singurul fel de a desena un separator. Documentația (`surfaces.md`,
  `button-row.md`, `hint-card.md`) și regulile (`ui-components.md`) spun forma nouă.
- **Insignele:** cele 39 de `ds::badge(pen, BadgeSpec { … })` au trecut pe
  `Badge::new(label).tone(…).paint(…)` / `.paint_right(…)`, iar `BadgeSpec` și `ds::badge` au
  fost șterse. Șase apeluri care își făceau `BadgeSpec`-ul într-o variabilă au fost scrise de
  mână. Testul care compara cele două forme compară acum doar forma rămasă.
- **Lăsat, cu motivul:** `primary_button` / `danger_button` / `secondary_button` /
  `toolbar_button` (99 de apeluri) nu sunt învelișuri peste `ds::button`, ci au desenul lor
  (`filled_button`, `busy_label`). Mutarea lor pe `ButtonSpec` poate schimba pixeli, iar
  egalitatea nu se poate verifica fără comparațiile de instantanee, oprite la cererea
  utilizatorului din 2026-11-03. „What the user sees stays” e deasupra curățeniei.
- **Verificat:** `cargo check --workspace --tests`; testele `ui-components` (627).

### 123g — porturile adevărate, toate pe `kernel::Failure`

- **Numărătoarea, corectată:** `string-errors-in-ports` număra orice `, String>`, deci și
  hărțile (`HashMap<String, String>`). Acum numără doar `Result<…, String>` (ultimul argument la
  adâncimea lui; `ratchets::results_failing_with_text`, cu testul lui). Lista a scăzut de la 41
  la 28 de fișiere înainte de orice mutare.
- **Trecute pe `Failure`** (trait-uri implementate de un adaptor din `infra/`):
  - bazele de date: `ConsoleStore`, `HistoryStore`, `DataSourceStore`, cu adaptoarele TOML din
    `storage` (`storage::invalid` pentru textul care nu se citește, `Failure::from` pentru
    disc) și falsurile din testele `console` și `explorer`;
  - `RecordingFiles` (profiler), `BrowserLauncher` (web-browsers), `ChartFiles` (charts),
    `AgentStarter` (agent-chat), `AgentProvider::rename_session` (agents, cu agentul Claude),
    fiecare cu adaptorul lui.
  
  Unde un mesaj ajungea la utilizator, textul a rămas exact cel de dinainte
  (`why.to_string()` e `detail`), deci nimic nu se schimbă la vedere. Traducerea pe tip (ca la
  `code-templates`) se adaugă modul cu modul, acum că tipul e acolo.
- **Lăsat, cu motivul:**
  - contractele aplicație → module din `workbench-model` (`rename_at_cursor`,
    `move_context`, `apply_refactoring`, `rename_entry`) întorc **mesaje deja traduse** de
    aplicație pentru utilizator: acolo `String` e ce trebuie;
  - funcțiile pure de citire (`oauth::read_token`, `openapi::yaml_to_json`, `xpath::select`,
    `env_edit`, `tls::of`, filtrul git, șabloanele extractoarelor, `ThemeProvider::parse`) nu sunt
    porturi: eroarea lor e textul parserului, arătat ca detaliu. Un `Failure` doar l-ar
    împacheta.
- **Cifrele:** de la 41 de fișiere (92 de numărători greșite) la 20 de fișiere și 39 de
  rezultate, toate din cele două categorii de mai sus. Testele crate-urilor atinse trec:
  database 580, console 281, explorer 265, storage 34, agent-sessions 50, charts 20,
  profiler 18 și celelalte.

### 123q — `kernel::paths`: cântărit din nou, rămâne

Tabelele `FOUND` și `LIBRARIES` sunt deja per proiect ca înțeles: fiecare intrare e cheiată pe
rădăcina proiectului (o cale se potrivește doar sub ea) și e ștearsă când proiectul se închide
(`forget_found`, `set_libraries(root, [])`). Cele 24 de apeluri `in_dependencies(path)` vin din
domenii pure (graful, indexul, căutarea, refactorizarea, regulile PHP), fără proiectul la
îndemână. Mutarea în `PerProject` ar cere un obiect de context dus prin toate motoarele, fără
câștig de corectitudine sau de memorie. Rămân cu comentariul `process-wide` și cu plafonul.

### 123i — desenul în `src/views/`, a doua mutare

- **Ce:** încă 9 părți de vedere au trecut sub `src/views/`, cu testele lor sub
  `tests/unit/views/`:
  - `database/console`: `profile/` (vederea profilului, ~57 de rânduri de desen);
  - `diagrams/diagrams`: `paint`;
  - `viewers/markdown`: `viewer`;
  - `editing/language-servers`: `log_view`, `bar`;
  - `project/tree`: `file_search`;
  - `system/running-work`: `stopping`;
  - `diagrams/diagram-files`: `window`;
  - `viewers/image`: `toolbar`.
  
  Numele rămân aceleași (`use views::profile;`, `pub use` acolo unde erau publice), iar căile
  din liste și din `#[path]` au fost rescrise. Scriptul știe acum un `views/` care există deja
  și un fișier fără folder.
- **Cifrele:** `drawing-outside-views` 96 → 8. Au rămas: 7 linii din `lib.rs` (vederea întoarsă
  de providerul modulului: un `ViewerPaint` numit în semnătură) și `diagram-editor/texts.rs`
  (așezarea textelor, folosită la fel de vedere, de SVG și de PNG: nu e o vedere).
- **Verificat:** testele celor 8 module (console 281, markdown 96, language-servers 67,
  tree 44, diagram-files 13, running-work 11, image 10, diagrams 7); `check-deps`.

### 123j — `infra/` pe porturi: 9 module

- **Ce:** în 9 module, `infra` era doar un sac de funcții chemate direct de modul. Acum fiecare
  are un port în `domain/` (trait-ul `Outside`: ce cere modulul de la lumea din afara lui, adică
  disc și programe), adaptorul `Local` în `infra/` (funcțiile de dinainte, devenite private) și
  o singură legătură în `lib.rs` (`pub(crate) const OUTSIDE: &dyn …::Outside = &…::Local;`).
  Toate apelurile din modul trec prin ea (`crate::OUTSIDE.read_text(…)`):
  `languages/dotenv`, `editing/language-servers`, `frameworks/symfony`, `ai/agent-sessions`,
  `system/log-viewer`, `database/extractors`, `database/explorer`, `languages/php`. Al nouălea,
  `project/path-marks`, are portul scris de mână, `MarksDisk`, după modelul
  `folder-sizes`. Tipurile numite în semnături au trecut în domeniu: `Moved`, `Stamp`,
  `MarksFile`. Erorile cu `String` ale portului `symfony` au devenit `Failure`, cu același
  text arătat.
- **Cum:** un generator citește semnăturile funcțiilor publice din `infra` și scrie trait-ul,
  adaptorul care le cheamă și legătura. Apelurile prin alias (`use … as disk;`,
  `infra::interpreter::…`) au fost mutate de mână, iar importurile nefolosite din domeniu au fost
  tăiate (domeniul nu numește `std::fs`).
- **De ce:** modulul nu se putea testa cu un port fals („a model tested with a fake port on
  `Manual`”), iar I/O-ul nu avea o margine: oricine din modul putea chema discul de oriunde.
- **Câștig:** discul și programele unui modul sunt într-un singur trait, numit la fel peste
  tot, ales într-un singur loc. Testele celor 9 module trec (dotenv 71, language-servers 67,
  symfony 39, agent-sessions 50, log-viewer 19, extractors 22, explorer 265, php 116,
  path-marks 7).
- **Lăsat, cu motivul:**
  - `editing/quality`: rezultatul unei rulări (`Ran`, `Limits`) ține tipuri ale procesului
    (`Output`, `Running`), care sunt ale infrastructurii. Portul cere întâi un tip neutru al
    ieșirii unei rulări. Modulul a fost readus exact cum era;
  - `viewers/markdown` (aduce imagini din rețea, cu limitele ei), `diagrams/diagram-web`
    (instalarea paginii draw.io: arhive, versiuni, 11 funcții) și `ai/mcp-server` (un pas al
    serverului) au tipurile lor de infrastructură în semnături. Fiecare are nevoie de un port
    scris de mână, nu generat.

### 123c — distanțele ca jetoane `space::*`

- **Ce:** un `px(4.0 / 8.0 / 12.0 / 16.0 / 24.0)` adunat la sau scăzut dintr-o poziție
  (`x + px(8.0)`, `right - px(12.0)`) e o distanță între două lucruri, adică exact ce sunt
  `space::XS / SM / MD / LG / XL`. Cele 933 de astfel de locuri din module și aplicație (152 de
  fișiere) au devenit `px(space::SM)` etc., cu importul pus unde lipsea. Aceleași valori,
  deci aceiași pixeli. O funcție din `log-viewer` trecuse de 80 de rânduri prin formatare: partea
  din stânga barei (numele, punctul, numărul de rânduri) e acum `paint_bar_status`, cu `Lines`.
- **Cifrele:** `literal-sizes` 3491 → 2558.
- **Lăsat, cu motivul:** restul de 2558 sunt înălțimi, lățimi, raze, mărimi de iconițe și
  transparențe al căror nume ține de locul lor: un `px(28.0)` e înălțimea unui rând aici și
  lățimea unei coloane dincolo. Fără judecată pe loc, un nume pus mecanic (`PX_28`) ar fi doar
  numărul rescris. Razele din `.rounded(px(…))` care se potrivesc cu `radius::*` sunt 34 și
  amestecate cu valori fără jeton (3, 2, 5, 1.75), deci se fac tot pe loc. Lista nu le lasă să
  crească.

### Testele, sub încărcare

- Testul meu pentru `i18n::text` depindea de limba procesului: alte teste o schimbă și compară
  cheile celor două cataloage. Acum pune cheia în ambele, cu același text, și nu mai
  compară referințele (`a_plain_text_says_what_t_says`). A trecut de 15 ori din 15.
- Cu mașina încărcată de alte programe (o medie de încărcare de 22–32), au picat pe rând
  teste de timp pe care nu le-am atins: `kernel::cpu` (60 ms de lucru măsurați ca 18 ms),
  `terminal/panel/infra` (un PTY real), `task-manager` (o redesenare care nimerește o trecere de
  secundă). Fiecare a trecut rulat singur și în suita lui de mai multe ori, iar gate-ul întreg a
  trecut la rularea următoare.

### 123j — porturile scrise de mână: `diagram-web`, `markdown`, `mcp-server`, `quality`

- **Ce:** cele patru module lăsate în runda trecută au acum portul lor, scris de mână, cu
  tipuri neutre în semnături:
  - `diagrams/diagram-web`: `diagram_web_domain::Outside` (citire mărginită, scriere întreagă,
    există, amprenta fișierului), răspuns de `diagram_web_infra::Local`. Fișierul diagramei,
    pagina noastră scrisă în instalare și exporturile trec prin el; erorile sunt `Failure`;
  - `viewers/markdown`: un crate nou de domeniu, `markdown-files`, cu portul spre fișierele
    locale (data modificării și mărimea unei imagini, o diagramă exportată scrisă, există),
    răspuns de `web_fetch::local::Local`;
  - `ai/mcp-server`: `mcp_server_domain::Outside` (serverul pe loopback ca `Listening`, pasul
    de configurare al unui agent), răspuns de `mcp_transport::Local`; `Handler` e acum tipul
    domeniului;
  - `editing/quality`: `quality_domain::Outside` (rularea unui program, scrierea înapoi,
    fișierele citite, programele găsite). Rezultatul unei rulări e `code_quality::ToolOutput`,
    tipul neutru care exista deja, cu `success()` și `summary()` mutate pe el (pure).
    Lista programelor care rulează (a Task Manager-ului) e a adaptorului (`Local::running`),
    în locul static-ului de dinainte (unul pentru altul: numărul de static-uri nu crește).
- **De ce:** un modul cu discul sau rețeaua chemate ca funcții libere nu se poate testa cu un
  fals și nu are o margine: oricine din modul ajunge la disc.
- **Câștig:** cele patru module au acum aceeași formă ca celelalte nouă: un trait în
  `domain/`, adaptorul în `infra/`, ales într-un singur loc (`OUTSIDE`). Textul arătat
  utilizatorului e același (`why.to_string()` dă detaliul de dinainte, de exemplu
  `a.php: …`).
- **Pe deasupra:** întrebările puse discului direct din crate-ul modulului au trecut în
  porturile care existau deja (`language-servers`, `quality`, `dotenv`, `markdown`,
  `extractors`). `templates::read_dir` din `extractors` se numește acum `in_folder`: numele
  lui era numărat ca o citire a unui folder.
- **Cifrele:** `disk-in-module-crate` 46 → 33. Testele celor patru module trec (quality 96,
  mcp-transport 17, diagram-web 49, markdown 5 + 3).
- **Lăsat, cu motivul:**
  - aducerea imaginilor din rețea în `markdown` (`web_fetch::fetch`, `DiskCache`) are deja
    eroarea ei cu tip (`web_fetch::Error`), nu `String`, și e singurul ei adaptor;
  - instalarea paginii draw.io (`diagram_web_infra::package`) e un adaptor cu 11 funcții;
  - cele 33 de întrebări rămase sunt în module fără port (`git`, `tree`, `remote-projects`,
    `local-history`, `indexing`, `claude`, `console`), două sunt în închiderile lui `Asked`
    (deja pe un worker), una e numele unei metode a unui trait (`read_dir`).

### 123l / 123m — încă o rundă

- **`key_editor`** (210 → ~45 de rânduri): tastele listei de completare
  (`completion_list_key`, care spune `Used` / `Refresh` / `Passed`), Home / End și ↑ / ↓ pe
  rândurile afișate când liniile se rup (`row_home_end_key`, `row_move_key`), mutarea peste
  regiunile pliate (`folded_move_key`), deschiderea unui bloc de documentație
  (`opens_doc_stub`), editarea (`key_edit`) și lista după o literă ștearsă
  (`completion_after_erase`). Ordinea pașilor e aceeași.
- **`click_editor`** (210 → ~25): un lanț de părți care răspund sau dau mai departe
  (`click_corner`, `click_viewer`, `click_find_bar`, `click_gutter`, `click_text`), fiecare
  întorcând `Option<MouseResult>`, în ordinea de dinainte.
- **`Workbench`**: încă 8 părți în `parts.rs`, fiecare cu `Default` din valorile de început
  de dinainte: `History` (înapoi / înainte), `Crumbs`, `PointerTips` (tooltip-uri, tip-ul
  unei erori, cardul de hover, textul de sub cursor), `Menus` (meniul de alegere și scopul
  lui, meniul contextual, sertarul), `EditMoments`, `Watchers`, `Inboxes` (cele patru canale
  ale worker-ilor) și `Highlighting` (colorarea sintaxei).
- **Cifrele:** câmpurile `Workbench` 111 → 93; `long-functions` 443 → 441; `wide-structs`
  362 → 336. Testele app-ului: 711 trec.
- **Gate-ul:** fmt, clippy (host, Windows, Linux), `check-deps` și site trec. Clippy a cerut
  întâi 9 lucruri mici în codul nou (un `let … else` scris cu `?`, cinci `Default` derivate).
  La teste, cu o medie de încărcare a mașinii de 52–66, au picat trei teste de timp:
  `kernel::cpu`, `task-manager` (o redesenare) și unul din `remote-projects`
  (`what_waits_shows_in_the_editor_the_tree_and_the_button`, într-un modul neatins aici). Toate
  trei trec rulate singure (de trei ori), iar suitele întregi ale celor trei crate-uri trec.

### 123j — discul din crate-ul modulelor, până la capăt

- **Ce:** întrebările puse discului din crate-ul modulului (nu din `infra/`) au trecut în
  porturi:
  - `project/local-history`: portul `history::WorkingFiles` primește amprenta unui fișier,
    citirea lui necontorizată (proiectul o numără ca a lui) și deschiderea lui
    (`OpenedFile`: pe Unix, fișierul deschis înainte de o salvare ține versiunea veche);
    `Job::KeepOpened` ține acum un `Box<dyn OpenedFile>`, nu un `std::fs::File`;
  - `project/indexing`: un port nou, `indexing_domain::disk::Outside` (ce e o cale schimbată,
    ce are un folder), răspuns de `indexing_infra::Local` — crate-ul `infra` era gol;
  - `ai/agents/claude`: redenumirea unei sesiuni adaugă înregistrarea prin
    `agent_claude_domain::Outside::append_line` (doar un fișier, niciodată o legătură; pe o
    linie a ei); textele erorilor sunt aceleași;
  - `database/console`: `ConsoleFiles` știe și `exists`, `is_file` (fișierele șterse sau
    redenumite pe disc ale consolelor);
  - `vcs/git`: `WorkingTree::exists` (din `size`); un singur port luat pe citire, nu unul pe
    cale;
  - `project/tree`: `folder_of` și dialogul de ștergere întreabă `EntryStore`, portul
    `workspace` pe care modulul îl folosește deja;
  - `project/remote-projects`: `LocalFolders` știe și `is_file`, `is_dir`, `exists`.
- **Cifrele:** `disk-in-module-crate` 33 → 4. Cele patru rămase: două în închiderile lui
  `Asked` (pe un worker, cum cere regula), una e numele unei metode de trait (`read_dir` al
  panoului), una e importul `std::fs::File` al citirilor sesiunilor lui `claude`.
- **Lăsat, cu motivul:** dialogul de ștergere din `tree` întreabă încă discul pe firul UI
  (acum prin port), la o apăsare; mutarea lui pe un worker ar schimba felul în care apare
  dialogul, deci e un pas al lui. Testele: local-history 15, indexing 43, claude 12, git 217,
  remote-projects 136 trec.
- **123l, pe deasupra:** `paint_view` al parametrilor consolei (342 de rânduri) e acum șase
  părți: sursa, instrucțiunile cu locurile parametrului aprins (`first_lit` scoasă afară),
  capul listei (care întoarce coloanele, `Columns`), rândurile, nota și butoanele. Fiecare își
  ia singură ce desenează din `ViewerPaint::lend`, deci nicio listă de argumente. Rândurile au
  rămas 125 (un rând are câmpul, felul și „ține minte”). Testele consolei: 281 trec.

### Încă o rundă: dialogul de ștergere, `Workbench`, funcții, jetoane

- **Dialogul de ștergere și lipirea din `tree` nu mai întreabă discul.** Dacă o intrare e
  folder (textul „Ștergi folderul…” față de „Ștergi fișierul…”, locul unde intră o lipire)
  vine acum din țintele comenzii (`Target::is_dir`), pe care arborele le știe din memorie:
  `Operations::delete` primește `Chosen { paths, folders }`, `paste` primește `(into, is_dir)`.
  Un clic nu mai citește nimic de pe disc. Testele `project-tree`: 44 trec.
- **`Workbench`**: încă 7 părți (`StatusArea`, `Actions`, `FileWork`, `EditorInput`,
  `SyntaxWork`, `Memos`, `WindowState`), cu `Default` derivat unde valorile de început
  erau cele implicite. Câmpuri: 93 → 72. Testele app-ului: 711 trec.
- **123l:** `paint_view` al formatelor CSV din `extractors` (284 de rânduri) e acum cinci
  părți (lista, câmpurile, opțiunile, previzualizarea, subsolul), cu `Form` (unde e
  formularul), `field_style` și constantele `PAD`, `LIST_W`, `LINE_H`. Cea mai lungă parte
  are 83 de rânduri. Testele `extractors`: 22 trec.
- **123c:** razele egale cu un jeton (`6 / 9 / 12 / 16` → `radius::SM / MD / LG / XL`) și
  fonturile din teste egale cu un pas al scării (`type_scale::*`): aceleași valori, aceiași
  pixeli. Mesajul din `check-deps` numea `ds::alpha::*`, care nu există: acum numește
  `radius::*`. `literal-sizes` 2554 → 2545.
- **Lăsat, cu motivul (123c):** din cele 2545 rămase, 2289 sunt `px(număr)` și 227
  `with_alpha(număr)`. Transparențele au peste 30 de valori diferite (0.025, 0.03, 0.05,
  0.06, 0.08, 0.12…), fiecare aleasă pentru locul ei: o scară de jetoane care să le cuprindă
  pe toate fără să miște un pixel ar fi doar numerele redenumite, iar una mai mică ar schimba
  ce vede utilizatorul. Se fac loc cu loc, odată cu componenta lor; lista nu le lasă să crească.

### Încă o rundă: `Workbench` 72 → 61, trei desene împărțite

- **`Workbench`**: încă 4 părți, cu valorile de început calculate în constructor puse în
  literalul părții (nu un `Default`): `Keeping` (sesiunea, sesiunile și fișierele recente de
  scris, dacă proiectele se țin minte), `Following` (schimbările intrărilor, pândele de
  inactivitate, ferestrele proiectului, abonamentele ferestrei, folderele de test ținute),
  `TabStrip` (bara, tab-urile colorate, numărul următorului fișier fără nume) și `Cards`
  (un hint, hint-ul parametrilor, fereastra About). Rescrierile care nimeriseră alte
  structuri cu câmpuri de același nume (`AppWindows`, `Ports`, `ThemeDecorations`) au fost
  întoarse; compilatorul le-a arătat pe toate. Câmpuri: 72 → 61. `parts.rs` are 764 de
  rânduri: o parte nouă merge într-un fișier al ei.
- **123l**:
  - `folder-sizes`, `paint_view` (218): capul (titlul, Refresh, ce s-a măsurat), drumul,
    inelul și lista, cu `Page` (coloana conținutului) și `CONTENT_MOST`;
  - `remote-projects`, `paint_body` al proprietăților (260): stările de așteptare, antetul,
    datele (loc, mărime, dată, proprietar, grup) și permisiunile, cu `Lines` (eticheta și
    valoarea unui rând, scrise o dată). `Pen` nu mai e desfăcut deloc în fișier
    (`pen-destructured` 23 → 22).
- **Testele:** app 711, folder-sizes 13, remote-projects 136 trec.

### Încă o rundă: `Workbench` 61 → 56, funcțiile lungi 441 → 431

- **`Workbench`**: încă 3 părți, într-un fișier-copil (`parts/window.rs`; `parts.rs` ajunsese la
  764 de rânduri): `Look` (fontul codului, iconițele fișierelor, setul de iconițe), `OverEditor`
  (modala unui modul, dialogurile, Search Everywhere) și `FromApp` (waker-ul, cititorul
  clipboard-ului). Fontul codului e luat din paletă înainte ca ea să fie mutată în fereastră.
  Rescrierile care nimeriseră `AppWindows`, `FindSink`, `WordSink` și `FileIcons` au fost
  întoarse la rândurile arătate de compilator. Câmpuri: 61 → 56. Cele rămase sunt miezul
  ferestrei (tab-urile și cel activ, paleta, scara, mărimea, proiectul și datele lui, limbajele,
  porturile) sau sunt deja părți.
- **Comentariul de sus din `parts.rs`** fusese stricat de rescrierile din rundele trecute
  (`self.completion.popup.popup`): reparat. Am căutat același tipar în tot app-ul: nu mai e.
- **123l**: părțile rămase peste 80 din rundele trecute sunt acum sub 80 (`folder-sizes`
  `measured_line`; formatele CSV `Form::label`; `remote-projects` `paint_bits`; parametrii
  consolei `keep_in_view` și `paint_row_choices`). Apoi funcțiile doar puțin peste 80, fiecare
  cu un pas al ei scos cu nume: `document::newline_with` (`on_base`: Enter unde arborele
  sintaxei știe baza blocului), `language-servers` (`server_detail`), setările consolei
  (`param_styles_row`), `activate` al consolei (`views::contribute`, ca `lib.rs` să rămână sub
  400 de rânduri), Task Manager (`paint_pieces`), `diagram-web` (`paint_offer_buttons`).
- **Cifrele:** `long-functions` 441 → 431. Testele: app 711, document 118, consola 281,
  remote-projects 136, extractors 22, folder-sizes 13, task-manager 107, diagram-web 49,
  language-servers 67 trec.

### Încă o rundă de funcții lungi: 431 → 423

Fiecare cu pasul ei scos cu nume, în ordinea de dinainte, aceleași valori:
- `explorer`, `paint_general`: culoarea sursei (`paint_source_color`);
- `canvas`, `paint_file_card`: rândul de titlu al unui tip (`CardLines::paint_title`);
- `http-client`, `paint_top_row`: metoda cererii (`paint_method`);
- app, `paint_viewer`: ce i se spune unei previzualizări despre documentul ei (`tell_source`);
  un comentariu repetat (două la fel, unul sub altul) a fost scos;
- căutarea în proiect, `paint_footer`: numărul de rezultate (`results_label`);
- `agent-chat`, `paint_items`: culoarea unui rând e acum a lui `Ink` (`Ink::color`), nu un
  `match` în desen;
- `metric_card` (componenta comună): legenda seriilor (`legend`);
- `icicle::layout` (componenta comună): închiderea cu 7 argumente și cea din ea au devenit
  `Placing`, cu `place` și `join`: aceeași așezare, numită și testabilă.

**Ce aduc și ce nu:** codul se citește și se schimbă mai ușor, dar e același la rulare: aceleași
instrucțiuni, aceleași valori, aceiași pixeli. Câștigurile de CPU, RAM, GPU sau disc ale planului
123 sunt în altă parte: discul scos de pe firul UI (linkurile din editor și terminal,
refactoring, arborele, dialogul de ștergere) și un singur port pe citire în `git`. Ele nu au fost
măsurate încă: o măsurătoare înainte / după (timpul unui cadru, memoria unei ferestre) e un pas
al ei.

Testele: agent-chat 13, indexing 43, http-client 134, canvas 11, explorer 265, ui-components
(icicle 10, metric card 4) trec.

### Încă o rundă de funcții lungi: 423 → 416

- **PHP** (`intelligence/context.rs`, ambele funcții ale fișierului): completarea într-un șir
  apelabil (`callable_context`) și ținta unui nume dintr-o linie `use` (`use_target`).
- **`environments::from_curl`**: o comandă `curl` citită (`Curl::read`, ce cere: metoda, URL-ul,
  antetele, datele, `-G`, `-d @fișier`) și apoi scrisă ca cerere (`Curl::request`): două pași,
  fiecare testabil.
- **Notițe** (`Notebook::apply_in_place`): mutarea (`move_nodes`) și eticheta pusă (`put_label`).
- **Bara de derulare comună** (`Scrollbar::paint`): ce i se spune cititorului de ecran
  (`describe`) și stilul la o opacitate (`style_at`, un `Cow`: la opacitate 1 nu se copiază
  nimic, ca înainte).
- **`git`** (`ChangeSet::apply`): căile schimbate (`note_changed`) și o citire întoarsă
  (`read_done`).
- Testele: lang-php 116, environments (curl) 4, notes 34, ui-components (scroll) 32, git 217 trec.
- **Gate-ul:** fmt, clippy (host, Windows, Linux), `check-deps`, site trec. La teste, cu o medie
  de încărcare de 37–46, au picat `kernel::cpu` (cel de mereu) și, în app,
  `a_route_added_is_known_without_reindexing`: își așteaptă modelul făcut pe un worker cel mult
  10 s, iar sub încărcare așteptarea a trecut fără model (`["first"]` în loc de
  `["first", "second"]`). Rulat singur a trecut de 5 ori din 5; suita app-ului (711) a trecut de
  două ori la rând.

### Încă o rundă de funcții lungi: 417 → 411

- **Temele** (`themes-builtin/src/file.rs`, două funcții): condiția `when` a unui strat
  (`read_when`) și numele din paletă cu care s-au scris tokenurile și scope-urile
  (`written_names`).
- **Stub-urile PHP** (`stubs::parse`): o înregistrare citită după felul ei e acum
  `Stubs::add` (funcție, clasă, metodă, constantă de clasă, proprietate, depreciere, constantă).
  Testele `lang-php` (116) și ale domeniului lui trec.
- **Căutarea semantică** (`embed::Model2Vec::load`): vocabularul modelului (`read_vocabulary`).
- **Exportul `xlsx` al tabelului comun** (`begin`): părțile fixe ale registrului
  (`fixed_parts`).
- **`explorer`** (`pane_rows::step`): o pagină venită e păstrată de starea ei (`State::took`),
  cu limita și „mai sunt” la un loc.
- Testele: themes-builtin 23, lang-php 116, embed, ui-components (xlsx 4), explorer (pane_rows 3) trec.

### Încă o rundă de funcții lungi: 411 → 405

- **Indexul schemei** (`database::SchemaIndex`, ambele funcții ale fișierului): rutinele cum
  le ține indexul, sortate (`index_routines`), și un tabel cum îl ia graful schemei
  (`graph_table`, cu schema țintei pusă unde motorul a lăsat-o goală).
- **Diagrama unei clase** (`code_intelligence::class_diagram`): tipurile care o extind / o
  implementează (`add_children`).
- **`theme-studio`** (`command`): comenzile numite printr-un cuvânt sunt acum un singur `match`
  (`word_command`), în locul a cinci `if` la rând.
- **Bara consolei** (`layout::place`): partea stângă și partea dreaptă, fiecare a ei
  (`place_left`, `place_right`).
- **Editorul `http-client`** (`paint_rows`): felul unui câmp multipart (`paint_part_kind`).
- Testele: database (schema_index 8), code-intelligence (diagram 2), theme-studio 34, consola
  (layout 8), http-client 134 trec.
- **Gate-ul:** fmt, clippy (host, Windows, Linux), `check-deps`, site trec. La teste, cu o medie
  de încărcare de 100–140, au picat trei teste de timp: `a_silent_servers_suggestions_dont_wait_for_its_timeout`
  (app), `a_huge_insert_is_laid_out_in_time` (database), `a_hostile_page_is_read_in_bounds`
  (charts). Rulate singure, trec toate trei.
- **De ce pică testul serverelor (a treia oară, mereu sub încărcare):** testul tastează
  `totalC` literă cu literă, iar clientul LSP anulează o cerere de completare înlocuită de una
  nouă la tasta următoare (`$/cancelRequest`, `lsp-client/src/client.rs`). Când mașina e
  încărcată, între două litere trece destul timp cât să plece o cerere pentru un cuvânt
  neterminat, anulată apoi de litera următoare: testul o vede ca „anulată”, deși nu e una
  dată afară de timeout. Logica nu s-a schimbat; testul depinde de viteza mașinii.

### Testele de timp, reparate (fără să le slăbesc)

- **Completarea cu un server tăcut** (`a_silent_servers_suggestions_dont_wait_for_its_timeout`):
  serverul fals ține acum metoda și id-ul fiecărei cereri (`Seen::asked`). Testul cere ca
  ultima cerere de completare (cea pe care un timeout ar anula-o) să nu fie anulată, și ca
  orice anulare să fie a unei cereri mai vechi, înlocuită la tasta următoare: ce verifica
  (nimic dat afară de timeout) rămâne, iar viteza mașinii nu mai contează.
- **Așezarea SQL** (trei teste „in time”) și **o pagină ostilă** (`charts`): timpul lor e cel de
  CPU al firului (`Spent`, din `kernel::cpu::thread_time`), cu aceleași limite. Un program
  pătratic le depășește la fel; o mașină ocupată cu alte programe, nu.
- **`kernel::cpu`**: munca se face până se văd 30 ms de CPU (o limită de 10 s), nu 60 ms de
  ceas: pe o mașină ocupată, 60 ms de ceas dădeau doar 18 ms de CPU.
- **Rutele Symfony** (`a_route_added_is_known_without_reindexing`): modelul făcut pe worker e
  așteptat până la 30 s și spune ce a așteptat dacă nu vine (`surely`), în loc de 10 s fără
  mesaj.

### Staging-ul a 820 de fișiere, măsurat pe un depozit de test

- Utilizatorul a văzut ceva „super greu” la bifa „Unstaged files” (toate pe stage). Măsurat pe
  un depozit de test cu 820 de fișiere schimbate, cu aplicația pornită pe el (`HOME` izolat,
  build de debug), printr-un pas nou al scenariilor: `click-at:<x>,<y>` (o apăsare în vederea
  de jos) și timpul fiecărui pas tipărit.
  - `git add` pe 820 de căi: 53 ms; statusul: 30 ms (110 ms pe depozitul proiectului);
  - în aplicație: de la apăsare până la listele citite din nou, 261 ms în debug; un cadru, sub
    2 ms; vederea Commit singură, în release: 97 ms până la liste, 15–20 µs pe cadru.
- Nu s-a reprodus: pe mașina utilizatorului rulau în același timp gate-urile mele (medie de
  încărcare 100–140, `cargo` pe toate nucleele și scriind în `target/`), ceea ce încetinește
  orice program.

### 123m — cutiile worker-ilor și metodele pe părțile lor

- **`kernel::work::Returns<T>`** (nou, cu test): rezultatele mai multor worker-i, fiecare cu
  `ReturnTo` lui; fereastra e trezită o singură dată pe lot, oricâte vin, iar firul UI le ia pe
  toate la poll (`drain`). E ce făcea `reactive::Inbox` pentru un model, fără model: un singur
  loc pentru „trimite și trezește”, scris până acum de mână în fiecare cutie. Cele patru cutii ale
  `Workbench` (`Inboxes`: fișierele citite din nou, citirile într-o codare, cuvintele găsite,
  căutarea întreagă) sunt acum `Returns`; căutarea și cuvintele țin un `ReturnTo` opțional (fără
  fereastră de trezit — teste, snapshot-uri — se face pe loc, ca înainte).
- **Lăsat, cu motivul:** căutarea depozitului (un singur rezultat) ar fi un `Pending`, dar
  are nevoie de anularea joburilor proiectului pe pool-ul lor, pe care `Pending::start_on` nu o
  primește; respectă deja regula (un mesaj și trezirea ferestrei). Confirmarea sincronă a unei
  sesiuni scrise, coada joburilor proiectului și deschiderea unui fișier (două mesaje pe aceeași
  deschidere) nu sunt cutii de felul acesta.
- **Metodele pe părți:** `History::left`, `History::step`, `History::can_go` (navigarea prin
  tab-uri, cu `HISTORY` și `push_history` lângă ea), `EditMoments::lock_hint_due`,
  `SyntaxWork::sweep_due` (cu `SWEEP_EVERY`). Părțile editării stau acum în `parts/editing.rs`
  (`parts.rs` trecuse de 800 de rânduri).

### 123c — module terminate întregi

- `folder-sizes` (21 de locuri), `agent-sessions`, `themes-builtin`, `diagram-files`,
  `log-viewer`, `code-templates`, `binary-files`, `terminal/panel`, `updates`: fiecare dimensiune
  are acum un nume după rolul ei, cu unitatea în comentariu (`TITLE_ROW`, `CRUMB_H`,
  `FILTER_GAP`, `NOTES_TOP_RAISE`…), aceeași valoare. Aceste nouă module nu mai au niciun număr
  în `px(…)` / `with_alpha(…)`. `literal-sizes` 2544 → 2508.

### 123l

- Componenta comună `ds::scroll_hints`: transparența unei benzi a umbririi (`fade_alpha`), banda
  la o margine (`edge_strip`), locul chevronului (`chevron_at`); setările, `paint_cards_row`:
  numele unui card și eticheta lui (`paint_card_name`); căutarea în proiect, `act`: ieșirea cu o
  acțiune (`leave_with`) și unde se deschide un rezultat (`opening`).
- Testele: app 711, kernel 138 (cu `Returns`), ui-components (scroll 32), ui-workbench 212,
  indexing 43, folder-sizes 13 și cele opt module de mai sus trec.

### 123l — Task Manager întreg, `http-client` pe jumătate (402 → 380)

- **Testul pool-ului** (`a_cautious_pool_keeps_to_what_the_server_takes`, picat sub o
  încărcare de 158): al doilea pool pornea înainte ca primul să-și fi închis conexiunile (un
  worker îl mai ținea o clipă), iar serverul de test, la limita lui, refuza. Testul așteaptă
  acum explicit ce spunea deja comentariul lui („conexiunile acestuia închise întâi”).
- **Task Manager**: nicio funcție peste 80 (11 împărțite): grupul operațiilor
  (`push_operations`), părțile aplicației din demo (`app_parts`), textele de stare
  (`write_status`), meniul (`popover_size`, `popover_anchor`), rezumatul (`paint_summary_line`,
  `paint_card_reading`), graficele (`reported_charts`, `chart_look`, tipul `Charts`),
  colectorul (`part_line`, `spread_threads`), bara de unelte (`paint_tool`, `paint_choice` — o
  singură funcție pentru cele două alegeri în segmente, care erau aproape la fel —,
  `paint_more`, `paint_filter_over`, `paint_status`), detaliul (`paint_back`,
  `paint_detail_head`, `paint_owner`, `paint_part_actions`, `paint_gone`), așezarea
  (`summary_form`, `lay_summary`, `split_detail`, `lay_table`, `row_height`) și rândul unei
  părți (`paint_part_table`, `paint_cell`, `paint_trend`, `paint_part_compact`).
- **`http-client`**: comenzile modulului (`contribute_commands`), corpul GraphQL
  (`paint_graphql`), WebSocket-ul (`ws_stream`, `handshake_error`), trimiterea unei cereri
  (`take_digest`, `store_cookies`, `header_value`, `digest_answer`, `is_body_header`,
  `leaves_trust`, `origin`), formularul (`BodyParts` în locul unui tuplu de șase valori,
  `auth_parts`, `apply_directives`; `BodyKind` are acum `Default`), desenul răspunsului
  (`paint_preview_wait`, `rewrap`, `paint_line` cu `LineDraw`, tipul `Wrapped`) și HTTP/2
  (`connect_tcp`, `session`, `send_body`, `answer_headers`).
- Testele: task-manager 107, http-client 134, http-transport 15 trec.

### 123l — `http-client` și `theme-studio` întregi, `remote-projects` pe drum (380 → 361)

- **`http-client`** (nicio funcție peste 80): apăsările din editor (`press_field`,
  `toggle_setting`, `show_tab`, `press_row`, `toggle_bulk`), lanțul cererilor (`paint_edges`,
  `paint_cards`, `paint_bar`), mediile (`paint_env_bar`, `paint_env_tabs`, `paint_variables`,
  `paint_variable` cu `VarGrid`, care întoarce zonele rândului în loc să primească un al
  patrulea argument) și rularea unei cereri: `job/steps.rs` nou, cu pașii lui `execute`
  (`run_before`, `run_after`, `outgoing`, `send_options`, `client_certificate`, `keep_body`,
  `write_saved`, `own_variables`, `prepared_options`, `send`, `done`, tipurile `Variables` și
  `Kept`).
- **`theme-studio`** (nicio funcție peste 80): filtrul temelor (`paint_base_filter`), comutatorul
  întunecat / luminos (`paint_light_switch`), antetul (`paint_studio_title`, `paint_changes`),
  cadrul (`paint_navigation`, `paint_footer`), catalogul (`surfaces`, `effect_entries`),
  controalele (`paint_segments`, `paint_icons`, `paint_global`), efectul (`effect_title`,
  `paint_effect_sections`), clicul (`press_part`, `choose_row`, `pick_token`) și galeria
  (`paint_gallery_head`, `paint_presets`, `paint_kinds`, `paint_thumbs`, `gallery_section`,
  `GalleryCards`, `CARD_PAD`).
- **`remote-projects`**: contribuțiile modulului într-un fișier al lor (`contributions.rs`:
  vederile, comenzile, transferurile, meniurile), pornirea sesiunii (`session_state`,
  `start_jobs`, `follow_saves`, `follow_moves`), asistentul (`choose_protocol`,
  `choose_write_as`, `choose_account`, `ask_folders`), jurnalul transferurilor
  (`paint_log_header`, `paint_transfer`), sumele de control (`paint_algo_row`, `paint_sum_row`,
  `Pen` nemaifiind desfăcut într-un tuplu) și fereastra de conectare (`paint_steps`,
  `paint_step`, `paint_accounts`).
- **Un comentariu desprins:** la `theme-studio`, comentariul lui `paint_pills` rămăsese deasupra
  altei funcții după o tăiere; pus la loc (clippy îl arată, deci nu e altul nicăieri).
- Testele: http-client 134, http-transport 15, theme-studio 34, remote-projects 136 trec.

### 123l — `remote-projects` și `git` întregi (365 → ~340)

- **`remote-projects`** (nicio funcție peste 80): rândul unui fișier schimbat
  (`paint_changed_file`), proprietarul și grupul (`paint_account_choices`), antetul revizuirii
  (`paint_review_head`), câmpul de conectare (`field_label`, `field_icon`,
  `paint_field_buttons`), antetul fișierelor de urcat (`paint_pending_header`, `header_button`
  — o închidere care ținea cinci valori a devenit o metodă), progresul transferului
  (`paint_applying`).
- **`git`** (nicio funcție peste 80, 13 împărțite):
  - contribuțiile pe comenzi, meniuri și fereastră; lista de comenzi în două tabele
    (`repository_commands`, `branch_commands`, cu `keyed` / `command` funcții, nu închideri);
  - jurnalul: așezarea panourilor (`lay_panels` → `Panels`), antetele, commit-urile, detaliile,
    separatoarele, filtrul deschis; rândurile (`paint_node`, `paint_entry_text` + `LogColumns`);
    apăsarea (`part_pressed`, `press_hit`); părțile ca controale (`date_refocus`,
    `follow_drags`, `files_shown`, `files_searching`); detaliile (`paint_commit_head`);
  - lista filtrului (`popup_rect`, `paint_popup_row`, `paint_popup_empty`, `paint_popup_foot`);
  - diferența din fereastra de commit (`settle_wrap`, `paint_diff_line` + `DiffPlace`,
    `paint_code_pieces` + `CodeLines`), mesajul (`paint_amend`), fereastra andocată
    (`docked_bounds`);
  - dialogul de push (`paint_remote_row`, `paint_branch_table`, `paint_boxes`, `PushColumns`);
  - modelele: staging (`committed`, `amend_to`, `amend_read`) și decorațiunile
    (`looked_now`, `diffed`).
- **Un strat mai puțin:** commit-urile jurnalului desenau starea goală pe stratul vederii și
  rândurile pe un strat nou; acum toate pe un singur strat tăiat la listă (ce se vede e același:
  starea goală era deja înăuntrul listei).
- **Un comentariu greșit:** `paint_message` spunea „Returns its height” și avea două prime
  rânduri; nu întoarce nimic — comentariul spune acum ce face.
- Testele: git 217, remote-projects 136 trec.

### 123l — `diagram-editor` și `database/diagram` întregi (346 → 332)

- **`diagram-editor`** (nicio funcție peste 80):
  - **panoul de proprietăți** (282 de linii): cinci închideri cu până la 8 argumente fiecare
    (`heading`, `label`, `number_row`, `swatch_row`, `switch_row`) au devenit `Rows`, un builder
    al formularului cu o metodă pe fel de rând, plus `page_rows` / `cell_rows`; desenul e același;
  - paleta (`shown_groups`, `paint_section_header`, `paint_drop_outline`), conexiunile
    (`paint_dot`, `dotted_line`, `paint_dragged`), forma unui stil (`shape_kind`), pagina
    (`paint_drawing`), selecția (`paint_handles`, `paint_outline`);
  - **două duplicate scoase:** eticheta de pe o linie se calcula în două locuri la fel
    (`label_on`), iar conturul în patru laturi era scris de două ori (selecția și forma trasă din
    paletă): acum `paint_outline`, una.
- **`database/diagram`** (nicio funcție peste 80): relațiile (`paint_edges`, `paint_cards`,
  `label_spot`), lista relațiilor găsite (`paint_list_head`, `paint_found_row`, `list_items`,
  felul unui rând `Kind` mutat din funcție la nivelul fișierului), bara (`paint_neighbors`,
  `paint_legend`), fereastra unei linii (`popover_anchor`, `popover_rect`, `popover_actions`),
  comenzile (`open_edge_named`, `table_named`, `table_command`) și așezarea (`links_among`,
  `place_alone`, `lanes`, `way`, `Draft` la nivelul fișierului).
- Testele: diagram-editor 76, database-diagram 29 (cu cele ale așezării) trec.

### 123l — terminalul întreg (332 → ~326)

- **Contribuțiile** într-un fișier al lor (`contributions.rs`: `views`, `commands`, `answers`,
  `menu`, `sleep_hint`); `activate` doar le cheamă.
- **Desenul vederii:** zonele (`place_areas`), sesiunea urmată (`follow_session`), somnul anunțat
  (`tell_sleep`), ecranul adus jos după un gest (`snap_to_bottom`), sesiunea pusă la zi
  (`sync_session`), ieșirea programului ajunsă din urmă (`catch_up`), încărcarea
  (`paint_loading`), linia de eroare (`paint_line`) și ce se spune peste ecran
  (`paint_over_screen`: banda de final și cardul de somn, înainte desenate în două locuri la fel).
- **Grila** (desenată la fiecare cadru): fundalurile (`paint_backgrounds`), sublinierile
  (`paint_lines`), cursorul (`paint_cursor`), fața unui caracter (`face_of`); funcții generice
  (`impl Fn`), fără apel dinamic pe celulă.
- **PTY:** opțiunile (`pty_options`), starea comună (`new_shared`), parcarea (`new_parking`),
  magazia luată acum sau așteptată (`store_now`).
- **Setările afișajului:** rândurile în două tabele (`look_rows`, `text_rows`), ajutoarele
  (`index`, `named`, `stops`) funcții, nu închideri.
- Testele: terminal-panel 70, pty 78 trec.

### 123l — PHP întreg; un cronometru comun pentru testele de timp (326 → ~315)

- **PHP** (nicio funcție peste 80): legăturile unei variabile (`assigned`, `iterated`, `marked`
  — două ramuri identice dintr-un `if` al lui `foreach` unite, cum a cerut clippy), etichetele
  PHPDoc (`template`, `property`, `set_param`), declarația unei clase (`trait_use`,
  `properties`, `constants`, `enum_case`), tipul unei expresii (`conditional`, `binary`,
  `match_arms`, `cast`), ce nu e folosit (`unused_imports`, `unused_members`, `owner_within`,
  `property_names`) și lexerul (`open_tag`, `block_comment`, `number_end`).
- **`kernel::cpu::Spent`:** cronometrul care măsoară timpul de CPU al firului (mașina ocupată de
  alte programe nu-l lungește) era scris de mână în două teste (SQL, `charts`); acum e unul, în
  kernel, cu testul lui. Al treilea test care pica sub încărcare (65) —
  `a_mark_finds_its_earlier_self_among_many`, 0,04 s din 0,5 permise rulat singur — îl
  folosește, cu aceeași limită.
- **Comentariul lui `budget`** (testele SQL) stătea deasupra altei structuri după o mutare: pus
  la loc.
- Testele: lang-php 116, kernel, ui-components 627, database 580 trec.

### 123l — serverele de limbaj întregi (~315 → ~309)

- `activate` pe două pași (`contribute_services`, `contribute_commands`); componentele
  descărcate (`component_row`, `installed_text`, `missing_text`); pornirea unui server
  (`client_config`, `on_event`, `keep_log`); instalarea unei componente (`claim`,
  `forget_install`, `told_end`); pagina (`licence_rows`, `ask_install`, `ask_uninstall`).
- `page.rs` trecuse de 800 de linii: rândurile și butoanele unui server instalat de utilizator
  sunt acum în `page/install.rs`.
- **O citire în minus:** pornirea citea setările serverelor de două ori (o dată doar pentru
  `idle`); acum o dată, în `client_config`.
- **Ce am greșit pe drum:** un `grep` fără rezultat a oprit un lanț `&&`, iar o schimbare n-a
  fost aplicată; am văzut-o la măsurare și am refăcut-o.
- Testele: language-servers 67 trec.

### 123l — `postgres` întreg (~309 → ~303)

- **Un pas al planului** (`node`, 224 de linii): cele 14 variabile care adunau ce spune pasul
  sunt acum `Gathered`, cu `stat` (statisticile) și `finish` (ce se pune pe pas, ce s-a
  scurs pe disc); câmpurile pasului (`node_field`) și pe ce lucrează (`works_on`) sunt funcții
  ale lor.
- **Interogarea profilată:** planificarea, triggerele, JIT-ul și serializarea au fiecare
  funcția lor de citire (`read_planning`, `read_triggers`, `read_jit`, `read_serialization`);
  sesiunea își începe profilarea (`begin_profile`) și spune ce a strâns (`collected`) în
  funcții proprii.
- **Structura unui tabel:** o coloană (`column_of`), indexurile (`read_indexes`); conectarea
  (`pg_config`).
- **Un duplicat scos:** cererea de oprire către server era scrisă de trei ori la fel (la
  anulare, când s-au primit destule rânduri); acum e `ask_to_stop`. Coloanele unui set nou:
  `columns_of`.
- **O copie în minus:** în `column_of` clippy a văzut o copie inutilă a valorii implicite
  (în buclă nu se vedea); scoasă.
- Testele: db-postgres 51 + 7 trec.

### 123l — mediile HTTP întregi; testul cu serverul blocat (~303 → ~297)

- **`faker`** (250 de linii): clasele pe grupe, o funcție fiecare (`people`, `web`, `code`,
  `business`, `words`); `fake` doar alege grupa. Testul care cere fiecare clasă din documentație
  a prins o greșeală a mea: cazul Shakespeare, scris pe mai multe rânduri, ajunsese la grupa
  greșită; mutat la `words`.
- **Cererea scrisă înapoi** (`to_text`): autentificarea (`write_auth`), corpul (`body_text`),
  multipart-ul făcut din nou (`multipart_text`). **Citirea unui bloc** (`block`): URL-ul pe mai
  multe rânduri (`url_lines`), antetele (`headers_of`), ce urmează (`tail_of` → `Tail`).
- **Importurile:** Insomnia (`insomnia_body`, `insomnia_auth`), Bruno (`bru_dict` — o închidere
  devenită funcție —, `bru_request`); OpenAPI (`request_body_of`).
- **`typing_never_waits_for_a_hung_server`** pica la încărcarea gate-ului (3,5 s din 3 permise,
  0,3 s rulat singur): fiecare tastă e măsurată acum pe ceas, sub 1 s (o așteptare după server ar
  dura cât timeout-ul unei cereri, 10 s — tot prinsă), iar toate împreună în timpul de CPU al
  firului (`kernel::cpu::Spent`), sub aceleași 3 s.
- **De urmărit:** `every_preset_builds_a_keymap_and_keeps_its_shortcuts` a picat o dată în gate
  („meniurile contextuale s-au schimbat”); singur, în suita app-ului (de două ori) și sub
  încărcare (24 de procese, de 5 ori) trece. Fișierul cu diferența era într-o mapă temporară
  ștearsă după test; la următoarea cădere îl păstrez.

### 123l — clientul LSP întreg (~297 → ~292)

- **Serverul fals al testelor** (`fake.rs`, 258 + 179 de linii): răspunsurile pe fel de cerere
  (`completion`, `references`, `rename`, `symbols`, `formatting`, `inlay_hints`, `code_lenses`,
  `links`, `signature`, `diagnostic`, cele despre cuvântul de acolo în `located`, cele fără
  document în `without_document`), locul întrebat într-un `Asked`; bucla lui pe ce reține
  (`note_answer`, `note_asked`), ce răspunde (`initialize`, `answer`) și ce urmează (`told`).
- **Clientul:** ce poate un server (`capabilities_of`, `sync_of`), locurile unei redenumiri
  (`renamed_places`), schemele făcute de sine stătătoare la instalare (`inline_schemas`).
- Testele: lsp-client 111, cele 60 ale app-ului cu servere trec.

### 123l — `sqlite` și `mysql` (~292 → ~285)

- **`sqlite`:** pagina unui tabel (`page_sql`, `key_columns`), un rând `SCAN` / `SEARCH` al
  planului (`scan`), mărimea fișierului (`file_size`).
- **Lăsat cu motiv:** `scanstatus` (91 de linii) e un singur bloc `unsafe` peste API-ul C al
  SQLite, permis printr-un `#[allow(unsafe_code)]` al lui. Ca să-l scurtez ar trebui o a doua
  funcție `unsafe` permisă: mai mult cod nesigur deschis pentru 11 linii. Rămâne în listă.
- **`mysql`:** linia unei scanări din arbore (`scan_node`), setările conexiunii (`base_opts`),
  conectarea cu timp limită (`connect_within`), serverul (`server_of`), cine oprește interogarea
  (`watch_cancel`), valorile unui rând (`values_of`), o coloană (`column_of`).
- Testele: db-sqlite 45, db-mysql 29 + 12 trec.

### 123l — `workspace` întreg (~285 → ~281)

- **Sesiunea:** citită (`saved_group`, `saved_tab`, `saved_tool_window`, `saved_view`,
  `old_terminal` — vechiul terminal citit ca fereastră —, `panels_of`, `sizes_of`, cu `count` și
  `flag`) și scrisă (`group_value`, `tab_value`, `tool_window_value`, `view_value`) cu câte o
  funcție pe parte, în oglindă.
- **Sursele de date:** etichetele și relațiile scrise (`put_relations`).
- **Ascultarea discului** (`hearing`): închiderea care ținea 13 valori e acum `Hearer`, cu pașii
  ei (`hear`, `in_vcs`, `internal`, `kept`, `heard_written`, `heard_entries`), în aceeași ordine
  (fișierele scrise trezesc doar fără schimbări de structură; intrările după).
- Testele: storage 34, fs-local 29 (cu watcher-ul) trec.

### 123l — profilerul întreg (~281 → ~277)

- **Pagina pregătită** (`prepare`, 269 de linii): seriile în timp (`series_of`), cardurile
  (`cards_of`) și fiecare tabel cu funcția lui (`modules_table`, `triggers_table`, `busy_table`,
  `io_table`, `threads_table`, `probes_table`).
- **Rezumatul:** ce adună eșantioanele e `Totals` (cu `add`), firele și modulele (`threads_of`),
  sondele (`probes_of`), rândurile cu tipuri numite (`ThreadRow`, `CounterRow`, `LevelRow`).
- **Desenul:** un tabel al paginii (`paint_heads`, `paint_cell`), lista înregistrărilor
  (`paint_recordings`).
- Testele: profiler 18, profiling 6 trec.

### 123l — `theming` (~277 → ~275)

- **Tema compusă în studio** (`compose`): antetul (`head_line`), culorile interfeței mutate pe
  noul fundal (`remap_line`), sintaxa cu stilul păstrat (`syntax_line`).
- **O opțiune a unui strat setată** (`set`): ghirlanda (`set_garland`) și efectul
  (`set_effect`), cu limitele într-un `Limits`.
- **O greșeală a mea, prinsă de compilator:** prima tăiere a luat `match key` din `get` (care e
  înaintea lui `set` și începe la fel); fișierul (schimbat doar de pasul ăsta) a fost pus înapoi
  și tăierea refăcută pornind de la `set`.
- **Lăsate cu motiv:** `EffectSpec::new` (222 de linii) și `presets::layers` (490) sunt tabele de
  valori implicite, un rând pe fel de efect; împărțite, n-ar spune nimic în plus.
- Testele: theming 43 și ale modulului de decorațiuni trec.

### 123l — `refactoring` și `keep-awake` (~275 → ~270)

- **Comenzile ca tabele:** la amândouă, blocurile `CommandContribution` repetate (patru „pe un
  fișier” la refactorizare, cinci la `keep-awake`) sunt acum un tabel parcurs o dată (tipul
  numit `FileCommand`); meniurile refactorizării în `contribute_menus`.
- **Setările `keep-awake`:** rândurile se puneau la poziții calculate (`rows.insert(at, …)`);
  acum se adaugă în ordine (orele în `hours_rows`, ecranul în `screen_rows`), aceeași ordine.
- **Vederile de redenumire și mutare:** antetul, rândul câmpului, notele (`paint_head`,
  `paint_name_row` / `paint_field_row`, `paint_notes`).
- **Un duplicat scos:** stilul câmpului (un `TextInputStyle` de 14 rânduri) era scris de două ori
  la fel; acum `name_field::field_style`. `ds::field_style` nu se potrivea (marginea 10 în loc de
  12, alt roșu): folosit, ar fi mutat pixeli, deci nu.
- Testele: refactoring 31, keep-awake 20 trec.

### 123l — comparația de fișiere (~270 → ~268)

- **Vederea** (`paint_view`, 191 de linii): derularea pe orizontală (`lay_across`), rândurile
  împărțite (`settle_wrap`), coloanele (`paint_columns`), clicurile pe diferențe
  (`push_change_hits`), rezultatul scris de mână (`paint_by_hand`), barele pe orizontală
  (`paint_across_bars`), „se compară” (`paint_comparing`), lățimea numerelor (`numbers_width`).
  `ds.px` rotunjește: pașii scoși rotunjesc la fel.
- **O celulă:** ce arată (`cell_look`, cu starea rândului în `RowState` și rezultatul în
  `CellLook`), fundalul (`paint_back`), partea schimbată (`paint_change` + `RowAt`), linia făcută
  aici (`make_line`), semnul de continuare (`paint_wrap_mark`).
- **Două greșeli ale mele, prinse de compilator:** o tăiere a scos câmpuri dintr-o construcție
  `CellSpec` de mai sus (aceleași nume); `cell_look` ca metodă ținea tot `self` împrumutat (iar
  memoria liniilor trebuia apoi schimbată) — e acum o funcție liberă care primește doar ce-i
  trebuie. Fișierul a fost pus înapoi din copie înainte de a reface.
- **Rămâne:** `paint_cell` (93 de linii), bucla pe rândurile unei linii lungi.
- Testele: compare 39 trec.
- **O cursă de teste reparată** (`explorer`): un test (`data.rs`) trece interfața pe română
  ținând lacătul `fake::LOCALE` pentru scriere; testele ferestrei comparau etichete traduse fără
  să-l țină pentru citire, cum cere regula scrisă lângă lacăt — gate-ul a prins una citită în
  engleză și comparată cu traducerea română. Cele 9 teste ale ferestrei care compară texte îl țin
  acum (`LOCALE.read_locked()`); rulate de trei ori, trec.
- **Testul meniurilor** (`every_preset_builds_a_keymap_and_keeps_its_shortcuts`) a picat iar în
  gate; mesajul nou a spus ce: meniul fișierului urmărit din depozit (`a.php`) n-avea rândurile
  „Compare with…”. Sub încărcare (32 de procese, suita app-ului de 4 ori) nu l-am putut
  reproduce. Ipoteza: testul aștepta doar starea fișierului nou; propriul `git status` al
  aplicației reîmprospătează indexul, care se aude ca o schimbare a depozitului, iar meniul se
  poate face chiar în timpul recitirii. Testul ia acum meniurile din depozit după ce au rămas
  aceleași o jumătate de secundă (`Wait::steady`). Cauza nu e dovedită: dacă mai pică, mesajul
  spune liniile, iar pasul următor e să scrie și faptele țintei.
- **`a_busy_named_thread_is_seen_with_its_cpu_time`** (`process-stats`) a picat la încărcarea
  156 (gate-ul a compilat totul de la zero): firul lucra 150 ms pe ceas și primise doar 34 ms de
  CPU, testul cere 50. Acum lucrează până își vede 60 ms de CPU (`kernel::cpu::Spent`, cu o
  limită de 10 s) și spune când e gata, în loc de un somn fix de 200 ms; aceeași verificare.
  Testul meniurilor a trecut la gate-ul acesta.

### 123l — app-ul, prima rundă (~268 → ~266)

- **Tooltip-ul ferestrei** (`tooltip_at`, 190 de linii): un lanț de răspundere. Fiecare parte a
  ferestrei își spune tooltip-ul pe rând (`strip_tip`, `bottom_tip`, `top_bar_tip`, `tab_tip`,
  `status_tip`, `tooltip_of`); un pas întoarce „răspuns” (`Some`, cu sau fără tooltip: peste
  butonul de maximizare pe Windows nu se arată niciunul) sau „nu e al meu” (`None`), ca locurile
  care opreau tot lanțul să-l oprească la fel.
- **Cererile vederilor** (`viewer_request`, 181): pe fel — temele (`theme_request`), repornirea
  (`restart_request`), alegerile de fișiere (`pick_request`), ce poate doar fereastra
  (`window_request`); trei cereri care făceau `relayout(); return;` cad acum în același
  `relayout` de la sfârșit.
- **Alegerile din setări** (`settings_action`): aspectul (`look_choice`), tastatura și limba
  (`input_choice`), modulele (`modules_choice`), câmpurile blocurilor (`block_choice`).
- **Evenimentele ferestrei** (`event_inner`): arătată din nou (`on_shown`), ascunsă
  (`on_hidden`), părăsită (`on_left`), numărată de profil (`count_cause`).
- **Un duplicat scos:** patru ramuri identice ale meniurilor părților (vederea de jos, o vedere,
  o bară, un panou lateral) sunt un tabel parcurs o dată (`MenuRun`); restul rândurilor cu
  prefix în `prefixed_row`.
- **Clicurile pe chenar** (`click_chrome`): panoul lateral (`click_side`), antetul lui
  (`click_side_header`), tab-urile (`click_tab`).
- **Task Manager-ul app-ului** (`app_parts`): fișierele deschise (`files_part`), framework-urile
  (`frameworks_part`), vederile (`views_memory`), un modul (`module_part`), o parte (`app_part`).
- Testele: app 711 trec după fiecare pas.
- **Cadrul** (`render`, 178 de linii — drumul cel mai fierbinte): desenul unui cadru întreg
  (`paint_whole` + `WholeFrame`: primește explicit părțile pe care le atinge, ca împrumuturile să
  rămână despărțite ca înainte; renderer-ul e luat acum abia unde e folosit), limita cheilor de
  glife (`bound_glyph_keys`), arborele de accesibilitate (`begin_access`), stratul plutitor
  (`render_floating`), cadrul lent (`log_slow_frame`, `SLOW_FRAME`), ce a spus placa video
  (`frame_ended`), cadrul păstrat dat înapoi (`ask_kept_release`). Aceleași apeluri, în aceeași
  ordine.
- **Un comentariu mutat din greșeală, pus la loc:** inserând `frame_ended`, documentația lui
  `frame_shown` ajunsese deasupra noii funcții.

### 123l — app-ul, a doua rundă (~265 → ~260)

- **`frame.rs`** trecuse de 800 de linii: desenul cadrului întreg e în `frame/whole.rs`.
- **Așezarea ferestrei** (`layout`, 151): ferestrele de deasupra tuturor (`set_viewports`),
  fereastra de jos (`place_bottom`), panourile laterale (`place_sides`), grupurile de editoare
  (`place_groups`).
- **Completarea** (`update_completion`, 134): lista serverului de limbaj (`ask_served`, care spune
  printr-un `Served` dacă a arătat-o, dacă lista deschisă rămâne cât e așteptată, sau ce se
  alătură motorului propriu). **Un duplicat scos:** ramura „fără inteligență a limbajului” și cea
  „fără context de cod” erau aceleași nouă rânduri; acum `show_without_engine`.
- **Hover-ul** (`hover_content`, 127): panoul lateral (`hover_side`), bara de căutare
  (`hover_find_bar`), vederea (`hover_viewer`), editorul (`hover_editor`); aceleași redesenări și
  același cursor, verificate caz cu caz.
- **Grupul de editoare** (`paint_group`): ce se aduce la zi înainte de desen (`sync_group`).
  **Rămâne la 107:** restul ține împreună `Decorations`, care împrumută deodată câmpuri diferite
  ale tab-ului; ca funcție separată ar împrumuta tot tab-ul, iar desenul textului de imediat după
  n-ar mai avea acces la vederea lui.
- Testele: app 711 trec după fiecare pas.

### 123l — app-ul, a treia rundă (din 27 de funcții lungi au rămas 4)

- **Bara de stare** (`paint_status`): munca în curs și semnele modulelor, zoom-ul, lacătul,
  pastilele resurselor fixate — fiecare o funcție (`push_work_items`, `push_zoom_items`,
  `padlock_item`, `follow_pinned_resources`).
- **Tragerea cu mouse-ul** (`mouse_drag`): tab-ul tras (`drag_tab`), selecția din text
  (`drag_selection`).
- **Acțiunile vederilor** (`viewer_action`): salvarea cerută, vederea cerută, refactorizarea
  aplicată din previzualizare. `OpenView` e acum reexportat de `ui-workbench`, ca restul
  contractului `Viewer`.
- **Meniul unui tab** (`tab_context_menu`): închiderile, împărțirea, acțiunile tab-ului, fiecare
  listă o funcție; o comandă a meniului (`doc_item`) scrisă o dată. Aceleași rânduri, în aceeași
  ordine.
- **Deschiderea ferestrei** (`window_opened`): renderer-ul (`start_renderer`) și clipboard-ul
  (`wire_clipboards`). **Un duplicat scos:** renderer-ul primit de la fereastra de dinainte și
  cel făcut nou erau date workbench-ului prin aceleași cinci rânduri; acum `use_renderer`.
- **Textul tastat** (`type_text`), **meniul listei de proiecte** (`move_to_rows`, `recent_item`),
  **salvarea** (ce urmează după scrierea pe disc: `saved_tab`), **antetul unui panou**
  (`header_actions`), **redeschiderea unei sesiuni** (`ask_reopen`, `take_reopen_found`),
  **copierea cadrelor unei pagini** (`Copies`: imaginea paginii și a popup-ului, cititorul de
  pixeli, cadrul ratat), **intrarea unei pagini** (mouse, text, compunere, tragere),
  **tastele** (`edit_key_of`, `record_key`), **rezultatul unui clic** (ce face doar fereastra
  e acum într-un singur loc: `window_result`), **răspunsul unui dialog** (`on_save_answer`,
  `on_open_target`), **paginile web** (`let_go_unseen`, `keep_made`), **secțiunea Module din
  setări** (`module_rows`, `fill_icons`, `framework_rows`), **semnele din editor**
  (`project_marks`, `marks_key` cu `MarksChoices` în loc de patru flaguri), **desenul
  ferestrei** (`fit_side_headers`, `paint_covered`, `paint_editors`, `paint_over_window`),
  **tastele peste editor** (`home_key`, `viewer_key_of`), **evenimentele aplicației**
  (`decorations_follow`, `focus_changed`, `follow_asked`) și **ale ferestrelor**
  (`window_closed`, `quit_asked`, `share_everywhere`), **`main`** (`print_mcp_header`,
  `handed_to_running`, `read_language_and_keys`, `load_modules_aside`, `Starting::make`).
- **`Workbench::new`** (122 → 105): părțile care pornesc goale își iau valoarea implicită
  (`Cards`, `OverEditor`, `FromApp` au acum `Default`).
- **Rămân, cu motiv:** `Workbench::new` (105) și `modules::load` (154) sunt literalele a două
  structuri de câte 56 și ~70 de câmpuri, un rând pe câmp; `menu_icon` (115) e un tabel de
  pictograme; `paint_group` (107), motivul de mai sus.
- Comportamentul: aceleași apeluri, în aceeași ordine; un singur loc atent verificat — fără
  fereastră, un clic care începe tragerea ferestrei tot își lasă apăsarea (`held = false`),
  ca înainte. Testele: app 711 trec după fiecare pas; build-ul cu `snapshot` compilează.

### 123l — consola de baze de date, prima rundă (36 → 22)

- **Profilul unei interogări:**
  - tabelele: coloanele arătate (`shown_columns`);
  - butonul unei severități (`severity_button`);
  - tastele din graf (`graph_key`);
  - rândurile unui pas (`works_on`, `rows_line`);
  - etichetele muchiilor (`place_edge_labels`);
  - rândul din comparație (`step_cell`, `change_cell`).
- **Meniul vederii de profil** e împărțit pe moduri (`compare_menu`, `graph_menu`, `flame_menu`,
  `tables_menu`, `push_common_rows`), iar **comenzile ei** în cele ale părților
  (`part_command`) și cele cu argument după prefix (`argument_command`); aceleași id-uri,
  aceleași rezultate.
- **Rularea unui profil** (`profile`, 128): conexiunea (`profile_session`), analiza
  (`analyzed`), eșecul (`profile_failed`), rularea încheiată (`profiled`).
- **Exportul:** cum s-a încheiat (`export_ended`: un eșec sau o oprire aruncă fișierul, nimic
  scris pe jumătate nu rămâne); bara lui: timpul (`paint_time`) și nota (`paint_note`).
- **Cardul de hover** (`card`): al unui tabel (`table_card`) și al unei coloane
  (`column_card`); **redenumirea**: stilul câmpului (`name_style`).
- **Mutarea consolelor** (`moved`, 122): ce i se spune utilizatorului (`tell_moved`), ce rămâne
  urmărit (`keep_followed`, scris o dată pentru ambele liste), scrierea listelor
  (`persist_moved`).
- **Rămân, cu motiv:** `commands` (lista de comenzi a modulului) și exemplele de profil
  (`sample.rs`: `report_with`, `indexed`) sunt tabele de date.
- Testele consolei (281) trec după fiecare pas.
- **Gate-ul după runda asta:** totul `ok`, în afară de un test de timp din app
  (`a_silent_servers_card_signature_and_declaration_dont_wait_for_its_timeout`), cu mașina la
  o încărcare de 21: cardul motorului propriu a apărut după 3,04 s, iar serverul își lăsase
  deja întrebarea la timeout-ul lui de 3 s. Rulat singur trece de 5 ori din 5, iar suita app-ului
  trece de două ori la rând. Testul pornește cardul de cod direct (`tips.code.track`), nu prin
  hover-ul mouse-ului împărțit mai devreme. E un test de timp din aceeași familie cu cele de mai
  sus; dacă mai pică, îl măsor cu timpul procesorului, ca pe celelalte.

### 123l — consola de baze de date, a doua rundă (22 → 15)

- **Un duplicat scos:** eroarea unei instrucțiuni era scrisă în jurnal (la locul ei din text,
  cu legătura acolo și diagnosticul) în două locuri la fel, rularea și profilul; acum
  `log_failure`, folosit de amândouă.
- **Rularea instrucțiunilor** (`run`, 161): execuția uneia (`execute` → `Executed`), eșecul ei
  (`statement_failed` cu `Failed`), deschiderea tranzacției manuale (`begin_if_manual`),
  progresul (`running_at`), sfârșitul rulării (`run_ended`), începutul (`LastRun::starting`).
- **Detaliile unui pas** (`sections`, 301): o funcție pe secțiune (`operation_lines`,
  `object_lines`, `estimated_rows`, `compare_lines`, `memory_lines`, `parallel_lines`,
  `wal_lines`); ale instrucțiunii (`statement_lines`, `jit_lines`, `counter_lines`).
- **Pastilele sumarului** (`pills`, 156): bufferele (`push_io_pills`), workerii
  (`workers_pill`), istoricul serverului (`history_pill`).
- **Celulele tabelelor și ale arborelui** (`table_cell`, 230; `cell`, 175): câte o funcție pe
  coloana cu logică (`name_cell`, `access_cell`, `rows_cell`, `dead_cell`, `analyzed_cell`;
  `self_cell`, `total_cell`, `buffers_cell`).
- **Bara profilului** (`paint_bar`, 281) e acum în `view/paint/bar.rs` (fișierul trecuse de
  800 de linii): ce încape (`fit_bar` → `BarFit`; lățimile într-un `BarWidths`), insignele
  (`bar_badges`, `paint_badges`, `badge_tip`), modurile, filtrul, uneltele, instrucțiunea, un
  buton al barei scris o dată (`bar_button`, `menu_button`). Lățimile insignelor se măsoară
  acum o dată pe cadru, nu de trei ori.
- **Lista „literal-sizes”:** cele 20 de mărimi ale barei s-au mutat cu ea în `bar.rs`; totalul
  fișierelor (49) e același.
- **O greșeală a mea, reparată:** mutarea barei a scos întâi codul din `paint.rs` și n-a putut
  scrie fișierul nou (dosarul lui nu exista); am refăcut fișierul din copia de dinainte de bară,
  repetând pașii. Testele consolei (281) trec.
- **Gate-ul după runda asta:** totul `ok`, în afară de un test de timp din `agent-sessions`
  (modul neatins acum): `the_list_scrolls_by_its_thumb` cere ca bara să ceară un cadru pentru
  estompare „după o vreme”; la o încărcare de 20, vremea aceea poate trece înainte de desenul
  următor. Rulat singur: 5 din 5.

### 123l — consola (a treia rundă) și `ui-components` (prima rundă)

- **Consola:** celulele tabelului de profil și ale arborelui au acum câte o funcție pentru
  fiecare coloană cu logică.
- **`ui-components`** (componentele tuturor modulelor; fiecare schimbare ajunge peste tot,
  la aceleași valori):
  - **tabelul comun** (`data_grid`):
    - fereastra unei valori lungi, cu subsolul ei (`paint_big_footer`);
    - bara, așezată pe cele două părți (`place_right`, `place_left`);
    - apăsarea: marginea rândurilor (`press_gutter`), o celulă (`press_cell`), un câmp al barei
      (`press_field`) și golirea lui (`clear_field`, scrisă o dată pentru toate trei);
    - filtrul: simbolurile (`symbol`, un singur tabel în locul a șapte ramuri), textele între
      ghilimele (`quoted`), numerele (`number_end`).
  - **ghirlanda:** laturile (`garland_sides`, cu `Lit`).
  - **pașii unui asistent:** cercul unui pas (`paint_step_circle`).
  - **rândul unei setări:** textul (`paint_row_text`).
  - **segmentele:** pista (`paint_track`), fundalul unui segment (`SegmentGround` în loc de
    două flaguri), culoarea (`segment_color`), eticheta (`segment_label`).
  - **antetul unui card pliabil:** mânerul (`paint_handle`) și pictograma (`paint_tile`). Am prins
    înainte de testare o diferență de rotunjire (mânerul și-ar fi calculat mijlocul din
    marginea rotunjită, adică sub un pixel mai jos); acum îl primește exact.
  - **jurnalul de linii** (`log_view`): culorile codului le face cache-ul lor
    (`CodeRuns::paint`); ora unei linii (`paint_time`).
  - **eticheta unui rând din liste:** culoarea (`label_color`), potrivirile căutării
    (`draw_marked`), pictograma de după ea (`after_icon`).
- **Rămân, cu motiv:** `palette.rs` (`dark`, `light_fallback`, `from_theme`): tabele de culori.
- Testele `ui-components` (627) trec după fiecare pas.

### 123l — `ui-components`, a doua rundă

- **Coloanele care încap** (`columns::fit`, 116): câtă loc cer (`needed`), care pleacă întâi
  (`next_to_leave`), lățimile (`widths_of`); aceleași reguli, scrise o dată.
- **Meniul tabelului comun** (`context_menu`, 130): al editorului mare (`big_menu`), al
  antetului (`header_menu`), al unei celule (`cell_menu`, cu `filter_menu` și `edit_rows`);
  un rând al meniului scris o dată (`item`).
- **Comenzile lui** (`command`, 141): cele pe coloane și rânduri (`column_command`), editările
  (`edit_command`), ce vine din afară (`set_from_outside`). **O greșeală a mea, prinsă de
  teste:** o înlocuire nimerise ramura `_ => return false` din `match`-ul mărimii paginii, nu
  pe cea a comenzii; trei teste au căzut, am pus-o la locul ei.
- **Barele lui:** filtrele (un câmp: `paint_filter_field`; fără filtrare: `paint_filter_limit`)
  și bara de sus (`toolbar_spec` cu `BarWidths`, textele ei: `bar_texts_now`, totalul:
  `paint_total`, câmpurile cu alegeri: `paint_bar_dropdown`, `paint_submit`, `paint_range`,
  butoanele uneltelor: `paint_tool_button`; pictogramele într-un tabel: `tool_icon`).
- Testele `ui-components` (627) trec.

### 123l — `ui-components`, a treia rundă

- **Diagramele:**
  - **arborele** (`tidy`): **un duplicat scos**, așezarea unui subarbore lângă cei deja puși
    după conturul lor, scrisă de două ori (pentru copii și pentru rădăcini); acum `beside`.
    Separat: ordinea în adâncime (`depth_first`), contururile de jos în sus
    (`subtree_contours`).
  - **graful pe niveluri** (`layered`): bucla unui nod (`loop_room`), mărimile pe axa
    nivelurilor (`down_sizes`), muchiile întoarse (`forward_edges`), nodurile ascunse de pe
    muchiile lungi (`hidden_chains`), benzile nivelurilor (`level_bands`), întinderea
    (`across_extent`).
- **Calendarul** (`date_range`): antetul lunii (`paint_month_head`), fundalul unei zile
  (`paint_day_ground` cu `DayMarks`).
- **Tabelul-arbore** (`tree_table`): antetul (`paint_header`), un rând (`paint_row`) cu
  fundalul (`paint_row_ground`), prima celulă (`paint_first_lead`), celula pliată
  (`folded_first`), bucățile de text ale unei celule (`paint_spans`).
- **Lista de alegere** (`picker`, a tuturor dropdown-urilor): unde se deschide (`placed`),
  căutarea (`paint_search`), rândurile pregătite (`prepare_rows`), subsolul cu taste
  (`paint_picker_footer`), urmărirea tastelor (`follow_highlight`), un rând (`paint_row_at`).
- **Lista comună** (`list_view`, a tuturor arborilor și listelor): rândurile fixate
  (`pin_rows`), cele în vedere (`rows_in_view`), trecerile de desen (`passes`), ce s-a
  desenat data trecută (`forget_drawn`), bara (`paint_bar`); un rând: fundalul
  (`paint_row_ground`), căsuța (`paint_check`), decorațiile (`paint_decorations`), semnul
  dinainte (`paint_lead`), punctul de pe pictogramă (`paint_icon_dot`).
- Testele `ui-components` (627) trec după fiecare pas; și cele ale editoarelor de diagrame și
  ale consolei, care le folosesc.
- **Gate-ul după runda asta:** a picat un test din `remote-projects`
  (`what_waits_shows_in_the_editor_the_tree_and_the_button`, la o încărcare de 44). Cauza e în
  test, nu în cod: testul aștepta lista de trimis a modulului, dar bara de upload citește lista
  așa cum o are vederea (`with_shown`), spusă puțin după, printr-un mesaj. Sub încărcare, bara
  era citită prea devreme. Am verificat că schimbările mele din `upload_bar.rs` (ajutorul
  `kernel::paths::relative`, identic cu cel scos; `Divider`; jetoanele de mărime, aceleași
  valori) nu ating logica. Testul așteaptă acum bara însăși (aceeași verificare); trece de 3
  ori din 3 în suita modulului.

### 123l — `ui-components`, a patra rundă (gata, în afară de paletă)

- **Câmpul pe mai multe rânduri** (`multiline`): cutia și zona textului (`place_text`), textul
  unei linii (`paint_line_text`), selecția și semnele de pe ea (`paint_line_marks`), cursorul
  (`paint_caret`), lungimea subiectului (`paint_subject_count`). Desenul lui e acum în
  `multiline/paint.rs` (fișierul trecuse de 800 de linii).
- **Cardul de indiciu** (`hint_card`): butoanele măsurate (`measured_buttons`), antetul
  (`paint_card_head`), textul (`paint_card_text`), butoanele (`paint_card_buttons`), inelul de
  spotlight (`paint_spotlight`).
- **Extractoarele tabelului:** lățimea (`extract_width`), un rând (`paint_extract_row`), titlul
  unui grup (`paint_pop_heading`), nota (`paint_pop_note`), pictogramele unui rând
  (`pop_icon`).
- **Graful flamă** (`icicle`): legenda (`paint_legend`), firul (`paint_crumbs`), axa
  (`paint_axis`), o bară (`paint_cell`), restul (`paint_rest`).
- **Tabelul comun** (`paint_table`, 473 de linii), acum în pașii lui, în aceeași ordine de
  desen: celulele (`paint_cells`; fundalul uneia: `paint_cell_ground`, valoarea ei:
  `paint_cell_value`, ce e peste ele: `paint_cell_marks`), editorul din celulă
  (`paint_editor`), numerele rândurilor (`paint_numbers`), anteturile (`paint_headers`; unul:
  `paint_column_header`), nimic de arătat (`paint_nothing`), barele (`paint_scrollbars`).
  **O greșeală a mea, prinsă înainte de teste:** în valoarea celulei pusesem locul coloanei la
  0, ceea ce ar fi dat aceeași lățime tuturor barelor care țin locul rândurilor încă nevenite;
  acum îl primește.
- **Rămân, cu motiv:** `palette.rs` (`dark`, `light_fallback`, `from_theme`), tabele de culori.
- Testele: `ui-components` 627, consola 281, `explorer`, `http-client` trec.

### 123l — `markdown`, prima rundă: diagramele (33 → 24)

- **Cum am verificat că desenul a rămas același:** testele modulului verifică mai ales că
  textele apar, nu pozițiile. Pentru fiecare diagramă refăcută am pus, temporar, așezarea veche
  (din copia de dinainte) lângă cea nouă și am comparat scenele întregi (`assert_eq!` pe
  `Scene`, care e `PartialEq`) pe exemple care ating fiecare ramură: toate au ieșit identice;
  testul temporar e apoi scos.
- **Diagrama de secvență** (`layout`, 390): o structură `Run` (coloanele, cele două scene,
  rândul, activările, blocurile deschise, numerotarea, întinderea), cu o metodă pe fel de
  element: mesaj către sine, mesaj, notă, sfârșit de bloc, încheiere; coloanele (`columns`).
- **Stările** (`composite_groups`, `state_size`, `draw_state`, `transition_edges`),
  **clasele** (`class_nodes`, `relation_edges`, `draw_class`, `member_rows`), **git**
  (`Lanes` cu `point`, `at`, `color`; `paint_branch`, `commit_mark`, `commit_labels`),
  **harta mentală** (`node_sizes`, `branch_line`, `node_shape`), **ER** (`column_widths`,
  `relation_edges`, `draw_entity`), **Gantt** (`paint_sections`, `paint_time_axis`,
  `paint_task`), **XY** (`XyPlot::at`, `xy_categories`, `value_range`, `paint_value_grid`,
  `paint_categories`, `paint_xy_series`), **Sankey** (`sankey_depths`, `order_columns`,
  `ribbon_ends`), **călătoria** (`paint_journey_sections`, `paint_journey_task`).
- **Rămâne, cu motiv:** `tex::symbol`, tabelul simbolurilor.
- Testele modulului (96) trec.
- **Gate-ul după runda asta:** totul `ok` în afară de un test din `explorer`
  (`a_chevron_slides_a_click_chooses_a_double_click_acts`, la o încărcare de 44): testul
  aștepta oprirea alunecării rândurilor citind pozițiile din ultimul desen; sub încărcare
  alunecarea se termina după acel desen (după ceas), iar clicul cădea pe rândul de deasupra.
  Testul desenează acum o dată în repaus înainte de clic (aceleași verificări). Rulat singur:
  5 din 5; suita modulului, de 3 ori la rând.

### 123l — `markdown`, a doua rundă

- **Desenul documentului** (`paint_view`, 221): trecerile lui, în aceeași ordine
  (`sync_layout`, `paint_shapes`, `paint_texts`, `paint_scrolled_code`, `paint_code_bar`,
  `paint_badges`, `paint_floating_buttons`); un `Frame` (unde e vederea, cât e derulată) dă
  `visible` și `offset`, aceleași pentru toate. Nu am cum să-l compar automat ca imagine:
  ordinea straturilor și formulele pozițiilor sunt verificate de mână.
- **Accentele din formule** (`accent`, 174): forma fiecăruia (`accent_item` cu `AccentRoom`),
  tilda (`tilde`), punctele (`dots`), acolada (`brace`).
- **Blocurile de cod** (`code_lines`): rândurile tăiate (`wrap_rows`), rama și eticheta limbii
  (`code_frame`), codul care se derulează pe orizontală (`scrolled_code`); **tabelele**
  (`table`): lățimile coloanelor (`table_widths`), liniile (`table_lines`).
- **Comparate cu desenul de dinainte** (scenele întregi, pe exemple care ating fiecare
  ramură): formele nodurilor din flowchart (toate 14, plin și punctat: `polygon_of`,
  `cylinder`), capetele liniilor (toate 11, în două direcții: `HeadFrame`, `crow_foot`,
  `cross`), cutiile C4 / cerințe / arhitectură (`card_size`, `box_edges`, `box_groups`),
  diagrama de blocuri (`block_arrows`), tabla kanban (`kanban_card`): toate identice.
- **Gate-ul după runda asta:** totul `ok` în afară de un test din app,
  `a_signature_the_server_cant_give_is_the_built_in_engines`, care a așteptat 30 s cardul
  parametrilor motorului propriu: nu e o încetineală, ci o cursă rară. **Am reprodus-o:** 1 din
  24 de rulări simultane, mereu în același caz (serverul răspunde gol la `signatureHelp`, după
  ce o cerere a fost anulată de tasta următoare). Pe codul de acum, apoi: 0 din 48 și 0 din 30
  (lângă șase suite întregi, la o încărcare de 289); pe codul de dinainte de împărțirea textului
  tastat și a completării (fișierele puse temporar înapoi): 0 din 24. Cu o rată de ~1 la 100,
  asta **nu dovedește** nici că e a mea, nici că nu e; drumul cardului (`update_param_hint`,
  răspunsurile serverului) nu l-am atins, iar ordinea pașilor din `type_text` e aceeași. E o
  problemă de cercetat separat (un răspuns gol care sosește după ce cererea lui a fost
  înlocuită pare să lase cardul să aștepte).
- **Sub o încărcare extremă (105), alte trei teste de timp din app** au picat câteodată, câte
  unul pe suită: meniurile (`every_preset_builds_a_keymap…`, o rulare git care întârzie), un
  fișier mare la insight (o limită de timp) și vederea care acoperă fereastra (cererea ei de
  cadre e deja scadentă când testul o caută). Toate trec în gate la o încărcare normală.

### 123l — markdown, a treia rundă: parserele de diagrame, formulele, documentul

- **Ce:** au fost împărțite pe pași cu nume:
  - parserul git (`direction_of`, `option`, `branch_of`);
  - parserul C4 (`c4_relation`, `c4_element`, lista `C4_ELEMENTS`);
  - parserul de blocuri (`arrow`);
  - atomul TeX (`fraction`, `text_font`, `math_font`, `accent_of`, `space_of`);
  - măștile unei formule (`colors_of`, `cover_glyphs`, `cut_to_ink`);
  - delimitatoarele și matricea (`bracket`, `brace`, `column_gap`, `cell_align`, `fences_of`);
  - pornirea documentului (`Walk::new`) și sfârșitul unui bloc de cod (`code_end`);
  - desenul grafului (`group_titles`, `edge_labels`, `paint_group`, `end_label_rect`);
  - așezarea rândurilor de text (`line_room`, `place_atom`, `PlacedLine`).
- **De ce:** fiecare funcție făcea mai multe lucruri deodată, cu tabele de nume amestecate
  printre pașii parserului. Acum un tabel (un font, un accent, un spațiu) se citește și se
  schimbă într-un singur loc, iar pasul parserului rămâne scurt.
- **Cum s-a verificat:** fiecare a fost comparată cu versiunea veche, pe exemple care ating
  toate ramurile:
  - parserele git, C4, de blocuri și TeX: ieșirea (Debug) e identică, inclusiv la erori;
  - formulele: scenele și măștile identice, pentru toate delimitatoarele și matricile, în
    ambele stiluri;
  - graful: șase diagrame (flowchart, graf cu stil, clase, stări, ER, C4), scenele identice;
  - documentul: 168 de elemente identice la două lățimi (imagini, formule, tabel aliniat,
    liste, citat, rupere forțată de rând).
- **Ce aduce:** `markdown` nu mai are nicio funcție lungă, în afară de tabelul de simboluri TeX
  (`symbols.rs`), lăsat așa: e un tabel de date. Totalul a scăzut la 160.
- **La rulare:** aceleași instrucțiuni, aceleași valori, aceiași pixeli.

### 123l — ui-workbench: ecranele aplicației, fiecare comparat scenă cu scenă

- **Ce:** toate cele 26 de funcții lungi din `ui-workbench` au fost împărțite pe părți cu
  nume:
  - meniul contextual (`MenuLook`, `measure`, `place`, `ShownRow`);
  - bara de sus (`BarRow`, o funcție pe fiecare parte: meniul, proiectul, ramura, insigna,
    butoanele ferestrei, butoanele înregistrate);
  - bara de stare (`ItemLook`, `Hits`, `fit_right`, `paint_left`);
  - sertarul de meniuri (`follow`, `place_panels`, `paint_glass`);
  - setările (rândul unui modul cu `paint_check` comun celor două bife, fereastra, căutarea:
    `block_entries`, `theme_entry`, `fingerprint`, `scored`, `take_vectors`, `start_vectors`,
    `paint_result`; paginile de aspect: `paint_card_frame` și `paint_card_texts`, care erau
    scrise de trei, respectiv două ori; clicul: `open_dropdown_at`, `field_click`,
    `content_click`);
  - lista de completare (`ListLook`, `place`, `paint_footer`, `ShownItem`);
  - dialogul (`check_lines`, `paint_check`, `place_card`, `paint_card`, `paint_buttons`);
  - cadrul ferestrelor modale (`panel_width`, `panel_heights`, `frame_of`, `paint_status`,
    `paint_nav_group`);
  - bara laterală, suprapunerea de diagnostic, lista de proiecte, previzualizarea unei
    erori, bara de taburi, tastele meniurilor (`results_key`, `menus_key`, `items_key`,
    `sub_key`), indiciul de parametri.
- **Cum s-a verificat:** scena desenată (`render_api::Scene`, care se poate tipări) a fost
  comparată între codul vechi și cel nou, cu ceasul de test oprit, în cazuri care ating
  toate ramurile: scări 1 / 1,5 / 2, ferestre late și înguste, fiecare hover, fiecare stare
  (bife, submeniuri, căutări, statusuri, animații la mijloc). Toate au ieșit identice.
  Momentele în care o parte cere cadre se compară relativ la primul moment al fiecărei
  rulări. Rotița „în lucru” a cadrului modal se învârte după ceasul real, așa că acel caz a
  rămas doar pe teste. Tastele meniurilor, lista de proiecte și previzualizarea erorii sunt
  verificate de testele lor (212 trec).
- **Ce aduce:** fiecare ecran se citește pe părți; trei duplicate scoase (rama unui card de
  aspect de trei ori, textele lui de două ori, cele două bife ale unui modul).
- **La rulare:** aceleași instrucțiuni, aceleași valori, aceiași pixeli.

### 123l — domeniul bazelor de date și `explorer`

- **Domeniul (`database`):**
  - `expect` (ce se așteaptă la cursor într-un SQL) e scris acum în trei trepte: în grup,
    la locul unui tabel, după clauză (`by_group`, `by_place`, `by_clause`). Ordinea și
    răspunsurile sunt aceleași; schema se copiază doar unde chiar e răspunsul.
  - `level_token` (323 de linii) e acum o funcție scurtă care întreabă pe rând șapte părți
    (`select_word`, `join_word`, `clause_word`, `change_word`, `statement_word`,
    `command_word`, `ddl_word`), brațele în aceeași ordine: primul care ia cuvântul câștigă,
    ca înainte.
  - listele de cuvinte-cheie sunt constante cu nume;
  - `derive` (profilul unei interogări) e pe trecerile lui (`gather_divisors`, `node_times`,
    `cte_readers`, `own_shares`, `shares_of_totals`, `hot_path`);
  - `operand` (cititorul de condiții) pe citirile lui (`value_list`, `cast_suffix`,
    `literal`, `cast_call`, `typed_literal`, `call`), în aceeași ordine;
  - alinierea a două planuri (`common`, `pair_swapped`, `best_wrap` și `unwrap_into` mutate
    într-un fișier al lor, `compare/wraps.rs`).
  - Verificat: cele 580 de teste ale crate-ului trec după fiecare pas.
- **`explorer`:** toate cele 21 de funcții lungi împărțite: meniul unui rând, vederea de
  date (lista, titlul, un rând de tabel, antetul, tabul de date, tabul de structură), ferestrele
  de schemă (formularul de tabel nou, cheile, indexurile, ce rulează, benzile), fereastra de
  surse, previzualizarea, modelul datelor unui tabel, arborele (doi constructori comuni,
  `Row::leaf` și `Row::folder`, în locul a șase literale lungi), ciorna SQL a unui formular,
  mutarea unui fișier.
- **Cum s-a verificat:** meniurile și rândurile arborelui comparate pe fiecare fel de rând;
  fiecare desen comparat scenă cu scenă cu codul vechi (o rotiță care se învârte după ceasul
  real lăsată deoparte, iar unde citirea pe fundal face desenul neregulat, comparația
  repetată până iese la fel). Toate identice; testele explorer-ului (265) trec.
- **La rulare:** același lucru; singura schimbare e că schema din `expect` nu se mai copiază
  la fiecare întrebare, ci doar unde e chiar răspunsul.

### 123l — consola de baze de date

- **Ce:** toate desenele consolei sunt împărțite pe părți cu nume:
  - fereastra istoricului (numărul găsit, rândurile, instrucțiunea aleasă, butoanele, stările
    goale; lista nu mai e copiată la fiecare cadru ca să fie desenată, ci luată și pusă
    înapoi);
  - fereastra de salt (antetul, un rând cu butoanele lui și numele luminat, partea de jos);
  - bara (textele ei, `BarTexts`; anunțurile; lățimile pentru așezare; un buton, o „pastilă”,
    starea);
  - fereastra de confirmare (sursa, motivele, codul, bifa, butoanele);
  - profilul: concluziile (cardul: rama, antetul, rândurile, SQL-ul, butoanele), comparația a
    două profile (fiecare rând al antetului, secțiunile concluziilor), diagrama (urmărirea
    pasului ales, muchiile, etichetele, cardurile; un card: antetul și rândurile), cadrul
    vederii, panoul lateral (fundalul, un antet, părțile), detaliile (un rând de fiecare fel).
  - Lista de comenzi e în două tabele (rularea; consolele), în aceeași ordine.
- **Cum s-a verificat:** fiecare fereastră comparată scenă cu scenă cu codul vechi (6–16
  cazuri fiecare: lățimi, scări, hover pe fiecare buton, liste lungi și goale); profilul
  întreg (cele patru vederi, două lățimi, un pas ales, comparația) — 7,8 MB de scenă, identice
  după fiecare pas. Testele consolei (281) trec.
- **Lăsate:** `sample.rs` (`report_with`, `indexed`): profilul demonstrativ scris literal,
  nod cu nod; e date, nu logică, ca tabelele lăsate înainte.

### 123l — ultimele crate-uri: funcțiile cu logică, toate sub 80 de linii

- **Ce:** fiecare funcție lungă rămasă cu logică e împărțită pe pași cu nume, în aceeași
  ordine:
  - **graficele:** exportul SVG (axele, liniile, semnele, o felie, legenda) și așezarea
    (legenda, locul desenului, punctele, histograma, categoriile, barele, liniile; mutată
    într-un fișier al ei, `geometry/marks.rs`); panoul seriilor (titlul, rândul seriilor,
    câmpurile, opțiunile, butonul de jos; `Pen::button` desenează un buton și îi ține locul,
    în locul a nouă blocuri la fel); tabelele unei pagini HTML (numele unui tag, rândurile și
    celulele);
  - **desenul pe placa video:** cadrul (ce se desenează, redimensionarea, tranzacția ferestrei
    pe macOS, un cadru sărit, desenul lui; cele două fanioane ale lui într-un tip cu nume,
    `Drawing`), contextul (shaderele, cele trei layout-uri; legătura unei imagini făcută într-un
    singur loc, `image_bind_group`, unde era scrisă de două ori), blurul (layout-ul, o trecere
    pe toată ținta), pregătirea cadrului (golirea, glifele); plăcile vectoriale (operațiile,
    culorile, ponderile, ordinea, celulele);
  - **fereastra (macOS, Windows, Linux):** evenimentele aplicației (aducerea în față, meniul,
    sursa tastaturii, accesibilitatea, tastele modificatoare) și ale ferestrei (compunerea
    IME, butoanele mouse-ului, fișierele trase, modificatoarele); deschiderea (atributele, ce
    se face cu fereastra făcută); regiunea paginilor pe Windows (colțurile, o gaură, fiecare
    `unsafe` cu siguranța lui scrisă); un nod de accesibilitate;
  - **componentele comune:** cursorul (urma lui, strălucirea), câmpul de text (locurile
    caracterelor ținute, cursorul);
  - **modulele:** chat-ul agentului (starea, câmpul, permisiunea, adaptorul lipsă), panoul de
    servicii (arborele: copiii, ce se arată, rândurile; panoul: așezarea, nimic încă, niciun
    tab), canvas-ul de cod (ce face un clic, editarea pe loc, muchiile), comparația de
    fișiere (un rând de text, `TextRow`), arborele proiectului (folderele schimbate, ce a citit
    firul de listare, ce a dispărut; lipirea: operația urmărită și lucrul pe worker,
    `PasteRun`; căutarea: segmentele numelui, folderul scurtat, fundalurile rândurilor),
    fereastra lucrului în curs (un rând, un program oprit), Emmet (atributele), temele
    (alegerile unei opțiuni, culoarea din paletă), setările pauzelor (cardurile, aspectul,
    pornirea), pagina de calitate (unealta găsită, starea), ornamentele de colț (câte o funcție
    pe stil), diagramele de clase (rândurile, muchiile), documentul draw.io (mesajele), JavaScript
    (limbajele, inteligența), procesele (comanda, ieșirile citite);
  - **domeniul bazelor de date:** lexerul SQL (comentariile și textele citate, restul),
    scopul (dacă e într-un literal, „gaura” cuvântului tastat), nivelurile (o interogare
    deschisă, ce ține o paranteză), `DROP` (felul lui, cuvintele ca o constantă), regulile de
    profil (coloana după care se face join-ul; perechile comparate, tabelele lor), folosirea
    tabelelor (aliasul, indexul, ce s-a citit, problemele), așezarea SQL (`FROM`, `INSERT`,
    join-urile ca o constantă); SQLite (statusul scanării: instrucțiunea, o cifră, un element
    al planului, fiecare `unsafe` cu siguranța lui); CSV (copia, înregistrările; planul
    coloanelor: câte o funcție pe schimbare);
  - **inteligența codului:** definiția unei clase și a unui membru (ce se caută strâns într-un
    tip, `Looking`), injecțiile declarate și suprapunerile; serverele de limbaj: câte o funcție
    pe răspuns.
- **De ce:** fiecare pas are acum un nume care spune ce face, iar o funcție se citește de sus
  până jos fără să sari peste blocuri de 30–60 de linii; un pas se schimbă sau se testează
  singur. Trei locuri scrise de mai multe ori sunt acum o singură dată (butoanele panoului de
  grafice, legătura unei imagini pe placa video, literalele de opțiuni din Emmet și din SQL).
- **Cum s-a verificat:** unde se desenează, scena comparată cu codul vechi, pe cazuri care
  trec prin toate ramurile:
  - panoul de grafice: 54 de cazuri (fiecare fel, una și trei serii, două înălțimi, trei
    hover-uri);
  - plăcile vectoriale: 172 de măști (puține și multe culori, trei scări);
  - câmpul și cursorul: 64 de cazuri (strălucire oprită și pornită, gol, derulat, secret, cu
    selecție); înmulțirea strălucirii păstrată în ordinea ei, ca valorile să fie identice până
    la ultimul bit;
  - chat-ul agentului, panoul de servicii (5 stări), comparația (4 cazuri), căutarea de fișiere
    (5 cazuri), lucrul în curs (10 cazuri; diferă doar rotițele, după ceas), ornamentele de colț
    (18 cazuri, pixel cu pixel), așezarea diagramelor de clase, expansiunile Emmet (16).
  Toate identice. Restul e verificat de testele crate-urilor (580 baze de date, 132
  inteligența codului, 49 draw.io, 45 SQLite, 44 arborele, 23 CSV etc.) și de clippy pe macOS,
  Windows și Linux pentru ce are cod pe sisteme (placa video, fereastra, procesele, SQLite).
- **La rulare:** același cod, aceleași valori. Singurele mici câștiguri: setarea de calitate nu
  mai copiază alegerea salvată (o mută), iar căutarea de fișiere nu mai ține două variabile pe
  care nu le folosea.
- **Lăsate (date, nu logică, cu motivul scris mai sus):** tabelele de culori ale paletei
  (`dark`, `light_fallback`, `from_theme`), presetările și efectele decorațiunilor, simbolurile
  TeX, pictogramele meniului, literalele `LanguageSupport` din `load` și cele ale
  constructorului `Workbench`, profilul demonstrativ (`sample.rs`) și `paint_group` (din cauza
  împrumuturilor). Acestea 12 rămân în lista din `check-deps`, care nu le lasă să crească.

### 123p — măsurat: drumul critic trece prin `code-intelligence` și `refactor`

- **Măsurat** (`cargo build --timings`, dev, rulat de utilizator): 201 crate-uri ale noastre
  reconstruite (`kernel` schimbat), 102 s pe 12 nuclee, ~1010 s de CPU. Nucleele sunt pline de la
  12 s la 88 s, deci minimul cu aceeași muncă e ~84 s.
- **Cele mai grele:** `database` 51 s (44 s analiza tipurilor), `code-intelligence` 39 s (21 s
  generarea codului), `ui-components` 31 s, `http-requests` 29 s, `lsp-client` 18 s.
- **Drumul critic:** `code-intelligence` → `refactor` → `workbench-model` → `ui-components` →
  toate modulele → `app`. `ui-components` și `workbench-model` (pe care stau toate modulele)
  iau din `code-intelligence` și `refactor` doar câteva tipuri mici; de aceea modulele încep abia
  la ~66 s.
- **Ce s-ar câștiga** (estimat din cifre, nemăsurat încă): mutate tipurile acelea într-un crate
  mic de contract, `ui-components` ar porni pe la ~26 s în loc de 41 s: o reconstruire întreagă
  ~102 → ~88 s, iar o schimbare în `code-intelligence` sau `refactor` n-ar mai recompila
  `ui-components`, `workbench-model` și modulele care nu le folosesc direct.
- **Coada:** `platform-winit` era gata de pornit la 12 s, dar a primit un nucleu abia la 88 s;
  ultimele 14 s merg aproape pe un singur nucleu (el, apoi `app` cu legarea, 11 s).

### 123p — măsurat din nou, fără concurență; `refactor` desprins în contract și algoritmi

- **Măsurat din nou:** compilate singure, fără cache, crate-urile de pe lanț sunt mici
  (`code-intelligence` 2,1 s, `refactor` 0,8 s, `workbench-model` 0,9 s, `ui-components` 4,2 s).
  Raportul arăta de ~15 ori mai mult: 12 compilări deodată, iar mașina era încărcată și de alte
  programe. Deci o reconstruire întreagă e dată de numărul de crate-uri (201), nu de lanț; o
  mutare a tipurilor câștigă acolo ~2 s, nu ~14.
- **Ce costă la lucru** (`touch`, apoi aplicația refăcută): un modul 7 s, `ui-components` 26 s,
  `workbench-model` 32 s, `refactor` 39 s (81 de crate-uri refăcute), `code-intelligence` 42 s
  (110), `kernel` 80 s (200).
- **Ce:** `refactor` e acum două crate-uri, în `platform/code/refactor/domain/` (ca
  `database/sources/domain/`, cu regulile clippy o singură dată, în `domain/`):
  - **`refactor-model`** — contractele: planul (`Plan`, `FilePlan`, `Occurrence`…), cum se scriu
    numele (`NameStyle`, `find_word`, `valid_name`), editările (`TextEdit`, `apply_edits`) și ce
    trebuie unui rename, unei mutări și unui Change Signature (țintele, contextele, porturile:
    `Sources`, `Resolver`, `NamespaceRules`, `SignatureSyntax`…), cu testele lor. Depinde doar
    de `kernel`;
  - **`refactor`** — algoritmii (`plan_rename`, `plan_move`, `find_calls`, `apply_plan`…). Dă mai
    departe contractele pe aceleași căi (`refactor::Plan`, `refactor::application::RenameContext`),
    deci niciun modul nu s-a schimbat.

  `workbench-model` și `ui-components` iau acum `refactor-model`; testul lui `workbench-model`
  care face un plan adevărat ține `refactor` ca dependență de test.
- **Cifrele:** o schimbare într-un algoritm de refactorizare reface 27 de crate-uri în loc de 81
  (aplicația, `ui-workbench`, modulele care chiar fac refactorizări). Măsurat cu mașina foarte
  încărcată (OrbStack ~385% CPU): 26–34 s, față de 39 s înainte; o măsurătoare curată cere
  mașina liberă.
- **Lăsat:** `code-intelligence`. `workbench-model` îi ia miezul (trait-ul limbajelor, indexul
  de simboluri), nu doar câteva tipuri: desprinderea ar cere împărțirea celor 10 000 de rânduri în
  model și motor, pentru un câștig doar la schimbările din motor (67 de crate-uri în loc de 110).

### D7 — cele 14 module cu vederi fără model: verificate, excepția scrisă

- **Verificat fiecare:** 8 nu așteaptă nimic (`colors`, `language-levels`, `switcher`,
  `relax`, `running-work`, `services-panel`, `binary-files`, `html-preview`). La alte 5, ce
  rulează pe un worker nu e starea unei vederi: serviciile procesului (`keep-awake` își ține
  modul, `updates` își face verificările programate), comenzile (`host.spawn` în `extractors`,
  `language-servers`), blocurile de setări (`language-servers`) și sursa tabelului din
  `log-viewer`, un flux marcat `// a stream:`. Terminalul își conduce sesiunea vie (PTY-ul) la
  fiecare tastă și cadru; pornirea ei e un singur `Pending`. Trecută printr-un model, fiecare
  tastă ar ocoli printr-un mesaj, fără nimic câștigat.
- **Ce:** regula din `.claude/rules/code.md` spune acum când o vedere n-are nevoie de model și
  când îl primește (în ziua în care așteaptă o citire, un worker sau un răspuns al ei).
- **De ce:** regula spunea „fiecare vedere are model”, iar codul avea 14 excepții nescrise;
  o regulă care nu se potrivește cu codul nu mai e citită ca regulă.

### 123c — toate mărimile scrise ca număr, numite (2484 → 0)

- **Ce:** fiecare `px(număr)`, `with_alpha(număr)` și `ui_font(număr)` rămas a primit un nume
  după rolul lui, modul cu modul, în fișierele modulului: un `const` cu doc-ul care spune ce e
  și unitatea (`/// … (logical pixels)`), lângă desenul care îl folosește. Ce folosesc mai multe
  vederi ale aceluiași modul stă o dată, lângă ele: `views/parts.rs` (clientul HTTP),
  `views/source_line.rs` (consola: linia sursei, comună ferestrelor de parametri și de
  confirmare, care o desenau fiecare a ei), `views/dialog_field.rs` (git),
  `views/page.rs` (refactorizarea). Jetoanele comune (`space::*`) doar unde valoarea chiar e un
  spațiu; niciun modul nu folosește constantele altuia.
- **De ce:** un număr gol nu spune ce e. Cu nume, o schimbare (liniile de stare mai înalte,
  cardurile mai largi) se face într-un loc, iar două desene care trebuie să se potrivească (o
  funcție care măsoară un card și una care îl desenează, în concluziile profilului) nu mai pot
  ajunge să difere.
- **Cum s-a păstrat aspectul:** un număr înlocuit cu o constantă de aceeași valoare dă aceleași
  instrucțiuni; `X * 2.0` doar unde e exact (14 × 2 = 28), ordinea înmulțirilor păstrată. Un
  nume nou putea totuși ascunde unul vechi cu altă valoare (o constantă locală bate un `use
  super::*`). Două s-au prins așa, văzute de compilator (constanta veche rămânea
  nefolosită): `TINT_INSET` în bara de tab-uri (2 în loc de 4: ar fi mutat fundalul colorat al
  unui tab) și `PILL_H` în bara consolei (28 față de 26 al barei); amândouă au acum nume ale lor.
  Un script compară apoi fiecare fișier schimbat cu commit-ul 94e64987a și caută constante noi
  cu nume deja folosite acolo sau în părinții lui: la final nu mai găsește niciuna. Pe drum,
  `POPOVER_GAP` din diagrama bazei de date a devenit `POPOVER_PART_GAP`, ca să nu se citească
  drept jetonul comun `ds::POPOVER_GAP` de lângă el.
- **Pe drum:** opt funcții trecute de 80 de rânduri după formatare, împărțite pe ce desenează
  (linia unei console, numele unui parametru, rândurile de sub un nume, fundalul unui tab,
  lățimea coloanelor din fereastra de diagnostic…).
- **Lista:** `literal-sizes` 2484 → 0; `check-deps` nu lasă să apară una nouă.

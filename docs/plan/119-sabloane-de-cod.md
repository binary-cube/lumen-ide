# 119 — Șabloane de cod: o abreviere + Tab, cu locuri pentru cursor, globale sau ale proiectului

Cerut 2026-12-08: „dacă deschid un HTML nu am autocomplete la taguri; vreau să scriu `doc` și să
dau Tab și să genereze un HTML complet cu tot ce trebuie; să pot face șabloane, cum e ăsta cu
`doc`, și să pot spune unde să poziționeze cursorul; șabloanele globale sau la nivel de proiect;
ceva frumos care să mă ajute să creez șabloanele; ținut cont de structura proiectului, DDD,
design patterns și tot ce e prin proiect”. Apoi: „cred că merge extins și la altele, PHP, JS,
CSS etc., deci la nivel de limbaj”.

Hotărât 2026-12-08: **șabloanele sunt ale limbajelor**, toate, nu ale HTML-ului: orice limbaj
își aduce șabloanele încorporate și locurile lui (ce înseamnă „în clasă”, „într-o regulă”);
modulul `code-templates` nu numește niciun limbaj. **Un singur schelet HTML**, cu `doc` și `!`
ca abrevieri ale lui (Emmet nu-și mai ține scheletul). **Un șablon poate avea mai multe
abrevieri** (prima e cea arătată). Șabloanele globale se dau altora prin **export / import** de
fișier `.toml`.

Numele în cod: **code-templates** (modulul, `templates.*` comenzile), **template** (un șablon),
**abbreviation** (ce se scrie înainte de Tab: `doc`), **body** (textul lui, cu locurile),
**tab stop** (un loc unde sare cursorul: `$1`, `${1:titlu}`), **final stop** (`$0`: unde
rămâne cursorul la sfârșit), **variable** (`$FILE_NAME`, `$SELECTION`…), **scope** (unde e
definit: încorporat, global, al proiectului), **context** (unde se aplică: limbajele, și în ele
unde: în text, într-un tag…), **session** (cât timp Tab sare între locurile unui șablon pus).

## Ce avem deja (punctul de plecare, verificat în cod)

- **Completarea HTML** (`modules/languages/html/src/intelligence.rs`): numele tagurilor apar
  **doar după `<`** (`ContextKind::Vocabulary("tag")`); în textul paginii (`di|` fără `<`)
  `context()` întoarce `None`, deci nicio sugestie. Asta e ce vede utilizatorul ca „nu am
  autocomplete la taguri”.
- **Emmet** (`modules/editing/emmet`): Tab extinde `div.card`, `ul>li*3`, `!` (scheletul HTML5),
  `lorem`. Prin contractul `code_intelligence::Expander` (`expand(line_before, indent, unit) ->
  Expansion { replace, text, cursor }`): **un singur loc** pentru cursor, nimic după.
- **Fragmentele serverelor de limbaj** (`lsp-client/src/snippet.rs`): `${1:a}`, `$0`, alegeri,
  variabile — citite, dar inserate doar cu **primul** loc; restul se pierd.
- **Editorul** (`workbench/editor/keys.rs::expand_abbreviation`): Tab cere primului `Expander`
  al limbajului de la cursor; nu există o sesiune în care Tab sare la locul următor.
- **Precedentul pentru fișiere globale + ale proiectului**: extractorii bazei de date
  (`modules/database/extractors/src/templates.rs`): globale în folderul de configurare
  (`storage::config_dir()/extractors/`), ale proiectului în folderul lui (`.lumen/extractors/`),
  citite pe worker, urmărite pe disc, o eroare arătată ca diagnostic în fișierul ei.

## Ce vede utilizatorul

### Scrie o abreviere și dă Tab

- `doc` + Tab într-un `.html` gol → documentul întreg:

  ```html
  <!DOCTYPE html>
  <html lang="${1:en}">
  <head>
      <meta charset="UTF-8">
      <meta name="viewport" content="width=device-width, initial-scale=1.0">
      <title>${2:$FILE_BASE}</title>
  </head>
  <body>
      $0
  </body>
  </html>
  ```

  Cursorul stă pe `en` (ales, scrii peste el), **Tab** sare la titlu (deja completat cu numele
  fișierului, ales), încă un **Tab** în `<body>`, unde rămâne. **⇧Tab** înapoi. **Esc** sau un clic
  în afară încheie sesiunea (textul rămâne cum e).
- Același număr pus în mai multe locuri (`<${1:div}>…</$1>`) se scrie **o dată, în toate**
  (cursoare multiple, ce avem deja în editor).
- O alegere (`${1|GET,POST,PUT|}`) deschide la locul ei lista comună (`picker::Picker`, ↑ ↓ ↵).
- Locurile sesiunii se văd: un chenar subțire în accent în jurul fiecărui loc, cel curent mai
  aprins; dispare la sfârșit. Un hint mic în bara de stare: `Tab următorul · ⇧Tab înapoi · esc gata`.
- Tab fără abreviere cunoscută face ce face azi (indentare, Emmet).
- **Ordinea când două răspund** la aceeași abreviere: un șablon al proiectului, apoi unul
  global, apoi unul încorporat, apoi Emmet (un lanț, mai jos). `doc` și `!` sunt ale aceluiași
  șablon HTML (Emmet și-a lăsat scheletul).

### În lista de completare

- Șabloanele limbajului apar în lista de completare cu semnul lor (`CompletionKind::Snippet`, nou),
  abrevierea, descrierea scurtă în dreapta, iar în detaliu **previzualizarea** corpului
  (colorată, cu locurile arătate). ↵ sau Tab pe ea pune șablonul și pornește sesiunea.
- **Tagurile HTML și în text**: scriind `di` în conținutul paginii (fără `<`), lista arată
  `div`, `dialog`… ca **abrevieri**: alese, devin `<div>|</div>` (cursorul între ele), cu
  atributele obligatorii ca locuri (`<img src="$1" alt="$2">`). Același vocabular ca după `<`
  (datele MDN pe care le avem), fără să ghicească în textul obișnuit: lista apare doar după
  litere de nume de tag la începutul unui cuvânt și nu se deschide singură în interiorul unei
  propoziții (o literă după un spațiu în mijlocul textului cere ⌃Space).

### „Șabloane de cod”: fereastra în care le faci (partea „frumoasă”)

Deschisă din Settings → Editor → **Șabloane de cod**, din paletă („Șabloane de cod…”) și din
meniul editorului („Salvează selecția ca șablon…”). Un tab al editorului (un view al modulului,
nu un modal: se lucrează mult în el), în trei zone:

- **Stânga — lista** (`TreeView`): grupate după **unde sunt** (Proiect · Global · Încorporate),
  apoi după limbaj (iconița limbajului). Rândul: abrevierea în fontul de cod
  (`Row::code`), descrierea ca subtitlu, un badge pentru „suprascrie unul încorporat”. Deasupra:
  `SearchField` (caută în abreviere, descriere, corp), `+` cu meniul „Șablon nou / Duplică”.
  Clic dreapta: Duplică, Mută în Proiect / în Global, Exportă…, Șterge (pericol, cu întrebarea).
  Încorporatele sunt doar de citit: „Duplică pentru a schimba” (copia, în Global, le ascunde
  pe cele încorporate cu aceeași abreviere).
- **Mijloc — formularul** (`form`): **Abreviere** (`TextInput`, refuzată pe loc dacă e goală,
  are spații sau mai există în același loc și limbaj: `set_edit_error`), **Descriere**,
  **Limbaje** (`Picker` cu mai multe, cu iconițe; „toate”), **Unde se aplică** în limbaj
  (`segmented`: Oriunde · În text · Într-un tag · În cod, după ce oferă limbajul), **Unde e
  păstrat** (`segmented`: Proiect · Global), **Formatează după inserare** (`switch`: indentarea
  liniei, unitatea fișierului).
  Dedesubt, **corpul**: un editor de cod adevărat, colorat în limbajul ales, cu o bară
  (`button_row`): „Loc pentru cursor” (`$1`, numerotat singur), „Loc cu text” (`${n:…}` în
  jurul selecției), „Alegere”, „Cursorul la sfârșit” (`$0`), „Variabilă ▾” (lista
  variabilelor, fiecare cu ce dă azi). Locurile din corp sunt colorate (un fundal în accent),
  cu numărul lor; un clic pe unul alege toate aparițiile lui.
- **Dreapta — previzualizarea**: șablonul pus cum ar apărea, cu variabilele completate cu valori
  de exemplu (`index.html`, data de azi), locurile numerotate pe margine în ordinea în care sare
  Tab-ul. Sub ea, **„Încearcă”**: un mic editor în care scrii abrevierea și dai Tab, cu sesiunea
  adevărată (sari prin locuri) — vezi exact ce va face, fără să deschizi un fișier.
- Salvarea: automată, după o pauză (`frame_deadline`), pe worker; o eroare (un `${` neînchis)
  arătată pe linia ei în corp și ca chip roșu pe rând, șablonul rămânând nefolosit până e bun.
- Footer-ul ferestrei nu e un modal; scurtăturile ei stau în bara ei (`⌘N` nou, `⌘D` duplică,
  `⌫` șterge cu întrebarea).

### Fișierele, pentru cine vrea să le scrie de mână

- **Globale**: `<config>/templates/*.toml` (un fișier pe limbaj sau pe temă, oricâte).
- **Ale proiectului**: `.lumen/templates/*.toml` — puse în Git dacă vrea echipa (nu scriem
  niciun `.gitignore`; e alegerea utilizatorului, ca la notițe).
- Formatul (TOML, un tabel per șablon; `id` UUID v4, pus de noi la creare):

  ```toml
  [[template]]
  id = "5b0c…"
  abbreviations = ["doc", "!"]
  description = "HTML document"
  languages = ["html", "php", "twig", "blade"]
  context = "text"
  body = '''
  <!DOCTYPE html>
  <html lang="${1:en}">
  …
  '''
  ```

- Un fișier schimbat pe disc (din editor, din Git) e citit din nou (watcher-ul proiectului
  pentru `.lumen/templates/`, unul al modulului pentru cel global cât e un proiect deschis, ca
  la extractori). O eroare în fișier: diagnostic pe linia ei (`DiagnosticsFound`), celelalte
  șabloane merg.

### Setări (Settings → Editor → Șabloane de cod)

- Tab extinde abrevierile (on); șabloanele în lista de completare (on); tagurile HTML în text
  (on); butonul „Deschide Șabloane de cod…”; „Arată încorporatele” (on).

## Sintaxa corpului

Sintaxa fragmentelor de cod pe care o folosesc deja serverele de limbaj (ca fișierele să se
poată aduce de oriunde o folosește), citită de un singur parser:

| Scris | Ce face |
|---|---|
| `$1`, `${1}` | un loc gol; Tab sare în ordinea numerelor |
| `${1:text}` | un loc cu text deja scris, ales (scrii peste); poate ține alte locuri |
| `$1` de mai multe ori | același loc în mai multe părți: scris o dată, apare peste tot |
| `${1\|a,b,c\|}` | o alegere: lista se deschide la loc |
| `$0` | unde rămâne cursorul la sfârșit (lipsă: la capăt) |
| `$NUME`, `${NUME:implicit}` | o variabilă (mai jos) |
| `\$`, `\}`, `\\` | caracterele însele |

**Variabilele** (un registru: fiecare e o strategie, numele ei static, ce dă din ce are deja
editorul — nimic citit de pe disc, nimic rulat):
`FILE_NAME` (`index.html`), `FILE_BASE` (`index`), `DIRECTORY` (numele folderului, nu calea),
`RELATIVE_PATH`, `PROJECT_NAME`, `LANGUAGE`, `SELECTION` (textul ales la inserare: „înconjoară
cu”), `CLIPBOARD` (prin host, citit doar la inserare), `LINE`, `DATE` / `TIME` / `YEAR` /
`MONTH` / `DAY`, `UUID` (v4, nou de fiecare dată), `INDENT` (unitatea fișierului), `CURSOR`
(sinonim pentru `$0`); plus cele contribuite de alte module (`TemplateVariable`). O variabilă necunoscută scrie valoarea ei implicită (`${NUME:implicit}`) sau nimic,
iar editorul șablonului o arată ca avertisment.

Indentarea: fiecare linie a corpului primește indentarea liniei unde e pus, iar un tab din corp
devine unitatea fișierului (spații sau tab-uri, după fișier) — ce face și Emmet azi.

## Arhitectura

### Unde stă fiecare parte (agnostic: nimeni nu numește un modul)

| Parte | Crate (strat) | Ce e |
|---|---|---|
| Sintaxa corpului | `crates/platform/code/snippet-syntax/domain` (**nou**, `snippet-syntax`, domeniu pur) | parserul (`Body`: bucăți de text, locuri, alegeri, variabile, oglinzi), erorile cu poziția, `render(body, &dyn Variables) -> Rendered { text, stops }`; folosit de serverele de limbaj, Emmet, șabloane |
| Sursele de completare | `code-intelligence` (**contract nou**) | `CompletionSource` contribuit de un modul (`languages()`, `items(context) -> Vec<CompletionItem>` din memorie, `apply(item) -> Expansion`), adunat de aplicație lângă al limbajului; `CompletionKind::Snippet` nou. Azi nu există: completarea vine doar de la limbaj și de la servere |
| Contractul expansiunii | `code-intelligence` (lărgit) | `Expansion` capătă `stops: Vec<TabStop>` (loc: intervale în text, alegeri) și `final_stop`; `cursor` rămâne pentru cine nu dă locuri (default); `Expander::priority()` (default: normal) |
| Sesiunea locurilor | editorul (`document` + aplicația) | `document::TabStops`: intervalele urmărite prin editări (ca selecțiile), locul curent, oglinzile ca cursoare multiple; aplicația o ține în `Tab`, Tab / ⇧Tab / Esc o mișcă, o desenează (`editor_view`); orice `Expansion` cu locuri o pornește |
| Șabloanele | `crates/modules/editing/code-templates` (**modul nou**, grupul `editing`) | familia de mai jos |
| Șabloanele încorporate ale unui limbaj | modulul limbajului (`html`: `doc`, `script`, `link:css`…) | o contribuție nouă, `TemplatePack` (tip în `snippet-syntax`, `&'static`, verificat cu `extensions::checked!`; tot acolo `TemplateVariable`): modulul HTML nu știe de `code-templates`, `code-templates` nu știe de HTML (lista tuturor `TemplatePack` din load) |
| Tagurile HTML în text | modulul `html` | `context()` dă `Vocabulary("tag-abbreviation")` în text la început de cuvânt; elementele vin cu `insert` ca fragment (`<div>$0</div>`, atributele obligatorii ca locuri) |
| Fragmentele serverelor | `lsp-client` | `snippet.rs` lasă parserul lui pentru `snippet-syntax`; completarea dă `Expansion` cu toate locurile (sesiunea merge și pentru ele) |
| Emmet | `emmet` | dă locuri pentru atributele goale și conținuturi (`$1`, `$2`… în ordinea lor), nu doar primul |

Grupul `editing` are acum 7 module; al 8-lea încape.

### Pe toate limbajele (ce dă fiecare limbaj, ce dă modulul)

Un limbaj își spune singur ce știe; `code-templates` doar adună și aplică:

- **Șabloanele încorporate**: un `TemplatePack` contribuit de **modulul limbajului** (date
  `&'static`, un fișier `data/templates.toml` inclus în binar și împrumutat, nu copiat). Pornim
  cu (fiecare în modulul lui, nimeni nu le numește în altă parte):

  | Limbaj (modulul) | Câteva încorporate |
  |---|---|
  | HTML (`html`) | `doc` / `!` (documentul), `script:src`, `link:css`, `meta:vp`, `form`, `table` |
  | PHP (`php`) | `php` (`<?php` + `declare(strict_types=1);`), `class`, `interface`, `enum`, `fn` / `pubf` / `prif` (metode), `ctor`, `foreach`, `try`, `test` (o metodă de test) |
  | JavaScript / TypeScript (`javascript`, `typescript` prin `javascript`) | `fn`, `afn` (arrow), `imp` (import), `cl` (class), `for`, `fof` (for…of), `try`, `log` (`console.log($SELECTION$0)`) |
  | CSS / SCSS (`css`, `scss`) | `media`, `flex` / `grid` (centrare), `kf` (`@keyframes`), `var` (`var(--$1)`), `mx` (mixin, doar SCSS) |
  | SQL (`sql`) | `sel`, `ins`, `upd` (cu `WHERE` ca loc), `ct` (`CREATE TABLE`), `join` |
  | Markdown (`markdown`) | `table`, `code` (bloc cu limbaj ca alegere), `todo`, `details` |
  | Twig / Blade | `block`, `extends`, `if`, `for` (ale lor) |

  Celelalte (YAML, TOML, Bash, Docker…) își pot adăuga oricând un pachet; până atunci au doar
  ce face utilizatorul.
- **Locurile limbajului**: `LanguageIntelligence` capătă (cu default, nimic schimbat pentru cine
  nu le dă) `template_contexts() -> &'static [TemplateContext]` (id static + cheia i18n a
  numelui: PHP `statement`, `class-body`, `expression`, `top`; CSS `rule`, `declaration`,
  `top`; HTML `text`, `tag`; JS `statement`, `class-body`, `expression`) și
  `template_context(text, offset) -> Option<&'static str>` (unde e cursorul acum, citit din
  arborele sintactic deja făcut, fără parsare nouă). Un șablon cu `context = "class-body"` nu
  apare în corpul unei funcții. Un limbaj fără ele: „oriunde”.
- **Limbajul de la cursor**, nu al fișierului: în `.php`, în HTML-ul lui merg șabloanele HTML,
  între `<?php ?>` cele PHP, într-un `<style>` cele CSS — ce face deja Tab-ul pentru Emmet
  (`language_at`), aplicat la fel.
- **Familiile de limbaje**: un șablon poate spune `languages = ["javascript", "typescript"]`;
  un limbaj își poate spune „moștenirea” (`template_parents()`: TypeScript ia și șabloanele
  JavaScript, SCSS pe ale CSS-ului, Blade / Twig pe ale HTML-ului), tot cu default gol.
- **Fereastra** își face grupele după limbajele încărcate (cu iconița și numele lor, din
  load), nu după o listă a ei; un limbaj al unui modul oprit nu apare, iar șabloanele lui
  scrise de utilizator rămân pe disc, neatinse.

### Agnostic și extensibil (regula planului)

Nimic din mecanism nu numește un limbaj, un modul sau un șablon; tot ce diferă e spus de cine îl
are, prin puncte de extensie listate din load:

| Ce se poate adăuga | Prin ce | Cine îl dă |
|---|---|---|
| Șabloane încorporate | `TemplatePack` (contribuție, date `&'static`) | orice modul (un limbaj, un framework: Laravel, Symfony…) |
| Locurile unui limbaj | `LanguageIntelligence::template_contexts` / `template_context` | limbajul |
| Moștenirea între limbaje | `LanguageIntelligence::template_parents` | limbajul |
| O variabilă nouă | `TemplateVariable` (contribuție: nume static, valoare din ce dă editorul, fără I/O) | orice modul (un framework: `NAMESPACE` din PSR-4, `CLASS` din numele fișierului) |
| Un alt fel de a extinde la Tab | `Expander` (cu prioritate, în lanț) | orice modul (Emmet) |
| Sugestii în lista de completare | `CompletionSource` | orice modul |
| Un alt loc de unde vin șabloane | `TemplateStore` (portul; azi: disc global + proiect) | infra (mâine: un depozit al echipei, fără nimic schimbat în rest) |

Un limbaj nou, un framework nou sau o variabilă nouă se adaugă **fără o linie schimbată** în
`code-templates`, în aplicație sau în alt modul; un test al aplicației verifică fiecare
`TemplatePack` încărcat (se citește, abrevierile sunt valide, limbajele există) fără să numească
vreunul (`extensions::checked!`, ca la descrierile serverelor). Scos `code-templates`, celelalte
module merg la fel (pachetele lor rămân date nefolosite), iar Tab face ce făcea.

### Modulul, ca pachet (plug and play)

Făcut cu `cargo xtask new-module editing code-templates`, adăugat în `modules.toml`, apoi
`cargo xtask modules`:

```
crates/modules/editing/code-templates/
├── Cargo.toml                  # code-templates
├── src/
│   ├── lib.rs                  # doar cablajul: manifest, activate, contribuții (≤ 400 rânduri)
│   ├── settings.rs             # Setting<T> + SettingsContribution
│   ├── expander.rs             # Expander-ul (lanțul): caută abrevierea, pune Rendered-ul
│   ├── completion.rs           # sursa de completare: șabloanele limbajului, previzualizarea
│   ├── variables.rs            # registrul variabilelor (strategii) din ce dă editorul
│   ├── application/            # modelele reactive, fără I/O
│   │   ├── catalog.rs          # Shared per proiect: încorporate + globale + ale proiectului, rezolvate
│   │   └── editing.rs          # Store-ul ferestrei: șablonul ales, ciorna, erorile, salvarea
│   ├── views/
│   │   ├── manager/            # fereastra: mod.rs (view + Viewer), paint/, input.rs, capabilities.rs
│   │   │   ├── list.rs         # TreeView-ul (proiect / global / încorporate → limbaj)
│   │   │   ├── form.rs         # abreviere, descriere, limbaje, context, unde
│   │   │   ├── body.rs         # editorul corpului + bara de locuri / variabile
│   │   │   └── preview.rs      # previzualizarea și „Încearcă”
│   │   └── commands.rs         # comenzile, meniul editorului („Salvează selecția ca șablon…”)
├── domain/                     # code-templates-domain: pur
│   └── src/
│       ├── template.rs         # agregatul Template: id (UUID v4), abreviere, limbaje, context, corp
│       ├── catalog.rs          # rezolvarea: proiect > global > încorporat, după (abreviere, limbaj)
│       ├── rules.rs            # invarianți: abreviere validă, unică per loc + limbaj, corp citit
│       ├── format.rs           # TOML: citit tolerant, scris stabil (ordinea, comentariile păstrate pe cât se poate)
│       └── ports.rs            # TemplateStore (citește / scrie un loc), Clock, IdSource
├── infra/                      # code-templates-infra
│   └── src/
│       └── fs_store.rs         # pe disc: fișierele unui folder, atomic, limite, urmărite
├── locales/{ro,en}.toml
└── tests/
```

`check-deps`: `application/` nu numește `crate::views`, `std::fs`, `std::process`; straturile în
`architecture.toml` (`snippet-syntax` în platformă, domeniu; `code-templates-infra` în
`module_infra.owned`).

### Încărcarea lazy

- **`activate`** doar contribuie: `Expander`, sursa de completare, comenzile, meniul
  editorului, `SettingsContribution`, `ViewerProvider` pentru fereastră, `ModuleThreads(&["templates-io"])`.
- **Primul Tab** (sau prima listă de completare) într-un limbaj cere catalogul proiectului:
  citit pe worker (pool `templates-io`); până vine, Tab-ul face ce făcea (Emmet, indentare) —
  niciodată o așteptare pe firul UI. După, catalogul e în memorie, indexat după
  (limbaj, abreviere), ținut sub o generație.
- **Fereastra** se face la prima deschidere; închisă, pleacă (ciorna salvată înainte).
- La închiderea proiectului: `PerProject` pleacă; globalele rămân cât e deschis un proiect,
  apoi pleacă și ele. `deactivate` oprește watcher-ul global (`forget(module)`).

### DDD: contextul „Code templates”

- **Agregatul `Template`**: identitatea e `TemplateId` (UUID v4), nu abrevierea (se poate
  redenumi); invarianții în `rules.rs` (abrevierea: litere, cifre, `-_.:!`, fără spații, ≤ 64;
  corpul citit fără erori ca să fie folosit; ≤ 64 KB).
- **Value objects**: `Abbreviation`, `Languages` (toate sau o listă), `Context`, `Scope`
  (`BuiltIn`, `Global`, `Project`), `Body` (din `snippet-syntax`).
- **Serviciul de domeniu `Catalog::resolve(language, context, abbreviation)`**: cel mai apropiat
  loc câștigă; încorporatele ascunse de o copie cu aceeași abreviere.
- **Porturi**: `TemplateStore` (`list(scope)`, `save(scope, file, templates)`, `delete`),
  `Clock`, `IdSource`; adaptorul pe disc în infra; un `FakeStore` în teste.

### Cum se întâlnește cu restul (fără să știe de alte module)

- **Contribuție**: `Expander` (existent, lărgit), `TemplatePack` (nou, pentru limbaje),
  `CompletionSource` (nou), `ViewerProvider`,
  comenzi, meniu, setări.
- **Eveniment**: schimbările de pe disc din `.lumen/templates/` vin pe bus-ul proiectului
  (ce face deja watcher-ul); nicio altă ascultare.
- **Cerere**: niciuna nouă.
- **Host**: clipboard-ul pentru `CLIPBOARD` (citit la inserare, ce face deja paste-ul), folderul
  de configurare.

### Design patterns (numite în doc comments)

| Pattern | Unde |
|---|---|
| Chain of Responsibility | expanderele, în ordinea priorității: șabloanele, apoi Emmet; primul care răspunde ia Tab-ul (`workbench/editor/keys.rs`, un singur loc) |
| Strategy | variabilele (`TemplateVariable`: nume static, `value(&Context)`), cele de bază ale modulului plus cele contribuite, listate din load |
| Interpreter | `snippet-syntax`: corpul ca arbore (text, loc, alegere, variabilă), randat cu un context |
| State | sesiunea locurilor: `Idle → Active { current } → Ended`, ca enum |
| Memento | ciorna ferestrei (șablonul cum era la deschidere: Anulează schimbările) |
| Registry | `TemplatePack` contribuite de limbaje, listate din load fără să fie numite |
| Repository | `TemplateStore` (portul), cu adaptorul pe disc |
| Observer | catalogul urmează evenimentele discului ale proiectului |
| Builder | `Expansion::of(text).stops(…).final_at(…)` (cine dă doar un cursor, ca azi) |

### Componentele folosite (nimic desenat de mână)

`TreeView` (lista), `SearchField`, `form`, `TextInput`, `picker::Picker` (limbaje, alegeri),
`ds::segmented_styled`, `ds::controls` (switch), `button_row` (bara corpului), `ds::Badge`,
`ds::chip` (eroarea), `splitter::Splitter` (cele trei zone), `ds::feedback` (starea goală:
„Niciun șablon încă — Creează primul”), `toast` (mutat / șters), lista de completare a
aplicației. Desenul locurilor în editor e al editorului (ca selecțiile), cu tokenii `ds`.
Ce lipsește se adaugă componentelor (de ex. un „editor de cod încorporat” într-un view al unui
modul, dacă nu există deja — de verificat la 119f; alternativa: corpul deschis ca fișier
temporar într-un tab cu bara modulului, ca la notițe).

### Intrare ostilă, siguranță

Șabloanele unui proiect vin din Git, deci de la oricine:
- limite: ≤ 200 de fișiere pe loc, ≤ 256 KB pe fișier, ≤ 2 000 de șabloane, corpul ≤ 64 KB,
  ≤ 100 de locuri, adâncimea locurilor în locuri ≤ 8, un text randat ≤ 1 MB;
- **nicio variabilă nu rulează nimic** (fără comenzi, fără citiri de fișiere, fără rețea);
  `CLIPBOARD` doar la inserare, de utilizator;
- nume și abrevieri curățate (`kernel::Text`: o linie, fără caractere de control);
- un fișier stricat nu strică restul; nimic din conținut în log (doar numărul și eroarea).

### Performanța

- Tab: o căutare într-o hartă din memorie (limbaj, abreviere), sub o microsecundă; randarea
  corpului e mică (sub 64 KB) și se face la apăsare — o măsurăm la 119c (ținta: sub 1 ms
  pentru `doc`).
- Lista de completare: șabloanele limbajului filtrate după prefix, din memorie; previzualizarea
  colorată se face doar pentru rândul ales (highlighter-ul de fragmente pe care îl avem).
- Sesiunea: intervalele mutate la fiecare editare, ca selecțiile (fără parcurgerea textului);
  desenul ei doar pentru liniile arătate.
- Fereastra: previzualizarea refăcută după o pauză de tastare, nu la fiecare tastă.

## Pașii

Fiecare pas: poarta (`./scripts/check.sh`), un commit `119x: …`, **Făcut** / **Lăsat** aici.

| Pas | Ce | Stare |
|---|---|---|
| 119a | Tagurile HTML în text: `Vocabulary("tag-abbreviation")`, elementele inserate ca fragment (`<div>$0</div>`, atributele obligatorii), regula când se deschide lista singură; teste pe context | done |
| 119b | `snippet-syntax` (platformă): parserul, erorile cu poziția, randarea cu variabile, indentarea; `lsp-client` trece pe el; teste multe (imbricări, oglinzi, alegeri, escape-uri, limite) | done |
| 119c | Sesiunea locurilor în editor: `Expansion` cu `stops`, `document::TabStops` urmărite prin editări, Tab / ⇧Tab / Esc, oglinzile ca cursoare multiple, alegerile prin `Picker`, desenul, hint-ul; completarea serverelor și Emmet o folosesc; docs/ui | done |
| 119d | Modulul `code-templates`: schelet, domeniu (`Template` cu mai multe abrevieri, `Catalog`, reguli, formatul TOML), infra pe disc (global + proiect, limite, watcher), `TemplatePack`; pachetul HTML (`doc` / `!` — Emmet își lasă scheletul); Expander-ul în lanț cu prioritatea; teste pe `Manual` cu `FakeStore` | done |
| 119e | `CompletionSource` (contractul, aplicația îl adună), șabloanele în lista de completare (cu previzualizarea), variabilele (registrul), „înconjoară cu” prin `SELECTION` | done |
| 119f | Fereastra „Șabloane de cod”: lista, formularul, corpul cu bara de locuri și variabile, previzualizarea, „Încearcă”, salvarea, erorile; „Salvează selecția ca șablon…” | done |
| 119g | Limbajele: `template_contexts` / `template_context` / `template_parents` în `LanguageIntelligence` (default gol) și pachetele PHP, JS / TS, CSS / SCSS, SQL, Markdown, Twig / Blade, fiecare în modulul lui, cu locurile lui; teste per limbaj (un șablon de clasă nu apare într-o funcție) | done |
| 119h | Export / import: „Exportă…” (alesele, un `.toml`), import prin alegerea unui fișier sau tras peste fereastră, cu întrebarea la abrevieri care există deja (păstrează / înlocuiește / ambele) | done |
| 119i | Setările, diagnosticele fișierelor stricate, testul care scoate modulul (Tab face ce făcea), `release_idle`; docs/ui pentru ce s-a adăugat componentelor | done |

| Parte atinsă | Ce îi trebuie | Stare |
|---|---|---|
| `snippet-syntax` (nou) | parser + randare | — |
| `code-intelligence` | `Expansion.stops`, `Expander::priority`, `CompletionSource`, `CompletionKind::Snippet`, `template_contexts` / `template_context` / `template_parents` | — |
| `document` | `TabStops` | — |
| aplicația (editorul) | sesiunea: taste, desen, hint, lanțul | — |
| `lsp-client` | trece pe `snippet-syntax`, toate locurile | — |
| `emmet` | locurile pentru toate atributele / conținuturile goale | — |
| `html` | tagurile în text; `TemplatePack` (`doc` / `!`…); locurile (`text`, `tag`) | done |
| `emmet` | scheletul `!` scos (e al pachetului HTML) | — |
| `php` | `TemplatePack`, locurile (`top`, `statement`, `class-body`, `expression`) | done |
| `javascript` (și TypeScript) | `TemplatePack`, locurile, TypeScript moștenește JavaScript | done |
| `css`, `scss` | `TemplatePack`, locurile (`top`, `declaration`; `rule` n-a fost nevoie), SCSS moștenește CSS | done |
| `sql`, `markdown`, `twig`, `blade` | `TemplatePack` (Twig / Blade moștenesc HTML) | done |
| `code-templates` (nou) | totul de mai sus | — |
| restul limbajelor | nimic obligatoriu: un pachet când vor | — |

## Teste (fiecare pas își aduce pe ale lui)

- `snippet-syntax`: fiecare rând din tabelul sintaxei; erori (`${1:` neînchis, `${x}`),
  oglinzi, alegeri cu virgule scăpate, variabile cu implicit, limitele (adâncime, număr), UTF-8.
- Sesiunea: Tab / ⇧Tab prin locuri, o editare în oglindă scrisă peste tot, un loc șters (sare
  la următorul), Esc, o editare în afara locurilor încheie sesiunea, Undo o încheie curat.
- Catalogul: ordinea proiect > global > încorporat, ascunderea, abrevierile dublate refuzate,
  fișierele stricate (restul merg), limitele.
- Limbajele: fiecare pachet încorporat se citește fără erori (testul modulului lui, din
  constanta contribuită); locurile: un șablon `class-body` apare în clasă și nu într-o funcție
  (PHP, JS), unul `declaration` doar într-o regulă (CSS); limbajul de la cursor (HTML în PHP,
  CSS în `<style>`); moștenirea (TypeScript primește `fn` al JavaScript-ului).
- HTML: contextul în text (început de cuvânt da, mijlocul unei propoziții nu), atributele
  obligatorii ca locuri.
- Aplicația (integrare): `doc` + Tab într-un `.html` → documentul, cursorul pe `en`, Tab la
  titlu cu numele fișierului, Tab în `<body>`; fără modulul `code-templates`, Tab face ce făcea.
- Fereastra: scrollbar-ul tras și roata (regula scroll-ului), abrevierea refuzată pe loc,
  salvarea după pauză, „Încearcă”.
- Nimic lăsat în urmă: totul în `kernel::Scratch`.

## Făcut

- **119a** (modulul `html`, doar datele lui): un nume de tag scris singur la început de rând, în
  textul paginii, propune elementul întreg (`ContextKind::Vocabulary("tag-in-text")`): `ul` →
  `<ul>|</ul>`, un element fără închidere (`br`) fără ea, iar câteva au atributele fără de care
  nu se scriu (`img` → `<img src="|" alt="">`, `a`, `link`, `script`, `input`, `label`,
  `form`; lista `NEEDED`). Nu se deschide după alte cuvinte pe rând (textul unui paragraf),
  după un tag sau într-un comentariu; tot în comentariu nu se mai propun nici atribute (un
  `<!-- <div cl` dădea atribute). Locurile pentru cursor (atributele ca `$1`, `$2`) vin cu 119c;
  până atunci cursorul stă în primul atribut. Teste: contextul și elementele în modul, și
  drumul întreg în aplicație (scris `ul` într-un `.html`, ales, `<ul></ul>` cu cursorul între).
- **119b**: crate-ul de platformă `snippet-syntax` (`crates/platform/code/snippet-syntax/domain`,
  domeniu pur): `parse` (un descendent recursiv: text, locuri, alegeri, variabile, transformări
  sărite) cu erori cu poziția (`Unclosed`, `Malformed`, `BadChoice`, `BadNumber`, `TooDeep`,
  `TooMany`, `TooLong`) și limitele (corp ≤ 64 KB, adâncime ≤ 8, ≤ 100 de locuri, text scris
  ≤ 1 MB, tăiat pe marginea unui caracter); `render` cu `Variables` (trăsătura valorilor,
  `()` pentru niciuna) și `Indent` (rândurile noi indentate ca rândul lor, un tab de început
  devine unitatea fișierului): `Rendered { text, stops, end }`, fiecare loc cu toate
  intervalele lui (oglinzile) și opțiunile alegerii; `Body::variables` / `places` pentru
  editorul de șabloane. `lsp-client::snippet` trece pe el (testele lui vechi, neschimbate,
  trec; un fragment refuzat e pus cum e scris). 13 teste.
- **119c**: `document::TabStops` (domeniul documentului, pur): locurile în ordinea lui Tab,
  fiecare cu toate intervalele lui (oglinzile alese ca cursoare multiple: ce scrii intră în
  toate), urmărite prin `changes_since`; o editare în afara locului curent încheie sesiunea.
  `code_intelligence::Expander` și `Expansion` mutate în `expansion.rs`, cu `Places` (locurile
  și sfârșitul `$0`) și `Expander::priority` (aplicația le sortează la încărcare și îl întreabă
  pe fiecare până răspunde unul). `CompletionItem.places`: fragmentele serverelor de limbaj
  (`snippet::expand_with_places`) le aduc. Emmet dă toate atributele goale și conținuturile
  goale. În aplicație, `editor/tab_stops.rs`: Tab / ⇧Tab prin locuri, Esc sau ultimul loc o
  încheie, un cursor plecat din loc la fel (Tab indentează apoi ca de obicei); alegerile își
  arată opțiunile în lista de completare; locurile rămase sunt desenate conturate
  (`Decorations::places`). Teste: domeniul (6), Emmet, și în aplicație (Emmet în HTML, o
  sugestie cu locuri, o alegere).
- **119d**: modulul `code-templates` (`crates/modules/editing/code-templates`, id
  `editing.code-templates`, făcut cu `cargo xtask new-module`):
  - **contractul** în `code-intelligence`: `Expander::expand(&ExpandAt)` (un DTO: linia până
    la cursor, indentarea, unitatea, limbajul de la cursor, proiectul, fișierul) și
    `Expander::applies` (cine are limbajele ca date răspunde în oricare); `templates`:
    `TemplateData` (mai multe abrevieri, limbaje, context, corp), formatul TOML (`read`
    tolerant: nume pe o linie, fără caractere invizibile; `write` stabil, corpul ca bloc de
    rânduri când se poate; citit înapoi la fel), regulile (`problem`, `valid_abbreviation`),
    limitele (256 KB pe fișier, 500 pe fișier, abrevierea ≤ 64), `TemplatePack` verificat cu
    `extensions::checked!`. Stă în contractul limbajelor, nu în `snippet-syntax` cum scria
    planul: regula cere parserul și verificarea unei contribuții cu date în crate-ul
    contractului ei, iar `code-intelligence` are deja `toml`, `serde` și `extensions`;
  - **domeniul**: `Template` (locul: încorporat / global / proiect, originea, corpul citit o
    dată), `Catalog` (după limbaj și abreviere: proiectul peste global peste încorporat, în
    același loc cel care numește limbajul peste cel pentru toate; ≤ 2 000), `read_scope`
    (fișierele unui loc, cele stricate spuse cu linia lor, restul merg), `Values` (variabilele
    fișierului: `FILE_NAME`, `FILE_BASE`, `DIRECTORY`, `LANGUAGE`), `expand` (abrevierea ca
    cuvânt de sine stătător înainte de cursor, randată la indentarea liniei), portul
    `TemplateStore`;
  - **infra**: `FsStore` (folderul global `<config>/templates/`, al proiectului
    `.lumen/templates/`), prin `files::bounded::files_of`, mutată din infra extractorilor în
    crate-ul comun `files` (un singur loc; acum sare și legăturile simbolice, ca orice citire a
    unui folder din proiect);
  - **modulul**: `State` (încorporatele din load, citite o dată la `joined`; catalogul fiecărui
    proiect în `PerProject`, ținut de abonamentul proiectului), modelul reactiv
    `TemplatesModel` (citit pe pool-ul `templates-io` prin port, cea mai nouă citire păstrată;
    testat pe `Manual` cu un `FakeStore`), serviciul pe proiect (citește la deschidere și când
    se schimbă `.lumen/templates/` sau se salvează în editor un fișier al folderului global),
    `TemplatesExpander` (prioritate 10, din memorie: proiectul, apoi încorporatele; un proiect
    încă necitit nu e așteptat);
  - **HTML**: `data/templates.toml` (`doc` / `!` documentul cu `${2:${FILE_BASE:Document}}`,
    `script:src`, `link:css`, `meta:vp`, `form:post`, `table:head`), contribuit ca
    `TemplatePack`; Emmet și-a lăsat scheletul (`!` nu mai e al lui).
  - Teste: formatul (5), domeniul (5), infra (1), modulul (5: citirea pe worker, cererile
    unite, pachetele, oprirea), pachetul HTML, `files::bounded` (2), și în aplicație `doc` +
    Tab (documentul, `en`, titlul cu numele fișierului, `<body>`) și un șablon al proiectului
    care câștigă peste cel încorporat.
- **119e**: șabloanele în lista de completare, variabilele, „înconjoară cu”:
  - **contractul** `CompletionSource` în `code-intelligence` (sugestii din memorie, cu câți
    octeți dinaintea cursorului înlocuiesc); aplicația le adună la încărcare
    (`LanguageSupport::completion_sources`) și le alătură oricărei liste (a limbajului, a
    serverului, a unui framework) într-un singur loc (`show_listed`), și acolo unde limbajul nu
    sugerează nimic; `ExpandAt` a crescut cu rădăcina proiectului, linia, textul ales și
    clipboard-ul (citit doar dacă un șablon îl numește: `Clipboard`, `ClipboardAt`); ce era în
    `expand_abbreviation` (locul cursorului) e acum comun Tab-ului și listei
    (`editor/expanding.rs`);
  - **variabilele** sunt un registru de strategii în modul (`variables.rs`): `FILE_NAME`,
    `FILE_BASE`, `DIRECTORY`, `RELATIVE_PATH` (cu `/` pe orice sistem), `PROJECT_NAME`,
    `LANGUAGE`, `LINE`, `INDENT`, `DATE` / `TIME` / `YEAR` / `MONTH` / `DAY`, `UUID`,
    `SELECTION`, `CLIPBOARD`, plus cele contribuite (`TemplateVariable` cu `VariableAt`: un
    `fn`, fără I/O); `$CURSOR` e sinonim pentru `$0` în parser; `Values` din domeniu a plecat
    (un singur loc pentru valori);
  - **lista**: abrevierile care încep cu ce s-a scris, cel mai apropiat loc câștigând, ≤ 20,
    fiecare randată deja cu locurile ei (aleasă, pornește sesiunea); **previzualizarea** lângă
    listă (`ui-workbench/completion_preview.rs`): textul cum ar fi pus, colorat lexical după
    extensia fișierului (`code_tokens::draw_code`, nimic parsat), locurile conturate ca în
    editor, ≤ 14 rânduri, la dreapta listei sau la stânga când nu e loc;
  - **„Înconjoară cu șablon…”** (`code.surround_with_template`, ⌘⌥J, meniul Code): cu un text
    ales, lista arată doar șabloanele care numesc `$SELECTION`, oricum s-ar numi; cel ales
    înlocuiește selecția (aleasă și invers);
  - **HTML**: un tag scris în text (`di` la începutul liniei) are acum atributele obligatorii ca
    locuri (`img`: `src`, apoi `alt`, apoi după tag; `a`: `href`, apoi textul legăturii);
  - **un șablon al proiectului ținut de proiect**: tabela `PerProject` îl ține slab, iar
    abonamentul proiectului îl ține viu (înainte catalogul citit se pierdea imediat);
  - Teste: variabilele (3), sugestiile și „înconjoară cu” în domeniu (2), previzualizarea (2),
    `$CURSOR`, locurile tagurilor HTML, și în aplicație lista cu `doc` aleasă (locurile ei) și
    „înconjoară cu” pe o selecție făcută invers.

- **119f**: fereastra „Șabloane de cod”, un tab al modulului (`view-code-templates`), deschisă
  din meniul Code („Șabloane de cod…”, `code.templates`) și cu „Salvează selecția ca șablon…”
  (`code.template_from_selection`: un șablon nou cu textul ales, în limbajul fișierului, în
  proiect când e unul):
  - **modelul** `application/editing.rs` (`Manager`): toate șabloanele (încorporate, globale, ale
    proiectului, și cele stricate, cu eroarea lor), schița aleasă, starea salvării; o schimbare
    e scrisă după o pauză (600 ms) pe worker, cu `start_kept_or` (o scriere începută se termină
    și dacă tabul se închide; la închidere, ce aștepta pauza e scris imediat); o abreviere luată
    deja în același loc și limbaj oprește salvarea; mutatul între Proiect și Global scrie în
    noul fișier și scoate din cel vechi; ștergerea, cu întrebarea; un încorporat se duplică în
    Global cu același nume (îl ascunde), o copie în același loc primește `-copy`;
  - **domeniul** (`editing.rs`): intrările listate cu cheia lor (loc, fișier, rang), înlocuirea și
    scoaterea unui șablon din textul unui fișier (după `id`, apoi după rang), fișierul în care
    merge unul nou (`<limbaj>.toml` / `all.toml`); portul `TemplateStore` scrie și șterge, iar
    `FsStore` scrie atomic, al proiectului doar cât proiectul există (`make_project_dir`), cu
    numele de fișier verificat (doar `.toml`, fără foldere);
  - **view-ul** (`views/manager/`): lista (`ListView`, titluri pe locuri, abrevierea în fontul de
    cod, descrierea ca subtitlu, limbajele ca detaliu, „stricat” ca badge), căutarea
    (`SearchField`), `+`; formularul (abrevieri, limbaje, descriere, „Se aplică” și „Păstrat
    în” ca `segmented`, un încorporat cu „Duplică pentru a-l schimba”), rândul de stare (salvat,
    se salvează, eroarea pe roșu); corpul, un `MultilineField` în **modul cod** nou (fontul de
    cod, culorile lexicale ale limbajului, tab-ul ca 4 spații, **marcaje** pe locurile și
    variabilele găsite de parser: `snippet_syntax::spans`), cu bara (`button_row`: loc numerotat
    singur, loc în jurul selecției, alegere, sfârșit, „Variabilă ▾” cu meniul tuturor
    variabilelor, și ale modulelor); previzualizarea din dreapta (valorile unei pagini
    `pages/index.html`, data de azi, `SELECTION` = „selection”), locurile numerotate pe margine;
  - **componente comune noi**: `MultilineField::set_code` + `MultilineSpec::marks` (implicit
    neschimbat), `ui_components::template_preview` (desenul unui șablon: lista de completare și
    fereastra îl folosesc pe același), `snippet_syntax::spans`;
  - după o scriere, cataloagele editorului sunt recitite (`State::stale_all`), deci un șablon
    salvat merge imediat la Tab;
  - Teste: modelul (6), fereastra (4: alegerea și câmpurile, salvarea după pauză, locurile
    numerotate, selecția ca șablon nou), `spans`, modul cod al câmpului (tab-ul ca spații),
    previzualizarea comună (2), scrierea în `FsStore`.

- **119g** — locurile și moștenirea limbajelor, pachetele lor:
  - **contractul** (`code-intelligence`): `LanguageIntelligence::template_context(text, offset)`
    (default `None`) spune unde e cursorul; `ExpandAt.context` îl cere leneș (`ContextAt`, găsit
    doar când un șablon e limitat la un loc, apoi ținut). Lista locurilor și moștenirea nu sunt
    pe `LanguageIntelligence`, cum scria planul, ci o contribuție de date,
    `templates::TemplateLanguage { language, contexts, parents }` (verificată cu
    `extensions::checked!`): modulul de șabloane le citește din load, unde intelligence-ul
    limbajelor nu ajunge (e al aplicației); numele locurilor sunt chei i18n
    (`template_context.*`, cele comune în textele aplicației);
  - **scanarea comună** (`templates::nesting`): parantezele deschise înaintea cursorului, sărind
    comentariile, șirurile și textul din afara codului (`<?php … ?>`), fiecare acoladă spusă
    „corp de tip” după cuvintele limbajului (`class`, `@media`); `places::of_code` o face loc
    (`top`, `statement`, `class-body`, `expression`); un fișier ostil: adâncimea limitată;
  - **aplicația** dă limbajului doar partea lui de text (`Snapshot::region_at`: un `<style>`
    din pagină), nu tot fișierul;
  - **catalogul**: toate șabloanele unei abrevieri păstrate, alese după loc (proiect > global >
    încorporat), limbaj (al cursorului > părinții > oricare), apoi cel limitat la locul
    cursorului peste cel de oriunde; un șablon limitat la alt loc nu apare; unul limitat la un
    loc pe care limbajul nu-l numește merge oriunde (un limbaj fără locuri le ia pe toate);
  - **limbajele**: HTML (`text`, `tag`), PHP (cele 4, cu `<?php`), JavaScript / TypeScript /
    TSX (cele 4; TypeScript ia șabloanele JavaScript, TSX pe ale TypeScript), CSS / SCSS
    (`top`, `declaration`; `@media` ține reguli; SCSS ia CSS-ul), Twig și Blade (iau HTML-ul),
    `markdown_inline` (ia Markdown-ul), `php_only` al Blade (ia PHP-ul);
  - **pachetele**: PHP (`php`, `class`, `interface`, `trait`, `enum`, `fn` — funcție / metodă
    în clasă / `fn() =>` în expresie —, `pubf` / `prif` / `prof`, `ctor`, `prop`, `test`,
    `foreach`, `if`, `try`, `match`), JavaScript (`fn`, `afn`, `imp`, `cl`, `ctor`, `for`, `fof`,
    `if`, `try`, `log`), CSS (`media`, `kf`, `ff`, `flex`, `grid`, `center`, `var`), SCSS (`mx`,
    `inc`, `each`), SQL (`sel`, `ins`, `upd`, `del`, `ct`, `join`), Markdown (`table`, `code`,
    `todo`, `link`, `details`), Twig și Blade (`extends`, blocurile, `if`, buclele);
  - **fereastra**: „Se aplică” e un dropdown (câmpul comun și `Picker`-ul sub el): Oriunde și
    locurile limbajelor șablonului, cu numele lor;
  - Teste: scanarea (corpul unei clase față de al unei funcții, comentarii, șiruri, textul
    paginii, atributele PHP), verificarea `TemplateLanguage`, catalogul (un șablon de clasă nu
    apare într-o funcție, limbajul fără locuri, moștenirea), fiecare limbaj (pachetul citit
    întreg, locurile lui), fereastra (locurile limbajului, alese și salvate), aplicația
    (integrare: `fn` + Tab e metodă în clasă și funcție în metodă).
  - **reparat pe drum** (o cădere a ferestrei raportată): un tab redeschis din sesiune începe gol
    și primește apoi fișierul citit, un document nou cu aceeași versiune; textul ținut de tab
    pentru versiunea aceea era cel gol, iar evidențierea serverului tăia la cursor peste capătul
    lui. Textul e ținut acum după document, versiune și lungime (`TextKey`), iar tăierile după
    cursor ale aplicației (evidențierea serverului, cuvântul de la cursor, tipul de la cursor)
    nu mai pot trece de capăt sau prin mijlocul unui caracter; testul care pica înainte e în
    `tests/unit/workbench/tab.rs`.
  - **din review** (fiecare cu testul lui): scanarea locurilor trece peste caractere întregi
    (un `ă` înaintea cursorului o oprea); în fereastră, alegerea altui șablon în pauza de
    salvare scrie mai întâi schimbarea în șablonul ei, iar locul scris e dat doar ciornei
    scrise; un fișier care nu poate fi citit (prea lung, nu e text) nu mai e scris peste;
    șabloanele globale merg și într-o fereastră fără proiect (citite la prima cerere, pe
    pool); contururile locurilor pleacă de îndată ce cursorul iese din ele; o editare
    înaintea snippetului (importul adus de rezolvarea unei sugestii) doar îl mută; un text
    care ar trece de `MAX_RENDERED` nu e pus deloc (o selecție uriașă nu mai e tăiată);
    `html:5` e iar documentul HTML; un nume după `->` / `=>` nu e abreviere.
  - **fereastra, după ce a fost văzută**: lista e un arbore (`TreeView`): loc → limbaj
    (închise la început, deschise cât se caută) → șablon pe un rând (abrevierea, descrierea
    alături), fiecare cu iconița lui (limbajul: a fișierelor lui, din `TemplateLanguage::sample`,
    ca în arborele proiectului); se merge prin el din taste (↓ din căutare, ↑ ↓ → ←);
    separatoare trase între coloane (`control::Divider`); limbajele se aleg dintr-o listă cu
    mai multe bifate, cu cele spuse de modulele încărcate (nu se mai scriu de mână); butoanele
    corpului au tooltip cu sintaxa pe care o scriu; un șablon inclus are câmpurile doar de
    citit (`control::ReadOnly`); un click oriunde în zona arborelui (sau nicio parte aleasă)
    îi dă tastele.
  - **Tab peste listă**: când sugestia aleasă ar scrie doar ce e deja scris (cuvântul cheie
    `foreach`), Tab pune șablonul cu numele acela, în orice limbaj (în aplicație, nu într-un
    limbaj); fără șablon, sau când sugestia adaugă ceva, Tab o ia ca înainte.

- **119h** — export și import:
  - **domeniul** (`exchange.rs`, pur): `exported` scrie alesele ca un fișier al formatului
    (id-urile păstrate); `incoming` citește un fișier adus față de un loc (cele stricate lăsate
    deoparte, cel mult `MAX_IMPORTED`, care se ciocnesc: aceeași abreviere într-un limbaj comun);
    `imported` face din nou fișierele locului cu ele, fiecare ciocnire după `Clash` (păstrează-l
    pe al meu / înlocuiește / ambele: abrevierea noului numerotată, `log` → `log2`); un id deja
    folosit e făcut nou, un fișier care nu poate fi citit nu e scris niciodată peste (noul merge
    în `php-2.toml`).
  - **portul**: `read_given` / `write_given` (un fișier dat din altă parte, citit cu limitele
    șabloanelor: `files::bounded::file`, nou).
  - **modelul**: exportul, citirea și importul sunt ordine în coada lui, pe worker; un import
    fără ciocniri intră direct, altfel `Exchange::Asking` așteaptă răspunsul; cum a mers rămâne
    până îl ia fereastra (o notificare).
  - **fereastra**: „Exportă…” pe un rând (șablonul) sau pe un folder (tot ce e sub el, ce arată
    lista), „Importă…” lângă „+” (în cele globale) și pe folderul unui loc (în el); dialogurile
    sistemului aleg fișierul; întrebarea ia locul formularului și al previzualizării, cu
    răspunsurile și tastele în bara ei (↵ ambele, Esc renunță; înlocuirea în culoarea de
    pericol); un `.toml` tras peste tab e importat.
  - **aplicația**: `Viewer::takes_files` / `files_dropped` (contract nou, `FilesTaken`): fișiere
    trase peste o vedere care le ia merg la ea, cardul spunând ce face; altfel se deschid ca
    înainte.
  - teste: domeniul (fiecare răspuns, fișierul stricat, id-urile), infra (limitele), modelul
    (export, import direct, întrebare și răspuns, eșec), fereastra (meniul, exportul, ↵,
    fișierul lăsat peste tab), aplicația (fișierele date vederii, un folder printre ele le
    deschide ca înainte).
- **119i** — setări, diagnostice, memorie:
  - **setările** (`settings.rs`, `[code_templates]`): `on_tab` (Tab pune șabloane), `in_completion`
    (în lista de completare), `built_in` (șabloanele limbajelor); blocul „Șabloane de cod” din
    Setări → Editor, cu butonul care deschide fereastra (`MANAGE`); starea modulului le
    urmează la fiecare schimbare.
  - **diagnosticele** (`diagnostics.rs`): problemele modelului își știu locul (global /
    proiect); la poll-ul serviciului, o dată pe citire, fiecare fișier stricat își primește
    erorile pe linia lor (`DiagnosticsFound`, sursa `code-templates`; calea relativă la
    proiect, a celor globale cum e); un fișier reparat sau șters e golit.
  - **watcher-ul folderului global comun**: `fs_local::folder_watch::watch_folder` (un watcher
    pe folder pentru tot procesul, cu ascultători, oprit cu ultimul); extractorii și-au lăsat
    `USER_WATCH`-ul pentru el, iar șabloanele îl folosesc cât e un proiect deschis (schimbările
    făcute de alt program în folderul global ajung și ele).
  - **`release_idle`**: șabloanele încorporate se citesc din pachete la prima folosire (nu la
    încărcare) și se lasă după o vreme nefolosite, la fel cele globale ale unei ferestre fără
    proiect; `loaded` spune ce e în memorie.
  - **docs/ui**: `takes_files` / `files_dropped` (`FilesTaken`) în pagina vederilor.
  - teste: setările (blocul, comutatoarele ajunse la stare), diagnosticele (liniile, o dată
    pe citire, golite), watcher-ul (un singur watcher pentru doi, oprit cu ultimul), memoria
    (citite la prima folosire, lăsate, citite din nou), aplicația fără modul (Tab lasă
    abrevierea cum e).

## Lăsat

- **119c**: indiciul de jos („Tab următorul · Esc gata”) nu e încă: locurile conturate arată
  ce a rămas; vine cu fereastra șabloanelor (119f), unde se vede și cum arată. Transformările
  (`${NUME/re/format/}`) sunt citite și sărite (valoarea scrisă așa cum e), cum făcea și
  parserul vechi al serverelor.
- **119d**: un fișier global schimbat de alt program cât aplicația e deschisă e citit abia la
  următoarea citire (deschiderea proiectului, o schimbare în `.lumen/templates/`, o salvare în
  editor a unui fișier global); un watcher al folderului global ar fi al doilea, lângă al
  extractorilor: îl facem comun la 119i, nu copiat. Erorile fișierelor (ținute de model în
  `problems`) devin diagnostice la 119i; variabilele dincolo de ale fișierului (data, `UUID`,
  `SELECTION`, `CLIPBOARD`, cele contribuite) la 119e; `context` (unde se aplică) e citit și
  păstrat, folosit la 119g.
- **119e**: lista nu se deschide singură în mijlocul unei propoziții, dar nici ⌃Space nu arată
  acolo tagurile (contextul limbajului spune „nimic” în text obișnuit); dacă se cere, un
  `explicit` în `CompletionContext`. Previzualizarea e colorată lexical (cuvintele limbajului),
  nu cu gramatica: o parsare la fiecare rând ales ar fi pe firul UI. „Salvează selecția ca
  șablon…” vine cu fereastra (119f).
- **119f**: „Încearcă” (un mic editor cu sesiunea adevărată de locuri) nu e: editorul aplicației
  nu e un component pe care un modul îl poate pune într-un view; până la un contract pentru el,
  previzualizarea arată ordinea locurilor. (Limbajele dintr-o listă, arborele pe locuri și
  limbaje, locurile limbajului și separatoarele între zone au venit la 119g.) Lipsesc: „Formatează după inserare”, Exportă…, scurtăturile ⌘N / ⌘D / ⌫, un clic
  pe un loc din corp care alege toate aparițiile lui, eroarea arătată pe linia ei în corp (e pe
  rândul de stare), badge-ul „suprascrie unul încorporat”, intrarea din Settings (vine cu setările,
  119i); lățimile date de separatoare nu se păstrează după închiderea tab-ului.
- **119g**: locurile se spun din text (o scanare a parantezelor), nu din arborele sintactic:
  limbajul primește doar textul, iar arborele e al aplicației; scanarea nu știe de expresiile
  regulate ale JavaScript-ului (un `/{/` o încurcă până la capătul expresiei) nici de heredoc-urile
  PHP. Un obiect JavaScript (`const a = {`) e „instrucțiuni”. YAML, TOML, Bash, Docker n-au încă
  pachete (le adaugă cine vrea, fără nimic schimbat în rest).
- **119h**: un import adus prin tragere merge mereu în cele globale (meniul folderului
  „Proiect” îl duce acolo); se ia un singur fișier o dată; exportul unui folder ia ce arată
  lista (o căutare activă îl restrânge).
- **119i**: „tagurile HTML în text” nu e o setare a șabloanelor: tagurile sunt ale modulului
  HTML (completarea lui), iar o setare pentru ele e a lui. Diagnosticele fișierelor globale
  merg cu calea lor întreagă (sunt în afara proiectului), deci se văd doar când fișierul e
  deschis în editor.

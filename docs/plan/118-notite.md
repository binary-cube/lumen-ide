# 118 — Notițe: un caiet al proiectului, în Markdown, cu foldere, culori și etichete

Cerut 2026-12-08: „un modul de notes, care mă ajută să mă organizez mai frumos: o notă cu titlu,
descriere, badge-uri, culori; intrare în bara din stânga (sub Proiect și Agenți); Markdown scris
și văzut frumos procesat; mici unelte de formatare (B, I, S, titlu, liste, tabel, citat, cod,
link, imagine); poze și fișiere atașate, afișate frumos, inline; totul în proiect, sub `.lumen`,
în `notes/`, fiecare notă un folder UUID cu atașamentele și Markdown-urile ei; notițe sparte
în mai multe pagini și înlănțuite prin referințe interne, cu căi **relative** (proiectul se poate
muta); organizate în foldere cu drag & drop, șterse; căutare, filtrare; paste de fișiere în
editor, puse inline”. Și: „e modul, deci tot ce ține de modul, cu încărcare lazy, ca restul”.

Hotărât 2026-12-08: UUID **v4** (regula proiectului, fără excepție); notițele **nu intră în Git**
(stau în `.lumen/` ale proiectului; ce face utilizatorul cu ele e treaba lui — nicio setare,
niciun `.gitignore` scris de noi); o notiță e **titlu + conținut**: „descrierea” e conținutul
ei, oricât de lung (Markdown, pagina principală `pages/index.md`), nu un câmp scurt; grupul `project/notes`; formatarea doar în notițe deocamdată,
**gândită de la început ca să poată fi folosită în tot proiectul** (vezi „Formatarea, partajabilă”).

Numele în cod: **notes** (modulul, `notes.*` comenzile), **notebook** (caietul: foldere, ordine,
etichete), **note** (o notă), **page** (un fișier `.md` al notei), **attachment** (un atașament),
**label** (o etichetă colorată, ce în UI e un badge).

## Ce vede utilizatorul

### Fereastra „Notițe” (stânga sus)

- Un buton în dock-ul din stânga sus, după Proiect și Agenți (iconița unui caiet); scurtătură de
  comutare. Nimic nu e creat sau citit până la prima arătare.
- **Antetul**: câmpul de căutare (`SearchField`), butonul de filtru (▾: etichete, culori, „doar
  fixate”), `+` cu meniul „Notă nouă / Folder nou”.
- **Filtrele active** stau sub căutare ca pastile cu × (`ds::chip`): `eticheta: bug ×`,
  `● roșu ×`. Un clic pe × scoate filtrul.
- **Arborele** (`TreeView`): foldere și notițe, în ordinea aleasă de utilizator.
  - Rândul unei notițe: semnul culorii ei în stânga (`ds::side_mark`), titlul, începutul
    conținutului pe al doilea rând (`Row::subtitle`, tăiat cu `…`: primele cuvinte ale paginii
    principale, fără marcajele Markdown, scoase pe worker și ținute după data fișierului), etichetele ca badge-uri colorate după titlu
    (`Row::tags`), o pioneză dacă e fixată, numărul de pagini în detaliu când are mai multe.
  - Rândul unui folder: chevron, nume, câte notițe ține (detaliu aliniat).
  - Notițele fixate stau sus, într-un titlu „Fixate” (`Row::header`), fără să-și piardă locul
    din folder.
- **Drag & drop**: o notiță sau un folder (sau mai multe alese, `multi`) trase între rânduri
  (`ListLook::reorder`: înainte / după) sau într-un folder (`spring_open`: folderul se deschide
  sub drag). Un folder nu poate fi tras în el însuși sau într-un copil al lui (refuzat vizibil).
  Fișiere trase din sistem peste o notiță: atașate ei.
- **Tastatura** (`row_keys`): ↑ ↓ ← →, ↵ deschide, F2 redenumește pe loc, ⌫ / Delete șterge (cu
  întrebarea), ⌘N notă nouă în folderul ales, litere sar la un titlu.
- **Meniul de clic dreapta**: Deschide, Deschide în Split, Pagină nouă, Redenumește, Proprietăți…
  (setările înainte de Proprietăți, ca peste tot), Culoare ›, Etichete ›, Fixează / Desprinde,
  Copiază referința (linkul relativ, de lipit în altă notă), Arată în Proiect, Arată în
  Finder/Explorer, Șterge (culoarea de pericol).
- **Gol**: o stare goală cu „Creează prima notiță” (`ds::feedback` empty state).

### O notiță deschisă

- **Titlu + conținut**: titlul e al notiței (în bara ei, editat pe loc sau în Proprietăți),
  conținutul e Markdown-ul ei, fără limită de lungime — pagina principală. O notiță nouă se
  deschide cu cursorul în titlu, apoi ↵ trece în conținut. Conținutul lung se poate sparge în
  pagini (mai jos), dar nu trebuie.
- Se deschide ca tab, pe pagina ei principală, **în Split** (sursa Markdown + previzualizarea
  procesată de modulul Markdown, aceeași pe care o avem deja), sau în modul ales în setări.
  Dacă modulul Markdown e oprit, se deschide doar editorul: totul în afară de randare merge.
- **Tab-ul** poartă titlul notiței (nu `index.md`), punctul culorii ei, iar breadcrumb-ul începe
  cu `Notițe › Folder › Titlu › Pagina`.
- **Bara notiței** deasupra textului (`EditorToolbar`), pe două zone:
  - **stânga — notița**: punctul culorii, titlul (clic: Proprietăți…), etichetele (badge-uri),
    lista paginilor (dropdown: paginile ei, „+ Pagină nouă”), „referită din N” (lista
    paginilor care trimit aici, clic: deschide);
  - **dreapta — formatarea** (butoane ghost, tooltip cu scurtătura, ce nu încape intră sub `…`,
    `overflow`): **B** (⌘B), *I* (⌘I), ~~S~~ (⌘⇧X), Titlu (H1→H2→H3→text, ⌘⌥1..3), listă cu
    puncte, listă numerotată, listă de bifat, tabel (3×2 gol, cursorul în prima celulă), citat,
    cod (inline pe o selecție dintr-un rând, bloc ```` ``` ```` pe mai multe), link (⌘K: un URL,
    sau **referință internă** — vezi mai jos), imagine / fișier (alegerea din sistem → atașat).
  - Fiecare buton e **comutator**: pe text deja îngroșat, B îl scoate; starea apăsată se vede
    după cursor (bara urmărește editorul, `follows_editor`).
  - În modul doar-Previzualizare butoanele de formatare sunt stinse (nu e unde să scrie).
- **Atașamente**:
  - **Paste** în editor (⌘V) cu fișiere copiate în Finder/Explorer sau cu o imagine în clipboard
    (o captură de ecran): fișierele sunt copiate în `attachments/` (pe worker), iar la cursor se
    pune `![nume](../attachments/nume.png)` pentru imagini, `[nume.pdf](../attachments/nume.pdf
    "attachment")` pentru restul. Textul se lipește ca înainte.
  - **Drag & drop** de fișiere peste editorul unei pagini: la fel, la locul unde sunt lăsate.
  - Butonul imagine / fișier din bară: alegerea din sistem, apoi la fel.
  - În previzualizare: imaginile **inline** (le arată deja modulul Markdown, căi relative), iar
    fișierele ca **o cartelă de atașament** (iconița tipului, numele, mărimea; clic: deschide în
    aplicație — PDF, imagine, text — sau în sistem). Cartela e o îmbunătățire generică a
    previzualizării Markdown (un link local cu titlul `attachment`), nu știe de notițe.
  - Un nume care există deja primește ` (2)`; numele e curățat (`kernel::Text`), fără căi.
  - Peste o mărime (setare, implicit 50 MB) se întreabă înainte de copiere.
- **Referințe interne** (înlănțuirea):
  - ⌘K / butonul link → un picker (`picker::Picker`, cu căutare) cu toate notițele și paginile
    lor (`Titlu › Pagina`) plus „URL…”; alegerea pune la cursor `[Titlu](../../<uuid>/pages/
    pagina.md)` — **cale relativă de la pagina curentă**, deci proiectul poate fi mutat oriunde.
  - Textul ales devine eticheta linkului; fără selecție, titlul notiței.
  - Un clic pe referință în previzualizare deschide pagina (merge deja: linkurile relative
    devin fișiere deschise în editor).
  - **Paginile**: „Pagină nouă” (din bară sau meniu) face `pages/<nume>.md` și, dacă era text
    ales, **„Extrage în pagină nouă”**: selecția se mută în pagina nouă și în locul ei rămâne
    referința — așa se sparge o notiță lungă.
  - Redenumirea unei pagini rescrie referințele către ea din toate paginile (o operație cu
    previzualizare, ca o refactorizare); redenumirea **titlului** unei notițe nu atinge nimic
    (căile sunt pe UUID, nu pe titlu).
  - **Referințele rupte** (pagina ștearsă) apar în bara notiței („2 referințe rupte”, clic:
    lista) — nu se repară singure.
- **Proprietăți…** (modal: `host.open_modal`, butoanele și tastele în footer): titlu, culoare (câteva culori ale temei ca `ColorSwatch`
  `.ringed_around` + „Alta…” cu `ColorField`), etichete (alese din catalog cu ✓, „+ Etichetă
  nouă” cu nume și culoare), fixată; creată / modificată (doar afișat).
- **Etichetele** sunt ale caietului (un catalog: nume + culoare), refolosite între notițe;
  „Gestionează etichetele…” (redenumire, culoare, ștergere — scoasă din toate notițele, cu
  întrebarea).

### Căutare și filtrare

- **Tastând în câmp**: imediat pe titlu, începutul conținutului, etichete și numele folderelor (din memorie),
  literele găsite luminate (`found`), folderele cu rezultate deschise singure.
- **În conținut**: după o clipă de pauză, căutarea continuă în textul paginilor, pe worker
  (indexul conținutului se face la prima căutare și se ține la zi din evenimente); notițele
  găsite doar în conținut apar cu un rând de context sub titlu.
- **Filtrele** (etichete — oricare / toate —, culori, fixate) se combină cu căutarea; arborele
  arată doar ce trece, cu folderele lor.
- Sintaxă scurtă în câmp, opțională: `#bug` (etichetă), `color:red`, `is:pinned`.

### Ștergerea

- Șterge (notiță, folder, mai multe): întrebarea în modal, cu numărul de notițe și atașamente
  („Folderul și cele 7 notițe din el, cu 12 atașamente”), butonul în culoarea de pericol.
- Ce se șterge merge în **coșul sistemului** (recuperabil), nu dispare pe loc; un toast „Șters ·
  Anulează” câteva secunde (mută înapoi din coș cât încă se poate; altfel nu se oferă).
- Un folder șters cu notițe: întrebarea oferă și „Păstrează notițele” (urcă în folderul
  părinte).

### Setări (Settings → Notițe)

- Cum se deschide o notiță: Split / Previzualizare / Editor (implicit Split).
- Mărimea peste care se întreabă la atașare (implicit 50 MB).

## Structura pe disc

```
<proiect>/.lumen/notes/
├── notebook.toml                 # caietul: folderele, ordinea, catalogul de etichete
├── 3f2b8c1e-…-7b2a/              # o notiță: UUID v4
│   ├── note.toml                 # titlu, culoare, etichete, fixată, pagina principală
│   ├── pages/
│   │   ├── index.md              # pagina principală
│   │   └── detalii-api.md        # alte pagini
│   └── attachments/
│       ├── captura-2026-12-08.png
│       └── raport.pdf
└── 9a0d4e57-…-41f0/
    └── …
```

- **Notițele stau plat**, una lângă alta, niciodată în foldere pe disc: folderele sunt ale
  caietului (`notebook.toml`). Mutarea unei notițe între foldere schimbă un rând în caiet, nu o
  cale — deci **nicio referință nu se rupe când organizezi**. Asta e decizia centrală a planului.
- **Nimic absolut** nu e scris: caietul ține doar UUID-uri, paginile doar căi relative
  (`../attachments/x.png`, `../../<uuid>/pages/y.md`). Proiectul mutat, clonat sau deschis pe
  alt sistem (Windows: `/` în linkuri, ca Markdown-ul) merge la fel.
- **Metadatele lângă Markdown, nu în el** (`note.toml`, nu front matter): paginile rămân
  Markdown curat, citit la fel de orice alt program, iar previzualizarea nu arată antete.
- `notebook.toml` (formă, `version = 1` pentru migrări):

  ```toml
  version = 1

  [[labels]]
  id = "5c1e…"          # UUID v4: o etichetă redenumită rămâne aceeași
  name = "bug"
  color = "#e5534b"

  [[folders]]
  id = "b7a2…"
  name = "Sprint 12"
  parent = ""           # gol: rădăcina
  order = ["<uuid notiță>", "<uuid folder>", …]   # copiii, în ordine

  [root]
  order = [ … ]
  pinned = [ … ]
  ```

- `note.toml`: `title`, `color` (un token al temei — `red`, `accent` — sau `#rrggbb`),
  `labels = [ids]`, `main = "index.md"`, `created`, `updated` (RFC 3339).
- **Fișierele care lipsesc sau sunt în plus se tolerează**: o notiță de pe disc pe care caietul
  n-o numește apare în rădăcină (adăugată la sfârșit); un UUID din caiet fără folder pe disc e
  scos; un `note.toml` stricat dă o notiță „(fără titlu)” cu pagina ei — nimic nu se pierde din
  cauza unui fișier editat de mână sau a unui merge Git.
- **UUID v4** (`uuid::Uuid::new_v4`, regula proiectului): ordinea notițelor nu depinde de numele
  folderelor, ci de caiet (ordinea aleasă) și de `created` din `note.toml`.
- **Nu e treaba noastră Git-ul**: nu scriem `.gitignore`, nu ascundem și nu adăugăm nimic;
  `.lumen/` e al proiectului, utilizatorul îl ține în Git sau nu.

## Arhitectura

### Modulul, ca pachet (plug and play)

Făcut cu `cargo xtask new-module project notes` (grupul `project`: notițele sunt ale proiectului
deschis; grupul are 7 module, al 8-lea încape), apoi adăugat în `modules.toml` și
`cargo xtask modules`. Familia:

```
crates/modules/project/notes/
├── Cargo.toml                  # notes
├── src/
│   ├── lib.rs                  # doar cablajul (≤ 400 rânduri): manifest, activate, contribuții
│   ├── settings.rs             # Setting<T> ale modulului + SettingsContribution
│   ├── application/            # cazurile de utilizare: modelele reactive, fără I/O
│   │   ├── notebook_model.rs   # Shared per proiect: caietul, notițele, starea filtrelor
│   │   ├── search_model.rs     # căutarea în conținut (worker), indexul ținut la zi
│   │   ├── page_model.rs       # bara unei pagini: notița ei, referințele, backlinks
│   │   └── operations.rs       # comenzile (create, move, delete, attach, extract…)
│   ├── views/
│   │   ├── panel/              # fereastra: mod.rs, paint.rs, input.rs, capabilities.rs
│   │   ├── bar/                # EditorToolbar-ul paginii: notița + formatarea
│   │   ├── properties/         # modalul Proprietăți
│   │   └── labels/             # modalul „Gestionează etichetele”
│   ├── paste.rs                # handler-ul de paste / drop (contractul nou, mai jos)
│   └── commands.rs             # comenzile și meniurile contribuite
├── domain/                     # notes-domain: pur (kernel, reactive, domeniile comune)
│   └── src/
│       ├── notebook.rs         # agregatul Notebook: foldere, ordine, etichete, invarianți
│       ├── note.rs             # agregatul Note: metadate, pagini, atașamente
│       ├── ids.rs              # NoteId, FolderId, LabelId (UUID v4), PageName, AttachmentName
│       ├── links.rs            # căi relative: de la o pagină la alta / la un atașament; parsare
│       ├── filter.rs           # specificația filtrului (etichete, culori, text, fixate)
│       ├── query.rs            # sintaxa scurtă `#bug color:red is:pinned`
│       ├── repair.rs           # caietul împăcat cu discul (lipsă / în plus / stricat)
│       └── ports.rs            # NotesStore, Trash, Clock, IdSource
├── infra/                      # notes-infra: adaptoarele porturilor
│   └── src/
│       ├── fs_store.rs         # NotesStore pe disc: TOML, scrieri atomice, limite
│       ├── trash.rs            # coșul sistemului
│       └── content_index.rs    # citirea paginilor pentru căutare (mărginită)
├── locales/{ro,en}.toml
└── tests/                      # unit/ (oglindind src/), modele pe Manual cu porturi false
```

`check-deps` verifică: `application/` nu numește `crate::views`, `std::fs`, `std::process`;
fiecare crate are stratul lui în `architecture.toml` (`notes-infra` în `module_infra.owned`).

### Încărcarea lazy (ciclul de viață al modulului)

- **`activate`** doar contribuie (tipuri și `&'static`), nu citește nimic, nu pornește nimic:
  `ToolWindowProvider`, `EditorToolbarProvider`, comenzile și meniurile, `SettingsContribution`,
  handler-ul de paste, `ModuleThreads(&["notes-io", "notes-search"])`, `ModuleCounters`
  (discul, pentru Task Manager), un `ProfileSource` dacă merită.
- **Prima arătare** a ferestrei face panoul (`ToolWindowProvider` e un Proxy) și cere modelului
  caietul: citirea `notebook.toml` și a `note.toml`-urilor pe worker (`kernel::work`, pool
  `notes-io`); până atunci, un loader în panou.
- **Bara unei pagini** e cerută doar când un tab sub `.lumen/notes/*/pages/` se deschide
  (`EditorToolbarProvider::open`: o privire la cale, nimic citit); metadatele notiței vin din
  modelul proiectului dacă e deja în memorie, altfel citite pe worker doar pentru ea.
- **Indexul conținutului** se face la prima căutare care ajunge la conținut, nu înainte.
- **Eliberarea**: `release_idle` lasă indexul conținutului și notițele necitite de mult (citite
  din nou când trebuie); `loaded` / `memory` spun Task Managerului ce ține; la închiderea
  proiectului totul pleacă (`PerProject`); `deactivate` oprește ce rulează (o copiere de
  atașamente în curs se oprește curat, fișierul pe jumătate șters).
- Nimic proces-wide: starea e `PerProject<NotebookModel>`; niciun `static` cu lacăt.

### DDD: contextul „Notes”

- **Agregatul `Notebook`** (rădăcină): folderele (un arbore — Composite), ordinea copiilor,
  catalogul de etichete, cele fixate. Invarianții lui, în cod pur și testați: fără cicluri, un
  nod are un singur părinte, o etichetă ștearsă dispare din filtre, ordinea fără dubluri.
  Operațiile lui întorc un **eveniment de domeniu** (`Moved`, `FolderRemoved`…) și sunt
  inversabile (pentru „Anulează”).
- **Agregatul `Note`**: id, metadate (titlu, culoare, etichete, fixată, date), paginile
  (nume, principala), atașamentele (nume, mărime). Invarianți: o pagină principală existentă,
  nume de pagini unice, nume curățate.
- **Value objects**: `NoteId`, `FolderId`, `LabelId` (UUID v4), `PageName`, `AttachmentName`
  (curățat, fără separatori, fără `..`), `NoteColor` (token al temei sau RGB), `RelativeLink`.
- **Serviciile de domeniu**: `links` (calea relativă de la pagina A la pagina / atașamentul B,
  și invers: un link citit → ținta lui, verificată că rămâne în `.lumen/notes/`); `repair`
  (caietul împăcat cu discul); `format` (formatarea).
- **Porturile** (`ports.rs`): `NotesStore` (citește / scrie caietul și o notiță, face o notiță,
  copiază un atașament cu progres, citește o pagină mărginit), `Trash` (mută în coș / înapoi),
  `Clock`, `IdSource` (testele dau UUID-uri fixe).
- **Infrastructura**: `FsNotesStore` (TOML prin `toml`, `files::write_atomic_into`,
  `kernel::paths::make_project_dir` — nimic scris după ce proiectul a dispărut), coșul.

### Modelele (component + reactive)

- `NotebookModel` (`reactive::Shared`, un `PerProject`): `Tracked` caietul, notițele (meta),
  starea citirii; `Derived` arborele filtrat (rândurile panoului) din caiet + filtre + rezultatele
  căutării; efectele: citiri / scrieri pe `notes-io` (`start_or`: o citire căzută spune de ce,
  nu rămâne „se încarcă”). O scriere a caietului pe rând, ultima stare luată în worker.
- `SearchModel`: textul căutat (cu `start_after`: o pauză de tastare), indexul conținutului pe
  `notes-search`, rezultatele ca mesaje.
- `PageModel` (al barei): notița paginii, paginile ei, backlinks, referințele rupte — din
  `NotebookModel` și un index al linkurilor (făcut odată cu cel de conținut).
- Panoul, bara și modalele țin doar ce trebuie desenării (rect-uri, hover, scroll, `Controls`).

### Cum se întâlnește cu restul (fără să știe de alte module)

| Nevoie | Mecanism |
|---|---|
| Butonul din stânga, panoul | contribuție: `ToolWindowProvider` (+ `MenuContribution` cu același id) |
| Bara peste pagină | contribuție: `EditorToolbarProvider` (căile sub `.lumen/notes/*/pages/*.md`) |
| Formatarea textului | gazda: `edit_active(range, text)` + `select_active(range)` (există) |
| Deschiderea în Split | gazda: `FileOpening` primește felul arătării (nou, mai jos) — nu numește modulul Markdown |
| Randarea Markdown | nimic: fișierul e `.md`, modulul Markdown îl arată dacă e pornit |
| Paste / drop de fișiere | contribuție nouă, generică: `PasteHandler` (mai jos) |
| Schimbări de pe disc (Git, alt editor) | eveniment: busul proiectului (schimbările discului sub `.lumen/notes`), cozi care adună (`kernel::queue`) |
| Coșul, Finder, clipboard | gazda (`SystemHost`) |
| Arată în Proiect | gazda: `reveal_in_project` |

### Contracte noi sau lărgite (generice, pentru toți)

1. **`FileOpening::shown(Shown)`** (workbench-model): `Shown::Source | Split | Preview` — cum
   vrea cel ce deschide să fie arătat fișierul, dacă are o previzualizare; fără una, editorul.
   Builder, implicit neschimbat (nimic nu se mișcă pentru cei de azi).
2. **`PasteHandler`** (workbench-model, Chain of Responsibility): un modul spune ce fișiere
   revendică (`claims(path)`: din memorie) și ce face cu un paste sau un drop care aduce
   **fișiere sau o imagine** (`PasteInput { path, cursor, files, image }` → un `Job` pe worker
   care întoarce textul de pus la cursor). Editorul întreabă lanțul doar când clipboard-ul are
   fișiere / imagine; textul simplu se lipește ca azi. Nimeni nu revendică → comportamentul de
   azi.
3. **`SystemHost::clipboard_image()`**: imaginea din clipboard ca PNG (o captură de ecran).
   Prin `arboard` cu trăsătura `image-data` (măsurat: dependențele adăugate, mărimea
   binarului), pe macOS și Windows.
4. **Cartela de atașament** în previzualizarea Markdown (modulul Markdown, generic): un link
   local spre un fișier care nu e Markdown, cu titlul `"attachment"`, e desenat ca o cartelă
   (iconița tipului din `file-icons` prin contractul lor, numele, mărimea citită pe worker).
5. **Iconițele noi** din setul aplicației: caiet, bold, italic, strikethrough, heading, listă,
   listă numerotată, tabel, citat, cod, link, imagine-fișier.

### Formatarea, partajabilă (azi în notițe, mâine oriunde)

Cerut: „momentan doar aici, DAR să fie gândit ca poate folosim și în restul proiectului”. Deci
formatarea nu e a modulului de notițe, ci o capabilitate comună, pe care notițele o folosesc
primele:

- **Regulile** — o capabilitate a platformei, pură: `crates/platform/code/markdown-edit/domain`
  (crate `markdown-edit`, lângă `markup`): `FormatAction` (Bold, Italic, Strike, Heading, Bullets,
  Numbers, Tasks, Table, Quote, Code, Link, Image), fiecare o funcție
  `(text, selecție) → Option<Edit { range, text, select }>` plus `active(text, cursor)` (butonul
  apăsat). Nu știe de editor, de UI sau de notițe; testată singură.
- **Bara** — o parte în `ui-components` (`format_bar::FormatBar`, un `Control`): butoanele
  (`ds::button` ghost), tooltip-urile cu scurtăturile, `overflow`, starea după `EditorState`;
  întoarce `FormatAction`-ul apăsat. O bară de editor (`EditorToolbar`) o pune în ea și aplică
  `Edit`-ul prin `host.edit_active` + `select_active`.
- **Scurtăturile** (⌘B, ⌘I…) sunt comenzi ale modulului care are bara, active doar unde bara
  e (`When`), deci nu se bat cu nimic în fișierele altora.
- **Ziua în care o vrem pentru toate `.md`** (README-uri): modulul Markdown contribuie un
  `EditorToolbarProvider` cu `FormatBar`-ul pentru fișierele lui; notițele rămân cu bara lor
  (care include deja formatarea) pentru paginile lor — o singură bară pe fișier: furnizorul
  general sare peste fișierele pe care altă bară le-a revendicat (ordinea din `modules.toml`,
  sau un `EditorToolbarProvider::yields` mic, decis atunci). Nimic din ce facem acum nu se
  rescrie.

### Design patterns folosite (numite în doc comments)

| Pattern | Unde |
|---|---|
| Repository | `NotesStore`: caietul și notițele, fără ca modelele să știe de TOML sau disc |
| Strategy | formatarea (`markdown-edit`): o `FormatAction` pe buton (`Bold`, `Heading`, `List`…), fiecare o funcție pură `(text, selecție) → Edit { range, text, select }`; o tabelă, nu un lanț de `if` |
| Command | operațiile caietului (`MoveNodes`, `Delete`, `Rename`…) ca valori aplicate și inversate (Anulează) |
| Memento | starea dinainte de o ștergere / mutare, pentru Anulează |
| Composite | arborele de foldere și notițe |
| Specification | filtrul: specificații mici combinate (`HasLabel`, `HasColor`, `Pinned`, `Matches`) |
| Chain of Responsibility | `PasteHandler`: editorul întreabă pe rând cine ia paste-ul |
| Factory Method | `EditorToolbarProvider::open` face bara unei pagini |
| Proxy | `ToolWindowProvider`: panoul făcut la prima arătare |
| Observer | busul proiectului (schimbările discului), `Tracked` / `Derived` |
| Builder | `NoteDraft::titled(…).in_folder(…).labels(…)`; `FileOpening::of(…).shown(Split)` |
| Facade | `WorkbenchHost`: tot ce cere modulul aplicației |

### Componentele folosite (nimic desenat de mână)

`TreeView` + `TreeSource` (reorder, spring_open, multi, `begin_new`, `found`, `subtitle`, `tags`,
`side_mark`), `SearchField`, `ds::chip`, `ds::Badge`, `ds::button` + `ButtonSpec` (bara),
`overflow`, `picker::Picker` (referințe, etichete, dropdown-ul paginilor prin
`ToolbarAction::List`), `ColorSwatch` / `ColorField`, `multiline`, `form`, `ds::feedback`
(gol, loader), `toast`, modalele aplicației (`open_modal`, footer cu butoane și taste, întrebarea
în același cadru), `tooltip`, `anim` pentru orice mișcare. Ce le lipsește se adaugă lor.

### Intrare ostilă, siguranță

- Un link citit dintr-o pagină e urmat doar dacă ținta rămâne sub `.lumen/notes/` (fără `..`
  care iese, fără symlink-uri); altfel e afișat, nu deschis.
- Limite: notițe citite (ex. 10 000), pagini pe notiță, adâncimea folderelor, mărimea unui
  `note.toml` / `notebook.toml`, octeții citiți pentru căutare pe pagină.
- Numele de atașamente și pagini curățate (fără control, fără separatori, fără nume rezervate pe
  Windows: `CON`, `NUL`…), lungime limitată.
- Nimic din notițe în jurnal (titluri, căi, conținut): doar numărul și durata
  (`privacy.md`).

### Performanța

- Firul UI doar desenează: orice citire, scriere, copiere, căutare pe worker; un clic nu
  citește un fișier (deschiderea unei notițe e `host.open`).
- Rândurile arborelui făcute o dată pe generația caietului + filtrelor, nu la fiecare cadru.
- Copierea atașamentelor mari: cu progres (Task Manager: o activitate a proiectului),
  anulabilă.
- Măsurat înainte de alegere și scris în plan: timpul de citire a 1 000 de notițe, memoria
  indexului de conținut pe 1 000 de pagini, costul `arboard` `image-data`.

## Pașii

Fiecare pas: poarta (`./scripts/check.sh`), un commit `118x: …`, **Făcut** / **Lăsat** aici.

| Pas | Ce | Stare |
|---|---|---|
| 118a | Scheletul modulului (`xtask new-module project notes`, `modules.toml`, straturi în `architecture.toml`, locales), domeniul: id-uri, `Notebook`, `Note`, invarianți, `repair`, `links` — cu teste | done |
| 118b | Infra: `FsNotesStore` (TOML, atomic, limite, toleranță), `Trash`; teste cu `kernel::Scratch` | done |
| 118c | `NotebookModel` (`PerProject`, worker, evenimentele discului) + fereastra „Notițe”: arborele, notă / folder nou, redenumire, deschidere (pagina principală), starea goală | done |
| 118d | `FileOpening::shown` (contract + aplicație) → notițele se deschid în Split | done (fără contract nou: un `.md` se deschide deja în Split, `side_viewer`) |
| 118e | Drag & drop în arbore (reorder, în folder, multi), mutare din tastatură; ștergerea cu întrebarea, coșul, Anulează | done (fără Anulează: ștergerea întreabă și duce în coșul sistemului) |
| 118f | Culori și etichete: catalogul, modalul Proprietăți, „Gestionează etichetele”, rândurile cu side mark + badge-uri, fixatele | done (Proprietăți și etichetele din meniuri și secțiunea „Etichete” a arborelui, nu modal) |
| 118g | Bara paginii: zona notiței (titlu, culoare, etichete, pagini), tab-ul (titlu, accent, breadcrumb) | done |
| 118h | Formatarea, partajabilă: crate-ul `markdown-edit` (platformă, strategiile pure, comutatoare, testate pe multe cazuri), partea `FormatBar` în `ui-components` (butoanele, scurtăturile, starea după cursor, `overflow`), folosită de bara notiței | done (`button_row` în `ui-components` în loc de `FormatBar`; fără scurtături proprii) |
| 118i | Paginile și referințele: pagină nouă, „Extrage în pagină nouă”, pickerul de referințe (⌘K), căile relative, backlinks, referințele rupte, redenumirea paginii cu rescrierea linkurilor | parțial (pagină nouă, extragere, referințe relative: done; backlinks, referințe rupte, rescrierea la redenumire: Lăsat) |
| 118j | Atașamente: `PasteHandler` (contract + editor), `clipboard_image`, drop pe editor și pe rând, butonul din bară, copierea cu progres, nume curățate și ` (2)` | done (⌘V în pagină: fișierele sau imaginea copiate devin atașamente cu linkuri la cursor, prin `EditorToolbar::paste_files`; butonul din bară; nume curățate, ` (2)`. Drop pe editor: Lăsat) |
| 118k | Cartela de atașament în previzualizarea Markdown (generic) | — (Lăsat: imaginile se văd deja inline în previzualizare) |
| 118l | Căutarea și filtrarea: din memorie imediat, conținutul pe worker, filtrele ca chip-uri, sintaxa scurtă | done |
| 118m | Setările modulului, `release_idle` / `memory`, profilul; testul care scoate modulul (nimic altceva nu se schimbă); docs/ui pentru ce s-a adăugat componentelor | parțial (docs/ui, testul care scoate modulul: done; setările, `release_idle`, profilul: Lăsat) |

## Teste (fiecare pas își aduce pe ale lui)

- Domeniu: invarianții caietului (cicluri refuzate, mutări, ștergeri inversate), `repair` pe
  fișiere lipsă / în plus / stricate, căile relative (aceeași notiță, altă notiță, atașament,
  Windows), formatarea (comutare B pe text îngroșat, selecții pe mai multe rânduri, liste
  începute / oprite, tabel, cod inline vs bloc), filtrul și sintaxa scurtă.
- Modele pe `kernel::work::Manual` cu porturi false: citire, scriere în ordine, căderea unei
  citiri spusă, evenimentele discului adunate.
- Panoul: drag-ul barei de scroll și roata (regula scroll-ului), reorder prin drag, tastatura.
- Integrare (aplicația): notița deschisă în Split, paste de fișiere → atașament + link la cursor,
  proiectul copiat în alt folder → linkurile merg.
- Nimic lăsat în urmă: totul în `kernel::Scratch`.

## Făcut

- **Domeniul** (`notes-domain`, pur): id-uri UUID v4, `Notebook` (foldere, ordinea, fixatele,
  etichetele; invarianți: fără cicluri, părinți cunoscuți), `Note` / `NoteMeta`, formatul TOML
  tolerant (`format::reconciled`: duplicate, bucle, părinți necunoscuți, notițe nelocate),
  `links` (căi relative între pagini și atașamente), `outline` (secțiunea fixatelor, arborele
  filtrat, secțiunea etichetelor), `filter` (`#eticheta color:x is:pinned cuvinte`), portul
  `NotesStore`. 33 de teste.
- **Formatarea partajabilă** (`markdown-edit`, platformă, fără dependențe): `Format` (B, I, S,
  titlu, liste, sarcini, citat, cod, tabel, link) ca strategii pure `apply(text, sel) → Edit`,
  starea după cursor (`active`), `link_to`, `insert`. 8 teste.
- **Infra** (`notes-infra`): `FsNotes` în `.lumen/notes/`, citiri limitate, scrieri atomice
  doar cât proiectul există, coșul sistemului, nume libere (` (2)`), copierea prin `.part`,
  imaginea din clipboard scrisă PNG (`png`), căutarea în pagini. 5 teste în `kernel::Scratch`.
- **Modelul** (`NotesModel`, `Shared` pe proiect, `PerProject` slab): încărcat leneș la prima
  fereastră / bară, lăsat cu ultima; scrieri una câte una, salvările caietului unite; ecoul
  propriilor scrieri citește doar caietul; schimbările discului (`.lumen/notes`) reciteasc ce
  ating; căutarea în conținut după o pauză de 250 ms; răspunsurile (`Done`) pe cereri.
- **Fereastra „Notițe”** (stânga, după Proiect/Agenți): `TreeView` cu filtru al proprietarului
  (opțiunea nouă `Filter::by_owner`, `set_field_text`), rânduri pe două linii (extras), etichete
  ca pastile colorate (`Decoration::Colored`, nou), pin, numărul din foldere; notă / folder /
  etichetă nouă numite pe loc, redenumire, drag & drop (în folder, reordonare), meniuri
  (culoare, etichete, fixare, ștergere cu întrebare), meniul filtrelor, starea goală.
- **Bara paginii** (`EditorToolbarProvider` pe `<uuid>/pages/*.md`): titlul notiței cu culoarea,
  etichetele, paginile (nouă, extrasă din selecție), formatele (`button_row`, componentă nouă,
  aprinse după cursor), referința la altă notiță / pagină (link relativ), atașamente (fișier
  ales, fișierele sau imaginea din clipboard: capabilitatea nouă `SystemHost::clipboard_image`).
  Tab-ul: „Titlu › pagină”, accentul culorii.
- **Aplicația, generic**: acțiunile barei după poll și comenzile ei ajung la aplicație.
- **Recenzia finală** (agent separat), reparate: modificările dinaintea primei citiri așteaptă
  citirea (aplicate pe un caiet gol, salvarea l-ar fi șters); citirea completă și cea a caietului
  pe sloturi separate; o citire depășită de o scriere începută între timp se reia (o notiță
  ștearsă nu mai revine, un titlu vechi nu mai înlocuiește unul nou); o notiță nescrisă la creare
  dispare din listă; caietul se scrie după fișierele notiței; „Extrage în pagină” înlocuiește
  textul doar dacă e încă acolo; erorile vechi nu se mai repetă la deschiderea panoului;
  `SetMeta` fără schimbare nu mai scrie; comenzile barei cu prefixul `note-bar.`; un
  `notebook.toml` care nu se citește e păstrat ca `notebook.broken.toml` înainte să fie rescris.
- **După primul test al utilizatorului**, reparate (fiecare cu un test care pica înainte):
  bara notiței era luată de bara unui server de limbaj pentru orice `.md` (furnizorii după loc,
  `by_place`, întrebați primii); butonul din antetul unui panou care începe un nume dă tastatura
  panoului (titlul notei, numele folderului ajungeau în editor); butoanele de colț ale
  previzualizării stau sub bara modulului; un link din previzualizare deschis la eliberarea
  mouse-ului ajunge la aplicație (se pierdea, în orice previzualizare Markdown); fără bulina
  de culoare pe tab; ⌘V cu fișiere sau o imagine copiate le atașează la cursor; ce e nou
  merge lângă rândul ales și se arată.
- **Atașamentele se văd și se ating**: sub notița care are atașamente apare un folder
  „Atașamente” (închis la început) cu fiecare fișier și mărimea lui; un clic îl deschide într-un
  tab, meniul lui îl arată în managerul de fișiere sau îl șterge definitiv (întrebat întâi:
  spațiul se eliberează, nu merge în coș). Un link Markdown din editor
  (`[nume](../attachments/a%20b.zip)`) se deschide cu ⌘+clic, în orice fișier (linkurile
  documentului, `code-intelligence`).
- **Tras din panou în pagină**: un atașament (sau o notiță) tras din arbore și lăsat peste
  textul paginii pune acolo linkul relativ la el (o imagine ca imagine), fără nicio copiere —
  generic: `ToolPanel::dragged_files` / `give_up_drag` + `EditorToolbar::accepts_files` /
  `drop_files`; cât timp tragi peste text, un cursor în culoarea accentului arată unde intră
  linkul și numele fișierului merge lângă mouse. O imagine lipită
  primește un UUID v4 în nume (`pasted-<uuid>.png`).
- **A doua revizuire (tot ce era pe stage)**, reparate, fiecare cu un test care pica înainte:
  o recitire nu mai scrie caietul (o notiță nouă sau dispărută îl face citit din nou de pe
  disc: un pull cu un folder și o notiță nu mai e suprascris); o citire învechită e refăcută
  și când scrierile s-au terminat deja; scrierile rămase în coadă când se închide ultima
  vedere sunt terminate pe un worker, în ordine, după cea care rula (`leftover.rs`); o pagină
  sau un atașament pentru o notiță ștearsă e refuzat (nu se mai face notița din nou); doar
  folderele cu id-ul scris canonic sunt notițe; blocul de cod nu mai unește două blocuri
  vecine; tragerea nu mai copiază caietul la fiecare mișcare (`Notebook::can_move`);
  imaginea din clipboard e decodată pe un worker (`clipboard_image_reader`); în aplicație,
  butonul din antet ia tastatura doar dacă abia a început un nume, comenzile ajung la bara
  tabului doar pentru fișierele alese (`picked-*`), iar ce cere bara la poll nu se mai pierde.
- **A treia revizuire (ce nu era pe stage)**, reparate: un rând de atașament e găsit după
  numele lui, nu după loc (un meniu nu mai poate șterge alt fișier după o recitire); locul
  linkului tras e refăcut la scroll și la eliberare; arborele nu mai derulează singur cât
  mouse-ul e peste pagină; cursorul tragerii dispare cu panoul; un link simbolic nu mai e
  atașament; `\[` din eticheta unui link Markdown nu-l mai taie. Folderul „Attachments” tras
  pune linkurile tuturor fișierelor lui.
- **Tastele într-un câmp sunt text, peste tot** (`Workbench::typing_in_field`): o tastă care
  scrie, fără ⌘ / Ctrl, nu mai pornește scurtătura din jur (`b` al imaginii cât scrii în
  căutarea notițelor sau a proiectului); un panou lateral cu tastatura nu mai dă tastele
  view-ului din tab.
- Teste: 36 în modul (model pe `Manual` cu `FakeStore`, registrul leneș, panoul, bara).

## Lăsat

- **Anulează după ștergere**: ștergerea întreabă și merge în coșul sistemului, de unde se
  poate recupera; un „Anulează” cere o restaurare din coș, pe fiecare sistem.
- **Backlinks, referințele rupte, rescrierea linkurilor la redenumirea unei pagini**: cer un
  index al linkurilor; pasul următor al modulului.
- **Drop de fișiere pe editor / rând**: lipirea (⌘V) și butonul barei atașează; tragerea
  fișierelor peste editor cere un contract de drop al editorului, de făcut separat.
- **Cartela de atașament în previzualizare (118k)**: imaginile apar deja inline; fișierele ca
  linkuri.
- **Setările modulului, `release_idle`, profilul**: nimic de reglat încă; modelul e lăsat cu
  ultima vedere, deci nu ține memorie nefolosită.
- **Imaginea din clipboard e decodată pe firul UI** (biblioteca clipboard-ului o dă ca RGBA, la
  un clic pe „Atașează ce e copiat”; codarea PNG și scrierea sunt pe worker): de mutat pe un
  worker când host-ul poate da clipboard-ul în afara firului UI.
- **Scurtăturile formatelor** (⌘B…): rămân ale editorului; bara are butoanele.

# 122 — Site-ul și documentația: toată aplicația, prezentată

Cerut 2026-12-14: site-ul (https://binary-cube.github.io/lumen-ide/) cu capturi noi, toată
aplicația cu toate funcțiile ei, cât mai multă informație pentru public și pentru motoarele de
căutare, urmărit cu bife aici; plus regula ca o funcție nouă să fie documentată odată cu ea
([regula](../../.claude/rules/site.md)).

**Cum se citește:** `[ ]` de făcut, `[x]` făcut (după gate-ul pasului). O pagină e bifată doar
când are **textul verificat**, **capturile noi** și **SEO-ul** ei. Stadiul pe scurt:

| Pas | Ce | Stare |
|---|---|---|
| 122a | Proiectul demonstrativ și capturile | făcut, necomis |
| 122b | Temelia site-ului: SEO, navigare, verificarea automată | făcut, necomis |
| 122c | Paginile de azi, refăcute (8 cu prima pagină) | făcut, necomis |
| 122d | Pagini noi: codul | făcut, necomis |
| 122e | Pagini noi: date, diagrame, web | făcut, necomis |
| 122f | Pagini noi: proiectul, aspectul, sistemul | făcut, necomis |
| 122g | Ghidurile de folosire | făcut, necomis |
| 122h | README-ul, la zi cu site-ul | făcut, necomis |

## Ce este azi (2026-12-14)

- **9 pagini** în sitemap: prima, PHP, baze de date, HTTP, Git, agenți, previzualizare HTML,
  descărcare, changelog. Se fac cu `site/build.py` din `site/pages/*.json` și se publică singure
  la push pe `main` (`pages.yml`).
- **10 capturi, din 18 noiembrie**: de atunci au apărut notițele, șabloanele de cod, Rust,
  taburile provizorii, iconițele browserelor și altele. HTTP și previzualizarea HTML n-au
  nicio captură.
- **87 de intrări în `modules.toml`**; multe funcții nu apar nicăieri pe site: notițe, șabloane,
  istoric local, proiecte la distanță, dimensiunile folderelor, pânza de dependențe, comparare,
  grafice, adormirea taburilor, focus, relaxare, profilare…
- **Greșeli deja văzute**: lista de limbaje a primei pagini nu are Rust; README-ul spune că
  profilarea „vine”, deși modulul există.
- **Capturile se pot face automat**: `scripts/ui-snapshots.sh` desenează peste 250 de scene,
  în engleză, la 1600×1000 (3200×2000 pixeli), temele închisă și deschisă. Probate 5 scene:
  arată bine, dar proiectul demonstrativ e prea sărac pentru public (două commit-uri, numele
  „project”, o cale temporară în bara de stare).
- **Mărimea**: aceeași captură în PNG / WebP fără pierderi: editorul 237 / 73 KB, log-ul Git
  322 / 108, tabela 379 / 114, Task Manager 393 / 120. Deci WebP fără pierderi: de 3–3,5 ori
  mai mic, fără nimic pierdut.

## Hotărâri

- **Limba site-ului: engleza**, ca azi (publicul și căutările sunt acolo). O versiune în română
  ar fi un pas separat.
- **Nimic inventat**: fiecare afirmație se verifică în cod sau în aplicație înainte de scris; ce e
  parțial sau doar pe un sistem se spune. Fără cifre nemăsurate, păreri sau note de utilizatori.
- **Fără numele altor produse** în comparații (regula proiectului).
- **Capturile doar din proiectul demonstrativ**, cu `HOME` izolat: niciun fișier, nume sau
  cont al utilizatorului; date inventate (`example.com`).
- **Fiecare captură dintr-o scenă cu nume**, refăcută cu o comandă, niciodată tăiată de mână.

## 122a — Proiectul demonstrativ și capturile

- [x] Un proiect demonstrativ bogat, același la fiecare rulare: un magazin mic (PHP, TypeScript,
      CSS, HTML, SQL, `.http`, `.env`, Markdown, Docker), cu un nume și căi curate
- [x] Istoricul lui Git: 15–20 de commit-uri, ramuri și un merge, autori inventați, date fixe
- [ ] Baza de date demonstrativă cu destule tabele și rânduri pentru planuri, relații, grafice
- [x] Lista capturilor site-ului într-un singur fișier: numele, scena, pagina, textul alternativ
- [x] `site/pictures.py`: toate capturile sau una, ambele teme, WebP
- [x] Nicio cale temporară, niciun nume de utilizator în imagini (verificat în arborele de
      accesibilitate al scenei, unde textul se poate căuta)
- [x] Pozele site-ului arată tema paginii (închisă / deschisă)

- [x] Capturi pentru graficele, istoricul local, framework-urile (proiecte demonstrative Laravel și
      Symfony), imaginile, profilarea, relaxarea, lucrul care rulează, exportul
- [ ] Capturi pentru previzualizarea HTML și draw.io (vezi „Lăsat”)

## 122b — Temelia site-ului

SEO:
- [x] Titlu (până în 60 de caractere) și descriere (120–160) unice pe pagină, pe ce caută
      oamenii („SQL client”, „HTTP client”), verificate la build
- [x] Imaginea de distribuire proprie fiecărei pagini (azi toate au aceeași)
- [x] Date structurate: aplicația pe prima pagină, firimiturile pe toate, întrebările unde sunt
- [x] Sitemap cu data reală a ultimei schimbări și cu imaginile
- [x] Imaginile cu dimensiuni potrivite ecranului (`srcset`), text alternativ care descrie
- [x] Fonturile servite de noi, nu de la terți (mai repede, și nimic trimis în altă parte)
- [x] Legături între paginile înrudite; nicio pagină la care nu duce nimic

Navigare:
- [x] `features/`: toate funcțiile, pe grupuri, fiecare cu pagina ei
- [x] Meniul de sus pe grupuri (încap ~25 de pagini), bun și pe telefon

Verificarea automată (ce ține regula în viață):
- [x] Fiecare pagină spune ce module prezintă (`"modules": […]`)
- [x] `python3 site/build.py --check`, în gate și în CI: pică la un modul din `modules.toml`
      fără pagină (sau fără un motiv scris pentru care n-are), la o captură lipsă, la o legătură
      ruptă, la un titlu sau o descriere în afara limitelor

## 122c — Paginile de azi, refăcute

- [x] **Prima pagină**: ce e, pentru cine, toate grupurile, limbajele la zi (cu Rust)
- [x] `php-ide/`: inferența tipurilor, refactorizarea, versiunile de PHP, calitatea codului —
      `lang-php`, `refactoring`, `quality`, `language-levels`
- [x] `database-client/`: consola, tabela editabilă, planurile, relațiile, exportul, driverele —
      `database-*`, `data-extractors`
- [x] `http-client/`: fișierele `.http`, mediile, scripturile, editorul vizual —
      `http-client`, `lang-http`
- [x] `git/`: log, ramuri, commit, comparare, merge, blame — `vcs-git`
- [x] `ai-agents/`: sesiunile, serverul MCP (conversația grafică nu e inclusă în aplicație) — `agent-*`, `mcp-server`
- [x] `html-preview/`: pagina lângă cod, browserele instalate — `html-preview`, `web-browsers`,
      `web-engine-install`
- [x] `download/`: pașii pe fiecare sistem, actualizarea — `updates`

## 122d — Pagini noi: codul

- [x] `languages/`: toate limbajele, ce știe fiecare (culori, pliere, server), într-un tabel —
      `lang-*`
- [x] `javascript-typescript/`: JS, TS, React, Vue — `lang-javascript`, `fw-react`, `fw-vue`
- [x] `laravel-symfony-yii/`: framework-urile PHP, Blade, Twig — `fw-laravel`, `fw-symfony`,
      `fw-yii`, `lang-blade`, `lang-twig`
- [x] `html-css/`: HTML, CSS, SCSS, abrevierile, culorile, htmx — `lang-html`, `lang-css`,
      `lang-scss`, `emmet`, `colors`, `fw-htmx`
- [x] `rust-cpp-zig/`: limbajele compilate, cu serverele lor — `lang-rust`, `lang-cpp`, `lang-zig`
- [x] `language-servers/`: descărcarea, alegerea, opțiunile — `language-servers`
- [x] `code-templates/`: șabloanele, locurile, importul — `code-templates`
- [x] `refactoring/`: redenumire, mutare, semnătura, formatarea și verificarea — `refactoring`,
      `quality`
- [x] `code-navigation/`: structura, pânza de dependențe, ierarhia, căutarea — `structure`,
      `canvas`, `diagrams`, `indexing`
- [x] `compare-and-merge/`: două fișiere comparate, al treilea compus — `compare`

## 122e — Pagini noi: date, diagrame, web

- [x] `query-profiler/`: planul ca arbore, diagramă, flame graph; ce se poate îmbunătăți —
      `database-console`
- [x] `csv-and-charts/`: CSV ca tabelă, grafice din rezultate — `database-csv`, `viewer-charts`
- [x] `diagram-editor/`: fișierele `.drawio`, formele, exportul — `diagram-editor`,
      `diagram-files`, `diagram-web`, `database-diagram`
- [x] `markdown-editor/`: Markdown lângă previzualizare, Mermaid — `lang-markdown`,
      `viewer-markdown`
- [x] `env-files/`: secretele ascunse, cheile urmărite prin cod — `lang-dotenv`
- [x] `configuration-files/`: fișierele de configurare — `lang-dockerfile`, `lang-yaml`, `lang-toml`,
      `lang-json`, `lang-bash`, `lang-lua`

## 122f — Pagini noi: proiectul, aspectul, sistemul

- [x] `projects/`: arborele, proiectele deschise, marcajele folderelor, dimensiunile, taburile
      provizorii — `project-tree`, `project-switcher`, `path-marks`, `folder-sizes`
- [x] `notes/`: notițele proiectului, atașamentele, etichetele — `notes`
- [x] `remote-projects/`: SFTP, FTP, FTPS, sincronizarea — `remote-projects`
- [x] `local-history/`: versiunile salvate, fără Git — `local-history`
- [x] `terminal/`: taburile, serviciile, lucrul care rulează — `terminal-panel`,
      `services-panel`, `running-work`
- [x] `themes/`: temele, studioul, decorațiunile, iconițele — `themes-builtin`, `theme-studio`,
      `theme-decorations`, `file-icons`, `icon-packs`
- [x] `task-manager/`: ce costă fiecare parte, profilarea, jurnalul — `task-manager`, `profiler`,
      `log-viewer`, `sleep-timer`
- [x] `performance/`: cum rămâne ușor, fișierele foarte mari, cu cifre măsurate de noi
- [x] `focus-and-comfort/`: focus, relaxare, calculatorul ținut treaz — `focus-mode`, `relax`,
      `keep-awake`
- [x] `images-and-files/`: imaginile, fișierele care nu sunt text — `viewer-image`, `binary-files`
- [x] `accessibility/`: cititorul de ecran, tastatura, tema monocromă
- [x] `privacy/`: nicio telemetrie, la ce se conectează, secretele

## 122g — Ghidurile de folosire

Pagini „cum fac”, scurte, pe pași, fiecare cu captura ei:
- [x] Primul proiect, în cinci minute
- [x] Prima conexiune la o bază de date
- [x] Prima cerere HTTP, cu un mediu
- [x] Un agent și serverul MCP (din `docs/mcp-server.md`)
- [x] Un proiect de pe un server
- [x] O temă proprie
- [x] Scurtăturile de tastatură, generate din aplicație, nu scrise de mână
- [x] Întrebări și probleme obișnuite (avertismentele macOS și Windows la prima pornire)

## 122h — README-ul

- [x] Funcțiile la zi, cu legături spre paginile site-ului; capturile noi; profilarea nu mai „vine”

## SEO, după publicare

- [ ] Sitemap-ul trimis în Search Console (de utilizator): `robots.txt` e citit de motoarele de căutare doar
      din rădăcina domeniului (`binary-cube.github.io/robots.txt`, inexistent azi), nu din `/lumen-ide/`
- [x] Paginile cu concurență mare (PHP, SQL, Git, HTTP, agenți) îmbogățite cu exemple și explicații
- [x] Celelalte pagini scurte, îmbogățite: nicio pagină de funcție sub 250 de cuvinte

## Cum se lucrează

Un commit pe pas sau pe grup de pagini, cu id-ul lui (`122c: …`). Site-ul se publică la push pe
`main`, deci push-ul se cere de fiecare dată. Gate-ul înainte de commit, bifele puse după el.

## Făcut

- **122a** — `site/demos/` (magazinul „pixel-store”), `site/pictures.json` (73 de scene, cu textul
  alternativ) și `site/pictures.py`: istoricul Git (21 de commit-uri, două ramuri unite, trei autori), notițele,
  sesiunile și un API local pe un port liber se fac la fiecare rulare, într-un folder temporar.
  Toate, în ambele teme, în ~3 minute. O captură în care apare numele utilizatorului sau al
  calculatorului e refuzată. Mărimea: WebP la 1600 px, calitatea 88 (45–75 KB), iar cele late și la
  3200 px; toate 15 MB. Cele din secțiuni sunt dintr-o fereastră de 1280×800, ca textul să se citească.
- **122b** — `site/build.py` face meniurile, subsolul, `features/`, firimiturile și sitemap-ul din
  pagini; `--check` rulează în gate (`site`) și înainte de publicare. Versiunea e citită din
  `Cargo.toml`: un release nu mai schimbă nimic în `site/`. Fonturile sunt în `site/fonts/`.
- **122c–f** — 35 de pagini de funcții (38 cu prima, lista și changelog-ul); toate cele 87 de intrări din
  `modules.toml` apar pe câte o pagină. Afirmațiile sunt luate din documentația modulelor și verificate
  în cod unde era îndoială. Corectate pe parcurs: secretele din `.env` sunt ascunse doar cu opțiunea
  pornită; tunelurile SSH la baze de date nu există încă; commit-ul cere Git instalat.
- **122h** — README-ul: capturile, funcțiile noi, legătura spre site.
- Pe lângă: căile dintr-un proiect real din exemplele capturilor și din teste, înlocuite cu unele neutre.

- **122g** — zece ghiduri în `guides/`: primul proiect, scurtăturile (generate din lista verificată de
  testele aplicației), o bază de date, o interogare lentă, un API, un commit pe bucăți, agenții și MCP, un
  server, o temă, probleme obișnuite.
- **Meniul** (cerut pe parcurs): un panou lat la hover, cu paginile grupului și prezentarea celei de sub
  mouse, pregătită dinainte (un rând răspunde în sub 4 ms); clicul duce la pagina grupului (`code/`,
  `data-and-web/`, `project/`, `editor/`, `guides/`). 53 de pagini în total.
- **Meniul pe ecrane mici** (cerut 2026-12-16): un sertar din dreapta (`<dialog>`), în rama paginii (linii,
  romburi), făcut la prima deschidere din panourile de mai sus: grupurile se deschid și se închid, cel al
  paginii citite e deschis; căutarea citește textul tuturor paginilor (`search.json`, 77 KB, 27 comprimat,
  adus doar la deschiderea sertarului). Fără script, butonul duce la `features/`.

## Lăsat

- **Previzualizarea HTML și draw.io**: o captură cu pagina randată are nevoie de motorul web, pe care
  scenele nu-l pornesc. Până atunci, paginile lor arată browserele din colțul fișierului, respectiv
  diagramele făcute de editor (clase, tabele).

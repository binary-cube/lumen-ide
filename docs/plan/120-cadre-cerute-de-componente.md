# 120 — Cadrele cerute de componente: o animație nu mai depinde de vederea care o ține

Cerut 2026-12-08: o listă de alegere (`Picker`) deschisă în fereastra șabloanelor apărea fără
fundal și se colora abia după o clipă (la următoarea mișcare a mouse-ului). Aceeași problemă „a
mai fost”: o componentă care se animă nu-și poate cere singură cadrele, le cere doar prin vederea
care o ține, iar o vedere care uită s-o întrebe o lasă desenată pe jumătate. „Dacă componenta se
animă, nu poate face ea cererea?” — da; și „să fie un loc unde se pun cererile, ca să nu avem
duplicate sau să desenăm același cadru de mai multe ori”.

## Ce vede utilizatorul

- Nimic nou: o listă, un selector de culoare, un selector de nivel, un tooltip apar **lin și
  întregi**, în orice vedere (fereastra șabloanelor, schema din exploratorul bazei de date,
  alegerea ramurii din Git, editorul de cereri HTTP, panoul sesiunilor…), fără să aștepte o
  mișcare a mouse-ului.
- Animațiile rămân exact cum sunt (durata, curba, opacitatea); nu se schimbă niciun pixel din
  ce se vede la final.
- Dedesubt, mai ieftin: nicio vedere nu mai cere cadre „pentru siguranță”; ce nu se desenează nu
  cere nimic.

## Cum e azi

- Aplicația **întreabă** după fiecare cadru, într-un singur loc (`Workbench::each_frame_asker`):
  vederile pe ecran (`Upkeep::is_animating`, `frame_deadline`), separatoarele, ferestrele de
  deasupra editorului (`OverlaySlot::animating`)… Din răspunsuri, `app/frame.rs` programează
  următorul cadru (acum, cu pragul `ANIMATION_FLOOR` dacă cel de dinainte n-a arătat nimic nou,
  sau la un termen).
- O componentă din `ui-components` (`Picker`, `level_picker`, `color_picker`, `tooltip`, rândurile
  care apar din `list_view`) are animația ei (`anim::Appear`) și știe când se mișcă
  (`Picker::is_animating`, `next_frame`), dar nu are cum s-o spună: o spune vederea, dacă își
  amintește (`ManagerView` n-o făcea pentru `languages` / `places`; schema din exploratorul bazei
  de date nu cere cadre deloc).
- Regula „nimic nu se mișcă nevăzut” e bună și rămâne: o parte ascunsă nu cere cadre.

## Arhitectura

### Dorința de cadru a scenei (un loc, o valoare)

Pe `render_api::Scene` (ce se desenează într-un cadru), un loc mic, golit la `Scene::reset`:

```rust
/// What the parts drawn in this frame want next: each name once (our code's: a profile, a
/// warning) with its soonest frame; the soonest of all is the frame asked.
pub struct FrameWish { wishes: [(&'static str, Option<Instant>); WISHERS], named: usize }

impl Scene {
    /// A part drawn now wants a frame at `at` (now: it moves): kept only if sooner.
    pub fn want_frame(&mut self, at: Instant, by: &'static str);
    /// What was wished while this frame was drawn (taken by the app once it's drawn).
    pub fn frame_wish(&self) -> FrameWish;
}
```

- **Nu o coadă, ci un minim pe nume**: zece liste care cer „acum” în același cadru dau o singură
  cerere; fiecare nume își ține momentul cel mai apropiat (profilerul nu dă vina pe cine nu se
  mișcă). Nimic nu crește: un tablou fix (`WISHERS`, puține; un nume repetat nu se adaugă; peste
  limită, momentul se unește cu ultimul nume, cererea nu se pierde). Un strat are și el una
  (`Layer::want_frame`), unită în a scenei.
- **Golită la fiecare cadru** (`Scene::reset`): o componentă care și-a terminat animația nu mai
  scrie, deci nu mai cere. Nicio cerere uitată.
- **Doar ce se desenează cere**: dorința se scrie în `paint`; o listă ascunsă sau închisă nu se
  desenează, deci nu cere nimic („nothing moves unseen” ținut de la sine).
- Numele sunt `&'static str` (regulile de confidențialitate: `kernel::probe`).

### Componentele scriu dorința cât se mișcă

- `Picker::paint` (prin `ScenePen`, care are scena): cât apare, `want_frame(now, "picker")`; cât
  i se estompează bara de scroll, `want_frame(next_frame, "picker")`.
- La fel `level_picker`, `color_picker`, `tooltip`, rândurile care apar ale `list_view`
  (`appear_rows`): fiecare cu numele lui. O componentă care desenează printr-un `Pen` (doar un
  strat, fără scenă) primește accesul la dorință printr-un câmp al lui `Pen` (de hotărât la
  120b: un `&mut FrameWish` împrumutat, nu scena întreagă).
- Componentele din `ui-workbench` (meniul contextual, completarea, dialogurile) sunt deja
  ferestre de deasupra editorului (`OverlaySlot::animating`): rămân cum sunt; le pot trece pe
  dorință mai târziu, nu e nevoie.

### Aplicația citește dorința în același loc unic

- După ce desenează, `app/frame.rs` ia dorința scenei (și a stratului plutitor, dacă e altă scenă)
  și o dă workbench-ului (`Workbench::set_painted_wish`).
- `each_frame_asker` o raportează ca încă un `Asker` (cu numele celor care au cerut): **un singur
  loc** care decide în continuare. Programarea rămâne cea de azi:
  - o dorință „acum” = ceva se mișcă: cadrul următor imediat, sau după `ANIMATION_FLOOR` dacă cel
    de dinainte n-a arătat nimic nou (o componentă care ar greși nu învârte procesorul);
  - o dorință la un termen intră în `full_due` (minimul cu celelalte termene): **o singură
    redesenare** programată, oricâte surse.
- `UnseenMotion` (avertismentul „zice că se mișcă, dar nu se vede nimic”) și profilerul văd
  numele (`picker`, `tooltip`…), ca pe ale vederilor.

### Ce rămâne în vederi

- `is_animating` / `frame_deadline` ale vederilor rămân pentru ce e al lor (separatoare, rânduri
  care se pliază, salvări după o pauză). Întrebările adăugate de mână pentru o componentă care
  acum își cere singură cadrele (`ManagerView`: `languages`, `places`) se scot la 120d, cu un test
  care arată că lista primește cadrele fără ele. Două cereri pentru același cadru nu fac rău
  (minimul le unește), deci scoaterea nu grăbește nimic.

### Performanța

- Cost pe cadru: o comparație de `Instant` și cel mult câteva nume într-un tablou fix, doar pentru
  componentele care chiar se mișcă; zero alocări (scena e refolosită).
- Mai puține cadre decât azi acolo unde o vedere cerea „acum” pentru o componentă deja oprită.
- Măsurat la 120c: cadrele pe secundă cu o listă care apare, înainte și după (profilerul), scris
  aici.

## Pașii

| Pas | Ce | Unde |
|---|---|---|
| 120a | `FrameWish` pe `Scene`: `want_frame`, `frame_wish`, golită la `reset`; minimul, numele unice, limita; teste | `render-api` |
| 120b | Componentele scriu dorința cât se mișcă: `Picker` (apariția, bara), `level_picker`, `color_picker`, `tooltip`, `list_view` (rândurile care apar); accesul prin `Pen` unde n-au scena | `ui-components` |
| 120c | Aplicația ia dorința după desenare, o raportează în `each_frame_asker`, programarea neschimbată (`ANIMATION_FLOOR`, `full_due`); `UnseenMotion` și profilerul cu numele; măsurătoarea | `app` |
| 120d | Întrebările de mână devenite inutile scoase (`ManagerView`); docs/ui (`anim.md`, `viewer.md`: o componentă își cere singură cadrele) și regula din `performance.md` | `code-templates`, `docs/ui`, `.claude/rules` |
| 120e | Toate componentele care se mișcă singure își cer cadrele (listele și arborii, barele de derulare, separatoarele, graficele, pastila de informații); un strat poate cere și el (`Layer::want_frame`); vederile, panourile și aplicația nu le mai întreabă (o cerere pe cadru) | `render-api`, `ui-components`, modulele, `ui-workbench`, `app` |
| 120f | Ferestrele de deasupra editorului (modalul, dialogul, About, setările, meniurile, fereastra din bara de jos, hover-ul, indiciul parametrilor, completarea, meniul lateral) și părțile ferestrei (taburile, editorul de cod și barele lui, bara de sus, dock-urile, nuanțele taburilor) își cer singure cadrele; `OverlaySlot::animating` e `false` din oficiu | `ui-workbench`, `app` |
| 120g | Trei feluri de dorință, unite pe nume: mișcare (acum), un cadru la un timp (vederile sunt interogate atunci), ritmul unui loader (`want_loader`); spinnerul și progresul care mătură o spun singure; `ui_components::Frames` pentru o vedere | `render-api`, `ui-components`, `app` |
| 120h | `ui-workbench` și aplicația spun la desenare tot ce cereau prin întrebări (modalul, notificările, bara de stare, cursorul, panoul de depanare) | `ui-workbench`, `app` |
| 120i | Toate vederile și panourile modulelor spun la desenare (`Frames`); „încă citește” al conținutului devine `Upkeep::working` | modulele |
| 120j | Întrebările șterse din contracte (`Control`, `Controls::settle`, `Upkeep`, `ToolPanel`, `EditorToolbar`, `OverlaySlot`) și din aplicație (`views_deadline`, `overlays_due`, încărcarea adunată); `check-deps` refuză o întrebare nouă într-un trait; docs/ui și regulile | toate |
| 120k | Cursorul cere pe stratul lui; ceasurile aplicației spuse ca dorințe; numele vechi redenumite (`moving`, `reading`), `frame_deadline` al listelor scos | `ui-kit`, `render-api`, `ui-components`, `ui-workbench`, `app`, modulele |

## Părțile atinse (ținute la zi: `done` doar după gate-ul pasului)

| Parte | Ce îi trebuie | Stare |
|---|---|---|
| `render-api` (`Scene`) | `FrameWish`, golită la `reset` | done |
| `ui-components` `picker` | dorința cât apare și cât se estompează bara | done |
| `ui-components` `level_picker`, `color_picker`, `tooltip` | dorința cât apar | done |
| `ui-components` `list_view` | dorința cât apar rândurile (`appear_rows`) | done |
| `ui-components` `ds::Pen` | accesul la dorință fără scena întreagă (dacă trebuie) | nu a trebuit (toate desenează cu scena) |
| `app` (`frame.rs`, `frame_askers.rs`, `unseen_motion.rs`) | dorința citită și raportată într-un singur loc | done |
| `editing/code-templates` | întrebările de mână pentru liste scoase | done |
| `database/explorer` (schema), `vcs/git`, `http/http-client`, `ai/agent-sessions` | nimic: verificat că lista apare întreagă fără schimbări în ele | acoperite de mecanism (testul aplicației: o vedere care nu întreabă); neîncercate încă în aplicație |
| 120e `render-api` (`Layer`) | dorința unui strat, unită în a scenei | done |
| 120e `ui-components` (`ListView` / `TreeView`, `EdgeScrollbar`, `Splitter`, `Chart`, `info_pill_moving`) | dorința în `paint`; `Control`-urile lor nu mai răspund (`Thumb`, `ScrollThumb`, `BarThumb`, `Divider`, `MultilineField`, `ReadText`, `TreePart`, graficul) | done |
| 120e module: `database` (explorer, console), `diagrams`, `insight/structure`, `project` (tree, notes, folder-sizes, local-history, indexing, remote-projects), `system` (task-manager, services-panel, updates, profiler), `editing/code-templates`, `vcs/git`, `http/http-client`, `viewers` (charts, image), `ai/agent-sessions` | întrebările către liste, arbori, bare, separatoare, grafice scoase | done |
| 120e `ui-workbench` / `app` | separatoarele ferestrei (`dividers`, împărțirile editorului și ale ferestrei de jos, a unei vederi), lista de proiecte, lista dropdown, completarea și hover-ul (barele lor) | done |
| 120f `ui-workbench` | `Modal`, `Dialog`, `About`, `SettingsView` (clipirea), `ContextMenu`, `ChoiceMenu`, `StatusPopover`, `CodeHover`, `ParamHint`, `CompletionPopup`, `MenuDrawer`, `TabBar`, `EditorView` (lățirea, previzualizarea, barele): dorința în `paint` | done |
| 120f `app` | sloturile lor nu mai răspund la `animating`; `docks`, `tab-tints`, `top-bar` cerute la desenare; `editor`, `tabs`, `top-bar`, `docks`, `tab-tints` scoase din `each_window_part`, barele editorului din `views_deadline` | done |
| 120f rămase pe întrebare | vederea unui modul într-un modal, notificările, bara unui editor dată de un modul, lista de proiecte de pe ecranul gol | done în 120g-i |
| 120g `render-api` / `ui-components` | `want_loader`, `Frames`, spinnerul și progresul cer ritmul unui loader | done |
| 120h `ui-workbench` / `app` | toate ferestrele și părțile, bara de stare (contorul), cursorul, panoul de depanare (tooltipul lui unit cu dorința ferestrei) | done |
| 120i module (toate grupurile) | `Frames` la sfârșitul desenării; testele citesc `frames()` | done |
| 120j contractele | întrebările șterse; regula în `check-deps` (`xtask/src/ui_conventions.rs`) | done |

## Teste

- **120a**: zece cereri în același cadru dau una (cea mai apropiată); „acum” bate „mai târziu”;
  un nume repetat apare o dată; peste limită, cererea rămâne; după `reset` nu mai e nimic.
- **120b**: un `Picker` deschis, desenat, lasă dorința „acum” cu numele lui; după ce a terminat
  de apărut, nimic; unul închis nu lasă nimic; la fel pentru celelalte componente.
- **120c**:
  - o listă dintr-o vedere care **nu o întreabă** (o vedere de test fără `is_animating`) primește
    cadre până termină de apărut, apoi niciunul;
  - două liste deodată: o singură redesenare programată;
  - o vedere ascunsă cu o listă deschisă nu cere cadre;
  - `moving_parts` numește `picker` cât apare.
- **120d**: fereastra șabloanelor, fără întrebările de mână, își vede lista întreagă (cadrele vin
  din dorință).

## De hotărât pe drum (cu propunerea mea)

- **Scena plutitoare**: dacă meniurile / dialogurile se desenează în altă scenă, dorințele
  ambelor se unesc (minimul) înainte de a fi date workbench-ului.
- **`Pen` fără scenă**: un `&mut FrameWish` împrumutat în `Pen` (nu scena întreagă), ca o
  componentă care desenează într-un strat să nu poată atinge restul scenei.
- **Componentele din `ui-workbench`** (meniul contextual, completarea): rămân pe
  `OverlaySlot::animating`; trecerea lor pe dorință e un pas separat, dacă aduce ceva.

## Făcut

- **120a** — `render_api::FrameWish` (`frame_wish.rs`): minimul cererilor (`want`), numele o
  dată, cel mult `WISHERS` (8; peste, numele se pierd, cadrul nu), `join` (scena plutitoare),
  `clear`. Pe `Scene`: `want_frame`, `frame_wish`, golită la `reset`. Teste: zece cereri dau
  una, „acum” bate „mai târziu”, numele unice, limita, unirea, golirea cu cadrul.
- **120b** — componentele își scriu dorința în `paint`, doar desenate și deschise: `Picker`
  (`next_frame`: apariția și estomparea barei, `picker`), `level_picker`, `color_picker`,
  `tooltip`, rândurile care apar ale `list_view` (`list-rows`). Toate desenează cu scena
  (`ScenePen` / `Painter`): `Pen` n-a avut nevoie de nimic. Un test pe componentă (cu ceasul de
  test): cere cât apare, nimic în loc, nimic închisă.
- **120c** — `Workbench::paint_with_floating` ia dorința scenei și a celei plutitoare
  (unite) după desenare (`painted_wish`); `each_frame_asker` o raportează cu numele ei (în
  mișcare dacă e scadentă: `animating`, profilerul, `UnseenMotion`); `app/frame.rs` programează
  dorințele de mai târziu prin același `due`, câte una pe nume. Test: o vedere care ține o
  listă și n-o întreabă deloc — lista cere cadre cât apare, nimic după, nimic în spatele altui
  tab.
- **120d** — `ManagerView` nu-și mai întreabă listele (`languages`, `places`); docs/ui
  (`anim.md`, `viewer.md`) și regula din `.claude/rules/performance.md`.

- **120e** — `Layer::want_frame` (o componentă care desenează doar într-un strat: `Pen`), unită
  în `Scene::frame_wish`; `FrameWish` ține fiecare nume cu momentul lui (profilerul nu mai dă
  vina pe cine nu se mișcă). Își cer singure cadrele: `ListView` / `TreeView` (o pliere, o
  tragere la margine, un folder care se deschide sub tragere, alegerea care se odihnește:
  `list`), `EdgeScrollbar` (apariția, așteptarea, estomparea: `scrollbar`), `Splitter`,
  `Chart`, `info_pill_moving`. Cine le ținea nu le mai întreabă: `Control`-urile lor
  (`Thumb`, `ScrollThumb`, `BarThumb`, `Divider`, `MultilineField`, `ReadText`, `TreePart`,
  graficul), ~40 de vederi și panouri din module, separatoarele aplicației, lista de proiecte,
  lista dropdown, barele completării și ale hover-ului. Teste: lista care se pliază și cea
  trasă la margine, bara care se arată, separatorul care se luminează, graficul, pastila,
  stratul; testele vechi care cereau prin vedere arată acum dorința.

- **120f** — ferestrele de deasupra editorului și părțile ferestrei își cer singure cadrele
  în `paint` (apariția, alunecarea, lățirea, un tab care vine sau pleacă, barele editorului
  care se estompează), cu numele lor; `OverlaySlot::animating` are implicit `false`, iar
  sloturile lor nu mai răspund. Cererea se face după ce desenarea a pornit mișcarea (bara de
  taburi o pornește chiar acolo, meniul lateral schimbă pagina tot acolo): altfel primul cadru
  al mișcării n-ar fi cerut. Teste: meniul contextual și dialogul cer cât apar și nimic după;
  un tab nou cere de la desenarea care îl vede; în aplicație, meniul deschis cere singur și
  nimic nu se mai mișcă după.

- **120g-j — un singur fel de a cere cadre** (cerut 2026-12-08: „să nu avem două feluri de
  implementare”). Dorința are trei feluri, unite pe nume, fiecare cu cel mai apropiat:
  mișcare (`want_frame(now)`), un cadru la un timp (`want_frame(at)`: pauza după tastare, o
  scriere amânată; vederile sunt interogate când vine) și ritmul unui loader (`want_loader`:
  spinnerul și progresul care mătură o spun singure). O vedere spune ce vrea la sfârșitul
  desenării cu `Frames { moving, at, loading }.ask(scene, nume)`; ~135 de răspunsuri la
  întrebări s-au mutat așa în desenare, iar întrebările au fost șterse din contracte
  (`Control::animating` / `frame_deadline`, `Controls::settle`, `Upkeep::is_loading` /
  `is_animating` / `frame_deadline`, `ToolPanel`, `EditorToolbar`, `OverlaySlot`). Aplicația
  citește doar dorința desenată (`each_frame_asker`, `loading`); bara de stare, cursorul și
  panoul de depanare au trecut și ele în ea. „Conținutul nu e încă gata” (o comparație, o
  diagramă care se citește) e `Upkeep::working`, nu cadre. `check-deps` refuză o întrebare de
  cadre nou declarată într-un trait.

- **120k — ultimele căi deosebite** (cerut 2026-12-08): cursorul își cere singur cadrele pe
  stratul pe care se desenează (`caret::paint` → `Layer::want_frame("caret")`; fără tastele
  ferestrei, `caret::set_still`: niciunul), în locul stării citite de aplicație după desenare
  (`take_next_frame` șters). Ceasurile aplicației (hover-ul după o pauză, salvarea automată,
  grația unui server de limbă, repausul, paginile web ascunse lăsate, tooltipul panoului de
  depanare) sunt spuse la desenare ca dorințe cu nume, de cel care le ține; `frame.rs`
  programează doar dorința. Metodele proprii cu numele vechi au fost redenumite după ce spun
  (`is_animating` → `moving`, `DataGrid::is_loading` → `reading`), iar `frame_deadline` al
  listelor, rămas fără cititori, a fost scos. Dorința ține acum 16 nume (ceasurile s-au
  adăugat; ~0,5 KB copiat o dată pe cadru).

## Lăsat

- **Șabloanele în comentarii și șiruri** (prima rundă de review): rămân oferite, ca în 119. Pentru
  Markdown, `.http`, `.env` „fără context” înseamnă orice loc, iar o limbă nu spune încă unde e
  un comentariu; o oprire corectă cere un răspuns al fiecărei limbi („în cod sau nu”).
- **Măsurătoarea** (cadre pe secundă cu o listă care apare, înainte și după) n-a fost făcută:
  cere aplicația pornită cu profilerul; de făcut la încercarea în aplicație. Ce se știe: cât
  apare lista se cer cadre (cum cerea și vederea care-și amintea), iar după nu se mai cere
  niciunul (nicio vedere nu mai cere „pentru siguranță”).
- **Ce nu e o componentă care se mișcă singură o spune vederea, tot la desenare** (120i):
  pauza după tastare, efectele editorului de teme, notița care trece din vizualizatorul de
  imagini (`PassingNote` nu se desenează singură).
- **Progresul care mătură și spinnerele** nu cer cadre ca mișcare: sunt lucru în
  desfășurare, la ritmul unui loader (`want_loader`, spus de ele), mai ieftin; o dorință „acum”
  le-ar fi dus la ritmul ecranului.
- **Bara listei de alegere** se ascunde doar cu setarea „doar la derulare” (globală pe proces):
  testul ei ar schimba setarea pentru celelalte teste; cererea ei e cea a barei, testată acolo.

## Review (a doua rundă)

- Șabloanele din Markdown / `.http` / `.env` dispăruseră din listă (închiderea listei „fără
  context”): repus comportamentul din 119.
- Previzualizarea rândului odihnit în panourile Diagrame și Notițe nu mai venea (panourile nu mai
  aveau termen, iar dorința listei redesena fără să sondeze vederile): la începutul cadrului,
  o dorință pentru mai târziu care a venit sondează vederile, ca termenul lor.
- O dorință pentru mai târziu care ajungea la scadență în timpul randării se pierdea: dorințele se
  despart acum după momentul în care s-a terminat desenarea (`Workbench::later_wishes`), nu după
  cel de după randare. Test: doar cea pentru mai târziu se programează, și după ce a venit.
- Răspunsul unui expander la Tab: `replace` peste începutul liniei sau în mijlocul unui caracter
  e refuzat, cursorul în mijlocul unui caracter merge la capăt (test).


## Review (a treia rundă, 120g-k)

Găsirile verificate și reparate:
- **Clipirea cursorului și ceasurile aplicației întrebau vederile** (`poll_viewers` la fiecare
  clipire, ~2 pe secundă cât clipește) și, trecute, erau socotite mișcare (`animating`,
  `UnseenMotion`): dorința are un al patrulea fel, **doar redesenare** (`FrameWish::redraw`,
  `want_redraw`), niciodată mișcare, fără interogarea vederilor; doar dorința unei părți care
  așteaptă ceva le interoghează (`Workbench::poll_due`).
- **Un cursor revenit după mai mult de `FORGET`** aluneca de unde fusese: urma lui veche
  începe din nou în locul unde e acum.
- **Ceasul paginilor** era citit doar la cadrele întregi: înapoi la fiecare cadru (cadrul unei
  pagini vine fără desenarea ferestrei și îl poate schimba).
- `caret::set_still` revine la implicit după desenarea ferestrei; un comentariu rămas fără
  cod scos; `FilesTree::next_frame` (o copie a lui `frame_deadline`, citită doar de teste)
  scos, testele citesc dorința desenată; sfatul profilerului nu mai numește `frame_deadline`.

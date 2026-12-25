# 125 — Proiecte găzduite în aceeași fereastră (grupuri de proiecte deschise)

Cerut 2026-12-25: „deschid 3–4 aplicații la un proiect și după le caut pe unde le-am deschis”.
Un proiect se deschide ca până acum, dar poate fi și **găzduit** în fereastra altuia: în locul
folderului din bara din stânga apar inițialele proiectelor, un clic trece de la unul la altul,
iar fiecare se poate trage afară (fereastra lui) sau înapoi. Fiecare rămâne izolat, cu tot ce
ține de el, ca niște desktopuri multiple.

**Stare (2026-12-25): aprobat, în lucru. Fără commit-uri până nu spune utilizatorul: codul se
adună în working tree, ca să-l vadă întâi.**

## Ce vede utilizatorul

- **Un singur proiect în fereastră: totul exact ca azi**, inclusiv iconița folderului.
- **De la două proiecte în sus**, butonul folderului e înlocuit de **șina de proiecte**: câte un
  pătrat colorat cu inițialele (aceleași ca în bara de sus), apoi „+”. Restul butoanelor din
  bară rămân sub ea, neschimbate.
  - Clic pe alt proiect: trece la el pe loc, în aceeași fereastră (loc, mărime, ecran întreg).
  - Clic pe cel activ: arată / ascunde arborele, adică exact ce făcea folderul (și ⌘1).
  - Cel activ are semnul din stânga; tooltipul spune numele, calea și scurtătura.
  - Un punct pe pătrat: în proiectul ascuns s-a întâmplat ceva (o notificare, o întrebare).
- **Se văd cel mult 4 proiecte.** Al cincilea face șina derulabilă cu rotița, **fără bară de
  derulare**: marginea se estompează, cu o săgeată sus / jos (`ds::scroll_hints`, există deja).
  Cel activ e adus mereu la vedere. „+” rămâne sub șină, nu se derulează.
- **Găzduirea unui proiect**, oricare dintre:
  - „+”: lista cu proiectele deschise în alte ferestre (vin aici), cele recente și „Alege un
    folder…”;
  - dialogul de azi „Unde îl deschid?” primește un buton în plus, **„În acest grup”**. Butonul
    principal rămâne „Fereastră nouă”;
  - clic dreapta pe un proiect recent: „Deschide în acest grup”;
  - proiectul e deja deschis în altă parte: dialogul de azi oferă și „Adu-l aici”.
- **Scoaterea:** tragi pătratul în afara șinei. Un card cu numele urmează mouse-ul, cu textul
  „Eliberează pentru o fereastră separată”; la eliberare, proiectul apare în fereastra lui, așa
  cum era. Esc renunță. La fel din meniul lui: „Mută în fereastră separată”.
- **Aducerea înapoi:** tragi fereastra (de bara de sus) peste șina alteia, care se luminează.
  Din meniu merge oriunde: „Mută în grupul lui ‹proiect›”.
- **Reordonarea:** tragi pătratul în sus sau în jos, în șină.
- **Meniul pătratului:** Mută în fereastră separată · Mută în grupul lui… · Schimbă numărul… ·
  Închide proiectul.
- **Tastatura:** ⌥⌘1…9 și lista ⌥⌘P merg ca azi și știu de grupuri (fereastra vine în față și
  trece la proiectul ales). ⌘1 / ⌘2 din schiță **nu** se folosesc: sunt ale panourilor. În plus,
  „Proiectul următor / anterior din grup”, fără taste implicite (⌥⌘↑ / ⌥⌘↓ sunt luate de cursoare).
- **Închiderea:**
  - „Închide proiectul” din șină: doar el, cu întrebările lui; vecinul îi ia locul;
  - butonul roșu: toată fereastra. Proiectele întreabă pe rând de fișierele nesalvate, fiecare
    adus la vedere când întreabă; un „Anulează” le lasă pe toate deschise.
- **La repornire**, sesiunea redeschide grupurile cum erau: ordinea și proiectul activ.

## Ce am verificat în cod

1. **Ferestrele de azi NU sunt procese separate.** Au fost (ADR-0008), apoi s-a trecut la un
   proces cu ferestre izolate (ADR-0009). A doua pornire își predă căile celei care rulează
   (`app/src/instance.rs`). Un `EditorApp` pe fereastră ține tot: proiectul, taburile, indexerul,
   terminalele, serverele, magistrala de evenimente. O cădere reface doar fereastra ei
   (`windows/closing.rs`).
2. **Fereastra altui proces nu se poate pune într-a noastră pe macOS** și nici sub Wayland. E
   motivul pentru care planul 68 a fost abandonat.
3. **O aplicație se poate deja așeza în altă fereastră de sistem.** La „Apply now” al modulelor,
   `hand_drawing` / `take_drawing` predau randarea aplicației noi din aceeași fereastră
   (`windows/reloading.rs`).
4. **Starea „ascuns” există:** `Occluded(true)` oprește desenul, iar munca din fundal continuă
   prin `Wake` (`app/events.rs`, `on_hidden` / `on_wake`).
5. **Capcana:** `EditorApp::event` răspunde `Control::Close` când nu are renderer. Un proiect
   ascuns, care și-a predat randarea, s-ar închide la primul `Wake`. Se repară în 125b.
6. **Comutatorul de proiecte** (planul 67) lucrează cu `ProjectWindow.window` și
   `focus_project`. Dacă identitatea aceea devine a aplicației, nu a ferestrei, merge neschimbat.

## Hotărârea principală: ce înseamnă „separat”

| | A. Aplicații izolate, în același proces (**propus**) | B. Procese separate |
|---|---|---|
| Izolarea datelor (taburi, terminale, index, Git) | da, exact ca ferestrele de azi | da |
| O cădere (`panic`) | doar proiectul ei | doar proiectul ei |
| Un blocaj al firului UI, un abort nativ | le atinge pe toate (ca azi) | doar proiectul ei |
| Găzduire reală pe macOS și Wayland | da | nu: doar ferestre suprapuse, mutate împreună |
| Ecran întreg, mutare, redimensionare | firești | ferestre de sincronizat, cu pâlpâiri |
| Memorie (planul 76, două proiecte Laravel) | 154 MB, cu o a treia fereastră mică | 218 MB |

**Propunerea: A.** Un proiect găzduit este *aceeași* aplicație pe care o deschide azi „Fereastră
nouă”, doar așezată în altă fereastră. Un proiect ascuns nu mai ține nici imaginile ferestrei lui
(~21 MB fiecare în planul 76), deci patru găzduite ar trebui să coste mai puțin decât patru
ferestre. E de măsurat în 125i. B ar însemna întoarcerea la ADR-0008 pentru toată aplicația.

## Arhitectura

Trei noțiuni noi, în `crates/app/app/src/windows/`:

- **locul** (`Seat`): un `EditorApp` cu identitatea lui, stabilă cât trăiește, oriunde s-ar muta;
- **grupul** (`Group`): o fereastră de sistem, locurile ei în ordine, cel activ;
- **fereastra locului** (`SeatWindow`, un **Proxy** peste `platform_api::Window`): ce primește
  `EditorApp` în loc de fereastra adevărată. De aceea aplicația unui proiect aproape nu se schimbă.

| Prin `SeatWindow` | Activ | Ascuns |
|---|---|---|
| `id()` | identitatea locului | aceeași |
| desen, cursor, IME, titlu, meniuri | trec la fereastră | nu trec; titlul se ține minte |
| `waker()` | trezește fereastra de acum | la fel; doar locul cerut primește `Wake` |
| `focus_window(id)` | grupul lui `id` trece la el, apoi fereastra vine în față | la fel |
| clipboard, selectoare de fișiere | trec | trec |

Trezirea citește ținta la fiecare apel, printr-o celulă mică partajată: firele de lucru pornite
înainte de mutare trezesc fereastra nouă.

**Trecerea de la A la B**, într-un singur eveniment:
1. A: se ia captura, se încheie o tragere sau o compunere IME, apoi `Focused(false)` și
   `Occluded(true)`;
2. randarea trece de la A la B (una pe fereastră, ca la reîncărcare);
3. B: mărimea, scara, tastele ținute și poziția mouse-ului, apoi `Occluded(false)` și
   `Focused(true)`;
4. B desenează un cadru întreg în același eveniment, fără cadru gol între ele.

**Evenimentele:** tastatura, mouse-ul, desenul și meniul merg doar la locul activ. Tema sistemului
merge la toate. `Wake` merge la locul cerut, iar trezirea comună la toate.

**Paginile web:** cele desenate de motorul nostru se mută cu proiectul. Cele ale sistemului sunt
legate de fereastră: se ascund la comutare, iar la mutare se refac prin `sleep::PageSleep`.
Pagina se reîncarcă, deci poate pierde ce era completat în ea. E singura excepție de la „apare
așa cum era”.

### Ce e al modulului și ce e al aplicației

Doar aplicația poate muta ferestre, deci mecanismul e al ei. Ce se vede și ce se oferă e al
modulului nou, `crates/modules/project/project-groups` (`project.groups`), cu anatomia obișnuită.
**Fără modul, niciun grup nu se poate face și totul e ca azi.**

| Bucată | Unde |
|---|---|
| `ProjectWindow` primește `group` și `place`; regulile pure (ordine, vecin, mutare) | `contracts::windows` |
| `host_project`, `detach_project`, `move_in_group`, `close_project_window` (implicit `false`) | `SystemHost` |
| `ProjectRail` (contribuție): ce stă în locul butonului de proiect de la două locuri în sus | `ui-components`, lângă `ToolWindowProvider` |
| `rail`: pătrate, derulare cu săgeți, tragere, punct, accesibilitate | `ui-components`, cu `docs/ui/components/rail.md` |
| comenzile, „+”, meniul, textele ro / en | modulul |
| locurile, grupurile, `SeatWindow`, comutarea | `app/src/windows/` |

Butonul „În acest grup” apare doar cât există o `ProjectRail`. Comutatorul și modulul nou nu știu
unul de altul: se întâlnesc în `open_projects` / `focus_project`.

### Ce presupune azi „o fereastră = un proiect”

- `Shared.windows` („ultima închisă oprește aplicația”) numără locurile.
- Închiderea și ieșirea trec prin toate locurile; `project_leaving` le vede și pe cele ascunse.
- O cădere reface doar locul ei; unul ascuns se reface fără randare.
- „Apply now” al modulelor păstrează grupurile; dacă modulul a fost oprit, fiecare proiect
  primește fereastra lui.
- `sessions.toml`: grup, ordine și activ, opționale; fișierele vechi se citesc la fel.
- Notificările întregii aplicații nu merg la un loc ascuns.
- Ecranul întreg și „mereu deasupra” sunt ale ferestrei: se citesc la fiecare comutare.
- `windows.rs` are 736 de rânduri (limita e 800): se desparte întâi.

## Pe sisteme

| | macOS | Windows | Linux X11 | Linux Wayland |
|---|---|---|---|---|
| Șina, comutarea, „+”, meniurile | da | da | da | da |
| Tras afară | da | da | da | da, dar locul ferestrei îl alege sistemul |
| Fereastră trasă peste șină | de probat | de probat | de probat | nu: sistemul nu spune unde e fereastra; din meniu |

Tragerea unei ferestre de bara ei e condusă de sistem, care nu ne trimite mișcările mouse-ului.
125g începe cu o probă pe fiecare sistem. Dacă nu iese curat, se trage pătratul proiectului din
bara de sus, iar meniul rămâne oricum.

## Pașii

Fiecare pas cu `./scripts/check.sh` verde. Până la 125d utilizatorul nu vede nimic nou.

| Pas | Ce | Gata când | Stare |
|---|---|---|---|
| 125a | ADR-0010; `windows.rs` despărțit; `Seat`, `Group`, `SeatWindow`, câte un loc pe fereastră | testele de azi trec neschimbate | făcut |
| 125b | comutarea: predarea randării, evenimentele, `Wake` pe loc, capcana rendererului | două locuri pe o fereastră falsă: doar cel activ primește taste, cel ascuns își termină munca | făcut |
| 125c | contractele, metodele gazdei, închiderea, ieșirea, căderea, reîncărcarea | un „Anulează” la al doilea proiect le ține pe toate | făcut |
| 125d | componenta `rail` și modulul: șina, „+”, meniul, comenzile | cu un proiect, bara e identică cu azi; al cincilea derulează | făcut |
| 125e | „În acest grup” și „Adu-l aici” în dialoguri și la recente | fără modul, dialogurile sunt cele de azi | făcut |
| 125f | tragerea: reordonare, scoatere cu card, fereastră nouă la mouse | terminalul care rula continuă după scoatere | făcut |
| 125g | fereastra trasă peste șină (întâi proba) | tabelul de mai sus completat cu ce s-a văzut | **nefăcut**: cere proba pe sisteme |
| 125h | sesiunile cu grupuri; punctul pe proiectele ascunse | un `sessions.toml` vechi se redeschide la fel | făcut |
| 125i | măsurătorile; site-ul, `CHANGELOG.md`, README | cifrele scrise aici | măsurătorile: vezi „Făcut”; textele: făcute |

**De măsurat în 125i**, față de același număr de ferestre: memoria cu 1 / 2 / 4 proiecte, durata
comutării până la primul cadru (ținta: sub 50 ms), procesorul în repaus cu trei ascunse.

## Făcut (2026-12-25)

- **125a** `windows.rs` despărțit (`projects`, `reopening`, `seat`, `groups`, `switching`); ADR-0010.
- **125b** `EditorApp` are stările „pleacă de pe ecran” / „vine pe ecran” (`app/on_screen.rs`), iar
  randarea trece între ele. Cel ascuns nu se mai închide pentru că n-are cu ce desena.
- **125c** `GroupAsk` și `ProjectWindow {group, place, shown, attention}` în contracte, o singură
  metodă la gazdă (`ask_group`). La „Anulează”, proiectele deja golite își primesc fișierele înapoi.
  Cu modulul oprit la „Apply now”, fiecare proiect ascuns primește fereastra lui.
- **125d** componenta se numește `project_rail`; modulul e `project.groups`. Oferta e un
  `ProjectRailProvider`, citit din ce s-a încărcat (`LanguageSupport::project_groups`).
- **125e** „În acest grup” și „Adu-l aici” în dialoguri. Un folder ales printr-o legătură simbolică e
  recunoscut ca proiectul deja deschis.
- **125f** reordonare, scoatere, tras peste șina altei ferestre; Esc renunță.
- **125h** `group` și `shown` în `sessions.toml`, opționale.

Testele: `tests/unit/windows/{seat,groups,switching}.rs` pe o fereastră falsă, `project_rail.rs`,
cele ale modulului și ale lui `domain/`.

**Măsurat** (macOS, versiune de dezvoltare, proiecte demo de un fișier, `HOME` izolat; câte 1–2
rulări, deci orientativ):

| | Memorie (footprint) | Procesor în 8 s de repaus |
|---|---|---|
| 1 proiect | 97 MB | 0,15 s |
| 4 proiecte în 4 ferestre | 186 MB | 0,03 s |
| 4 proiecte într-o fereastră | 68 și 108 MB | 0,01 și 0,25 s |

O comutare pe randarea adevărată: 3,6 ms. De măsurat pe proiecte mari, în versiunea finală.

Pătratele au 18 px, ca iconițele din bara laterală (`project_rail::STRIP_ICON`; cerut 2026-12-25).

**După review (2026-12-25)**, nouă reparații, fiecare cu testul ei:

- o fereastră doar cu fișiere nu intră în grupuri: proiectul cerut lângă ele primește fereastra lui;
  unul adus într-o fereastră goală îi ia locul;
- ce așteaptă închiderea (o întrebare, programele care se opresc) e mereu pe ecran;
- pagina web văzută la plecare se păstrează cât proiectul e ascuns;
- un pătrat lăsat peste o fereastră acoperită nu i se alătură;
- a doua pornire a aplicației păstrează proiectul de pe ecran;
- nicio fereastră goală rămasă după o cădere sau după o mutare făcută la „Apply now”;
- un proiect care nu repornește nu le mai ia celorlalte evenimentul.

## Lăsat

- Probat pe Windows și Linux: doar clippy, nu rulat acolo.

- **125g**, fereastra întreagă trasă peste șină: mișcarea o conduce sistemul, trebuie probată pe
  fiecare. Până atunci: pătratul tras pe șina altei ferestre, „Adu un proiect în această fereastră…”
  sau „Mută în fereastra cu ▸” din meniu.

## Riscuri

- **Randarea predată** poate păstra ultima imagine a celuilalt proiect: primul cadru e întreg, cu
  un test pe ce se desenează.
- **Un proiect ascuns consumă în continuare** (indexare, servere, terminale), ca o fereastră
  acoperită. E intenționat: un build trebuie să meargă mai departe.
- **Întrebări nevăzute** într-un proiect ascuns: punctul de pe pătrat; la închidere, proiectul
  care întreabă e adus în față.

## Ce nu facem

- Alte programe găzduite (planul 68 rămâne abandonat).
- Două proiecte unul lângă altul în aceeași fereastră: se vede câte unul.
- Taburi sau panouri mutate între proiecte: sunt izolate.
- Nicio schimbare a felului în care se deschide implicit un proiect.

## Hotărât cu utilizatorul (2026-12-25)

1. Varianta A: izolate ca ferestrele de azi, în același proces.
2. Butonul roșu închide toată fereastra, cu proiectele ei.
3. Cele 4 vizibile includ proiectul gazdă.
4. Codul văzut întâi de utilizator, apoi comis (2026-12-25).

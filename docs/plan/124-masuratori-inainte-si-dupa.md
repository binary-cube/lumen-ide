# 124 — Măsurători înainte și după: ce a câștigat aplicația la resurse

**Cerut 2026-12-24**, după planul 123. Planul 123 a schimbat mai ales felul în care e scris
codul (funcții împărțite, câmpuri grupate, mărimi numite, porturi); la rulare a schimbat doar
câteva lucruri: discul scos de pe firul UI (linkurile la ⌘ + hover, terminalul, mutarea din
refactoring, arborele, dialogul de ștergere), `git` făcut o dată pe citire, rezultatele
worker-ilor strânse cu o singură trezire pe lot (`Returns`), câteva copii făcute la fiecare
cadru evitate. Nimic din toate astea n-a fost măsurat înainte și după. Planul de față face
măsurătorile, ca să putem spune cu cifre ce s-a câștigat, ce a rămas la fel și ce s-a stricat.

**Doar măsurători.** Planul nu schimbă codul aplicației (o regresie găsită se repară separat, cu testul ei). Ce lipsește unei unelte de măsură se
adaugă în unealtă (o scenă de instantaneu, un câmp în ce tipărește), ca pas al lui, cu test.
Dacă o măsurătoare arată o regresie, ea devine un pas al unui plan nou, cu cauza găsită întâi.

**Ce așteptăm, spus dinainte**, ca să nu citim în cifre ce vrem să vedem:

- **cadrele, memoria, GPU-ul, pornirea:** la fel, în marja zgomotului. Codul desenează aceleași
  lucruri, cu aceleași valori, iar împărțirea funcțiilor nu schimbă ce face procesorul (doar
  unde compilatorul alege să nu mai pună o funcție în alta, cu un cost de ordinul
  nanosecundelor);
- **răspunsul la ⌘ + hover pe un link:** mai bun pe un disc lent; pe un SSD local, diferența
  e probabil sub ce se poate măsura;
- **recompilarea după o schimbare într-un algoritm de refactorizare:** mai rapidă (27 de
  crate-uri refăcute în loc de 81, după desprinderea lui `refactor-model`);
- **o reconstruire completă și mărimea binarului:** la fel.

## Ce comparăm

- **Înainte:** `90caf64eb` (ultimul commit dinaintea planului 123).
- **După:** `9a6879e46` (planul 123 încheiat, cu mărimile numite).
- **Aceeași mașină, în aceeași stare**, pentru amândouă, una după alta, de trei ori fiecare,
  alternat (înainte, după, înainte…): o singură rulare pe o mașină încărcată nu spune nimic.
  OrbStack și aplicația deschisă țineau până la ~385% și ~110% din procesor în timpul
  gate-urilor din planul 123; dacă rămân pornite, cifrele le notăm cu încărcarea medie de atunci.
  Le închide utilizatorul, dacă vrea cifre curate: nu le oprim noi.
- **Build-ul:** `release` (profilul aplicației date utilizatorilor: `lto = "fat"`,
  `codegen-units = 1`), cum a măsurat și planul 107. Nu e o construire de distribuție (pachetul,
  semnarea): doar binarul. Fiecare revizie într-un worktree al ei, în scratchpad, cu
  `CARGO_TARGET_DIR` al ei, niciodată `target/` comun (o dată a stricat build-ul de release);
  worktree-urile și țintele lor se șterg la final. Spațiu: două ținte de release, cam 10–15 GB
  fiecare; înainte, `df` arată cât e liber și, dacă e puțin, se rulează pe rând.
- **Rulările aplicației:** cu `HOME` izolat și `EDITOR_NEW_INSTANCE=1`, pe proiectul demo din
  `site/demos/` (`laravel`), niciodată pe proiectele utilizatorului; `CARGO_HOME` și
  `RUSTUP_HOME` reale.
- **Ce socotim diferență:** mediana uneia ieșită din intervalul celor trei rulări ale celeilalte,
  și cu mai mult de 10%. Altfel scriem „la fel”.

## Uneltele care există deja (verificate în cod)

| Ce măsoară | Cum | Unde |
|---|---|---|
| cât costă un cadru întreg, în repaus (scena, timpul desenului: mediana, a zecea parte cea mai lentă, cel mai lent; fiecare parte) | `EDITOR_SNAPSHOT_FRAMES=<n>` | `crates/app/app/src/snapshot/frames.rs` (plan 107a) |
| un cadru cu ceva făcut înainte: o selecție trasă, derularea, tastarea | `EDITOR_SNAPSHOT_FRAMES_ACTION=drag\|scroll\|type` | același fișier |
| cât costă deschiderea unei ferestre (prima dată și următoarele) | `EDITOR_SNAPSHOT_FRAMES_OPEN=<comanda>` cu `FRAMES=<n>` | `snapshot/opening.rs` (plan 107i) |
| memoria după ce totul s-a liniștit | `EDITOR_SNAPSHOT_MEMORY=1` | `snapshot/capture.rs` |
| codarea unui cadru pe GPU | `EDITOR_SNAPSHOT_GPU=<n>` | `src/snapshot_gpu.rs` |
| timpul de la input la cadrul care îl arată | sonda `app` / `input-to-frame`, citită de o înregistrare de profil (plan 91) | `src/app/frame.rs` |
| pornirea: primul cadru și editorul gata | rândurile de jurnal `first frame shown` (`elapsed`) și `editor ready` | `src/app/frame.rs`, `crate::startup` |
| cine cere cadre când nimic nu se mișcă | `Workbench::each_frame_asker`, `UnseenMotion` în jurnal, `moving:` în instantanee | `performance.md` |
| timpul de compilare | `cargo build --timings`, `touch` pe un fișier + `cargo build -p app` | planul 123p |

## Pașii

### 124a — Bancul de măsură

Un script în scratchpad (nu în proiect) care, pentru o revizie, face worktree-ul, construiește
release, rulează scenele de mai jos de trei ori și scrie cifrele într-un fișier, câte un rând pe
măsurătoare. Același script pentru amândouă reviziile, ca nimic să nu difere în afară de cod.
Dacă o scenă de care e nevoie nu există încă, se adaugă în `src/snapshot/` (cu doc-ul ei în
tabelul din `snapshot/mod.rs`) în commit-ul pasului care o folosește; o scenă nouă nu există în
revizia „înainte”, așa că se măsoară doar dacă poate fi pusă și acolo fără să atingă altceva
(un `cherry-pick` al scenei singure, în worktree).

**Verificare:** scriptul rulat de două ori pe aceeași revizie dă aceleași cifre în marja de
mai sus; asta e și zgomotul măsurat, scris în tabel.

### 124b — Cadrele în repaus și la lucru

`FRAMES=300` pe cele trei scene ale planului 107 (doar editorul, 1200×700; editor împărțit cu
panou și terminal; la fel, 1800×1100), apoi `FRAMES_ACTION=drag`, `scroll`, `type` pe un fișier
de 670 de rânduri și pe un jurnal de 60 MB făcut pentru măsurătoare, cu text inventat (ca în
107), în scratchpad. Se notează mediana, a zecea parte cea
mai lentă, cel mai lent cadru și partea cea mai scumpă.

### 124c — Deschiderea ferestrelor

`FRAMES_OPEN` pentru căutarea în proiect, lista proiectelor, setările, Task Manager-ul și o
fereastră laterală (arborele), `FRAMES=10`: prima deschidere și următoarele.

### 124d — Memoria

`MEMORY=1` după ce totul s-a liniștit, în patru stări: fereastra fără proiect; proiectul demo
deschis; după indexare; după ce proiectul s-a închis (memoria trebuie să coboare înapoi; dacă
scena „închis” nu există, se adaugă la 124a). Planul 123 a grupat câmpurile lui `Workbench` în
părți: nu trebuie să se vadă nimic aici; dacă se vede, se caută.

### 124e — Procesorul în repaus

Aplicația reală (nu instantaneul), cu proiectul demo deschis și indexat, lăsată 60 s fără
nicio atingere: CPU-ul procesului (luat din afară, `ps`), cadrele cerute pe secundă și cine le
cere (o înregistrare de profil de 1 minut, plan 91). Ținta, din planul 107: zero cadre când
nimic nu se mișcă.

### 124f — Pornirea

Aplicația pornită de la zero de cinci ori, cu proiectul demo: `first frame shown` și
`editor ready` din jurnal. Primul rând al fiecărei revizii nu se socotește (fișierele încă
necitite de sistem).

### 124g — Răspunsul la input și discul

`input-to-frame` dintr-o înregistrare de profil cât se tastează și se derulează (scenele de la
124b, `type` și `scroll`), plus ⌘ + hover peste linkurile unui document. Pentru disc, încă o
rulare cu proiectul demo pe un disc lent: o imagine de disc montată (`hdiutil`, pe macOS),
nu un disc de-al utilizatorului; aici se vede câștigul linkurilor întrebate pe un worker.
Dacă nu se poate face un disc lent fără drepturi de administrator, se scrie la **Lăsat**.

### 124h — Compilarea și binarul

Pe amândouă reviziile, în worktree-urile lor:
- o reconstruire completă (`cargo build -p app`, dev), cu `--timings`;
- după `touch`, până la aplicația refăcută: `kernel`, `ui-components`, `workbench-model`, un
  algoritm din `refactor`, `code-intelligence` și un modul (git);
- mărimea binarului de release.

Aici se vede singurul câștig de compilare așteptat (refactor: 81 → 27 de crate-uri); restul ar
trebui să fie la fel.

### 124i — GPU-ul

`EDITOR_SNAPSHOT_GPU=300` pe a doua scenă de la 124b: codarea unui cadru.

### 124j — Rezultatele

Tabelul de mai jos completat, fiecare rând cu „mai bine”, „la fel” sau „mai rău” după regula
de mai sus, cu zgomotul măsurat; o regresie primește un rând în **Lăsat** și un plan al ei.
Cifrele se scriu și în jurnalul planului 123, la pasul la care țin (regula: cifrele unei
măsurători se scriu în commit sau în plan).

## Tabelul măsurătorilor

**Măsurat 2026-12-24** (release, Apple M2 Max, scara 2, `HOME` izolat, copia proiectului demo
`laravel` cu un fișier PHP de 665 de rânduri și un jurnal de 60 MB, ambele cu text inventat).
Fiecare scenă de trei ori pe fiecare revizie, alternat. Mașina **n-a fost liberă**: OrbStack,
Godot și aplicația utilizatorului au rulat tot timpul, cu încărcarea medie pe 5 minute între 7
și 62. Medianele scenelor ușoare au rămas stabile; cele mai lente cadre au sărit după încărcare
(un cadru de 0,5 ms a ajuns la 35 ms într-o rundă), deci la ele se citește doar ordinul de
mărime. Celula: cele trei rulări, în ordine.

| Pas | Măsurătoare | Înainte (`90caf64eb`) | După (`9a6879e46`) | Concluzie |
|---|---|---|---|---|
| 124b | editorul în repaus, 1200×700 (mediana cadrului) | 0,13 / 0,14 / 0,13 ms | 0,13 / 0,13 / 0,13 ms | la fel |
| 124b | editor împărțit + terminal | 0,14 / 0,15 / 0,14 ms | 0,14 / 0,15 / 0,14 ms | la fel |
| 124b | la fel, 1800×1100 | 0,27 / 0,30 / 0,28 ms | 0,28 / 0,28 / 0,27 ms | la fel |
| 124b | selecție trasă, 665 de rânduri | 0,13 / 0,14 / 0,17 ms | 0,13 / 0,15 / 0,14 ms | la fel |
| 124b | derulare, 665 de rânduri | 0,24 / 0,24 / 0,24 ms | 0,24 / 0,25 / 0,24 ms | la fel |
| 124b | tastare, 665 de rânduri | 0,60 / 0,68 / 0,59 ms | 0,59 / 0,66 / 0,61 ms | la fel |
| 124b | selecție trasă, jurnal de 60 MB | 0,14 / 0,15 / 0,15 ms | 0,14 / 0,15 / 0,14 ms | la fel |
| 124b | derulare, jurnal de 60 MB | 0,24 / 0,26 / 0,25 ms | 0,24 / 0,26 / 0,24 ms | la fel |
| 124b | **tastare, jurnal de 60 MB** | 12,5 / 21,2 / 17,8 ms | 12,1 / 77,5 / 14,2 ms | la fel, și **lentă în amândouă**: reparată după (mai jos) |
| 124c | căutarea în proiect, prima deschidere (comanda + primul cadru) | 2,1 / 0,9 / 3,0 ms | 1,8 / 0,8 / 1,6 ms | la fel (în zgomot) |
| 124c | lista proiectelor | 1,2 / 2,4 / 2,2 ms | 2,1 / 1,1 / 2,7 ms | la fel |
| 124c | Task Manager-ul | 1,8 / 0,8 / 2,8 ms | 5,1 / 1,0 / 3,2 ms | la fel (o rulare în zgomot) |
| 124c | structura (fereastră laterală) | 1,0 / 1,5 / 1,7 ms | 2,9 / 1,2 / 1,6 ms | la fel |
| 124c | terminalul | 1,3 / 1,2 / 1,1 ms | 1,2 / 3,4 / 1,2 ms | la fel |
| 124d | memoria, fereastra fără proiect (instantaneu, după `release_free`) | 9 / 9 / 9 MB | 9 / 9 / 9 MB | la fel |
| 124d | memoria, cu proiectul deschis (la fel) | 14 / 15 / 14 MB | 15 / 15 / 15 MB | la fel |
| 124d | memoria aplicației adevărate, proiectul deschis (RSS, 5 porniri) | 149–154 MB | 148–161 MB | la fel |
| 124e | CPU în 60 s de repaus (aplicația adevărată) | 0,13 s | 0,07 s | la fel: amândouă sub 0,25 % dintr-un nucleu |
| 124f | primul cadru = editorul gata (5 porniri) | 396 / 332 / 302 / 304 / 286 ms | 393 / 349 / 346 / 299 / 297 ms | la fel (prima pornire mai lentă în amândouă) |
| 124h | binarul de release | 104,63 MB | 104,78 MB | la fel (+0,15 %) |
| 124h | build-ul de release, de la zero | 779 s | 639 s | nu se compară: „înainte” a construit și dependențele, „după” le-a găsit compilate |
| 124h | build de dev al aplicației, de la zero | 227 s | 446 s | nu se compară: o singură rulare pe fiecare, cu încărcarea între 29 și 54 |
| 124h | recompilare după o schimbare în `kernel` (crate-uri refăcute, timp) | 185 · 22 / 29 s | 200 · 29 / 31 s | la fel (cu 15 crate-uri în plus, din planul 123) |
| 124h | după o schimbare în `ui-components` | 49 · 16 / 22 s | 49 · 16 / 16 s | la fel |
| 124h | după o schimbare în `workbench-model` | 74 · 34 / 35 s | 74 · 25 / 24 s | la fel (diferența de timp e din încărcare) |
| 124h | **după o schimbare într-un algoritm de refactorizare** | **81 · 33 / 38 s** | **27 · 11 / 13 s** | **mai bine: de trei ori mai repede** (desprinderea lui `refactor-model`, 123p) |
| 124h | după o schimbare în `code-intelligence` | 108 · 58 / 52 s | 110 · 30 / 28 s | la fel în crate-uri; timpul nu se compară (încărcare) |
| 124h | după o schimbare în modulul git | 2 · 13 / 16 s | 2 · 11 / 22 s | la fel |
| 124i | codarea unui cadru pe GPU (mediana) | 0,34 / 0,34 / 0,35 ms | 0,34 / 0,33 / 0,33 ms | la fel |

**Concluzia:** planul 123 n-a schimbat nimic din ce se măsoară la rulare: cadrele, deschiderea
ferestrelor, memoria, repausul, pornirea și GPU-ul sunt aceleași în marja zgomotului. E ce se
aștepta: codul face aceleași lucruri, doar scris altfel.

**Găsit pe drum (124b):** tastarea în jurnalul de 60 MB costa 12–21 ms pe cadru în **ambele**
revizii (planul 107 măsurase 0,13 ms), deci nu din planul 123. Eșantionată cu `sample`: la fiecare
tastă, `update_completion` cerea `Tab::text()`, o copie a tot documentului de 60 MB. Paza care
evită copia (`completion_answerable`, din planul 107) răspundea „da” doar pentru că proiectul are
un framework (Laravel), deși niciun framework nu sugerează în text simplu; planul 107 măsurase
într-un proiect fără framework. Acum frameworkurile contează doar într-un fișier al unui limbaj
(testul `a_framework_suggests_nothing_in_plain_text`, care pica înainte). Măsurat cu reparația,
trei rulări alternate cu revizia „după”:

| Scenă | După (`9a6879e46`), mediana / cel mai lent | Cu reparația |
|---|---|---|
| tastare, jurnal de 60 MB | 13,8 / 23,7 · 13,5 / 17,6 · 15,4 / 27,0 ms | 0,18 / 0,83 · 0,18 / 0,65 · 0,20 / 1,05 ms |
| tastare, 665 de rânduri | 0,65 · 0,63 · 0,65 ms | 0,64 · 0,66 · 0,72 ms (la fel) |
| editorul în repaus | 0,13 ms | 0,13 ms (la fel) |

Pornirile cu reparația: 347 / 308 / 302 / 297 / 314 ms; CPU în 60 s de repaus 0,04 s.

## Ce nu propunem

- **Nicio optimizare în acest plan.** Întâi cifrele; ce merită optimizat iese din ele, într-un
  plan al lui.
- **Nicio măsurătoare pe Windows sau Linux aici.** Mașina pe care lucrăm e macOS; pe celelalte,
  cifrele vin dintr-o înregistrare de profil făcută de utilizator (plan 91), dacă vrea.
- **Nicio telemetrie:** nimic nu pleacă de pe mașină; înregistrările rămân în scratchpad.

## Făcut

- **124a:** bancul de măsură e în scratchpad, nu în proiect: cele două revizii exportate cu
  `git archive`, fiecare construită în release cu ținta ei, cu scenele într-o listă
  (`scenes.txt`) și un script care rulează o rundă (`run.sh`). Pentru aplicația adevărată e un
  script separat, care o pornește, citește jurnalul și măsoară procesorul cu `ps`. Două lucruri
  găsite la scenele de instantaneu: programul trebuie pornit fără intrarea standard a scriptului
  (scena terminalului o citea și consuma restul listei), iar setările nu se pot deschide prin
  `FRAMES_OPEN` (nu sunt o comandă din registru, ci o cerere a aplicației).
- **124b–124d, 124i:** măsurate prin instantanee, trei runde alternate.
- **124h:** măsurat pe rând, câte o revizie (o țintă de dev de ~7,7 GB, ștearsă după): un build
  complet, apoi câte două recompilări după ce se atinge fiecare crate (`touch`), numărând
  crate-urile refăcute. Singurul câștig așteptat s-a confirmat: o schimbare într-un algoritm de
  refactorizare reface 27 de crate-uri în loc de 81, în 11–13 s în loc de 33–38 s.
- **124e, 124f:** măsurate pe aplicația adevărată (5 porniri pe revizie, ultima lăsată 60 s
  neatinsă).
- **124j:** tabelul de mai sus; singura diferență găsită (tastarea în jurnalul mare) nu venea din
  planul 123 și a fost reparată.

## Lăsat

- **Zgomotul.** Mașina a fost ocupată tot timpul (încărcarea între 7 și 62); medianele au rămas
  stabile, dar cele mai lente cadre nu sunt de încredere. O rulare pe mașina liberă le-ar da curat.
- **124g (`input-to-frame` și discul lent):** nefăcut, și nu se poate face singur. `input-to-frame`
  vine dintr-o înregistrare de profil, care cere acordul utilizatorului în fereastra ei (plan 91):
  o face utilizatorul, iar cifrele se citesc din fișierul ei. Un disc lent nu se poate imita
  cinstit aici: o imagine de disc montată stă tot pe SSD. Câștigul așteptat (linkurile la ⌘ +
  hover întrebate pe un worker) se vede doar pe un disc lent sau de rețea.
- **Deschiderea setărilor:** nu se poate măsura cu `FRAMES_OPEN` (vezi 124a).

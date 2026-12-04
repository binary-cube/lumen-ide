# 110 — Ceasul testelor: timpul împins înainte, nu așteptat

Cerut 2026-12-04, după ce așteptările testelor au trecut toate prin `kernel::eventually`
(`Wait`): au rămas ~135 de **pauze voite** — un test care doarme cât trece o pauză a aplicației
(becul acțiunilor după ce se mișcă cursorul, tranziția unui splitter, intervalul unei colectări,
o animație), pentru că aplicația citește ceasul sistemului (`Instant::now()`, 428 de locuri în
`src/`). Un test nu poate decât să aștepte timpul real: lent sub încărcare, și instabil când
pauza și verificarea se ating (cum era testul indiciilor).

## Ideea

Un singur ceas al aplicației, `kernel::time` (`now()`), citit în locul lui `Instant::now()` de
tot ce măsoară timpul pentru interfață și pentru pauze. În producție e ceasul sistemului, fără
niciun cost în plus (o funcție inline). Într-un test, ceasul **firului** testului poate fi oprit
și împins înainte (`Clock::manual()`, `advance(BULB_DELAY)`): pauza aplicației trece într-o
clipă, iar testul verifică exact momentul de dinainte și de după.

Același ceas e cel al lui `kernel::work` (`after`, `every`, `Manual::advance`): munca programată
și pauzele interfeței merg pe aceeași oră.

## Pași

1. **110a — `kernel::time`**: `now()`, `Clock` (sistemul / manual, pe fir), `advance`; teste.
   `check-deps` refuză `Instant::now()` în `src/` în afara lui `kernel::time` (o listă a celor de
   dinainte, care doar scade, ca la fișierele lungi), cu excepția măsurătorilor de performanță
   (`kernel::probe`, profilul), care vor timpul real.
2. **110b — componentele** (`ui-components`, `ui-kit`): animațiile (`kernel::anim`), bara de
   derulare, cursorul, tooltip-urile, notificările — tot ce are o pauză sau o tranziție.
3. **110c — aplicația și modulele**: pauzele lor (becul, indiciile, salvarea automată, lentilele).
4. **110d — testele**: fiecare `sleep` voit devine `clock.advance(…)`; ce rămâne pe timpul real
   (un proces adevărat, discul) e spus lângă el.

## Măsurat înainte

- 135 de pauze voite în teste; gate-ul: testele ~30–40 s (cel mai lent binar, aplicația, ~13 s).
- De măsurat după 110d: timpul testelor aplicației și de câte ori pică un test sub încărcare.

## Făcut (2026-12-04)

- **110a — `kernel::time`**: `now()`, `since(clipă)` și `TestClock` (`stopped()`, `advance(…)`,
  pe firul testului; înapoi la timpul real când e lăsat). Ceasul de test există doar cu funcția
  `test-clock`, cerută de teste prin dependențele lor de test (resolver 3: niciodată în
  programul livrat) și de testele lui `kernel` însuși (`cfg(test)`): în aplicație `now()` e
  `Instant::now()`, fără niciun cost. `check-deps` refuză un `Instant::now()` nou în `src/`
  fără `// real time: de ce` deasupra; cele de dinainte, în `xtask/data/clock-reads.txt`, doar
  scad (371 → 255).
- **110b — componentele**: `ui-components` și `ui-kit` (graficele, tabelele, bara de derulare,
  somnul vederilor, splitter-ul, tooltip-urile, cursorul) și `kernel::anim::Tween` citesc ceasul
  aplicației (și `kernel::time::since` în loc de `.elapsed()`, care citea tot ceasul
  sistemului). Testele lor nu mai dorm: împing ceasul.
- **110c — aplicația și modulele**: spațiul de lucru, ecranele aplicației, serviciile
  editorului și vederile modulelor citesc ceasul aplicației. Rămân pe timpul real, cu bună
  știință: bucla de evenimente și cadrele (`src/app`, `windows.rs`), pornirea, watchdog-ul,
  măsurătorile pentru jurnal (deschiderea proiectului), datele Task Manager-ului, randarea,
  evenimentele sistemului, și tot ce e `infra/` sau lucrează pe un fir (procese, rețea, disc,
  token-uri, descărcări).
- **110d — testele**: pauzele aplicației (becul acțiunilor, pauza indiciilor, sertarul
  meniurilor, bara de încărcare la distanță, tranzițiile componentelor) împing ceasul; cele
  care așteptau ora unui fișier o pun direct (`set_modified`), inclusiv o pauză de 1,1 s.

## Lăsat

- Ce depinde de timpul altui program (un server de limbaj real, `git`, discul) rămâne pe timpul
  real, prin `kernel::eventually::Wait`.
- Pauzele rămase din teste țin de alt program sau de sistem (shell, servere, git, motorul web),
  de un worker pe timpul real, sau de părți încă pe ceasul sistemului (decorațiunile temei,
  bugetul imaginilor din markdown, colectorul Task Manager-ului): fiecare trece pe ceas când
  partea lui o face.
- `check-deps` numără doar `Instant::now()`; un `.elapsed()` pe o clipă citește și el ceasul
  sistemului, dar seamănă cu cel al unui `SystemTime` (legitim): de prins la o trecere de mână.

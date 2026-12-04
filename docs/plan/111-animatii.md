# 111 — Animațiile: aceeași mișcare peste tot, și unde lipsea

Cerut și aprobat 2026-12-04, după `kernel::anim` (curbele, `Motion` fluent, tokenurile `look`)
și ceasul testelor (planul 110). Ce se mișcă are aceleași timpi și curbe în toată aplicația,
din tokenuri; unde azi ceva apare sau dispare brusc, se mișcă scurt. Durata zero e instant
(`look::INSTANT`): o zonă care nu vrea animație o spune așa. Fiecare animație nouă cere cadre
doar cât se mișcă și e testată pe ceasul de test (fără pauze reale).

| Pas | Ce | Stare |
|---|---|---|
| 111a | Duratele ferestrelor care apar (90–160 ms în 14 locuri) pe tokenuri: `look::POPOVER` (100 ms: ce apare lângă cursor) și `look::APPEAR` (140 ms: ferestrele); lățirea barei pe `STANDARD`, sertarul pe `SLIDE` | done |
| 111b | Notificările intră cu o mică revenire (`look::ARRIVE`): locul lor trece puțin de capăt și revine (`Toast::arrived`), opacitatea nu trece niciodată de întreg | done |
| 111c | Lista de completări și listele de alegere (`Picker`) apar scurt, ca meniurile (`look::POPOVER`, cadre doar cât apar) | done |
| 111d | Panourile laterale și cel de jos se dezvăluie la deschidere și se închid lin (`tools::reveal`): așezate de la început la mărimea lor (un terminal nu e redimensionat cadru cu cadru, un arbore nu e reașezat), editorii dau loc lin, panoul e desenat decupat la partea arătată (`Scene::clip_from`); la închidere, locul se strânge lin. Cadre doar cât se mișcă; la pornire și la proiectul redeschis, panourile sunt acolo dintr-odată. În testele aplicației, la o clipă (durata zero), afară de testul alunecării | done |
| 111e | Un folder deschis sau închis în arbore: rândurile de dedesubt alunecă, cele noi ies de sub el, desenate doar sub el (`tree::Unfold`, găsit comparând rândurile desenate înainte și acum: orice cale, un clic, o tastă, o citire întârziată; niciodată la primul desen; cel mult 400 de rânduri); arborele proiectului îl folosește, celelalte arbori îl pot lua. Un tab nou crește în locul lui (desenat întreg, decupat: titlul nu se strânge), unul închis își lasă locul să se strângă (`tab_bar/motion.rs`). Bara de taburi a devenit un folder (desenul unui tab în `tab_bar/look.rs`: sub 800 de linii pe fișier) | done |
| 111f | Rândurile unei liste noi apar pe rând (`kernel::anim::Stagger`: o scurtă apariție, fiecare la 16 ms după cel de deasupra, doar primele 12; restul cu ultimul): rezultatele căutării în proiect, doar când lista apare din nimic (rafinată cât scrii, nu pâlpâie) | done |
| 111g | Setarea Appearance → Animații: ca sistemul (implicit: oprite când sistemul cere mai puțină mișcare), pornite, oprite (`kernel::anim::set_still`: orice mișcare la capăt dintr-odată, fără cadre; testele o pot porni doar pe firul lor) | done |

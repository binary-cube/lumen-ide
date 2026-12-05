# 114 — Git pe ce e ales în arbore („Show Git Log” pe un fișier)

Cerut 2026-12-03, reluat 2026-12-05 („comenzile Git din meniul arborelui trebuie să lucreze pe
fișierul ales acolo, nu pe cel din editor”). E mic.

## Ce e azi

- Comenzile Git de fișier din meniul arborelui (Compare with HEAD / Revision / Branch, Show
  History) iau deja ținta meniului (`handlers::target`: fișierul pe care s-a deschis meniul,
  altfel cel activ; unul închis citit pe un worker — `with_target_file`), cu un test.
- **„Show Git Log” nu apare pe un fișier sau un folder**: e un rând al repository-ului
  (`Needs::global(DOMAIN)`), arătat doar unde subiectul e Git (butonul lui, rădăcina
  proiectului). Pe un fișier din arbore nu există un log al acelui fișier — de aici cererea.
- Log-ul știe deja să filtreze pe căi (`filter.paths`, filtrul „Paths” din bara lui) și să fie
  cerut din altă parte (`ShowAnnotatedCommit` îi cere să aleagă un commit).

## Ce facem

| Pas | Ce | Cum |
|---|---|---|
| 114a | **„Show Git Log” pe un fișier sau un folder** (arbore, tab, editor) | un rând al meniului Git cu ținta lui (`Needs` fișier *sau* folder, urmărit); deschide log-ul **filtrat pe calea aleasă** (filtrul „Paths” pus, vizibil și ștergibil în bară), log-ul deschis deja: doar filtrul schimbat |
| 114b | **Toate comenzile Git de fișier, verificate pe ținta meniului** | un test pentru fiecare rând al meniului Git pe un fișier ales în arbore, diferit de cel activ în editor (Compare HEAD / Revision / Branch, Show History, Show Git Log): fiecare lucrează pe cel ales, niciodată pe cel din editor |
| 114c | **Mai multe alese** | pe mai multe fișiere / foldere alese: Show Git Log filtrat pe toate (filtrul ia o listă); comenzile care au sens pentru unul singur (Compare) nu apar |
| 114d | **Fereastra Git îngustă** (notat în TODO: lista commit-urilor ascunsă) | verificat la lățimi mici; dacă lista dispare, panourile se strâng (lista rămâne mereu, detaliile cedează primele) |

## Cum (pe regulile proiectului)

- Rândul nou e o contribuție a modulului Git (`MenuContribution`), cu `Needs` care descrie ținta
  — aplicația nu știe nimic de Git.
- Log-ul primește calea printr-o cerere a modulului lui (ca `ShowAnnotatedCommit`), nu prin
  codul aplicației; ținta vine din `ActionContext` (`target_path` / țintele meniului).
- Nimic pe firul interfeței: log-ul filtrat se citește pe worker-ul lui, ca acum.

## Bifat la sfârșit

- Testele 114b trec; „Show Git Log” pe un fișier din arbore deschide log-ul doar cu commit-urile
  lui; pe un folder, cu cele care îl ating.

## Făcut (2026-12-05)

- **„Show History” e log-ul Git al ce e ales**, în arbore, în tab sau în editor, și apare acum
  și pe foldere și pe mai multe alese (`Needs` fișier sau folder, urmărit, unul sau mai multe):
  - un singur fișier: tab-ul lui de istoric, ca înainte (versiunile lui comparate acolo);
  - un folder, sau mai multe fișiere și foldere: log-ul cu filtrul „Paths” pus
    (`LogData.paths` → `filter.paths`, vizibil și ștergibil în bara lui), titlul
    „{nume} · History” / „{n} paths · History”;
  - eticheta: „Show History” / „Arată istoricul (Git)” (nu mai spune „fișier”).
- **Toate comenzile Git de fișier** (Compare with HEAD / Revision / Branch, Show History)
  lucrează pe ținta meniului (`handlers::target`), testat: pe fișierul ales în arbore, cel din
  editor doar fără meniu.
- **Fereastra îngustă:** lista commit-urilor păstrează cel puțin 40 % din lățime la orice
  lățime — calculul nu număra spațiile dintre panouri (ieșea 38 % la 900 px); testat la 260,
  480, 600, 900, 1400 px.
- Golden-urile meniurilor actualizate (rândul nou pe un folder, eticheta).

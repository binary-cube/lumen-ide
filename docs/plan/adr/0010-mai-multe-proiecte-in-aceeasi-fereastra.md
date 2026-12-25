# ADR-0010: Mai multe proiecte în aceeași fereastră

**Status:** Acceptat (2026-12-25). Completează [ADR-0009](0009-un-proces-ferestre-izolate.md).

## Context
Cu 3–4 proiecte deschise, fiecare în fereastra lui, utilizatorul le caută prin ferestre. Vrea să
le poată ține într-una singură, fiecare cu tot ce ține de el, ca niște desktopuri multiple.

## Decizie
Un proiect rămâne un `EditorApp` întreg, izolat ca până acum. Se schimbă doar legătura lui cu
fereastra de sistem (`app/src/windows/`):

- **locul** (`SeatWindow`) e fereastra pe care o vede aplicația unui proiect: un Proxy peste
  `platform_api::Window`, cu o identitate stabilă și când proiectul se mută;
- **grupul** (`Group`) e o fereastră de sistem cu locurile ei în ordine; unul singur e pe ecran;
- randarea (suprafața) e una pe fereastră și trece la proiectul arătat;
- un proiect ascuns lucrează mai departe: primește `Wake`, nu primește taste, mouse sau cadre;
- ce se oferă (șina, meniul, comenzile) e al unui modul. Fără el nu se poate forma niciun grup.

## Alternative
- **Un proces pentru fiecare proiect găzduit:** macOS nu lasă fereastra altui proces într-a
  noastră, iar memoria s-ar dubla (ADR-0008).
- **Un `EditorApp` cu mai multe proiecte:** ar fi amestecat stările pe care azi le desparte tipul.

## Consecințe
+ Un proiect se mută între ferestre fără să-și piardă terminalele sau starea.
+ Un proiect găzduit costă mai puțin decât o fereastră: nu are suprafața lui.
− Un blocaj al firului UI le afectează pe toate, ca la ADR-0009.
− O pagină afișată de motorul sistemului e legată de fereastră: se reîncarcă la mutare.

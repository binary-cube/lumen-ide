# 121 — Latența de la input la ecran pe Windows

## De ce

O comparație făcută de altă echipă (aceeași interfață, refăcută pe alt framework UI, pe aceeași
mașină Windows) a arătat că, pe Windows, selecția cu mouse-ul și scroll-ul se simt mai „vii” acolo
decât la noi, inclusiv într-un fișier de ~5 MB. Cauza găsită nu e viteza de desenare, ci felul în
care prezentăm frame-ul:

- scena se construiește întâi, apoi `get_current_texture()` așteaptă vsync-ul (`Fifo`, latență 1):
  frame-ul e gata cu poziția mouse-ului de dinainte de așteptare;
- prin DirectComposition (fereastra transparentă, colțurile tăiate), DWM îl compune la vblank-ul
  următor.

Asta adaugă 1–2 frame-uri (16–33 ms la 60 Hz) față de minimul posibil.

## Ce s-a făcut (121a)

- **Prezentarea fără așteptare prin compozitor**
  (`render-wgpu/src/surface.rs`, `present_mode`). Un DX12 transparent, deci prin DirectComposition,
  prezintă `Mailbox`, adică `Present(0)` fără tearing. Compozitorul arată cel mai nou frame la
  refresh-ul lui, așa că imaginea nu se rupe.
  Restul rămâne pe `Fifo`, ca înainte:
  - calea directă pe fereastră (`EDITOR_DX12_HWND=1`);
  - Vulkan, Metal și stratul transparent de pe macOS.

  `EDITOR_VSYNC=0` alege în continuare modul cel mai rapid oferit. Testul e
  `a_composited_window_hands_its_frames_over_at_once`.
- **Ritmul frame-urilor, dat de aplicație** (`app/src/app/pace.rs`, `FramePace`).
  - Unde prezentarea nu mai așteaptă ecranul (`Renderer::paced_by_app`), un frame cerut
    mai devreme de un refresh după ultimul arătat așteaptă până atunci (`request_redraw_at`).
    Se desenează atunci cu tot ce a venit între timp.
  - Primul frame după o pauză se desenează imediat.
  - Refresh-ul monitorului vine din `Window::refresh_interval` (winit, monitorul ferestrei) și e
    citit cel mult o dată pe secundă. E mărginit la 2–33 ms; necunoscut, se ia 120 Hz.
  - Frame-ul vine cu 1 ms mai devreme decât un refresh întreg (`SLACK`), ca un timer care se trezește
    puțin târziu să nu rateze un refresh.
  - Fără ritmul ăsta, un mouse de 1000 Hz sau o animație ar fi desenat sute de frame-uri pe secundă.
  - Testele sunt în `tests/unit/app/pace.rs`.
- **Overlay-ul F12 și log-ul** („rendering driver active”) spun și modul de prezentare
  (`wgpu / Dx12 / … / Mailbox`), ca o măsurătoare să știe ce cale a rulat.

**Încercat pe Windows (2026-12-09):** selecția și scroll-ul se mișcă „super rapid” (spus de utilizator).

## Lăsat

- **Un thread care să urmeze compozitorul**, ca la framework-ul comparat: un fir care apelează
  `DwmFlush` și trimite un eveniment la fiecare vblank. Ritmul dat de timer face același lucru
  (cel mult un frame pe refresh, cu ultimul input) fără un thread în plus. Îl facem dacă
  măsurătorile arată frame-uri ratate.
- **Imaginea cerută înainte de construirea scenei**, pe `Fifo`. Se ciocnește cu regula „nimic
  schimbat → niciun frame” (imaginea se cere doar după ce damage-ul nu e gol) și cu tranzacțiile
  ferestrei de pe macOS. Pe calea compusă nu mai e nevoie de ea, pentru că acolo cererea nu
  mai blochează.
- **Rezoluția timerelor (`WaitUntil`)**: verificat. winit 0.30.13 folosește deja pe Windows
  `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`, deci nu e nimic de făcut.
- **Copia frame-ului păstrat în imaginea ferestrei** (~32 MB pe 4K la fiecare frame parțial): de
  măsurat pe un GPU integrat înainte de orice schimbare.

## De măsurat pe Windows (F12, drag de selecție ~5 s în fișierul mare)

| Rulare | Cum | Frame (CPU) | Input → screen p95 |
|---|---|---|---|
| implicit (acum `Mailbox` + ritm) | — | | |
| ca înainte (`Fifo`) | `set EDITOR_DX12_HWND=1` (colțuri drepte) | | |
| Vulkan | `set EDITOR_GPU_API=vulkan` | | |

Criteriul: Input → screen p95 ≤ ~20 ms la 60 Hz, fără tearing, fără CPU în plus în repaus.

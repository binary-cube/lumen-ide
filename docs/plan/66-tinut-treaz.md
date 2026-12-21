# Plan 66 — Ținut treaz: calculatorul nu adoarme cât lucrează ceva

## Context
Cerut de utilizator (2026-11-06 / 07, intrarea din `TODO.md`): pornesc un AI în terminal (sau
transferuri, o indexare lungă) și calculatorul nu trebuie să intre în sleep și să oprească
treaba. Cât e ținut treaz și nimeni nu atinge nimic, ecranul nu trebuie să rămână ore cu aceeași
imagine (burn-in) și se poate întuneca după un timp. Totul configurabil, dintr-o singură sursă.

## Principii (cerute de utilizator, 2026-11-07)
- **Utilizatorul controlează.** Totul e oprit implicit; nimic nu ține calculatorul treaz
  până nu alege el (butonul sau Setările). Modul automat („doar cât rulează ceva”) e și el o
  alegere a lui, nu implicit.
- **Mereu știe.** Cât calculatorul e ținut treaz, se vede: butonul aprins și un indicator în
  bara de jos („Ținut treaz”, clic îl oprește, tooltip-ul spune de ce: pornit de el, sau ce
  rulează în modul automat). În modul automat, o notificare când începe și când se oprește.

## Ce facem

- **66a — portul și implementările pe sisteme.**
  - Domeniu nou, pur: `crates/domain/tools/power` (`power`).
    - Portul `SleepBlocker`: `hold(reason) -> Result<Box<dyn SleepHold>, PowerError>`. Ținerea
      e eliberată când `SleepHold` e aruncat (și când procesul moare: sistemul o eliberează).
    - Politica (funcții pure, testate): **când** se ține treaz (`Mode`: oprit / mereu / doar cât
      rulează ceva) și **ce face ecranul** după un timp fără activitate (`ScreenCare`: dim după N
      minute, cât de întunecat, ceva care se mișcă împotriva burn-in-ului).
  - Infra nou: `crates/infra/system/power` (`power-system`), câte o implementare pe sistem:
    - macOS: `IOPMAssertionCreateWithName(kIOPMAssertPreventUserIdleSystemSleep)`, motivul
      vizibil în `pmset -g assertions`; eliberată cu `IOPMAssertionRelease`.
    - Windows: `PowerCreateRequest` + `PowerSetRequest(PowerRequestSystemRequired)` (legată de
      un handle, nu de un fir), eliberată cu `PowerClearRequest` / `CloseHandle`.
    - Linux: `systemd-inhibit --what=sleep:idle --mode=block … sleep infinity` ca proces copil,
      oprit la eliberare (fără systemd: eroare clară, „nesuportat”).
- **66b — modulul.** `crates/modules/tools/keep-awake` (`keep-awake`):
  - Butonul lui în bara din dreapta, **deasupra lui „Mod concentrare”** (înregistrat ca
    `ToolWindowProvider`, comandă, aprins cât e pornit), comanda `keep_awake.toggle` (scurtătura
    aleasă în keymap).
  - Setările `[keep_awake]` declarate o dată în `src/settings.rs` (`Setting<T>`), pagina lui
    în Setări → Interface (`SettingsContribution`): pornit, când (mereu / doar cât rulează ceva),
    dim (după câte minute, cât de întunecat), mișcare împotriva burn-in-ului.
  - Ținerea luată și eliberată în fundal (niciodată pe UI thread), o singură dată pe proces
    (toate ferestrele o împart), eliberată la oprire și la închiderea aplicației. O eroare (un
    sistem fără suport) e spusă o dată, ca notificare.
- **66c — ecranul protejat.** Cât e ținut treaz și nu atinge nimeni nimic N minute
  (`IdleAction`, ca la Relax): o vedere peste toată fereastra (`host.open_overlay`) se întunecă
  treptat până la nivelul ales; dacă e cerut, un ceas mic plutește încet (poziția se schimbă din
  când în când, nimic nu stă pe loc). Câteva cadre pe secundă, nimic altceva. Orice mișcare de
  mouse, click sau tastă o închide.
- **66d — opțiuni directe și „doar cât rulează ceva”.**
  - Click dreapta pe buton: meniul lui (`MenuContribution` cu același id): pornit / oprit, „doar
    cât rulează ceva”, „întunecă ecranul acum”, **Setări…** (deschide pagina lui). Ca orice
    meniu de buton, din comenzi — fără cod dublat.
  - API nou, folosibil de orice modul: `open_settings_page(page)` pe host (aplicația deschide
    Setările la pagina dată).
  - Indicatorul din bara de jos cât e ținut treaz (vezi „Principii”).
  - „Doar cât rulează ceva” (ales de utilizator, nu implicit): ținut treaz cât aplicația are de lucru (ce întreabă și la închidere:
    `running_work` — terminale cu procese, transferuri, interogări), verificat rar (la câteva
    secunde, în fundal), eliberat când nu mai rulează nimic.
- **66e — în Task Manager.** Rândul modulului spune dacă ține treaz și de când.

- **66f — și ecranul aprins** (cerut, 2026-11-07, după ce ecranul s-a stins și s-a blocat cât
  calculatorul era ținut treaz): opțiunea „Ține și ecranul aprins” (`[keep_awake] screen`,
  oprită implicit), în Setări și în meniul butonului (`keep_awake.screen`).
  - Portul primește ce să țină (`power::Keep { screen }`):
    - macOS: `PreventUserIdleDisplaySleep`;
    - Windows: și `PowerRequestDisplayRequired`;
    - Linux: `--what=sleep:idle` (fără ecran: doar `sleep`).
  - Ținut deja: luat din nou pe noua alegere, înainte ca vechiul să plece. Nu există niciun
    moment fără, iar „de când” rămâne același.

## Stare
- [x] 66a
- [x] 66b
- [x] 66c
- [x] 66d
- [x] 66e
- [x] 66f
- [x] 66g

## 66f. Semnul din afara ferestrelor (2026-11-11)

Cerut: „dacă keep awake e on, să apară și un icon lângă ceas, atât pe Mac cât și pe Windows,
și pe iconul aplicației, un identificator că keep awake e ok și rulează”. **Făcut:**

- contribuția `workbench_model::SystemIndicator` (`SystemSign`: iconița, tooltip-ul, insigna,
  acțiunea meniului); modulul o dă cât ține calculatorul treaz;
- aplicația o trimite platformei doar când se schimbă (`app/src/app/system_sign.rs`, una
  pentru toată aplicația), cu iconița desenată o dată (macOS: template, în culoarea barei;
  Windows: accentul temei);
- `platform_api::Window::set_system_sign`: pe macOS un `NSStatusItem` în bara de meniu (cu
  meniul: „Oprește «Ține treaz»”, „Arată {app}”) și insigna ☕ pe iconița din Dock; pe Windows
  iconița din zona de notificări (`Shell_NotifyIconW`, meniul la clic, refăcută dacă
  Explorer repornește, ștearsă la ieșire) și semnul pe butoanele din bara de activități
  (`ITaskbarList3::SetOverlayIcon`, și pe ferestrele deschise după).
- Verificat pe macOS (instanță izolată): insigna ☕ în Dock (`lsappinfo`), iconița în bara de
  meniu (19 → 18 la oprirea instanței), hold-ul eliberat la ieșire. Windows: compilat și
  verificat de clippy; de probat pe un Windows real.

## 66g. Cât timp: non-stop, un timp sau între două ore (2026-12-20)

Cerut: „activ non-stop sau să pot defini eu un interval from-to sau rapid, 30 min, 1h, 2h, 4h
[…] și când e cu timer după expirare se dezactivează, ideea e să lăsăm după laptopul să intre
în sleep / hibernare sau ce configurație are setat”. **Făcut:**

- domeniul (`power::span`, pur): `Length` (non-stop, minute, între două ore `DayTime`), din
  care pornirea face un `Span` (`starts`, `ends`, secunde UNIX) și `Phase` (așteaptă, în curs,
  expirat). Între ore: de acum dacă e în interval, altfel de la următoarea dată când vine
  prima oră; peste miezul nopții dacă a doua e înaintea ei; aceeași oră de două ori: o zi;
- setările `[keep_awake] length` (0 non-stop, 30, 60, 120, 240, -1 între ore), `from`, `to`
  (`22:00`, `07:00`), și momentele pornirii `starts`, `ends` (păstrate: după o repornire ține
  până la același capăt; trecut de capăt se citește oprit, fără nimic de scris);
- se măsoară după ceasul de perete (`clock`, `chrono::Local`), nu după `Instant`: un capac
  închis între timp nu amână sfârșitul. Watcher-ul (5 s, pe pool-ul `keep-awake`) se uită
  doar cât e cu timp sau „doar cât rulează ceva”; non-stop nu pornește nimic. La capăt: oprit
  în memorie, hold-ul eliberat, privirile oprite, notificare; sistemul face ce are setat;
- meniul butonului: „Ține treaz” (comutatorul) și submeniul „Ține treaz pentru ›” cu
  „Non-stop / 30 de minute / O oră / 2 ore / 4 ore / Între orele alese”, ✓ pe lungimea aleasă
  (alegerea pornește); lungimea rămâne pentru clicul următor pe buton. Alegerea dintre mai
  multe comenzi e un rând nou al meniurilor contribuite, `MenuRow::Choices` (un submeniu cu ✓,
  nu câte un comutator pe fiecare); în paletă comenzile își păstrează numele întregi;
- pagina din Setări: „Cât timp” (pastile), „De la” / „Până la” doar pentru între ore (o oră
  scrisă greșit e refuzată, `7:30` devine `07:30`) și rândul „Ținut treaz până la 06:00”;
  tooltip-ul din bara de jos, semnul de lângă ceas și rândul din Task Manager spun până când.

Apoi, după review (cerut: „reparat toate” și „da, adaugă” — repetarea zilnică):

- **În fiecare zi** (`[keep_awake] daily`, comutatorul sub „De la / Până la”): nu se mai
  oprește singur; la capătul intervalului trece la următoarea lui dată, socotită de la capăt
  (nu de la ora la care se uită watcher-ul: o privire întârziată nu regăsește același
  interval), lasă hold-ul și anunță; la o repornire, intervalul e cel de acum sau următorul;
- `settings::time_up(span)` spune ce a făcut (`Ended::Off`, `NextDay`, `Moved`): pornit din
  nou între timp (alt interval), nu mai stinge nimic — înainte putea suprascrie o pornire
  făcută chiar în clipa expirării;
- în așteptarea intervalului, bara de jos spune „Treaz de la 22:00” (clic îl oprește);
- „doar cât rulează ceva” cu o durată: tooltip-ul, semnul de lângă ceas și rândul din Setări
  spun și până când („Ținut treaz cât rulează ceva, până la 07:00”);
- orele de afișat se socotesc o dată, când se face intervalul (`Config::hours`, `DayTime`),
  nu la fiecare cerere a barei; starea de așteptare citește doar `SystemTime` (fără fus orar).

- la o schimbare de oră (vară / iarnă) în interval, capetele sunt puse după ceasul local
  (`clock::span`: momentul cel mai apropiat, în 2 ore, la care ceasul arată ora aleasă), deci
  `07:00` rămâne `07:00`; o oră sărită de ceas rămâne cea numărată. Testat pe un an de zile în
  București, New York și Lord Howe (schimbare de 30 de minute).
- meniul: ✓ testat în aplicație (orice meniu cu o alegere, fără să numească modulul) și în modul.

**Lăsat:** nimic din review.

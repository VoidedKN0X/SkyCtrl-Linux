# SkyCtrl for Linux phones

[![Tests](https://github.com/VoidedKN0X/SkyCtrl-Linux/actions/workflows/ci.yml/badge.svg?branch=main&event=push)](https://github.com/VoidedKN0X/SkyCtrl-Linux/actions/workflows/ci.yml) [![Latest release](https://img.shields.io/github/v/release/VoidedKN0X/SkyCtrl-Linux?label=release)](https://github.com/VoidedKN0X/SkyCtrl-Linux/releases/latest) [![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue)](LICENSE)

SkyCtrl is a weather app for Linux phones (postmarketOS, Mobian and others with Phosh), part of the
VKNXWorks "Ctrl" series. It's native Rust with GTK4 and libadwaita and needs no account or key: it talks straight to public weather services and sends them only the places you
look at.

It is meant as a replacement for Breezy Weather on a Phosh phone, in the series' "Ctrl Tonal" look
(SkyCtrl's seed colour is purple, #C084FC, or your phone's accent colour).

## Screenshots

<p><img src="data/screenshots/1-today.png" width="200" alt="Today, with the animated sky"> <img src="data/screenshots/2-hourly.png" width="200" alt="Hour by hour"> <img src="data/screenshots/3-daily.png" width="200" alt="16 days"></p>

## Features

- **Places**: search any city, town or village (Open-Meteo's geocoding, from GeoNames), in your
  language; rename ("Home"), reorder and remove places; each shows its weather now in the list.
  Up to 30 places.
- **Current location** (off until you allow it, with a clear consent question): the phone's location
  service (GeoClue), read only when that place is refreshed, rounded to about 100 m, never kept more
  exactly and only sent to the weather services.
- **Sources**: Open-Meteo by default (the best model for each place, 16 days, every detail), or
  MET Norway (about 10 days). Belgium's KMI/IRM has no documented public forecast API (see below); Open-Meteo
  includes the KMI's ALARO model among its models for Belgium, and the KMI's warnings come in through
  MeteoAlarm.
- **Today**: weather warnings on top, then the current weather on an animated sky (temperature,
  condition, feels like, high and low, chance of rain), the next 2 hours of rain in 15-minute steps
  (from Open-Meteo, with any source), the next 24 hours, the week, and detail tiles: wind (speed,
  direction arrow, gusts), humidity and dew point, UV index with its level, pressure with its trend,
  visibility, cloud cover, today's precipitation and its chance, feels like.
- **Hourly**: a sideways-scrolling chart of the next 48 hours for temperature (with feels like and
  condition symbols), precipitation (amount and chance), wind (speed, gusts, direction), UV index,
  humidity, pressure or cloud cover; then every hour with its details (tap for more).
- **Daily**: up to 16 days with symbols, chance of rain and temperature range bars; tap a day for its
  page: summary, precipitation and its hours, wind, UV, the day's air quality, its hours as a chart
  and a list, and its sun and moon.
- **Air quality and pollen** (Open-Meteo, CAMS): the European and US air quality index with advice,
  PM2.5, PM10, ozone, nitrogen dioxide, sulphur dioxide and carbon monoxide, the index for the next
  days and hour by hour, and pollen in Europe (alder, birch, grass, mugwort, olive, ragweed) with
  levels. When CAMS Europe has a gap, the global model fills in.
- **Sun and moon**: sunrise, sunset, daylight and the sun's arc; moon phase (drawn), how much is lit,
  moonrise and moonset. Worked out on the phone, so they're right for every source and offline.
- **Weather warnings**: the official warnings of Europe's national weather services from MeteoAlarm
  (in Belgium the KMI/IRM's), matched to each place by the warning's polygon, its NUTS region (looked
  up once per place through the EU's GISCO service) or its area name, in your language where the
  service sends it; each with level, area, times, description, advice and a link.
- **Units**: °C or °F; km/h, m/s, mph, knots or Beaufort; mm or inches; hPa, inHg or mmHg; km or
  miles; 24 or 12 hours (or like the phone).
- **Offline**: the last forecast of each place is kept and shown without a connection, marked
  "Offline" with when it was updated.
- **Background check and notifications** (all off until you turn them on): SkyCtrl then starts at
  login (`skyctrl --background`, no window) and keeps running with its window closed. It sleeps until
  a check is due (every 30 minutes to 12 hours, and right after the phone wakes from suspend), then
  refreshes one place (the first, or the one you pick). With
  [NtfyCtrl](https://github.com/VoidedKN0X/NtfyCtrl-Linux) installed and switched on, SkyCtrl doesn't
  stay running for this: NtfyCtrl's one small service wakes it when a check is due (also after the
  phone slept), it checks, notifies and ends again. It sends:
  new weather warnings (from yellow, orange or red up); "rain soon" when rain is about to start in the
  next 2 hours; one quiet "current weather" notification that is always up to date and shows on the
  lock screen; and a morning forecast at the time you choose. Plain desktop notifications, no extra
  service.
- **Animated backgrounds**: a lightweight moving sky per condition (clouds, rain, snow, fog, stars,
  sun glow, lightning), drawn on the GPU at 10 frames a second (17 for rain and snow) only while it's
  on screen and the app is in front. Can be turned off (a still picture).
- **Encrypted on the phone**: your places, the kept forecasts and the background check's notes are
  sealed with AES-256-GCM under a key in the keyring, as in the Android app (without a keyring they
  are plain files only you can read).
- **Series features**: app lock with its own PIN (PBKDF2, 600,000 rounds, peppered with a keyring
  secret) and optional fingerprint unlock through fprintd (PIN needed after a restart and every
  72 hours, growing waits after wrong PINs); theme System, Light, Dark or Pure black; "Colour from
  wallpaper" (the phone's accent colour, on by default); Reduce transparency; backup and restore of
  places and settings as JSON (never the PIN or your location); the You page; English, Dutch,
  French and German following the phone's language.
- **Short vibrations** when you switch tabs, flip a switch or type your PIN; a firmer one after a
  wrong PIN. They follow the phone's own feedback setting (feedbackd): on silent nothing vibrates.
  The app has no switch of its own for them.
- **App menu** (long-press the icon): Places, Add a place, 16-day forecast.

## Install

**With apk (recommended).** Add the [Ctrl apk repository](https://github.com/VoidedKN0X/ctrl-apk) to the phone once (three commands, in its README), then:

```sh
sudo apk add skyctrl
```

It installs in `/usr` with everything it needs, and updates with the rest of the system (`sudo apk upgrade`, or GNOME Software's updates).

**Or by hand, from a release:**

On the phone (postmarketOS / Alpine edge, aarch64), the runtime packages are already there on a
Phosh phone:

    sudo apk add gtk4.0 libadwaita gnome-keyring geoclue

Then unpack the release tarball and run its installer (no root, installs into `~/.local`):

    tar -xzf SkyCtrl-Linux-<version>-aarch64-alpine.tar.gz
    sh SkyCtrl-Linux-<version>-aarch64-alpine/install.sh

## Built by GitHub

**Built by GitHub, not on a personal computer.** Releases are built by [GitHub Actions](.github/workflows/ci.yml)
from the code in this repository, natively on aarch64 in Alpine edge, after the tests pass; the job that
builds has no secrets and the job that publishes runs none of the app's code.

**Check a download.** Compare `sha256sum SkyCtrl-Linux-<version>-aarch64-alpine.tar.gz` with the SHA-256 in
the release notes, and check where it was built with the [GitHub CLI](https://cli.github.com/):
`gh attestation verify SkyCtrl-Linux-<version>-aarch64-alpine.tar.gz -R VoidedKN0X/SkyCtrl-Linux --signer-workflow VoidedKN0X/ctrl-apk/.github/workflows/app-release.yml`
(the release workflow is shared by all Ctrl apps and lives in the Ctrl apk repository).

## Privacy

SkyCtrl has no server of its own and no analytics. It only talks to:

- **Open-Meteo**: forecasts, the next 2 hours, air quality and pollen, place search
- **MET Norway**, only when you pick it as the source
- **MeteoAlarm**: warnings for places in Europe
- **the EU's GISCO service**, to find which region a place is in for the warnings

They get the coordinates of the place, and see your IP address as any website does. The links on the You
page and the links you tap open in your browser.

## Security

Found a security problem? Please don't open a public issue: [report it privately](https://github.com/VoidedKN0X/SkyCtrl-Linux/security/advisories/new). [SECURITY.md](SECURITY.md) says what counts, which versions get fixes and how releases are built and protected.

## Not possible on Phosh

Phosh has no home-screen widgets, so there are none; the nearest thing is the optional "current
weather" notification, which stays up to date and shows on the lock screen. Belgium's KMI/IRM has no
documented public forecast API (its own app uses a private one), so it isn't a source; its warnings come through MeteoAlarm instead. There is no
precipitation radar map (no free, key-less radar tile service that may be used this way) and no
nowcast from MET Norway outside the Nordic countries, so the next 2 hours always come from
Open-Meteo. Weather has no file type or link scheme to be the default app for, so SkyCtrl has no
"Use as default" setting. The background check can't wake a suspended phone by itself: it runs when
the phone is awake and right after it wakes up.

## Building

See [DEVELOPMENT.md](DEVELOPMENT.md) for building from source.

## Data and credits

Weather data by [Open-Meteo.com](https://open-meteo.com/) (CC BY 4.0) and
[MET Norway](https://api.met.no/) (CC BY 4.0); air quality and pollen from the Copernicus
Atmosphere Monitoring Service (CAMS) through Open-Meteo; places from GeoNames through Open-Meteo;
warnings from [MeteoAlarm](https://meteoalarm.org/); NUTS regions from Eurostat's GISCO. SkyCtrl is
not made or endorsed by any of them.

## Support the project

SkyCtrl is free and open source. If it's useful to you, you can support development on [GitHub Sponsors](https://github.com/sponsors/VoidedKN0X). Bugs and ideas are welcome in the [issue tracker](https://github.com/VoidedKN0X/SkyCtrl-Linux/issues). Starring the repo helps too.

## The Ctrl series

Native apps for self-hosted services and everyday tools, all with the same design. Most of them exist for Android and for Linux phones (postmarketOS / Phosh). The Android apps install from their Releases page or the [CtrlF-Droid](https://github.com/VoidedKN0X/CtrlF-Droid) F-Droid repo, the Linux apps with apk from the [Ctrl apk repository](https://github.com/VoidedKN0X/ctrl-apk).

| App | What it's for | Android | Linux |
| --- | --- | --- | --- |
| AdCtrl | Control your AdGuard Home DNS server | [AdCtrl](https://github.com/VoidedKN0X/AdCtrl) | [AdCtrl-Linux](https://github.com/VoidedKN0X/AdCtrl-Linux) |
| ArrCtrl | Radarr, Sonarr, Prowlarr, Bazarr, qBittorrent, autobrr and Cleanuparr in one app | [ArrCtrl](https://github.com/VoidedKN0X/ArrCtrl) | [ArrCtrl-Linux](https://github.com/VoidedKN0X/ArrCtrl-Linux) |
| AskCtrl | Chat with Claude, OpenAI and your own AI servers, with your own keys | [AskCtrl](https://github.com/VoidedKN0X/AskCtrl) | [AskCtrl-Linux](https://github.com/VoidedKN0X/AskCtrl-Linux) |
| AuthCtrl | Offline two-factor authenticator with an encrypted vault | [AuthCtrl](https://github.com/VoidedKN0X/AuthCtrl) | [AuthCtrl-Linux](https://github.com/VoidedKN0X/AuthCtrl-Linux) |
| BeamCtrl | TV remote for phones with an IR blaster | [BeamCtrl](https://github.com/VoidedKN0X/BeamCtrl) | – |
| BinCtrl | Waste collection calendar for Belgium, with reminders | [BinCtrl](https://github.com/VoidedKN0X/BinCtrl) | [BinCtrl-Linux](https://github.com/VoidedKN0X/BinCtrl-Linux) |
| CallCtrl | Phone app: dialer, call history and in-call screen | [CallCtrl](https://github.com/VoidedKN0X/CallCtrl) | – |
| CameraCtrl | Private camera with RAW (DNG) on every lens | [CameraCtrl](https://github.com/VoidedKN0X/CameraCtrl) | [CameraCtrl-Linux](https://github.com/VoidedKN0X/CameraCtrl-Linux) |
| ChatCtrl | Matrix chat client for matrix.org and self-hosted Synapse | [ChatCtrl](https://github.com/VoidedKN0X/ChatCtrl) | [ChatCtrl-Linux](https://github.com/VoidedKN0X/ChatCtrl-Linux) |
| ClockCtrl | Alarms, timers, stopwatch and world clock | [ClockCtrl](https://github.com/VoidedKN0X/ClockCtrl) | [ClockCtrl-Linux](https://github.com/VoidedKN0X/ClockCtrl-Linux) |
| ContactCtrl | Contacts: browse, edit, import and export | [ContactCtrl](https://github.com/VoidedKN0X/ContactCtrl) | – |
| CordCtrl | Unofficial, native Discord client | [CordCtrl](https://github.com/VoidedKN0X/CordCtrl) | [CordCtrl-Linux](https://github.com/VoidedKN0X/CordCtrl-Linux) |
| CraftyCtrl | Manage Minecraft servers on Crafty Controller | [CraftyCtrl](https://github.com/VoidedKN0X/CraftyCtrl) | [CraftyCtrl-Linux](https://github.com/VoidedKN0X/CraftyCtrl-Linux) |
| DateCtrl | Calendar for the calendars on your phone and your accounts | [DateCtrl](https://github.com/VoidedKN0X/DateCtrl) | [DateCtrl-Linux](https://github.com/VoidedKN0X/DateCtrl-Linux) |
| DiagCtrl | Offline phone tests and reports | [DiagCtrl](https://github.com/VoidedKN0X/DiagCtrl) | – |
| DocCtrl | Private, offline viewer for PDFs, e-books and comics | [DocCtrl](https://github.com/VoidedKN0X/DocCtrl) | [DocCtrl-Linux](https://github.com/VoidedKN0X/DocCtrl-Linux) |
| FilesCtrl | File manager with NFS, SMB, SFTP, FTP and WebDAV | [FilesCtrl](https://github.com/VoidedKN0X/FilesCtrl) | [FilesCtrl-Linux](https://github.com/VoidedKN0X/FilesCtrl-Linux) |
| FluxCtrl | Native Fluxer chat client with voice and video calls | [FluxCtrl](https://github.com/VoidedKN0X/FluxCtrl) | [FluxCtrl-Linux](https://github.com/VoidedKN0X/FluxCtrl-Linux) |
| FrigateCtrl | Watch and review your Frigate NVR cameras | [FrigateCtrl](https://github.com/VoidedKN0X/FrigateCtrl) | [FrigateCtrl-Linux](https://github.com/VoidedKN0X/FrigateCtrl-Linux) |
| GalleryCtrl | Private, offline gallery with an encrypted vault | [GalleryCtrl](https://github.com/VoidedKN0X/GalleryCtrl) | [GalleryCtrl-Linux](https://github.com/VoidedKN0X/GalleryCtrl-Linux) |
| HomeCtrl | Native app for your Home Assistant | [HomeCtrl](https://github.com/VoidedKN0X/HomeCtrl) | [HomeCtrl-Linux](https://github.com/VoidedKN0X/HomeCtrl-Linux) |
| ImmichCtrl | Photos and backup for your Immich server | [ImmichCtrl](https://github.com/VoidedKN0X/ImmichCtrl) | [ImmichCtrl-Linux](https://github.com/VoidedKN0X/ImmichCtrl-Linux) |
| JellyCtrl | Movies, shows, music and Live TV from Jellyfin | [JellyCtrl](https://github.com/VoidedKN0X/JellyCtrl) | [JellyCtrl-Linux](https://github.com/VoidedKN0X/JellyCtrl-Linux) |
| LijnCtrl | Live De Lijn bus and tram departures | [LijnCtrl](https://github.com/VoidedKN0X/LijnCtrl) | [LijnCtrl-Linux](https://github.com/VoidedKN0X/LijnCtrl-Linux) |
| LinkCtrl | Connect your phone and computer (KDE Connect) | [LinkCtrl](https://github.com/VoidedKN0X/LinkCtrl) | [LinkCtrl-Linux](https://github.com/VoidedKN0X/LinkCtrl-Linux) |
| LumenCtrl | Private, offline photo and video editor | [LumenCtrl](https://github.com/VoidedKN0X/LumenCtrl) | [LumenCtrl-Linux](https://github.com/VoidedKN0X/LumenCtrl-Linux) |
| MailCtrl | Email for Gmail and Proton Mail | [MailCtrl](https://github.com/VoidedKN0X/MailCtrl) | [MailCtrl-Linux](https://github.com/VoidedKN0X/MailCtrl-Linux) |
| MapsCtrl | Private, offline maps and navigation | [MapsCtrl](https://github.com/VoidedKN0X/MapsCtrl) | [MapsCtrl-Linux](https://github.com/VoidedKN0X/MapsCtrl-Linux) |
| MemoCtrl | Notes on your Memos server | [MemoCtrl](https://github.com/VoidedKN0X/MemoCtrl) | [MemoCtrl-Linux](https://github.com/VoidedKN0X/MemoCtrl-Linux) |
| NaviCtrl | Music player for Navidrome servers | [NaviCtrl](https://github.com/VoidedKN0X/NaviCtrl) | [NaviCtrl-Linux](https://github.com/VoidedKN0X/NaviCtrl-Linux) |
| NtfyCtrl | Shared ntfy push service for the Ctrl apps, with topics and history | – | [NtfyCtrl-Linux](https://github.com/VoidedKN0X/NtfyCtrl-Linux) |
| PaperCtrl | Scan and browse documents on Paperless-ngx | [PaperCtrl](https://github.com/VoidedKN0X/PaperCtrl) | [PaperCtrl-Linux](https://github.com/VoidedKN0X/PaperCtrl-Linux) |
| PrintCtrl | Bambu Lab printers through Bambuddy, and Spoolman spools | [PrintCtrl](https://github.com/VoidedKN0X/PrintCtrl) | [PrintCtrl-Linux](https://github.com/VoidedKN0X/PrintCtrl-Linux) |
| ProxCtrl | Manage your Proxmox VE server | [ProxCtrl](https://github.com/VoidedKN0X/ProxCtrl) | [ProxCtrl-Linux](https://github.com/VoidedKN0X/ProxCtrl-Linux) |
| RecorderCtrl | Private, offline voice recorder | [RecorderCtrl](https://github.com/VoidedKN0X/RecorderCtrl) | [RecorderCtrl-Linux](https://github.com/VoidedKN0X/RecorderCtrl-Linux) |
| ReelCtrl | Video and music player for the files on your phone and network streams | [ReelCtrl](https://github.com/VoidedKN0X/ReelCtrl) | [ReelCtrl-Linux](https://github.com/VoidedKN0X/ReelCtrl-Linux) |
| RideCtrl | Offline maintenance, fuel and mod log for your vehicles | [RideCtrl](https://github.com/VoidedKN0X/RideCtrl) | [RideCtrl-Linux](https://github.com/VoidedKN0X/RideCtrl-Linux) |
| SeerrCtrl | Request movies and shows on Seerr / Jellyseerr | [SeerrCtrl](https://github.com/VoidedKN0X/SeerrCtrl) | [SeerrCtrl-Linux](https://github.com/VoidedKN0X/SeerrCtrl-Linux) |
| SendCtrl | Send files and text to nearby devices with LocalSend | [SendCtrl](https://github.com/VoidedKN0X/SendCtrl) | [SendCtrl-Linux](https://github.com/VoidedKN0X/SendCtrl-Linux) |
| ShutterCtrl | Remote control and photo transfer for Canon cameras | [ShutterCtrl](https://github.com/VoidedKN0X/ShutterCtrl) | – |
| **SkyCtrl** (this app) | Weather, air quality, pollen and warnings for your places | [SkyCtrl](https://github.com/VoidedKN0X/SkyCtrl) | [SkyCtrl-Linux](https://github.com/VoidedKN0X/SkyCtrl-Linux) |
| SoundCtrl | JBL headphones and speakers, without the account | [SoundCtrl](https://github.com/VoidedKN0X/SoundCtrl) | – |
| SumCtrl | Offline calculator, unit converter and work tools | [SumCtrl](https://github.com/VoidedKN0X/SumCtrl) | [SumCtrl-Linux](https://github.com/VoidedKN0X/SumCtrl-Linux) |
| SynapseCtrl | Administer your Matrix Synapse server | [SynapseCtrl](https://github.com/VoidedKN0X/SynapseCtrl) | [SynapseCtrl-Linux](https://github.com/VoidedKN0X/SynapseCtrl-Linux) |
| TalkCtrl | Cardo intercom settings, radio and updates | [TalkCtrl](https://github.com/VoidedKN0X/TalkCtrl) | – |
| TapoCtrl | Tapo plugs, bulbs and cameras on your home network | [TapoCtrl](https://github.com/VoidedKN0X/TapoCtrl) | [TapoCtrl-Linux](https://github.com/VoidedKN0X/TapoCtrl-Linux) |
| TextCtrl | Private SMS and MMS messaging | [TextCtrl](https://github.com/VoidedKN0X/TextCtrl) | – |
| TrueCtrl | Monitor and manage your TrueNAS server | [TrueCtrl](https://github.com/VoidedKN0X/TrueCtrl) | [TrueCtrl-Linux](https://github.com/VoidedKN0X/TrueCtrl-Linux) |
| TubeCtrl | YouTube without ads, with SponsorBlock, Return YouTube Dislike and DeArrow | [TubeCtrl](https://github.com/VoidedKN0X/TubeCtrl) | [TubeCtrl-Linux](https://github.com/VoidedKN0X/TubeCtrl-Linux) |
| VaultCtrl | Bitwarden and Vaultwarden password manager | [VaultCtrl](https://github.com/VoidedKN0X/VaultCtrl) | [VaultCtrl-Linux](https://github.com/VoidedKN0X/VaultCtrl-Linux) |
| WakeCtrl | Keep the screen awake, per app or while charging | [WakeCtrl](https://github.com/VoidedKN0X/WakeCtrl) | – |
| WrtCtrl | Manage your OpenWrt router | [WrtCtrl](https://github.com/VoidedKN0X/WrtCtrl) | [WrtCtrl-Linux](https://github.com/VoidedKN0X/WrtCtrl-Linux) |

## License

GNU General Public License v3.0 only (see LICENSE).

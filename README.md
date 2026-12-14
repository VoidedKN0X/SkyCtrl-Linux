# SkyCtrl for Linux phones

SkyCtrl is a weather app for Linux phones (postmarketOS, Mobian and others with Phosh), part of the
VKNXWorks "Ctrl" series. It's native Rust with GTK4 and libadwaita, has no Android version and needs
no account or key: it talks straight to public weather services and sends them only the places you
look at.

It is meant as a replacement for Breezy Weather on a Phosh phone, in the series' "Ctrl Tonal" look
(SkyCtrl's seed colour is purple, #C084FC, or your phone's accent colour).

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
  refreshes one place (the first, or the one you pick) and sends:
  new weather warnings (from yellow, orange or red up); "rain soon" when rain is about to start in the
  next 2 hours; one quiet "current weather" notification that is always up to date and shows on the
  lock screen; and a morning forecast at the time you choose. Plain desktop notifications, no extra
  service.
- **Animated backgrounds**: a lightweight moving sky per condition (clouds, rain, snow, fog, stars,
  sun glow, lightning), drawn with cairo at 20 frames a second only while it's on screen and the app
  is in front. Can be turned off (a still picture).
- **Series features**: app lock with its own PIN (PBKDF2, 600,000 rounds, peppered with a keyring
  secret) and optional fingerprint unlock through fprintd (PIN needed after a restart and every
  72 hours, growing waits after wrong PINs); theme System, Light, Dark or Pure black; "Colour from
  wallpaper" (the phone's accent colour, on by default); Reduce transparency; backup and restore of
  places and settings as JSON (never the PIN or your location); the You page; English, Dutch,
  French and German following the phone's language.
- **App menu** (long-press the icon): Places, Add a place, 16-day forecast.

## Install

On the phone (postmarketOS / Alpine edge, aarch64), the runtime packages are already there on a
Phosh phone:

    sudo apk add gtk4.0 libadwaita gnome-keyring geoclue

Then unpack the release tarball and run its installer (no root, installs into `~/.local`):

    tar -xzf SkyCtrl-Linux-1.0.0-aarch64-alpine.tar.gz
    sh SkyCtrl-Linux-1.0.0-aarch64-alpine/install.sh

## Build

Cross-compiled on a PC for `aarch64-unknown-linux-musl` against an Alpine sysroot (never on the
phone):

    scripts/make-sysroot.sh                  # once: ~/.cache/chatctrl-linux/sysroot-aarch64
    scripts/build-phone.sh --release         # target/aarch64-unknown-linux-musl/release/skyctrl
    scripts/make-release.sh                  # the tarball with install.sh
    PHONE=user@phone scripts/install-phone.sh

`cargo build` and `cargo test` work on the PC too. Translations: `python3 -I scripts/i18n.py table .`
builds `data/i18n/{nl,fr,de}.json` from `data/i18n/manual-*.json` and lists anything untranslated in
`data/i18n/missing.tsv`. The app icon is drawn by `python3 -I scripts/make-icon.py
data/icons/com.vknxworks.SkyCtrl.png`.

## Testing hooks

- `SKYCTRL_TEST=1`: a separate instance (`com.vknxworks.SkyCtrl.Test`) with its own D-Bus name,
  notifications, autostart entry and keyring items. Use it with temporary `XDG_CONFIG_HOME`,
  `XDG_DATA_HOME`, `XDG_CACHE_HOME` and `HOME`.
- `SKYCTRL_IMPORT=backup.json`: applies a backup at start (places and settings).
- `SKYCTRL_TAB=today|hourly|daily|places`, `SKYCTRL_PAGE=settings,you,air,alerts,day/2,search,…`
  (several, 6 seconds apart), `SKYCTRL_SCROLL=0,700,1400` (scrolls the tabs, 4 seconds apart).
- `SKYCTRL_FAKE_LOCATION=50.8467,4.3525`: "Current location" answers with that point.
- `SKYCTRL_SEARCH=Gent`: fills the place search.
- `SKYCTRL_CHECK_NOW=1`: runs the background check 5 seconds after start and sends one of every
  notification; `SKYCTRL_FAKE_ALERT=1` adds a made-up warning (marked as a test).
- `SKYCTRL_QUIT_AFTER=40`: quits after 40 seconds and takes back every notification it sent.
- `SKYCTRL_TEST_BASE=http://127.0.0.1:PORT`: sends every request to a local test server.

## Data and credits

Weather data by [Open-Meteo.com](https://open-meteo.com/) (CC BY 4.0) and
[MET Norway](https://api.met.no/) (CC BY 4.0); air quality and pollen from the Copernicus
Atmosphere Monitoring Service (CAMS) through Open-Meteo; places from GeoNames through Open-Meteo;
warnings from [MeteoAlarm](https://meteoalarm.org/); NUTS regions from Eurostat's GISCO. SkyCtrl is
not made or endorsed by any of them.

## Licence

GNU General Public License v3.0 only (see LICENSE).

## Not possible on Phosh

Phosh has no home-screen widgets, so there are none; the nearest thing is the optional "current
weather" notification, which stays up to date and shows on the lock screen. Belgium's KMI/IRM has no
documented public forecast API (its own app uses a private one), so it isn't a source; its warnings come through MeteoAlarm instead. There is no
precipitation radar map (no free, key-less radar tile service that may be used this way) and no
nowcast from MET Norway outside the Nordic countries, so the next 2 hours always come from
Open-Meteo. Weather has no file type or link scheme to be the default app for, so SkyCtrl has no
"Use as default" setting. The background check can't wake a suspended phone by itself: it runs when
the phone is awake and right after it wakes up.

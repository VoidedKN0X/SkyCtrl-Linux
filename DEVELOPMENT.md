# Developing SkyCtrl for Linux

Notes for building and testing SkyCtrl. For what the app does and how to install it, see
[README.md](README.md).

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

The hooks exist only in builds with the `testhooks` cargo feature (off by default, never in a
release): `scripts/build-phone.sh --release --features testhooks`, `cargo test --features testhooks`.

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
- `SKYCTRL_TEST_FRAMES=12`: scrolls the visible list for 4 s after 12 s and prints the frame times
  (`CTRL_BLUR=0` turns the blur behind the tab bar off, `CTRL_BLUR_RADIUS=<px>` changes its radius).

`CTRL_FONT_SCALE=1.25` scales every text as the phone's text size setting would (GtkSettings gtk-xft-dpi), for
checking layouts with large text.
`SKYCTRL_LEAKCHECK=1` prints how many widgets taken off the screen are still alive 4 s later (a reference
cycle); `SKYCTRL_REBUILD=20` builds the weather tabs again every 20 s (memory checks).

### Long runs and large text (test builds)

`SKYCTRL_TEST_SOAK=5` goes back to the first screen and opens the next tab or screen every 5 s, round and
round (`SKYCTRL_TEST_SOAK_ONLY=a,b` only those steps; `blank` is a plain page to compare with), to watch
memory, threads and file descriptors over long runs. `SKYCTRL_TEST_FONT=1.25` or `CTRL_FONT_SCALE=1.25` scales
text like the system's text size and prints `TEST overflow` lines for anything wider than the window.
`CTRL_TEST_RELEASE=1` reports whether closed screens are freed (release.rs; `=0` keeps their handlers).
Run these in a private headless phoc (WLR_BACKENDS=headless, temp HOME/XDG, private D-Bus, throwaway keyring).

## Releases

Releases are built by GitHub Actions, not on the PC (`.github/workflows/ci.yml`): bump `version` in
`Cargo.toml`, write the release note as the commit message's body, push to main. The tests run first;
then `scripts/make-release.sh` builds the tarball natively on aarch64 in Alpine edge, and the release is
published with the tarball, its SHA-256 and a build attestation.

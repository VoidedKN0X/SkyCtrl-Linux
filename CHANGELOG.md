# Changelog

What changed in each release of SkyCtrl for Linux, newest first. Every release on the [Releases page](https://github.com/VoidedKN0X/SkyCtrl-Linux/releases) has the same notes, with the download and its SHA-256.

This file follows the release list in the app's AppStream metadata (`data/com.vknxworks.SkyCtrl.metainfo.xml`), which is what GNOME Software shows.

## v1.0.15 (2026-12-26)

When a setting or a place can't be saved, for example because the phone's storage is full, SkyCtrl now says so. Before, it said nothing, and "Added" or "Restored" could show although nothing was kept. A place that can't be taken off the list keeps its weather. A page that another program asks SkyCtrl to open while it is locked now waits until you unlock it, and only the last one asked for opens. Seen on the phone: the message with a setting that couldn't be saved, and the update from 1.0.14 with a PIN. The message for places was only checked by automatic tests.

## v1.0.14 (2026-12-25)

when your places can't be opened, SkyCtrl says why instead of 'No places yet', and they come back by themselves. A backup is no longer made while something in it can't be opened, and restoring a file without places leaves yours alone. With large text the weather card no longer cuts off its last line. Damaged files are kept and mentioned, and the app lock stays on. **New:** short vibrations in the same places as on Android, following the phone's feedback setting. Seen on a phone with made-up places and weather: the update with a PIN, damaged files, a keyring that doesn't answer, backup and restore, and 'Forgot PIN?'. The vibrations themselves were not felt by anyone yet.

## v1.0.13 (2026-12-24)

The chance of rain can be read in light mode. After wrong PINs, a wait that is over no longer starts again when you open SkyCtrl again; one that is still running goes on. If the phone's keyring doesn't answer, SkyCtrl says so instead of counting your PIN as wrong.

## v1.0.12 (2026-12-24)

The app now rests while it is locked: about 0.1 instead of 2 wake-ups a second (measured three times on a Fairphone 6).

## v1.0.11 (2026-12-23)

"Forgot PIN?" now erases everything SkyCtrl keeps on this phone and says exactly what goes, as on Android; cut off halfway, it finishes at the next start. The daily forecast is no longer lost when NtfyCtrl (1.0.9 or older) wakes SkyCtrl just before its time.

## v1.0.10 (2026-12-23)

The moving sky uses much less battery: it is drawn more cheaply, and it comes to rest after 20 seconds without a touch. Touch the screen and it moves again. You can still turn it off in the settings.

## v1.0.9 (2026-12-23)

Pages no longer run off the right edge with large text. "Forgot PIN?" deletes your places first and takes the app lock off last; if it is interrupted, SkyCtrl finishes it at the next start.

## v1.0.8 (2026-12-22)

Clearer icons for air quality and pressure, long weather names in the hourly list stay whole on two lines, and the day's name in the hourly chart no longer runs into an icon.

## v1.0.7 (2026-12-22)

The columns of the hour and day lists line up in every language, the moon can be seen in the light theme, the unit under the charts no longer touches the corner, and the settings icons have one colour.

## v1.0.6 (2026-12-22)

With NtfyCtrl installed and switched on, SkyCtrl no longer stays running for its weather checks: NtfyCtrl wakes it when a check is due, also right after the phone slept. Tapping the tab you are on scrolls back to the top; messages at the bottom wrap instead of being cut off.

## v1.0.5 (2026-12-18)

The app lock is harder to get around: it stays on when its settings file is removed, the wait after wrong PINs survives a restart, the app locks when the phone's screen locks, and Forgot PIN asks for the phone's password first. Messages appear above the tab bar.

## v1.0.4 (2026-12-16)

The animated sky no longer wakes the phone while SkyCtrl is behind another app or the screen is off. Hourly rows show rain and wind in full instead of cutting them off, the chart's unit no longer runs into the first rain chance, Dutch, French and German show decimal commas, and the saved forecasts' file names no longer reveal your places.

## v1.0.3 (2026-12-16)

Privacy and polish: data the app keeps (history, recents, saved forecasts and similar) is now encrypted at rest with a key in your keyring; GalleryCtrl no longer leaves thumbnails of vaulted or deleted photos behind; lower idle CPU in SkyCtrl; layout fixes found in the final review.

## v1.0.2 (2026-12-15)

The floating tab bar sits lower: 12 px above the bottom edge instead of higher up, with lists, mini player, buttons and toasts moved along.

## v1.0.1 (2026-12-15)

Full review: memory leaks fixed, lower idle battery use, smoother scrolling with the Android blur, text grows with the system text size, no keyboard popping up on page open, a "Run in the background" switch where the app can run in the background, translations and dates in your language, and many smaller look and stability fixes.

## v1.0.0 (2026-12-14)

First release.

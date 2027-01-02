# Changelog

What changed in each release of SkyCtrl for Linux, newest first. Every release on the [Releases page](https://github.com/VoidedKN0X/SkyCtrl-Linux/releases) has the same notes, with the download and its SHA-256.

This file follows the release list in the app's AppStream metadata (`data/com.vknxworks.SkyCtrl.metainfo.xml`), which is what GNOME Software shows.

## v1.0.27 (2027-01-02)

**Improved:** With the phone on its side and the keyboard open, a long title takes one line instead of two, and the field you type in stays in sight in a few more cases.

**Under the hood:** the libraries for the connection to the keyring are up to date. When a weather service sends SkyCtrl on to another address, that address is no longer told where it came from.

## v1.0.26 (2026-12-31)

**Two weather signs are clearer.** The sign for a thunderstorm now has a raindrop on each side of the lightning; before, the only one lay across it. In the light look, hail is drawn in the blue that snow has; it was almost white and hardly to be seen.

**Settings saved for the first time are always kept.** Rarely, a file that was read at the very moment it was first saved counted as unreadable until the next start. That was found in a test, never seen in the app.

Seen on a PC with the phone's system: all signs in the light and the dark look; starting with the app lock's file cut short, damaged and missing: SkyCtrl stayed locked. Every page in German and French on a screen of 360 points; once the moving sky has come to rest, no processor time that could be measured in 30 seconds; 400 starts, half of them on one processor core and half of them with the app lock on. On a Fairphone 6: the update from 1.0.25 with a PIN, a wrong and the right PIN, and five locked starts. Not seen on the phone itself: the two signs.

## v1.0.25 (2026-12-31)

**Fixed: Settings after a restore.** After restoring a backup, the page went on showing the old choices until it was opened again; now it shows the restored ones at once.

**Fixed: a rare crash.** SkyCtrl could, rarely, close by itself while a window to save a file closed.

Checked on a PC with the phone's system and made-up weather: a backup saved, cancelled and replaced, and restored, with the page the same as after a restart; every page in German and French on a screen of 360 points; the pages at rest. On a Fairphone 6: updated from the last version with a PIN, a wrong and the right PIN, five starts. Not tried: a file window on the phone itself.

## v1.0.24 (2026-12-30)

**Fixed: "Forgot PIN?" asks the keyring first.** When the phone's keyring stayed shut, what SkyCtrl keeps on the phone could already be erased although the app lock stayed on. Now nothing is erased until the keyring is open.

Checked on a PC with the phone's system and made-up data: "Forgot PIN?" with the phone's question refused, the keyring's question closed, not answered, and answered after 25 seconds, and with the PIN typed in the meantime; the pages on a screen of 360 points, in German and French, also with large text. On a Fairphone 6: updated from the last version with an app PIN, a wrong and the right PIN, five starts. Not tried: a real finger on the screen.

## v1.0.23 (2026-12-30)

**Better with large text:** the words in empty text fields are shown whole, and short messages no longer break a word.

**Better in German:** dates have their dot: "30. Dezember".

Checked on a PC with the phone's system and made-up data: the pages in German and French with large text and long names; the app lock turned on and off with both keyring services; 400 starts one after another, half of them with the app lock on and half on one processor core. On a Fairphone 6: updated from the last version with an app PIN, a wrong and the right PIN, five starts. Not tried: a real finger on the screen.

## v1.0.22 (2026-12-30)

**PIN:** typed while the phone's keyring still asks for its password, it waits for the answer and says so, instead of failing after a few seconds. The password can be typed at leisure; SkyCtrl then opens by itself.

**Places added while the keyring doesn't answer** are only kept in memory until it does. SkyCtrl now says so.

**Very large text:** the name of a place keeps its long words whole, the name of the page in the tab bar fits, and texts that were cut can be read to their end: when the weather was updated and by whom, the weather under a place, titles of charts, and the lines under the settings.

Tested on a PC with the phone's system, with the app's own made-up weather: every page, light and dark, in normal and in very large text, in English, German and French, upright and on its side; the keyring shut, refused, and opened after 25 seconds, with and without a PIN, with all places there again; the PIN page with a keyboard and by touch, "Forgot PIN?" refused and agreed to; 400 starts, half of them locked. On a Fairphone 6: the update from 1.0.21 with a PIN, a wrong and the right PIN, "Forgot PIN?" refused, five starts while locked. Not tried: the phone's own password prompt and fingerprint reader.

## v1.0.21 (2026-12-30)

With the phone on its side, the page for your PIN goes back to its top after a wrong PIN, so you see "Wrong PIN" or how long to wait. Before, that text stayed out of sight when you had scrolled down to the lower digits. At a large text size a long word in the tiles of the first page gets smaller letters instead of being broken in two ("Niedrig" in German). Checked on a Fairphone 6 with made-up data and a test build of the same code: updated from 1.0.20 with a PIN, a wrong PIN refused, PIN changed, after a restart the old one is refused and the new one opens. On a PC with the phone's system: the lock page on its side at two text sizes with wrong PINs, the wait and the right PIN, the tiles at twice the text size in German, Dutch and French, and 100 starts with and without a PIN. Not tried: turning the phone itself, a real finger.

## v1.0.20 (2026-12-30)

SkyCtrl's icon is drawn cleaner. At twice the text size the air quality page fits the screen, the hours have room between them, and the names of days and places are no longer cut off. With only an old forecast left, Today says so and offers to try again instead of showing empty cards. With a real keyboard, Enter on the lock page gives your PIN instead of typing a digit once more. "Forgot PIN?" says what it waits for, and erases nothing when SkyCtrl was opened or locked again in the meantime.

## v1.0.19 (2026-12-29)

**Better:** Typing with the phone on its side: when the keyboard leaves only a low strip of the window, the search for a place keeps its field and the cursor in sight. With large text, the weather under each hour and a day's high and low are shown whole.

Found by testing on a PC with the phone's system, and checked there: typing in windows as low as the keyboard leaves, at normal and twice the text size, all pages upright and sideways, and 100 starts in a row. Checked on a Fairphone 6 with made-up places on a stand-in server: the update from 1.0.18 with an app PIN and a stand-in for the fingerprint reader, a wrong PIN, and changing the PIN. Not tried: a real finger, and turning the phone itself.

## v1.0.18 (2026-12-28)

**Better:** The PIN of the app lock is kept more carefully. When the phone's storage is full or its keyring doesn't take a new PIN, SkyCtrl says so and your old PIN keeps working. Your PIN and places also stay when the phone's keyring service, gnome-keyring, is replaced by its successor oo7. A rare case in which the app wouldn't have opened is gone; it was found by reading the code and never seen in SkyCtrl.

With large text, long answers, notes and buttons are shown whole, and so is an empty page such as "No warnings" when you hold the phone sideways.

Found by testing on a PC with the phone's system, and checked there: a full storage, the change of keyring service with saved places, "Forgot PIN?", 100 starts in a row, and all pages at twice the text size, upright and sideways. Checked on a Fairphone 6 with made-up places on a stand-in server: the update from 1.0.17 with an app PIN and a stand-in for the fingerprint reader, a wrong PIN, and changing the PIN. Not tried: a real finger.

## v1.0.17 (2026-12-27)

The lock page fits on the screen with very large text and the fingerprint on; in German it was wider than the screen. When you turn on "Unlock with fingerprint" and leave Settings before you touch the reader, the question for your finger ends; before, it went on, and a later touch still turned it on.

Checked on a PC with the phone's system: the lock page at three text sizes in German and French, and the fingerprint with a stand-in reader. Checked on a Fairphone 6: the update keeps your PIN, a wrong one is refused, a changed one counts from then on, the app locks when another app covers it, and the lock page in German with very large text. Not tried: a real finger, a screen reader.

## v1.0.16 (2026-12-26)

The hourly charts grow with the text: in large text the hours, values and rain chances ran over each other. In large text the pages are no longer wider than the screen, and an open menu stays open while the page is refreshed.

Turning on "Unlock with fingerprint" asks for your PIN first now, so that nobody else can add a finger as a way in.

The fingerprint reader is given back when you leave SkyCtrl, and the question comes back by itself when you return. The page that asks for your PIN in Settings has a back button now, and when the lock comes on while your PIN is being checked, it stays on.

Changing the PIN: when the app locked between your current and your new PIN and was opened with a fingerprint, it went on without asking for the current one. It starts again there now.

Settings that can't be saved to a file are said and leave the older file as it was. A screen reader now says the name of the delete key on the PIN page.

Checked on a PC with the phone's system: the hourly charts and the menus of the places at three text sizes and in four languages, and the lock at the new PIN. Checked on a Fairphone 6: the update keeps your places, PIN and fingerprint unlock; a wrong PIN, the right PIN, changing the PIN and turning the lock off. The fingerprint was tried with a stand-in reader only, not with a real finger.

## v1.0.15 (2026-12-26)

**Fixed:** When a setting or a place can't be saved, for example because the phone's storage is full, SkyCtrl now says so. Before, it said nothing, and "Added" or "Restored" could show although nothing was kept. A place that can't be taken off the list keeps its weather. A page that another program asks SkyCtrl to open while it is locked now waits until you unlock it, and only the last one asked for opens. Seen on the phone: the message with a setting that couldn't be saved, and the update from 1.0.14 with a PIN. The message for places was only checked by automatic tests.

## v1.0.14 (2026-12-25)

**Fixed:** when your places can't be opened, SkyCtrl says why instead of 'No places yet', and they come back by themselves. A backup is no longer made while something in it can't be opened, and restoring a file without places leaves yours alone. With large text the weather card no longer cuts off its last line. Damaged files are kept and mentioned, and the app lock stays on. **New:** short vibrations in the same places as on Android, following the phone's feedback setting. Seen on a phone with made-up places and weather: the update with a PIN, damaged files, a keyring that doesn't answer, backup and restore, and 'Forgot PIN?'. The vibrations themselves were not felt by anyone yet.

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

**Changed:** With NtfyCtrl installed and switched on, SkyCtrl no longer stays running for its weather checks: NtfyCtrl wakes it when a check is due, also right after the phone slept. Tapping the tab you are on scrolls back to the top; messages at the bottom wrap instead of being cut off.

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

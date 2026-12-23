// SPDX-License-Identifier: GPL-3.0-only
//! The background check and its notifications. With "Check in the background" on, SkyCtrl starts at
//! login (`skyctrl --background`, no window) and keeps running with the window closed. It wakes up
//! only when something is due (the next check, every 30 minutes to 6 hours, or the morning forecast)
//! and right after the phone wakes from suspend, refreshes the forecast of one place and then:
//! - notifies about new official warnings (from the level you chose up);
//! - notifies when rain is about to start in the next two hours (when the source has the nowcast);
//! - updates one quiet notification that always shows the weather now (it shows on the lock screen,
//!   the nearest Phosh has to a home-screen widget);
//! - once a day, at the time you chose, sends the day's forecast.
//!
//! Plain desktop notifications through GNotification: Phosh shows them and the lock screen lists them.

use std::cell::RefCell;
use std::collections::HashSet;

use gtk::prelude::*;
use gtk::{gio, glib};
use serde::{Deserialize, Serialize};

use crate::data::{places, prefs};
use crate::i18n::{f, t};
use crate::model::{Alert, Forecast};
use crate::{rt, time, units};

pub const INTERVALS: [u32; 6] = [30, 60, 120, 180, 360, 720];

thread_local! {
    static APP: RefCell<Option<adw::Application>> = const { RefCell::new(None) };
    static HELD: RefCell<Option<gio::ApplicationHoldGuard>> = const { RefCell::new(None) };
    static TIMER: RefCell<Option<glib::SourceId>> = const { RefCell::new(None) };
    static CHECKING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// NtfyCtrl woke SkyCtrl while a check was running: these keep it going until one more is done.
    static WAITING: RefCell<Vec<crate::ntfyctrl::Work>> = const { RefCell::new(Vec::new()) };
    /// Keeps the weather watcher alive (watchers live as long as a widget).
    static ANCHOR: RefCell<Option<gtk::Label>> = const { RefCell::new(None) };
    static SENT: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct NotifyState {
    last_check: i64,
    /// Warnings already notified (ids of the ones still on).
    seen_alerts: Vec<String>,
    /// The day ("2026-12-14") the morning forecast was last sent.
    last_daily: String,
    /// When "rain soon" was last sent.
    last_rain: i64,
}

fn state_path() -> std::path::PathBuf {
    prefs::dir().join("notify-state.json")
}

thread_local! {
    /// The notes while their file can't be opened (sealed, and the keyring out of reach): kept in
    /// memory so nothing is notified twice, and the file isn't written over.
    static HELD_STATE: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
}

/// The background check's notes, encrypted at rest ([crate::data::sealed]).
fn load_state() -> NotifyState {
    use crate::data::sealed::Read;
    match crate::data::sealed::read(&state_path()) {
        Read::Data(b) => {
            HELD_STATE.with(|h| h.replace(None));
            serde_json::from_slice(&b).unwrap_or_default()
        }
        Read::Missing => {
            HELD_STATE.with(|h| h.replace(None));
            NotifyState::default()
        }
        Read::Locked => HELD_STATE.with(|h| serde_json::from_slice(h.borrow_mut().get_or_insert_with(Vec::new)).unwrap_or_default()),
    }
}

fn save_state(s: &NotifyState) {
    if let Ok(j) = serde_json::to_vec_pretty(s) {
        if HELD_STATE.with(|h| h.borrow().is_some()) {
            HELD_STATE.with(|h| h.replace(Some(j)));
        } else {
            let _ = crate::data::sealed::write(&state_path(), &j);
        }
    }
}

/// "07:30" → (7, 30).
pub fn parse_hm(s: &str) -> Option<(i32, i32)> {
    let (h, m) = s.split_once(':')?;
    let (h, m): (i32, i32) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some((h, m))
}

fn app() -> Option<adw::Application> {
    APP.with(|a| a.borrow().clone())
}

fn send(id: &str, title: &str, body: &str, icon: &str, priority: gio::NotificationPriority, target: &str) {
    let Some(app) = app() else { return };
    // Through NtfyCtrl when it does the background work (a tap then reaches SkyCtrl even after the
    // process that sent it has ended); otherwise the system's own way, as before.
    let mut n = crate::ntfyctrl::Note::new(title);
    if !body.is_empty() {
        n.set_body(Some(body));
    }
    n.set_priority(priority);
    n.set_icon(&gio::ThemedIcon::new(icon));
    n.set_default_action_and_target_value("app.open", Some(&target.to_variant()));
    if id == "current" {
        n.set_category(Some("weather"));
    }
    crate::ntfyctrl::send(&app, Some(id), &n);
    SENT.with(|s| s.borrow_mut().insert(id.to_string()));
}

fn withdraw(id: &str) {
    if let Some(app) = app() {
        crate::ntfyctrl::withdraw(&app, id);
    }
    SENT.with(|s| s.borrow_mut().remove(id));
}

/// Takes back every notification this instance sent (test instances do this before they exit).
pub fn withdraw_all() {
    let ids: Vec<String> = SENT.with(|s| s.borrow().iter().cloned().collect());
    for id in ids {
        withdraw(&id);
    }
}

/// The place the notifications are about: the one you picked, else the first.
pub fn place() -> Option<places::Place> {
    let id = prefs::load().notify_place;
    places::find(&id).or_else(|| places::get().places.into_iter().next())
}

/// Whether SkyCtrl keeps running with its window closed: "Run in the background" is on and
/// NtfyCtrl doesn't do the timing.
pub fn keeps_running() -> bool {
    prefs::load().background && !via_ntfyctrl()
}

/// NtfyCtrl's shared timer wakes SkyCtrl for its checks (it is installed and switched on), so
/// SkyCtrl doesn't stay running for them, and a check that fell due while the phone slept comes
/// when it wakes.
pub fn via_ntfyctrl() -> bool {
    crate::ntfyctrl::in_use()
}

/// What SkyCtrl hands to NtfyCtrl: a check every "refresh" minutes (15 at least) and one at the
/// morning forecast's time.
fn registration(p: &prefs::Prefs) -> crate::ntfyctrl::Registration {
    let mut extra = vec![];
    if p.notify_daily {
        if let Some((h, m)) = parse_hm(&p.daily_time) {
            extra.push(crate::ntfyctrl::Extra { kind: "daily".into(), every_min: 0, first_after_s: 60, daily_at_min: Some((h * 60 + m) as u32) });
        }
    }
    crate::ntfyctrl::Registration {
        name: "SkyCtrl",
        enabled: p.background && any_notifications(p),
        topics: vec![],
        check_every_min: p.refresh_minutes.max(15),
        first_check_after_s: 30,
        push_min_gap_s: 0,
        extra_checks: extra,
        resident: false,
        background_args: vec![],
        categories: vec![],
        settings_action: "app.open::settings".into(),
    }
}

/// NtfyCtrl woke SkyCtrl (without a window when it wasn't running): one check, then the process
/// is let go again.
pub fn on_wake(_trigger: crate::ntfyctrl::Trigger, work: crate::ntfyctrl::Work) {
    WAITING.with(|w| w.borrow_mut().push(work));
    // When a check is running already, another follows it (`run_checks`), for what falls due only now.
    check(false);
}

fn any_notifications(p: &prefs::Prefs) -> bool {
    p.notify_alerts || p.notify_daily || p.notify_current || p.notify_rain
}

/// Holds the app (or lets it go), writes or removes the autostart entry, and plans the next wake-up.
pub fn apply() {
    let Some(app) = app() else { return };
    let p = prefs::load();
    let handed_over = via_ntfyctrl();
    if handed_over && p.background && any_notifications(&p) {
        crate::ntfyctrl::register(&registration(&p));
    } else {
        crate::ntfyctrl::unregister();
    }
    let keep = p.background && !handed_over;
    HELD.with(|h| {
        let mut h = h.borrow_mut();
        if keep && h.is_none() {
            *h = Some(app.hold());
        } else if !keep {
            *h = None;
        }
    });
    set_autostart(keep);
    if !p.notify_current || !p.background {
        withdraw("current");
    }
    schedule();
}

/// This program's path for the autostart entry. While a new version is being installed over a
/// running one, Linux reports the old file as "… (deleted)": then the installed copy
/// (~/.local/bin/skyctrl) is the one to start.
fn stable_exe() -> String {
    let own = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
    let own = own.trim_end_matches(" (deleted)").to_string();
    if !own.is_empty() && std::path::Path::new(&own).is_file() {
        return own;
    }
    let installed = glib::home_dir().join(".local/bin/skyctrl");
    if installed.is_file() { installed.display().to_string() } else { "skyctrl".into() }
}

fn set_autostart(on: bool) {
    let dir = glib::user_config_dir().join("autostart");
    let file = dir.join(format!("{}.Background.desktop", crate::app_id()));
    if !on {
        let _ = std::fs::remove_file(file);
        return;
    }
    let exe = stable_exe();
    let test = if crate::is_test() { "env SKYCTRL_TEST=1 " } else { "" };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(file, format!("[Desktop Entry]\nType=Application\nName=SkyCtrl (background)\nComment=Weather warnings and forecast notifications\nExec={test}{exe} --background\nIcon=com.vknxworks.SkyCtrl\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n"));
}

/// Seconds until the next thing is due (a check, or the morning forecast).
fn next_due(now: i64) -> i64 {
    let p = prefs::load();
    let s = load_state();
    let every = (p.refresh_minutes.max(15) as i64) * 60;
    let mut due = (s.last_check + every - now).max(0);
    if p.notify_daily {
        if let Some((h, m)) = parse_hm(&p.daily_time) {
            let z = time::Zone::local();
            let (y, mo, d, _, _, _) = z.parts(now);
            if let Some(at) = z.make(y, mo, d, h, m) {
                let today = format!("{y:04}-{mo:02}-{d:02}");
                let next = if s.last_daily == today || at <= now - 3 * 3600 { at + 86400 } else { at };
                due = due.min((next - now).max(0));
            }
        }
    }
    due
}

/// Plans the next wake-up (one timer, nothing in between).
fn schedule() {
    if let Some(id) = TIMER.with(|t| t.borrow_mut().take()) {
        id.remove();
    }
    if !keeps_running() {
        return;
    }
    // At least a minute apart; the monotonic clock stops while the phone sleeps, so wake-ups after
    // suspend come from the resume signal instead.
    let wait = next_due(time::now()).clamp(60, 6 * 3600) as u32;
    let id = glib::timeout_add_seconds_local_once(wait, || {
        TIMER.with(|t| t.replace(None));
        check(false);
    });
    TIMER.with(|t| t.replace(Some(id)));
}

/// Called once at start-up.
pub fn start(app: &adw::Application) {
    APP.with(|a| a.replace(Some(app.clone())));
    // Writes the autostart entry again (one left with an old or "(deleted)" path is repaired), or
    // removes one left behind with "Run in the background" off.
    set_autostart(keeps_running());
    let anchor = gtk::Label::new(None);
    // When the app itself refreshes the notification place, the current-weather notification follows.
    crate::weather::watch(&anchor, |id| {
        let p = prefs::load();
        if p.background && p.notify_current && place().is_some_and(|pl| pl.id == id) {
            if let (Some(pl), Some(fc)) = (place(), crate::weather::forecast(id)) {
                current_notification(&pl, &fc);
            }
        }
    });
    ANCHOR.with(|a| a.replace(Some(anchor)));
    // Right after the phone wakes up: whatever came due while it slept.
    if let Ok(bus) = gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE) {
        #[allow(deprecated)]
        bus.signal_subscribe(Some("org.freedesktop.login1"), Some("org.freedesktop.login1.Manager"), Some("PrepareForSleep"), Some("/org/freedesktop/login1"), None, gio::DBusSignalFlags::NONE, |_, _, _, _, _, params| {
            if params.get::<(bool,)>().is_some_and(|(going,)| !going) {
                glib::timeout_add_seconds_local_once(20, || {
                    if keeps_running() && next_due(time::now()) == 0 {
                        check(false);
                    } else {
                        schedule();
                    }
                });
            }
        });
    }
    apply();
    if keeps_running() && next_due(time::now()) == 0 {
        glib::timeout_add_seconds_local_once(30, || check(false));
    }
}

/// Refreshes the notification place and sends what's due. `test` sends everything once (for testing).
pub fn check(test: bool) {
    if CHECKING.with(|c| c.replace(true)) {
        return;
    }
    rt::spawn_local(async move {
        run_checks(test).await;
        CHECKING.with(|c| c.set(false));
        schedule();
    });
}

/// A check, and another one for whoever asked while it ran.
async fn run_checks(test: bool) {
    loop {
        let served = WAITING.with(|w| std::mem::take(&mut *w.borrow_mut()));
        run_check(test).await;
        drop(served);
        if WAITING.with(|w| w.borrow().is_empty()) {
            return;
        }
    }
}

async fn run_check(test: bool) {
    let p = prefs::load();
    let Some(place) = place() else {
        let mut s = load_state();
        s.last_check = time::now();
        save_state(&s);
        return;
    };
    if !any_notifications(&p) && !test {
        let mut s = load_state();
        s.last_check = time::now();
        save_state(&s);
        return;
    }
    let fc = crate::weather::refresh_now(&place.id).await;
    let mut s = load_state();
    s.last_check = time::now();
    let Some(fc) = fc else {
        save_state(&s);
        return;
    };
    let mut fc = (*fc).clone();
    // For tests on a device: SKYCTRL_FAKE_ALERT=1 adds a made-up warning.
    if hook!("SKYCTRL_FAKE_ALERT").is_ok() {
        fc.alerts.insert(0, fake_alert());
    }
    let now = time::now();
    let zone = crate::weather::zone(&place);

    if p.notify_alerts || test {
        let active: Vec<&Alert> = fc.active_alerts(now).into_iter().filter(|a| a.level >= p.notify_alert_level || test).collect();
        for a in &active {
            if !s.seen_alerts.contains(&a.id) {
                alert_notification(&place, a, &zone);
            }
        }
        s.seen_alerts = active.iter().map(|a| a.id.clone()).collect();
    }
    if p.notify_rain || test {
        if let Some(text) = rain_soon(&fc, now, &zone) {
            if now - s.last_rain > 2 * 3600 || test {
                s.last_rain = now;
                send("rain", &f("Rain soon in {place}", &[("place", &place.title())]), &text, "weather-showers-symbolic", gio::NotificationPriority::Normal, &format!("place/{}", place.id));
            }
        }
    }
    if (p.notify_current && p.background) || test {
        current_notification(&place, &fc);
    }
    if p.notify_daily || test {
        let lz = time::Zone::local();
        let (y, mo, d, _, _, _) = lz.parts(now);
        let today = format!("{y:04}-{mo:02}-{d:02}");
        let due = parse_hm(&p.daily_time).and_then(|(h, m)| lz.make(y, mo, d, h, m)).is_some_and(|at| now >= at && now - at < 3 * 3600);
        if (due && s.last_daily != today) || test {
            s.last_daily = today;
            daily_notification(&place, &fc, &zone);
        }
    }
    save_state(&s);
}

fn level_name(level: u8) -> &'static str {
    match level {
        4 => t("Red warning"),
        3 => t("Orange warning"),
        _ => t("Yellow warning"),
    }
}

fn alert_notification(place: &places::Place, a: &Alert, zone: &time::Zone) {
    let title = format!("{}: {}", level_name(a.level), if a.event.is_empty() { &a.headline } else { &a.event });
    let mut body = format!("{} · {}", place.title(), f("{from} to {to}", &[("from", &time::date_time(zone, a.onset)), ("to", &time::date_time(zone, a.expires))]));
    if !a.description.is_empty() {
        body.push('\n');
        body.push_str(&a.description.chars().take(240).collect::<String>());
    }
    let pri = if a.level >= 4 { gio::NotificationPriority::Urgent } else if a.level == 3 { gio::NotificationPriority::High } else { gio::NotificationPriority::Normal };
    let key: String = a.id.chars().filter(|c| c.is_ascii_alphanumeric()).rev().take(24).collect();
    send(&format!("alert-{key}"), &title, &body, "weather-severe-alert-symbolic", pri, &format!("alerts/{}", place.id));
}

/// "Rain from about 14:30 (1.2 mm in the next 2 hours)" when it's dry now and rain is coming.
pub fn rain_soon(fc: &Forecast, now: i64, zone: &time::Zone) -> Option<String> {
    let next: Vec<_> = fc.minutely.iter().filter(|m| m.time + 900 > now && m.time < now + 2 * 3600).collect();
    if next.is_empty() {
        return None;
    }
    if next.first().is_some_and(|m| m.precip >= 0.1) || fc.current.precip >= 0.1 {
        return None;
    }
    let start = next.iter().find(|m| m.precip >= 0.1)?;
    let total: f64 = next.iter().map(|m| m.precip).sum();
    Some(f("From about {time} ({amount} in the next 2 hours)", &[("time", &time::clock(zone, start.time.max(now))), ("amount", &units::precip(total))]))
}

fn current_notification(place: &places::Place, fc: &Forecast) {
    let now = time::now();
    let c = &fc.current;
    let title = format!("{} · {} · {}", units::temp(c.temp), c.cond.name(), place.title());
    let mut body = f("Feels like {temp}", &[("temp", &units::temp(c.feels))]);
    if let Some(d) = fc.today(now) {
        body.push_str(&format!(" · {} {} / {}", t("Today"), units::temp(d.max), units::temp(d.min)));
        if let Some(pp) = d.precip_prob.filter(|p| *p >= 10.0) {
            body.push_str(&format!(" · {} {}", t("Rain"), units::percent(pp)));
        }
    }
    let alerts = fc.active_alerts(now);
    if let Some(a) = alerts.first() {
        body.push_str(&format!("\n{}: {}", level_name(a.level), a.event));
    }
    send("current", &title, &body, c.cond.icon(c.day), gio::NotificationPriority::Low, &format!("place/{}", place.id));
}

fn daily_notification(place: &places::Place, fc: &Forecast, zone: &time::Zone) {
    let now = time::now();
    let Some(d) = fc.today(now) else { return };
    let title = f("Today in {place}: {weather}", &[("place", &place.title()), ("weather", &d.cond.name())]);
    let mut parts = vec![format!("{} / {}", units::temp(d.max), units::temp(d.min))];
    if let Some(pp) = d.precip_prob {
        parts.push(f("Rain {chance} ({amount})", &[("chance", &units::percent(pp)), ("amount", &units::precip(d.precip))]));
    }
    parts.push(f("Wind up to {speed}", &[("speed", &units::wind(d.gust.unwrap_or(d.wind).max(d.wind)))]));
    if let Some(uv) = d.uv.filter(|u| *u >= 3.0) {
        parts.push(f("UV {uv} ({level})", &[("uv", &uv.round()), ("level", &units::uv_level(uv))]));
    }
    let mut body = parts.join(" · ");
    let n = fc.active_alerts(now).len();
    if n > 0 {
        body.push('\n');
        body.push_str(&crate::i18n::p("{n} weather warning", "{n} weather warnings", n as i64, &[]));
    }
    let _ = zone;
    send("daily", &title, &body, d.cond.icon(true), gio::NotificationPriority::Normal, &format!("place/{}", place.id));
}

/// A made-up warning for testing notifications (SKYCTRL_FAKE_ALERT=1). Never shown otherwise.
pub fn fake_alert() -> Alert {
    let now = time::now();
    Alert {
        id: "skyctrl-test-alert".into(),
        event: "Test warning for wind".into(),
        headline: "Test warning (not real)".into(),
        description: "This warning was made up by SkyCtrl's test mode.".into(),
        instruction: String::new(),
        level: 3,
        onset: now - 600,
        expires: now + 6 * 3600,
        sender: "SkyCtrl test".into(),
        web: String::new(),
        area: "Test area".into(),
    }
}

#[cfg(test)]
mod handover_tests {
    use super::*;

    #[test]
    fn what_ntfyctrl_is_asked_to_do() {
        let mut p = prefs::Prefs::default();
        p.background = true;
        p.notify_alerts = true;
        p.notify_daily = false;
        p.notify_current = false;
        p.notify_rain = false;
        p.refresh_minutes = 60;
        let r = registration(&p);
        assert!(r.enabled && !r.resident && r.extra_checks.is_empty());
        assert_eq!(r.check_every_min, 60);
        // Never more often than every 15 minutes; the morning forecast gets its own time.
        p.refresh_minutes = 5;
        p.notify_daily = true;
        p.daily_time = "07:30".into();
        let r = registration(&p);
        assert_eq!(r.check_every_min, 15);
        assert_eq!(r.extra_checks.iter().map(|x| (x.kind.as_str(), x.daily_at_min)).collect::<Vec<_>>(), [("daily", Some(450))]);
        // Nothing to notify about, or "Run in the background" off: nothing is handed over.
        p.notify_alerts = false;
        p.notify_daily = false;
        assert!(!registration(&p).enabled);
        p.notify_alerts = true;
        p.background = false;
        assert!(!registration(&p).enabled);
    }
}

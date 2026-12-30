// SPDX-License-Identifier: GPL-3.0-only
pub mod backup_whole;
pub mod fit;
pub mod unreadable;
// The shared Ctrl file: not every app uses all of it (set_radius, set_backdrop).
#[allow(dead_code)]
pub mod blurbar;
#[cfg(feature = "testhooks")]
pub mod frametest;
pub mod flat;
pub mod air;
pub mod alerts;
pub mod charts;
pub mod daily;
pub mod home;
pub mod hourly;
pub mod cover;
pub mod calm;
pub mod inview;
pub mod room;
mod title_slot;
pub mod covered;
pub mod lock;
pub mod places;
pub mod release;
pub mod settings;
pub mod sky;
#[cfg(feature = "testhooks")]
pub mod soak;
pub mod today;
pub mod hint;
pub mod widgets;
pub mod window;
pub mod you;

use window::Window;

/// Opens what a launch request, a notification or SKYCTRL_PAGE points at: a tab name ("today",
/// "hourly", "daily", "places"), "place/<id>" (shows that place), "alerts/<id>", "air", "day/<n>"
/// (n days from today), "search", "you", "settings", "app-lock", "refresh".
pub fn open_target(win: &Window, target: &str) {
    // (Locked meanwhile: after the unlock.)
    if lock::shut() {
        return home::request_launch(target);
    }
    let parts: Vec<&str> = target.split('/').collect();
    let p = |i: usize| parts.get(i).copied().unwrap_or("");
    match p(0) {
        "today" | "hourly" | "daily" | "places" => win.select_tab(p(0)),
        "place" => {
            if crate::data::places::find(p(1)).is_some() {
                crate::data::places::select(p(1));
            }
            win.select_tab("today");
        }
        "alerts" => {
            if crate::data::places::find(p(1)).is_some() {
                crate::data::places::select(p(1));
            }
            win.select_tab("today");
            alerts::open(win);
        }
        "air" => air::open(win),
        "day" => daily::open_day(win, p(1).parse().unwrap_or(0)),
        "search" => places::open_search(win),
        "refresh" => home::refresh_selected(win, true),
        "you" => you::open(win),
        "toast" => win.toast("A message that is long enough to wrap over two lines"),
        "settings" => settings::open(win),
        "app-lock" => lock::pin_request(win, lock::Request::Enable, || {}),
        _ => {}
    }
}

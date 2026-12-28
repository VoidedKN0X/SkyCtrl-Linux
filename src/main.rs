// SPDX-License-Identifier: GPL-3.0-only
//! SkyCtrl for Linux phones: the weather for your places, with the next two hours, hourly and 16-day
//! forecasts, air quality and pollen, sun and moon, and official warnings, on GTK4/libadwaita.


/// Test and measuring hooks (environment variables) exist only in builds with the `testhooks`
/// feature; in a normal build they read as unset and their names aren't in the program.
#[cfg(feature = "testhooks")]
macro_rules! hook {
    ($n:expr) => {
        std::env::var($n)
    };
}
#[cfg(not(feature = "testhooks"))]
macro_rules! hook {
    ($n:expr) => {{
        let _ = &$n;
        Err::<String, std::env::VarError>(std::env::VarError::NotPresent)
    }};
}
#[cfg(feature = "testhooks")]
#[allow(unused_macros)]
macro_rules! hook_os {
    ($n:expr) => {
        std::env::var_os($n)
    };
}
#[cfg(not(feature = "testhooks"))]
#[allow(unused_macros)]
macro_rules! hook_os {
    ($n:expr) => {{
        let _ = &$n;
        None::<std::ffi::OsString>
    }};
}

mod api;
mod astro;
mod data;
mod haptic;
mod i18n;
// (Shared by the Ctrl apps: not every app uses all of it.)
#[allow(dead_code)]
mod intact;
mod location;
mod model;
mod notify;
mod ntfyctrl;
mod rt;
mod saved;
mod theme;
mod time;
mod ui;
mod units;
mod weather;
#[cfg(all(test, feature = "testhooks"))]
mod fuzz_tests;
#[cfg(all(test, feature = "testhooks"))]
mod fuzzmock;


use adw::prelude::*;
use gtk::gio;

/// SKYCTRL_TEST=1: a test instance with its own app id (com.vknxworks.SkyCtrl.Test), D-Bus name,
/// notifications, autostart entry and keyring items, so it never talks to your running SkyCtrl.
/// Use it with temporary XDG_CONFIG_HOME / XDG_DATA_HOME / XDG_CACHE_HOME.
pub fn is_test() -> bool {
    hook!("SKYCTRL_TEST").is_ok_and(|v| v == "1")
}

pub fn app_id() -> &'static str {
    if is_test() { "com.vknxworks.SkyCtrl.Test" } else { "com.vknxworks.SkyCtrl" }
}

fn main() -> gtk::glib::ExitCode {
    // The main thread owns the main context from here on: a thread that is ready before run() starts would take it otherwise, and the app wouldn't open.
    let context = gtk::glib::MainContext::default();
    let _main = context.acquire();
    data::guard::harden_process();
    let _ = rt::rt();
    // How the lock's file is, before anything is written.
    data::lock::init();
    // "Forgot PIN?" that was cut off is finished before anything shows.
    data::reset::finish();
    // The app lock's state in the keyring and in the app's files are brought in line, off the start
    // path (it asks the keyring). A lock that was taken off by deleting a file comes back on.
    std::thread::spawn(|| {
        let turned_on = data::lock::reconcile();
        gtk::glib::MainContext::default().invoke(move || ui::lock::settled(turned_on));
    });
    gio::resources_register_include!("skyctrl.gresource").expect("bundled resources");
    let app = adw::Application::builder().application_id(app_id()).flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE).build();
    app.connect_startup(|app| {
        // The phone locks its screen or goes to sleep: SkyCtrl locks with it.
        data::guard::on_screen_lock(|| {
            if data::lock::enabled() && data::lock::is_open() {
                ui::lock::lock_now();
            }
        });
        if let Some(d) = gtk::gdk::Display::default() {
            gtk::IconTheme::for_display(&d).add_resource_path("/com/vknxworks/SkyCtrl/icons");
        }
        let p = data::prefs::load();
        // Test hook: SKYCTRL_TEST_FONT / CTRL_FONT_SCALE=1.25 scales every text like the phone's text size setting.
        #[cfg(feature = "testhooks")]
        ui::soak::font("SKYCTRL_TEST_FONT");
        theme::init("/com/vknxworks/SkyCtrl", &p.theme, p.wallpaper_colour, p.reduce_transparency);
        let quit = gio::SimpleAction::new("quit", None);
        let a = app.clone();
        quit.connect_activate(move |_, _| a.quit());
        app.add_action(&quit);
        // A tapped notification: "place/<id>", "alerts/<id>" ("" opens the app as it was).
        let open = gio::SimpleAction::new("open", Some(gtk::glib::VariantTy::STRING));
        let a = app.clone();
        open.connect_activate(move |_, v| {
            activate(&a, true);
            if let Some(target) = v.and_then(|v| v.str().map(str::to_owned)).filter(|s| !s.is_empty()) {
                ui::home::request_launch(&target);
            }
        });
        app.add_action(&open);
        notify::start(app);
        // NtfyCtrl's timer wakes SkyCtrl (without a window) for the weather checks.
        ntfyctrl::install_action(app, notify::on_wake);
        // For tests: SKYCTRL_QUIT_AFTER=40 quits after 40 seconds, taking back every notification it sent
        // (so a test leaves nothing behind on the phone).
        if let Some(secs) = hook!("SKYCTRL_QUIT_AFTER").ok().and_then(|s| s.parse::<u32>().ok()) {
            let a = app.clone();
            gtk::glib::timeout_add_seconds_local_once(secs, move || {
                notify::withdraw_all();
                a.quit();
            });
        }
    });
    app.connect_command_line(|app, cl| {
        let args: Vec<String> = cl.arguments().iter().map(|a| a.to_string_lossy().to_string()).collect();
        let background = args.iter().any(|a| a == "--background");
        let target = args.iter().find_map(|a| match a.as_str() {
            "--places" => Some("places".to_string()),
            "--add-place" => Some("search".to_string()),
            "--daily" => Some("daily".to_string()),
            "--refresh" => Some("refresh".to_string()),
            _ => None,
        });
        if let Some(g) = &target {
            ui::home::request_launch(g);
        }
        activate(app, !background || target.is_some());
        0.into()
    });
    app.connect_activate(|app| activate(app, true));
    app.connect_shutdown(|_| {
        if is_test() {
            notify::withdraw_all();
        }
    });
    app.run()
}

fn activate(app: &adw::Application, show: bool) {
    if let Some(w) = ui::window::Window::current() {
        if show {
            w.present();
        }
        return;
    }
    if !show {
        // Started at login: only the background check, no window until you open SkyCtrl.
        if !notify::keeps_running() {
            app.quit();
        }
        // For tests on a device: SKYCTRL_CHECK_NOW=1 runs the check (and sends every kind of
        // notification once) 5 seconds after start.
        if hook!("SKYCTRL_CHECK_NOW").is_ok() {
            gtk::glib::timeout_add_seconds_local_once(5, || notify::check(true));
        }
        return;
    }
    let win = ui::window::Window::new(app);
    win.start();
    win.present();
    if hook!("SKYCTRL_CHECK_NOW").is_ok() {
        gtk::glib::timeout_add_seconds_local_once(5, || notify::check(true));
    }
}

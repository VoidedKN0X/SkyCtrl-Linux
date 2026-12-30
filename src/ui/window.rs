// SPDX-License-Identifier: GPL-3.0-only
//! The one window: the tabs with pushed screens on top, toasts, and the app lock watching when you
//! leave and come back.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use crate::data::lock;

#[derive(Clone)]
pub struct Window(Rc<Inner>);

struct Inner {
    win: adw::ApplicationWindow,
    nav: adw::NavigationView,
    toasts: adw::ToastOverlay,
    tabs: RefCell<Option<adw::ViewStack>>,
    /// What's at the bottom of the navigation stack: "home" or "locked".
    root: RefCell<String>,
}

thread_local! {
    static CURRENT: RefCell<Option<Window>> = const { RefCell::new(None) };
}

impl Window {
    pub fn new(app: &adw::Application) -> Self {
        let nav = adw::NavigationView::new();
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&nav));
        let win = adw::ApplicationWindow::builder()
            .application(app)
            .title("SkyCtrl")
            .default_width(400)
            .default_height(800)
            .width_request(360)
            .height_request(120)
            .build();
        crate::ui::cover::install(&win, &toasts);
        crate::ui::calm::dialogs(&win);
        crate::ui::inview::pages(&win);
        // With the background check on, closing the window keeps SkyCtrl running without it.
        win.connect_close_request(|w| {
            crate::ui::lock::on_background();
            if crate::notify::keeps_running() {
                w.set_visible(false);
                gtk::glib::Propagation::Stop
            } else {
                gtk::glib::Propagation::Proceed
            }
        });
        win.connect_is_active_notify(|w| {
            if w.is_active() {
                crate::ui::lock::on_foreground();
                crate::ui::sky::touched();
            } else {
                crate::ui::lock::on_background();
            }
        });
        // Any touch or key: a sky that came to rest moves again.
        let any = gtk::EventControllerLegacy::builder().propagation_phase(gtk::PropagationPhase::Capture).build();
        any.connect_event(|_, _| {
            crate::ui::sky::touched();
            gtk::glib::Propagation::Proceed
        });
        win.add_controller(any);
        // Closed screens are freed (release.rs).
        crate::ui::release::watch(&win, &nav);
        let this = Self(Rc::new(Inner { win, nav, toasts, tabs: RefCell::new(None), root: RefCell::new(String::new()) }));
        CURRENT.with(|c| c.replace(Some(this.clone())));
        this
    }

    pub fn current() -> Option<Window> {
        CURRENT.with(|c| c.borrow().clone())
    }
    pub fn present(&self) {
        // Locked before it's on the screen again, not once it is.
        crate::ui::lock::before_showing();
        self.0.win.present();
    }
    pub fn widget(&self) -> &adw::ApplicationWindow {
        &self.0.win
    }
    pub fn nav(&self) -> &adw::NavigationView {
        &self.0.nav
    }

    pub fn push(&self, p: &adw::NavigationPage) {
        self.0.nav.push(p);
    }
    pub fn pop(&self) {
        self.0.nav.pop();
    }
    /// Closes every pushed screen.
    pub fn pop_to_root(&self) {
        let stack = self.0.nav.navigation_stack();
        if let Some(first) = stack.item(0).and_downcast::<adw::NavigationPage>() {
            self.0.nav.pop_to_page(&first);
        }
    }
    /// Shows a toast, above the floating tab bar when the tabs show (Android's snackbar sits over
    /// the bottom bar).
    fn show_toast(&self, toast: adw::Toast) {
        let tabs = self.0.nav.visible_page().and_then(|p| p.tag()).is_some_and(|t| t == "home");
        if tabs {
            self.0.toasts.add_css_class("above-bar");
        } else {
            self.0.toasts.remove_css_class("above-bar");
        }
        self.0.toasts.add_toast(toast);
    }
    pub fn toast(&self, t: &str) {
        // A long text wraps instead of being cut off at the edge of the message.
        let toast = adw::Toast::new("");
        // Fewer characters a line when the text is large, or the message is measured wider than the
        // screen, too low for its lines, and the first and last line are cut off.
        let chars = (30.0 * 98304.0 / gtk::Settings::default().map_or(98304, |s| s.gtk_xft_dpi()).max(98304) as f64) as i32;
        // (But as many as its longest word has, up to 19: a word stays whole where there is room.)
        let chars = t.split_whitespace().map(|w| w.chars().count() as i32).max().unwrap_or(0).min(19).max(chars);
        let label = gtk::Label::builder().label(t).wrap(t.chars().count() as i32 > chars).wrap_mode(gtk::pango::WrapMode::WordChar).max_width_chars(chars).justify(gtk::Justification::Center).build();
        toast.set_custom_title(Some(&label));
        toast.set_timeout(4);
        self.show_toast(toast);
    }
    pub fn set_tabs(&self, s: Option<adw::ViewStack>) {
        self.0.tabs.replace(s);
    }
    pub fn is_home(&self) -> bool {
        *self.0.root.borrow() == "home"
    }
    /// Shows a main tab ("today", "hourly", "daily", "places"), closing pushed screens.
    pub fn select_tab(&self, name: &str) {
        if !self.is_home() {
            return;
        }
        self.pop_to_root();
        if let Some(s) = self.0.tabs.borrow().as_ref() {
            s.set_visible_child_name(name);
        }
    }

    /// The right screen at the bottom of the stack: the tabs, or nothing behind the lock screen.
    pub fn show_root(&self) {
        let locked = lock::enabled() && !lock::is_open();
        let want = if locked && *self.0.root.borrow() != "home" { "locked" } else { "home" };
        if *self.0.root.borrow() == want {
            return;
        }
        self.0.root.replace(want.into());
        self.0.tabs.replace(None);
        let page = match want {
            // Nothing is built or loaded behind the lock screen until it's unlocked.
            "locked" => adw::NavigationPage::builder().title("SkyCtrl").tag("locked").child(&gtk::Box::new(gtk::Orientation::Vertical, 0)).build(),
            _ => crate::ui::home::page(self),
        };
        // The screens it replaces are freed (release.rs), like closed ones.
        let old: Vec<gtk::Widget> = self.0.nav.navigation_stack().iter::<gtk::Widget>().flatten().collect();
        self.0.nav.replace(&[page]);
        for p in old {
            crate::ui::release::removed(&p);
        }
        if want == "home" {
            crate::ui::home::after_start(self);
        }
    }

    /// Builds the first screen (and the lock screen over it when the app lock is on).
    pub fn start(&self) {
        // For tests on a device: SKYCTRL_IMPORT=export.json applies a backup (as Restore does, without asking).
        if let Some(text) = hook!("SKYCTRL_IMPORT").ok().and_then(|f| std::fs::read_to_string(f).ok()) {
            if let Ok(e) = crate::data::backup::parse(&text) {
                crate::data::places::update(|d| crate::data::backup::apply_places(d, &e));
                let p = crate::data::prefs::update(|p| crate::data::backup::apply_settings(p, &e.settings));
                crate::theme::apply(&p.theme);
                crate::theme::set_options(p.wallpaper_colour, p.reduce_transparency);
            }
        }
        self.show_root();
        if lock::enabled() && !lock::is_open() {
            crate::ui::lock::lock_screen(self);
        }
        tell_unreadable(self.widget());
        let me = self.clone();
        crate::saved::on_failure(move || {
            let now = me.widget().is_visible() && !(crate::data::lock::enabled() && !crate::data::lock::is_open());
            if now {
                me.toast(crate::i18n::t("This couldn't be saved. Is this phone's storage full?"));
            }
            now
        });
        crate::saved::later();
    }
}

/// Says once what of the app's own files couldn't be read.
pub fn tell_unreadable(win: &impl IsA<gtk::Widget>) {
    // Behind the app lock the note stays where it is: unlocking calls this again.
    if win.as_ref().downcast_ref::<adw::ApplicationWindow>().is_some_and(crate::ui::cover::shown) {
        return;
    }
    crate::ui::unreadable::tell(win, &[
        (crate::data::places::path(), crate::i18n::t("Places: some may be missing. Add them again.")),
        (crate::data::prefs::path(), crate::i18n::t("Settings: some are back to what they were at the start. Check them.")),
        (crate::data::lock::lost_file(), crate::i18n::t("App lock: what it saved was damaged, so the lock is off now. Set a PIN again.")),
    ]);
}

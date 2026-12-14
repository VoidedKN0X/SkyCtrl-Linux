// SPDX-License-Identifier: GPL-3.0-only
//! Weather warnings for the place on screen, from MeteoAlarm (the national weather services' own
//! warnings; in Belgium the KMI/IRM's), each with its level, area, times, description and advice.

use adw::prelude::*;

use crate::data::places;
use crate::i18n::{f, t};
use crate::time;
use crate::ui::window::Window;
use crate::ui::{today, widgets};
use crate::weather;

pub fn open(win: &Window) {
    let Some(place) = places::selected() else { return };
    let body = widgets::column();
    let zone = weather::zone(&place);
    let now = time::now();
    let fc = weather::forecast(&place.id);
    let mut alerts: Vec<crate::model::Alert> = fc.as_ref().map(|f| f.active_alerts(now).into_iter().cloned().collect()).unwrap_or_default();
    if std::env::var("SKYCTRL_FAKE_ALERT").is_ok() {
        alerts.insert(0, crate::notify::fake_alert());
    }
    if alerts.is_empty() {
        let sub = if crate::data::places::find(&place.id).is_some_and(|p| crate::api::meteoalarm::feed_for(&p.country_code).is_none() && !p.country_code.is_empty()) {
            t("MeteoAlarm only covers Europe, so SkyCtrl has no warnings for this place.")
        } else if !crate::data::prefs::load().alerts_shown {
            t("Warnings are turned off in Settings.")
        } else {
            t("No warnings for this place right now.")
        };
        body.append(&widgets::empty("weather-severe-alert-symbolic", t("No warnings"), Some(sub)));
    }
    if fc.as_ref().is_some_and(|f| f.alerts_failed) {
        body.append(&widgets::text(t("Couldn't check for new warnings at the last refresh; these are the ones known before."), &["tile-sub", "group-footer"]));
    }
    for a in &alerts {
        let b = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let badge = gtk::Label::builder().label(today::level_title(a.level)).css_classes(["level-badge", today::level_class(a.level)]).build();
        head.append(&badge);
        b.append(&head);
        b.append(&gtk::Label::builder().label(if a.event.is_empty() { &a.headline } else { &a.event }).xalign(0.0).wrap(true).css_classes(["title-4"]).build());
        b.append(&widgets::text(&f("From {from} to {to}", &[("from", &time::date_time(&zone, a.onset)), ("to", &time::date_time(&zone, a.expires))]), &["tile-sub"]));
        if !a.area.is_empty() {
            b.append(&widgets::text(&f("Area: {area}", &[("area", &a.area)]), &["tile-sub"]));
        }
        if !a.description.is_empty() {
            b.append(&widgets::text(&a.description, &[]));
        }
        if !a.instruction.is_empty() {
            b.append(&widgets::text(&f("What to do: {advice}", &[("advice", &a.instruction)]), &["tile-sub"]));
        }
        if !a.sender.is_empty() {
            b.append(&widgets::text(&f("Issued by {sender}", &[("sender", &a.sender)]), &["tile-sub"]));
        }
        if a.web.starts_with("https://") {
            let (w, url) = (win.clone(), a.web.clone());
            b.append(&widgets::link_button(t("More on the weather service's site"), move || widgets::open_url(&w, &url)));
        }
        let c = widgets::card(&b, true);
        c.add_css_class("alert-card");
        c.add_css_class(today::level_class(a.level));
        c.set_margin_start(20);
        c.set_margin_end(20);
        c.set_margin_top(12);
        body.append(&c);
    }
    body.append(&widgets::text(t("Warnings come from MeteoAlarm (meteoalarm.org), which publishes the official warnings of Europe's national weather services. Always follow your local authorities."), &["caption", "dim-label", "group-footer"]));
    let (page, _) = widgets::page(t("Weather warnings"), &widgets::scroll(&body));
    win.push(&page);
}

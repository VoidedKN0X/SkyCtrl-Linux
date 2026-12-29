// SPDX-License-Identifier: GPL-3.0-only
//! Hourly: a chart for the next 48 hours (temperature, precipitation, wind, UV, humidity, pressure or
//! clouds, picked with the chips), then every hour in a list with its details.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;

use crate::i18n::{f, t};
use crate::model::Hour;
use crate::time::{self, Zone};
use crate::ui::charts::{self, Kind};
use crate::ui::window::Window;
use crate::ui::{sky, today, widgets};
use crate::{units, weather};

thread_local! {
    static KIND: Cell<usize> = const { Cell::new(0) };
}

pub const HOURS: usize = 48;

pub fn tab(win: &Window) -> gtk::Widget {
    today::weather_tab(win, render)
}

/// The chart with its chips, for `hours` (the Hourly tab and a day's page).
pub fn chart_card(hours: Vec<Hour>, zone: &Zone) -> gtk::Box {
    let hours = Rc::new(hours);
    let holder = gtk::ScrolledWindow::builder().vscrollbar_policy(gtk::PolicyType::Never).hscrollbar_policy(gtk::PolicyType::Automatic).build();
    let show = {
        let (holder, hours, zone) = (holder.clone(), hours.clone(), zone.clone());
        move |k: Kind| holder.set_child(Some(&charts::hourly(hours.clone(), zone.clone(), k)))
    };
    let kinds: Vec<Kind> = Kind::all()
        .into_iter()
        .filter(|k| match k {
            Kind::Uv => hours.iter().any(|h| h.uv.is_some()),
            Kind::Humidity => hours.iter().any(|h| h.humidity.is_some()),
            Kind::Pressure => hours.iter().any(|h| h.pressure.is_some()),
            Kind::Cloud => hours.iter().any(|h| h.cloud.is_some()),
            _ => true,
        })
        .collect();
    let cur = kinds.get(KIND.with(|k| k.get())).copied().unwrap_or(Kind::Temp);
    let items: Vec<(usize, String)> = kinds.iter().enumerate().map(|(i, k)| (i, k.name().to_string())).collect();
    let kinds2 = kinds.clone();
    let s2 = show.clone();
    let chips = widgets::chips(items, Some(kinds.iter().position(|k| *k == cur).unwrap_or(0)), move |i| {
        KIND.with(|k| k.set(i));
        s2(kinds2[i]);
    });
    show(cur);
    let b = gtk::Box::new(gtk::Orientation::Vertical, 4);
    chips.set_margin_start(6);
    chips.set_margin_end(6);
    b.append(&chips);
    let c = widgets::card(&holder, false);
    c.set_margin_start(20);
    c.set_margin_end(20);
    c.set_margin_top(6);
    holder.set_margin_top(10);
    holder.set_margin_bottom(4);
    b.append(&c);
    b
}

/// One hour in the list: time, symbol, temperature, rain, wind; the rest underneath.
pub fn hour_row(cols: &today::Cols, h: &Hour, zone: &Zone, now: i64) -> gtk::Widget {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 2);
    row.add_css_class("hour-row");
    // Large text: a tighter row, and "feels 10°" on two lines. In one, the row was wider than the screen
    // and stretched every tab past its edge (German, French).
    let large = gtk::Settings::default().is_some_and(|s| s.gtk_xft_dpi() > 110_000);
    let top = gtk::Box::new(gtk::Orientation::Horizontal, if large { 6 } else { 8 });
    let label = if h.time <= now { t("Now").to_string() } else { time::clock(zone, h.time) };
    let when = gtk::Label::builder().label(label).width_chars(6).xalign(0.0).css_classes(["day-name", "numeric"]).build();
    if when.label().chars().count() > 6 {
        // "Maintenant": smaller, so its column leaves the rain and the wind on one line.
        when.add_css_class("long");
    }
    cols.add(0, &when);
    top.append(&when);
    top.append(&sky::icon(h.cond, h.day, 28));
    let mid = gtk::Box::new(gtk::Orientation::Vertical, 0);
    mid.set_hexpand(true);
    // "Partiellement nuageux" takes two lines rather than losing its end.
    mid.append(&gtk::Label::builder().label(h.cond.name()).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).lines(2).ellipsize(gtk::pango::EllipsizeMode::End).build());
    let mut bits: Vec<String> = vec![];
    if let Some(p) = h.precip_prob {
        bits.push(f("Rain {chance}", &[("chance", &units::percent(p))]));
    }
    if h.precip >= 0.05 {
        bits.push(units::precip(h.precip));
    }
    bits.push(format!("{} {}", units::wind(h.wind), h.wind_dir.map(units::compass).unwrap_or("")));
    // Rain and wind on a second line when one isn't enough: cut short, the wind was never shown.
    // A line only breaks between two of them, after the dot.
    let summary = bits.iter().map(|b| b.trim().replace(' ', "\u{a0}")).collect::<Vec<_>>().join("\u{a0}· ");
    mid.append(&gtk::Label::builder().label(summary).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).lines(3).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["tile-sub"]).build());
    // From 1.5 times the text on, the weather gets the whole width under the hour: beside it, "Nuageux" was cut to "Nua…".
    let below = gtk::Settings::default().is_some_and(|s| s.gtk_xft_dpi() > 144_000);
    if below {
        top.append(&gtk::Box::builder().hexpand(true).build());
    } else {
        top.append(&mid);
    }
    let temps = gtk::Box::new(gtk::Orientation::Vertical, 0);
    temps.append(&gtk::Label::builder().label(units::temp(h.temp)).xalign(1.0).css_classes(["day-max"]).build());
    if let Some(fl) = h.feels {
        let feels = f("feels {temp}", &[("temp", &units::temp(fl))]);
        let feels = if large { feels.replacen(' ', "\n", 1) } else { feels };
        temps.append(&gtk::Label::builder().label(feels).xalign(1.0).justify(gtk::Justification::Right).css_classes(["tile-sub"]).build());
    }
    cols.add(1, &temps);
    top.append(&temps);
    row.append(&top);
    if below {
        row.append(&mid);
    }
    // Tap to see the rest.
    let more = gtk::Box::new(gtk::Orientation::Vertical, 2);
    more.set_margin_start(4);
    let mut lines: Vec<String> = vec![];
    if let Some(g) = h.gust {
        lines.push(f("Gusts {speed}", &[("speed", &units::wind(g))]));
    }
    if let Some(x) = h.humidity {
        lines.push(f("Humidity {value}", &[("value", &units::percent(x))]));
    }
    if let Some(x) = h.dew_point {
        lines.push(f("Dew point {temp}", &[("temp", &units::temp(x))]));
    }
    if let Some(x) = h.pressure {
        lines.push(f("Pressure {value}", &[("value", &units::pressure(x))]));
    }
    if let Some(x) = h.cloud {
        lines.push(f("Clouds {value}", &[("value", &units::percent(x))]));
    }
    if let Some(x) = h.visibility {
        lines.push(f("Visibility {value}", &[("value", &units::distance(x))]));
    }
    if let Some(x) = h.uv.filter(|u| *u >= 0.5) {
        lines.push(f("UV {uv} ({level})", &[("uv", &x.round()), ("level", &units::uv_level(x))]));
    }
    more.append(&gtk::Label::builder().label(lines.join(" · ")).xalign(0.0).wrap(true).css_classes(["tile-sub"]).build());
    let rev = gtk::Revealer::builder().child(&more).reveal_child(false).build();
    row.append(&rev);
    let b = widgets::row_button(&row, move || rev.set_reveal_child(!rev.reveals_child()));
    b.upcast()
}

fn render(win: &Window, body: &gtk::Box) {
    let Some((place, fc)) = today::placeholder(win, body) else { return };
    let now = time::now();
    let zone = weather::zone(&place);
    let hours: Vec<Hour> = fc.hours_from(now).iter().take(HOURS).cloned().collect();
    if hours.is_empty() {
        body.append(&widgets::empty("weather-overcast-symbolic", t("No hourly forecast"), Some(t("Refresh to get a new forecast."))));
        return;
    }
    body.append(&chart_card(hours.clone(), &zone));
    let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let mut last_day = zone.day_start(now);
    let cols = today::Cols::new(2);
    for h in &hours {
        let d = zone.day_start(h.time);
        if d != last_day {
            last_day = d;
            list.append(&gtk::Label::builder().label(time::day_name(&zone, d, now)).xalign(0.0).css_classes(["list-day"]).build());
        }
        list.append(&hour_row(&cols, h, &zone, now));
    }
    let c = widgets::card(&list, false);
    c.set_margin_start(20);
    c.set_margin_end(20);
    c.set_margin_top(12);
    body.append(&c);
}

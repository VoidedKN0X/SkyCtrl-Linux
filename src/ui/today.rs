// SPDX-License-Identifier: GPL-3.0-only
//! Today: warnings, the current weather on its animated sky, the next two hours, the next 24 hours,
//! the week, the details (wind, humidity, UV, pressure, visibility, clouds, rain), air quality and
//! pollen, and the sun and moon.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use crate::astro;
use crate::data::{places, prefs};
use crate::i18n::{f, t};
use crate::model::Forecast;
use crate::time::{self, Zone};
use crate::ui::{charts, home, sky, widgets};
use crate::ui::window::Window;
use crate::{units, weather};

/// Rebuilds a weather tab's body whenever the place, its forecast or the settings change.
pub fn weather_tab(win: &Window, render: impl Fn(&Window, &gtk::Box) + 'static) -> gtk::Widget {
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    outer.append(&home::weather_header(win));
    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.set_margin_bottom(widgets::BOTTOM_CLEARANCE);
    let sc = widgets::scroll(&body);
    outer.append(&sc);
    scroll_hook(&sc);
    let last = Rc::new(RefCell::new(String::new()));
    let render = Rc::new(render);
    let redo = {
        let (w, b, last, render) = (win.clone(), body.clone(), last.clone(), render.clone());
        move |force: bool| {
            let key = match places::selected() {
                Some(p) => {
                    let s = weather::state(&p.id);
                    let fetched = s.forecast.as_ref().map(|f| f.fetched).unwrap_or(0);
                    format!("{}|{}|{}|{}|{}", p.id, p.title(), fetched, s.error.is_some() && s.forecast.is_none(), serde_json::to_string(&prefs::load()).unwrap_or_default())
                }
                None => "none".into(),
            };
            if !force && *last.borrow() == key {
                return;
            }
            last.replace(key);
            widgets::clear(&b);
            render(&w, &b);
        }
    };
    redo(true);
    // Test hook: SKYCTRL_REBUILD=<s> builds the tab again every <s> seconds (memory checks).
    if let Some(secs) = hook!("SKYCTRL_REBUILD").ok().and_then(|v| v.parse::<u32>().ok()) {
        let r = redo.clone();
        gtk::glib::timeout_add_seconds_local(secs, move || {
            r(true);
            gtk::glib::ControlFlow::Continue
        });
    }
    let r = redo.clone();
    places::watch(&body, move || r(false));
    let r = redo.clone();
    weather::watch(&body, move |_| r(false));
    let r = redo.clone();
    prefs::watch(&body, move |_| r(false));
    // The theme's colours are drawn into the charts. (The style manager outlives the tab: it only
    // reaches the tab through a slot emptied when the tab closes.)
    let slot = widgets::release_when_closed(body.upcast_ref(), Rc::new(redo.clone()) as Rc<dyn Fn(bool)>);
    adw::StyleManager::default().connect_dark_notify(move |_| {
        let r = slot.borrow().clone();
        if let Some(r) = r {
            r(true);
        }
    });
    outer.upcast()
}

pub fn tab(win: &Window) -> gtk::Widget {
    weather_tab(win, render)
}

/// For checking screens on a device: SKYCTRL_SCROLL=0,900,1800 scrolls the tabs to those positions,
/// one every 4 seconds, starting 4 seconds after the start (screens can't be scrolled by script).
pub fn scroll_hook(sc: &gtk::ScrolledWindow) {
    let Ok(v) = hook!("SKYCTRL_SCROLL") else { return };
    for (i, y) in v.split(',').filter_map(|x| x.trim().parse::<f64>().ok()).enumerate() {
        let sc = sc.clone();
        gtk::glib::timeout_add_local_once(std::time::Duration::from_secs(4 + 4 * i as u64), move || sc.vadjustment().set_value(y));
    }
}

/// What the weather tabs show when there's nothing to show yet.
pub fn placeholder(win: &Window, body: &gtk::Box) -> Option<(places::Place, Rc<Forecast>)> {
    let Some(place) = places::selected() else {
        if let Some(why) = crate::ui::places::why_missing() {
            let s = crate::ui::places::missing_page(win, why);
            s.set_vexpand(true);
            body.append(&s);
            return None;
        }
        let w = win.clone();
        let s = widgets::empty_with_button("mark-location-symbolic", t("No places yet"), Some(t("Search for a city to see its weather, or let SkyCtrl use where you are in Places.")), t("Add a place"), move || crate::ui::places::open_search(&w));
        s.set_vexpand(true);
        body.append(&s);
        return None;
    };
    let st = weather::state(&place.id);
    match (st.forecast, st.error) {
        (Some(fc), _) => Some((place, fc)),
        (None, Some(e)) => {
            let w = win.clone();
            let s = widgets::empty_with_button("network-offline-symbolic", t("No forecast"), Some(&e), t("Try again"), move || home::refresh_selected(&w, true));
            body.append(&s);
            None
        }
        (None, None) => {
            body.append(&widgets::loading());
            None
        }
    }
}

/// A Ctrl card with a small label on top.
pub fn section(title: &str, child: &impl IsA<gtk::Widget>) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let l = widgets::label(title);
    b.append(&l);
    b.append(child);
    let c = widgets::card(&b, true);
    c.set_margin_start(20);
    c.set_margin_end(20);
    c.set_margin_top(12);
    c
}

fn render(win: &Window, body: &gtk::Box) {
    let Some((place, fc)) = placeholder(win, body) else { return };
    let now = time::now();
    let zone = weather::zone(&place);

    // Warnings first (SKYCTRL_FAKE_ALERT=1 adds a made-up one, for testing).
    let fake = if hook!("SKYCTRL_FAKE_ALERT").is_ok() { Some(crate::notify::fake_alert()) } else { None };
    let mut alerts = fc.active_alerts(now);
    if let Some(fake) = &fake {
        alerts.insert(0, fake);
    }
    for a in alerts.iter().take(2) {
        body.append(&alert_banner(win, a, &zone));
    }
    if alerts.len() > 2 {
        let w = win.clone();
        let more = widgets::secondary(&crate::i18n::p("{n} more warning", "{n} more warnings", alerts.len() as i64 - 2, &[]), Some("weather-severe-alert-symbolic"), move |_| crate::ui::alerts::open(&w));
        more.set_margin_start(20);
        more.set_margin_end(20);
        more.set_margin_top(8);
        body.append(&more);
    }

    body.append(&hero(&fc, now));

    if !fc.minutely.is_empty() {
        body.append(&nowcast(&fc, now, &zone));
    }
    // (An old saved forecast has none left: an empty card and "0-day forecast" said nothing.)
    if !fc.hours_from(now).is_empty() {
        body.append(&next_hours(win, &fc, now, &zone));
    }
    if !fc.days_from(now).is_empty() {
        body.append(&week(win, &fc, now, &zone));
    } else {
        let w = win.clone();
        body.append(&widgets::empty_with_button("x-office-calendar-symbolic", t("No daily forecast"), Some(t("Refresh to get a new forecast.")), t("Try again"), move || home::refresh_selected(&w, true)));
    }
    body.append(&details(&fc, now));
    if let Some(air) = fc.air.as_ref().filter(|_| prefs::load().air_quality) {
        body.append(&air_card(win, air));
    }
    body.append(&sun_moon(&fc, now, &zone));
    body.append(&credits(win, &fc));
}

pub fn level_class(level: u8) -> &'static str {
    match level {
        4 => "level-red",
        3 => "level-orange",
        _ => "level-yellow",
    }
}

pub fn level_title(level: u8) -> &'static str {
    match level {
        4 => t("Red warning"),
        3 => t("Orange warning"),
        _ => t("Yellow warning"),
    }
}

fn alert_banner(win: &Window, a: &crate::model::Alert, zone: &Zone) -> gtk::Widget {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let icon = gtk::Image::builder().icon_name("weather-severe-alert-symbolic").pixel_size(22).css_classes(["alert-icon"]).build();
    row.append(&icon);
    let texts = gtk::Box::new(gtk::Orientation::Vertical, 2);
    texts.set_hexpand(true);
    let title = if a.event.is_empty() { a.headline.clone() } else { a.event.clone() };
    texts.append(&gtk::Label::builder().label(format!("{}: {}", level_title(a.level), title)).xalign(0.0).wrap(true).css_classes(["alert-title"]).build());
    let when = if a.onset > time::now() {
        f("From {from} to {to}", &[("from", &time::date_time(zone, a.onset)), ("to", &time::date_time(zone, a.expires))])
    } else {
        f("Until {to}", &[("to", &time::date_time(zone, a.expires))])
    };
    texts.append(&gtk::Label::builder().label(when).xalign(0.0).wrap(true).css_classes(["alert-sub"]).build());
    row.append(&texts);
    row.append(&gtk::Image::from_icon_name("go-next-symbolic"));
    let w = win.clone();
    let b = widgets::row_button(&row, move || crate::ui::alerts::open(&w));
    b.add_css_class("alert-banner");
    b.add_css_class(level_class(a.level));
    b.set_margin_start(20);
    b.set_margin_end(20);
    b.set_margin_top(8);
    b.upcast()
}

/// The current weather on its sky.
fn hero(fc: &Forecast, now: i64) -> gtk::Widget {
    let c = &fc.current;
    // The texts lie over the sky in the same cell of a grid, so the card grows with large text. (An overlay gives them
    // the height they need at their narrowest, and the last line fell off the card.)
    let cell = gtk::Grid::new();
    let bg = sky::background(c.cond, c.day);
    bg.set_size_request(-1, 236);
    cell.attach(&bg, 0, 0, 1, 1);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 2);
    content.set_margin_start(22);
    content.set_margin_end(18);
    content.set_margin_top(18);
    content.set_margin_bottom(18);
    content.set_valign(gtk::Align::Fill);
    let top = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    let left = gtk::Box::new(gtk::Orientation::Vertical, 0);
    left.set_hexpand(true);
    let temp = gtk::Label::builder().label(units::temp(c.temp)).xalign(0.0).css_classes(["hero-temp"]).build();
    // (The big number grows with the text size up to 1.3 times: "-23°" and the drawing next to it still fit then.)
    let grown = gtk::Settings::default().map_or(98304, |s| s.gtk_xft_dpi()) as f64 / 98304.0;
    if grown > 1.3 {
        let a = gtk::pango::AttrList::new();
        a.insert(gtk::pango::AttrFloat::new_scale(1.3 / grown));
        temp.set_attributes(Some(&a));
    }
    left.append(&temp);
    left.append(&gtk::Label::builder().label(c.cond.name()).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).css_classes(["hero-cond"]).build());
    // The texts lie over the moving sky and have a soft shadow: kept as textures (flat.rs), they
    // aren't laid out and shadowed again for every frame of the sky, only blended over it.
    top.append(&crate::ui::flat::Flat::new(&left));
    let art = sky::hero_art(c.cond, c.day, 104, Some(&bg));
    top.append(&art);
    content.append(&top);
    let spacer = gtk::Box::builder().vexpand(true).build();
    content.append(&spacer);
    let lines = gtk::Box::new(gtk::Orientation::Vertical, 2);
    lines.append(&gtk::Label::builder().label(f("Feels like {temp}", &[("temp", &units::temp(c.feels))])).xalign(0.0).css_classes(["hero-line"]).build());
    if let Some(d) = fc.today(now) {
        let mut s = f("High {max} · Low {min}", &[("max", &units::temp(d.max)), ("min", &units::temp(d.min))]);
        if let Some(p) = d.precip_prob.filter(|p| *p >= 10.0) {
            s.push_str(&format!(" · {} {}", t("Rain"), units::percent(p)));
        }
        lines.append(&gtk::Label::builder().label(s).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).css_classes(["hero-line"]).build());
    }
    content.append(&crate::ui::flat::Flat::new(&lines));
    cell.attach(&content, 0, 0, 1, 1);
    let frame = gtk::Box::new(gtk::Orientation::Vertical, 0);
    frame.add_css_class("hero-sky");
    frame.set_overflow(gtk::Overflow::Hidden);
    frame.append(&cell);
    frame.set_margin_start(20);
    frame.set_margin_end(20);
    frame.set_margin_top(10);
    frame.update_property(&[gtk::accessible::Property::Label(&format!("{} {}", units::temp(c.temp), c.cond.name()))]);
    frame.upcast()
}


fn nowcast(fc: &Forecast, now: i64, zone: &Zone) -> gtk::Widget {
    let mins: Vec<crate::model::Minute> = fc.minutely.iter().filter(|m| m.time + 900 > now).take(8).cloned().collect();
    let b = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let total: f64 = mins.iter().map(|m| m.precip).sum();
    let wet_now = mins.first().is_some_and(|m| m.precip >= 0.1);
    let summary = if total < 0.1 {
        t("No rain expected in the next 2 hours").to_string()
    } else if wet_now {
        match mins.iter().find(|m| m.precip < 0.1) {
            Some(m) => f("Rain stopping around {time}", &[("time", &time::clock(zone, m.time))]),
            None => f("Rain for the next 2 hours ({amount})", &[("amount", &units::precip(total))]),
        }
    } else {
        crate::notify::rain_soon(fc, now, zone).unwrap_or_else(|| t("Some rain in the next 2 hours").into())
    };
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    row.append(&gtk::Image::builder().icon_name(if total < 0.1 { "weather-clear-symbolic" } else { "weather-showers-symbolic" }).css_classes(["accent-icon"]).build());
    row.append(&gtk::Label::builder().label(summary).xalign(0.0).wrap(true).hexpand(true).build());
    b.append(&row);
    if total >= 0.1 {
        b.append(&charts::nowcast(mins, zone.clone()));
    }
    section(t("Next 2 hours"), &b).upcast()
}

fn next_hours(win: &Window, fc: &Forecast, now: i64, zone: &Zone) -> gtk::Widget {
    // (Large text: the temperatures touched each other.)
    let large = gtk::Settings::default().is_some_and(|s| s.gtk_xft_dpi() > 150_000);
    let strip = gtk::Box::new(gtk::Orientation::Horizontal, if large { 12 } else { 0 });
    for h in fc.hours_from(now).iter().take(25) {
        let col = gtk::Box::new(gtk::Orientation::Vertical, 4);
        col.set_size_request(54, -1);
        let label = if h.time <= now { t("Now").to_string() } else { time::hour(zone, h.time) };
        col.append(&gtk::Label::builder().label(label).css_classes(["hour-label"]).build());
        col.append(&sky::icon(h.cond, h.day, 30));
        col.append(&gtk::Label::builder().label(units::temp(h.temp)).css_classes(["hour-temp"]).build());
        let pp = h.precip_prob.filter(|p| *p >= 10.0).map(units::percent).unwrap_or_default();
        col.append(&gtk::Label::builder().label(pp).css_classes(["hour-rain"]).build());
        strip.append(&col);
    }
    let sc = gtk::ScrolledWindow::builder().vscrollbar_policy(gtk::PolicyType::Never).hscrollbar_policy(gtk::PolicyType::Automatic).propagate_natural_height(true).child(&strip).build();
    let b = gtk::Box::new(gtk::Orientation::Vertical, 6);
    b.append(&sc);
    let w = win.clone();
    let more = widgets::link_button(t("Hourly charts"), move || w.select_tab("hourly"));
    b.append(&more);
    section(t("Next 24 hours"), &b).upcast()
}

/// The columns of a list of days or hours, equally wide in every row: a long name ("Donnerstag",
/// "Maintenant") would otherwise push the rest of its own row aside.
#[derive(Clone)]
pub struct Cols(Vec<gtk::SizeGroup>);

impl Cols {
    pub fn new(n: usize) -> Self {
        Self((0..n).map(|_| gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal)).collect())
    }

    /// The next cell of a row belongs to column `i`.
    pub fn add(&self, i: usize, cell: &impl IsA<gtk::Widget>) {
        if let Some(g) = self.0.get(i) {
            g.add_widget(cell);
        }
    }
}

/// One row of the daily list: day, symbol, rain chance, low, range bar, high.
#[allow(clippy::too_many_arguments)]
pub fn day_row(cols: &Cols, win: &Window, d: &crate::model::Day, index: usize, all_lo: f64, all_hi: f64, now_temp: Option<f64>, zone: &Zone, now: i64) -> gtk::Widget {
    let large = gtk::Settings::default().is_some_and(|s| s.gtk_xft_dpi() > 150_000);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, if large { 3 } else { 6 });
    row.add_css_class("day-row");
    let name = time::day_name(zone, d.time, now);
    // Large text: the day above the rest. Beside it, "Thursday" was cut to "Thurs…" and the bar had no room.
    let names = gtk::Box::new(if large { gtk::Orientation::Horizontal } else { gtk::Orientation::Vertical }, 0);
    names.set_size_request(78, -1);
    names.append(&gtk::Label::builder().label(&name).xalign(0.0).hexpand(large).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["day-name"]).build());
    names.append(&gtk::Label::builder().label(time::date_short(zone, d.time + 12 * 3600)).xalign(0.0).css_classes(["day-date"]).build());
    let whole = gtk::Box::new(gtk::Orientation::Vertical, 0);
    if large {
        whole.add_css_class("day-row");
        row.remove_css_class("day-row");
        whole.append(&names);
    } else {
        cols.add(0, &names);
        row.append(&names);
    }
    row.append(&sky::icon(d.cond, true, 30));
    let pp = gtk::Label::builder().label(d.precip_prob.filter(|p| *p >= 10.0).map(units::percent).unwrap_or_default()).css_classes(["hour-rain"]).width_chars(3).xalign(1.0).build();
    cols.add(1, &pp);
    row.append(&pp);
    let min = gtk::Label::builder().label(units::temp(d.min)).css_classes(["day-min"]).width_chars(3).xalign(1.0).build();
    cols.add(2, &min);
    row.append(&min);
    row.append(&charts::range_bar(d.min, d.max, all_lo, all_hi, now_temp));
    let max = gtk::Label::builder().label(units::temp(d.max)).css_classes(["day-max"]).width_chars(3).xalign(0.0).build();
    cols.add(3, &max);
    row.append(&max);
    whole.append(&row);
    whole.update_property(&[gtk::accessible::Property::Label(&format!("{name}: {}, {} / {}", d.cond.name(), units::temp(d.max), units::temp(d.min)))]);
    let w = win.clone();
    widgets::row_button(&whole, move || crate::ui::daily::open_day(&w, index)).upcast()
}

fn week(win: &Window, fc: &Forecast, now: i64, zone: &Zone) -> gtk::Widget {
    let days: Vec<&crate::model::Day> = fc.days_from(now).iter().take(7).collect();
    let all_lo = days.iter().map(|d| d.min).fold(f64::MAX, f64::min);
    let all_hi = days.iter().map(|d| d.max).fold(f64::MIN, f64::max);
    let b = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let cols = Cols::new(4);
    for (i, d) in days.iter().enumerate() {
        let cur = if i == 0 { Some(fc.current.temp) } else { None };
        b.append(&day_row(&cols, win, d, i, all_lo, all_hi, cur, zone, now));
    }
    let n = fc.days_from(now).len();
    let w = win.clone();
    b.append(&widgets::link_button(&f("{n}-day forecast", &[("n", &n)]), move || w.select_tab("daily")));
    section(t("This week"), &b).upcast()
}

/// A tile of the details grid: icon and name, value, a line under it, optional extra widget.
pub fn tile(icon: &str, title: &str, value: &str, sub: &str, extra: Option<gtk::Widget>) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    head.append(&gtk::Image::builder().icon_name(icon).pixel_size(14).css_classes(["muted"]).build());
    head.append(&gtk::Label::builder().label(title).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).css_classes(["ctrl-label"]).build());
    b.append(&head);
    let vrow = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    // Next to a drawing (the wind arrow) the value is a size smaller, so "25 km/h" fits a half-width tile.
    let class = if extra.is_some() { "tile-value-small" } else { "tile-value" };
    // Long words ("24 · Redelijk") wrap onto a second line instead of being cut off.
    let vl = gtk::Label::builder().label(value).xalign(0.0).hexpand(true).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).css_classes([class]).build();
    // (A word that alone is wider than the tile gets smaller letters: "Niedri-g" at a large text size. Two tiles stand side by side.)
    let beside = if extra.is_some() { 42 } else { 0 };
    crate::ui::fit::when_sized(&vl, move |l, width| widgets::word_fits(l, (width.min(640) - 50) / 2 - 32 - beside));
    vrow.append(&vl);
    if let Some(e) = extra {
        vrow.append(&e);
    }
    b.append(&vrow);
    if !sub.is_empty() {
        // Long words ("Wahrscheinlichkeit" at large text) break instead of widening the tile.
        b.append(&gtk::Label::builder().label(sub).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).css_classes(["tile-sub"]).build());
    }
    let c = widgets::card(&b, true);
    c.set_hexpand(true);
    c.add_css_class("tile");
    c
}

fn details(fc: &Forecast, now: i64) -> gtk::Widget {
    let c = &fc.current;
    let today = fc.today(now);
    let mut tiles: Vec<gtk::Box> = vec![];
    let wind_sub = match (c.wind_dir, c.gust) {
        (Some(d), Some(g)) => f("From {dir} · gusts {speed}", &[("dir", &units::compass(d)), ("speed", &units::wind(g))]),
        (Some(d), None) => f("From {dir}", &[("dir", &units::compass(d))]),
        (None, Some(g)) => f("Gusts {speed}", &[("speed", &units::wind(g))]),
        _ => String::new(),
    };
    tiles.push(tile("weather-windy-symbolic", t("Wind"), &units::wind(c.wind), &wind_sub, c.wind_dir.map(|d| charts::wind_arrow(d, 34).upcast())));
    if let Some(h) = c.humidity {
        let sub = c.dew_point.map(|d| f("Dew point {temp}", &[("temp", &units::temp(d))])).unwrap_or_default();
        tiles.push(tile("sky-humidity-symbolic", t("Humidity"), &units::percent(h), &sub, None));
    }
    let uv_now = c.uv.or_else(|| fc.hours_from(now).first().and_then(|h| h.uv));
    if let Some(uv) = uv_now {
        let max = today.and_then(|d| d.uv).map(|m| f("Today's highest {uv}", &[("uv", &m.round())])).unwrap_or_default();
        let b = tile("weather-clear-symbolic", t("UV index"), &format!("{} · {}", uv.round(), units::uv_level(uv)), &max, None);
        b.first_child().and_downcast::<gtk::Box>().map(|inner| inner.append(&charts::level_bar(uv / 11.0, charts::uv_colour(uv))));
        tiles.push(b);
    }
    if let Some(p) = c.pressure {
        let trend = fc.hours_from(now).get(3).and_then(|h| h.pressure).map(|later| {
            if later - p > 1.0 {
                t("Rising")
            } else if p - later > 1.0 {
                t("Falling")
            } else {
                t("Steady")
            }
        });
        tiles.push(tile("sky-gauge-symbolic", t("Pressure"), &units::pressure(p), trend.unwrap_or(""), None));
    }
    if let Some(v) = c.visibility {
        let sub = if v < 1000.0 { t("Fog") } else if v < 5000.0 { t("Hazy") } else if v >= 20000.0 { t("Very clear") } else { t("Clear") };
        tiles.push(tile("view-reveal-symbolic", t("Visibility"), &units::distance(v), sub, None));
    }
    if let Some(cl) = c.cloud {
        tiles.push(tile("weather-overcast-symbolic", t("Cloud cover"), &units::percent(cl), "", None));
    }
    if let Some(d) = today {
        let sub = d.precip_prob.map(|p| f("Chance {chance}", &[("chance", &units::percent(p))])).unwrap_or_default();
        tiles.push(tile("weather-showers-symbolic", t("Precipitation today"), &units::precip(d.precip), &sub, None));
    }
    tiles.push(tile("sky-thermometer-symbolic", t("Feels like"), &units::temp(c.feels), &f("Actual {temp}", &[("temp", &units::temp(c.temp))]), None));
    let grid = gtk::Grid::builder().column_spacing(10).row_spacing(10).column_homogeneous(true).margin_start(20).margin_end(20).margin_top(12).build();
    for (i, t) in tiles.into_iter().enumerate() {
        grid.attach(&t, (i % 2) as i32, (i / 2) as i32, 1, 1);
    }
    grid.upcast()
}

fn air_card(win: &Window, air: &crate::model::Air) -> gtk::Widget {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 8);
    if let Some(v) = air.eu_aqi {
        let (word, band) = units::eaqi_level(v);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        row.append(&gtk::Label::builder().label(format!("{}", v.round())).css_classes(["tile-value"]).build());
        row.append(&gtk::Label::builder().label(word).xalign(0.0).hexpand(true).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).css_classes(["aqi-word"]).build());
        b.append(&row);
        b.append(&charts::level_bar(v / 100.0, charts::aqi_colour(band)));
    } else if let Some(v) = air.us_aqi {
        let (word, band) = units::usaqi_level(v);
        b.append(&gtk::Label::builder().label(format!("{} · {}", v.round(), word)).xalign(0.0).wrap(true).css_classes(["tile-value"]).build());
        b.append(&charts::level_bar(v / 300.0, charts::aqi_colour(band)));
    }
    let mut parts: Vec<String> = vec![];
    for (name, v) in [("PM2.5", air.pm2_5), ("PM10", air.pm10), ("O₃", air.o3), ("NO₂", air.no2)] {
        if let Some(v) = v {
            parts.push(format!("{name} {}", v.round()));
        }
    }
    if !parts.is_empty() {
        b.append(&gtk::Label::builder().label(format!("{} µg/m³", parts.join(" · "))).xalign(0.0).wrap(true).css_classes(["tile-sub"]).build());
    }
    let pollen: Vec<String> = air.pollen.iter().filter(|(_, v)| *v >= 1.0).map(|(k, v)| format!("{} {}", units::pollen_name(k), units::pollen_level(k, *v).0.to_lowercase())).collect();
    if !air.pollen.is_empty() {
        let text = if pollen.is_empty() { t("Pollen: none to speak of").to_string() } else { f("Pollen: {list}", &[("list", &pollen.join(", "))]) };
        b.append(&gtk::Label::builder().label(text).xalign(0.0).wrap(true).css_classes(["tile-sub"]).build());
    }
    let w = win.clone();
    b.append(&widgets::link_button(t("Air quality and pollen"), move || crate::ui::air::open(&w)));
    section(t("Air quality"), &b).upcast()
}

/// Sunrise and sunset (with the sun's arc) and the moon, for the day holding `day_t`.
pub fn sun_moon_box(lat: f64, lon: f64, day_t: i64, now: i64, zone: &Zone) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let midnight = zone.day_start(day_t);
    match astro::sun(midnight + 12 * 3600, lat, lon) {
        astro::SunDay::RiseSet { rise, set, .. } => {
            b.append(&charts::sun_arc(rise, set, now));
            // Under each other at the largest text: "Sonnenaufgang" next to "Sonnenuntergang" was wider than the screen.
            let large = gtk::Settings::default().is_some_and(|s| s.gtk_xft_dpi() > 150_000);
            let row = gtk::Box::builder().homogeneous(true).orientation(if large { gtk::Orientation::Vertical } else { gtk::Orientation::Horizontal }).spacing(if large { 8 } else { 0 }).build();
            for (icon, label, value) in [("daytime-sunrise-symbolic", t("Sunrise"), time::clock(zone, rise)), ("daytime-sunset-symbolic", t("Sunset"), time::clock(zone, set))] {
                let c = gtk::Box::new(gtk::Orientation::Vertical, 2);
                let h = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                h.append(&gtk::Image::builder().icon_name(icon).pixel_size(14).css_classes(["muted"]).build());
                h.append(&gtk::Label::builder().label(label).xalign(0.0).wrap(true).css_classes(["ctrl-label"]).build());
                c.append(&h);
                c.append(&gtk::Label::builder().label(value).xalign(0.0).css_classes(["tile-value-small"]).build());
                row.append(&c);
            }
            b.append(&row);
            b.append(&gtk::Label::builder().label(f("Daylight {length}", &[("length", &time::duration(set - rise))])).xalign(0.0).css_classes(["tile-sub"]).build());
        }
        astro::SunDay::AlwaysUp => b.append(&gtk::Label::builder().label(t("The sun doesn't set today")).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).build()),
        astro::SunDay::AlwaysDown => b.append(&gtk::Label::builder().label(t("The sun doesn't rise today")).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).build()),
    }
    b.append(&widgets::divider_plain());
    let (illum, phase) = astro::moon_phase(if zone.day_start(now) == midnight { now } else { midnight + 21 * 3600 });
    let mrow = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    mrow.append(&charts::moon(phase, 44));
    let mt = gtk::Box::new(gtk::Orientation::Vertical, 2);
    mt.set_hexpand(true);
    mt.append(&gtk::Label::builder().label(astro::phase_name(phase)).xalign(0.0).wrap(true).css_classes(["tile-value-small"]).build());
    mt.append(&gtk::Label::builder().label(f("{percent} lit", &[("percent", &units::percent(illum * 100.0))])).xalign(0.0).css_classes(["tile-sub"]).build());
    mrow.append(&mt);
    let (mr, ms) = astro::moon_times(midnight, lat, lon);
    // Rise and set under the phase (side by side they don't fit a phone in every language).
    let times = format!(
        "{} · {}",
        f("Moonrise {time}", &[("time", &mr.map(|x| time::clock(zone, x)).unwrap_or_else(|| "–".into()))]),
        f("Moonset {time}", &[("time", &ms.map(|x| time::clock(zone, x)).unwrap_or_else(|| "–".into()))])
    );
    mt.append(&gtk::Label::builder().label(times).xalign(0.0).wrap(true).css_classes(["tile-sub"]).build());
    b.append(&mrow);
    b
}

fn sun_moon(fc: &Forecast, now: i64, zone: &Zone) -> gtk::Widget {
    section(t("Sun and moon"), &sun_moon_box(fc.lat, fc.lon, now, now, zone)).upcast()
}

fn credits(win: &Window, fc: &Forecast) -> gtk::Widget {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 2);
    b.set_margin_start(36);
    b.set_margin_end(36);
    b.set_margin_top(16);
    let main = if fc.source == "met" { t("Weather data: MET Norway (CC BY 4.0); next 2 hours: Open-Meteo.com (CC BY 4.0)") } else { t("Weather data: Open-Meteo.com (CC BY 4.0)") };
    b.append(&widgets::text(main, &["caption", "dim-label"]));
    if fc.air.is_some() {
        b.append(&widgets::text(t("Air quality and pollen: CAMS through Open-Meteo.com"), &["caption", "dim-label"]));
    }
    if prefs::load().alerts_shown {
        b.append(&widgets::text(t("Warnings: MeteoAlarm (meteoalarm.org) from the national weather services"), &["caption", "dim-label"]));
    }
    let _ = win;
    b.upcast()
}

// SPDX-License-Identifier: GPL-3.0-only
//! Daily: up to 16 days (about 10 with MET Norway), each with its range bar; tap a day for its page:
//! the day's summary, details, its hours, sun and moon, and air quality.

use adw::prelude::*;

use crate::data::places;
use crate::i18n::{f, t};
use crate::model::Hour;
use crate::time;
use crate::ui::window::Window;
use crate::ui::{charts, hourly, sky, today, widgets};
use crate::{units, weather};

pub fn tab(win: &Window) -> gtk::Widget {
    today::weather_tab(win, render)
}

fn render(win: &Window, body: &gtk::Box) {
    let Some((place, fc)) = today::placeholder(win, body) else { return };
    let now = time::now();
    let zone = weather::zone(&place);
    let days = fc.days_from(now);
    if days.is_empty() {
        body.append(&widgets::empty("x-office-calendar-symbolic", t("No daily forecast"), Some(t("Refresh to get a new forecast."))));
        return;
    }
    let all_lo = days.iter().map(|d| d.min).fold(f64::MAX, f64::min);
    let all_hi = days.iter().map(|d| d.max).fold(f64::MIN, f64::max);
    let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let cols = today::Cols::new(4);
    for (i, d) in days.iter().enumerate() {
        let cur = if i == 0 { Some(fc.current.temp) } else { None };
        list.append(&today::day_row(&cols, win, d, i, all_lo, all_hi, cur, &zone, now));
    }
    body.append(&gtk::Label::builder().label(f("{n} days", &[("n", &days.len())])).xalign(0.0).css_classes(["ctrl-label", "group-title"]).build());
    let c = widgets::card(&list, false);
    c.set_margin_start(20);
    c.set_margin_end(20);
    body.append(&c);
}

/// The page of one day (`index` days from today).
pub fn open_day(win: &Window, index: usize) {
    let Some(place) = places::selected() else { return };
    let Some(fc) = weather::forecast(&place.id) else { return };
    let now = time::now();
    let zone = weather::zone(&place);
    let Some(d) = fc.days_from(now).get(index).cloned() else { return };
    let body = widgets::column();
    // Summary.
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    head.append(&sky::icon(d.cond, true, 72));
    let texts = gtk::Box::new(gtk::Orientation::Vertical, 2);
    texts.set_valign(gtk::Align::Center);
    texts.append(&gtk::Label::builder().label(d.cond.name()).xalign(0.0).wrap(true).css_classes(["title-3"]).build());
    texts.append(&gtk::Label::builder().label(f("High {max} · Low {min}", &[("max", &units::temp(d.max)), ("min", &units::temp(d.min))])).xalign(0.0).wrap(true).css_classes(["tile-value-small"]).build());
    texts.append(&gtk::Label::builder().label(time::date_short(&zone, d.time + 12 * 3600)).xalign(0.0).css_classes(["tile-sub"]).build());
    head.append(&texts);
    let hc = widgets::card(&head, true);
    hc.set_margin_start(20);
    hc.set_margin_end(20);
    hc.set_margin_top(8);
    body.append(&hc);
    // Details.
    let mut tiles: Vec<gtk::Box> = vec![];
    let sub = d.precip_hours.filter(|h| *h > 0.0).map(|h| f("{n} h with rain", &[("n", &h.round())])).unwrap_or_default();
    tiles.push(today::tile("weather-showers-symbolic", t("Precipitation"), &units::precip(d.precip), &sub, None));
    if let Some(p) = d.precip_prob {
        tiles.push(today::tile("weather-showers-scattered-symbolic", t("Chance of rain"), &units::percent(p), "", None));
    }
    let wsub = match (d.wind_dir, d.gust) {
        (Some(dir), Some(g)) => f("From {dir} · gusts {speed}", &[("dir", &units::compass(dir)), ("speed", &units::wind(g))]),
        (Some(dir), None) => f("From {dir}", &[("dir", &units::compass(dir))]),
        (None, Some(g)) => f("Gusts {speed}", &[("speed", &units::wind(g))]),
        _ => String::new(),
    };
    tiles.push(today::tile("weather-windy-symbolic", t("Wind"), &units::wind(d.wind), &wsub, d.wind_dir.map(|x| charts::wind_arrow(x, 34).upcast())));
    if let Some(uv) = d.uv {
        tiles.push(today::tile("weather-clear-symbolic", t("UV index"), &format!("{} · {}", uv.round(), units::uv_level(uv)), "", None));
    }
    if let Some(air) = fc.air.as_ref() {
        if let Some((_, v)) = air.daily.iter().find(|(t, _)| *t == d.time) {
            let (word, _) = units::eaqi_level(*v);
            tiles.push(today::tile("sky-air-symbolic", t("Air quality"), &format!("{} · {}", v.round(), word), t("European AQI, worst of the day"), None));
        }
    }
    let grid = gtk::Grid::builder().column_spacing(10).row_spacing(10).column_homogeneous(true).margin_start(20).margin_end(20).margin_top(12).build();
    for (i, tl) in tiles.into_iter().enumerate() {
        grid.attach(&tl, (i % 2) as i32, (i / 2) as i32, 1, 1);
    }
    body.append(&grid);
    // Its hours.
    let hours: Vec<Hour> = fc.hourly.iter().filter(|h| zone.day_start(h.time) == d.time).cloned().collect();
    if hours.len() > 1 {
        body.append(&gtk::Label::builder().label(t("Hour by hour")).xalign(0.0).css_classes(["ctrl-label", "group-title"]).margin_top(12).build());
        body.append(&hourly::chart_card(hours.clone(), &zone));
        let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let cols = today::Cols::new(2);
        for h in &hours {
            list.append(&hourly::hour_row(&cols, h, &zone, now));
        }
        let c = widgets::card(&list, false);
        c.set_margin_start(20);
        c.set_margin_end(20);
        c.set_margin_top(12);
        body.append(&c);
    }
    body.append(&today::section(t("Sun and moon"), &today::sun_moon_box(fc.lat, fc.lon, d.time + 12 * 3600, now, &zone)));
    let title = time::day_name(&zone, d.time, now);
    let (page, _) = widgets::page(&title, &widgets::scroll(&body));
    win.push(&page);
}

// SPDX-License-Identifier: GPL-3.0-only
//! Air quality and pollen for the place on screen: the European (and US) index, each pollutant, the
//! index for the next days and hours, and pollen per plant (Europe).

use adw::prelude::*;

use crate::data::places;
use crate::i18n::{f, t};
use crate::time;
use crate::ui::window::Window;
use crate::ui::{charts, today, widgets};
use crate::{units, weather};

pub fn open(win: &Window) {
    let Some(place) = places::selected() else { return };
    let body = widgets::column();
    let zone = weather::zone(&place);
    let now = time::now();
    match weather::forecast(&place.id).and_then(|f| f.air.clone()) {
        None => {
            let sub = if crate::data::prefs::load().air_quality { t("Refresh to get it, or try again later.") } else { t("Air quality is turned off in Settings.") };
            body.append(&widgets::empty("sky-air-symbolic", t("No air quality data"), Some(sub)));
        }
        Some(air) => {
            if let Some(v) = air.eu_aqi {
                let (word, band) = units::eaqi_level(v);
                let b = gtk::Box::new(gtk::Orientation::Vertical, 8);
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
                row.append(&gtk::Label::builder().label(format!("{}", v.round())).css_classes(["hero-number"]).build());
                let tt = gtk::Box::new(gtk::Orientation::Vertical, 0);
                tt.set_valign(gtk::Align::Center);
                tt.append(&gtk::Label::builder().label(word).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).css_classes(["title-3"]).build());
                tt.append(&gtk::Label::builder().label(f("Measured for {time}", &[("time", &time::clock(&zone, air.time))])).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).css_classes(["tile-sub"]).build());
                row.append(&tt);
                b.append(&row);
                b.append(&charts::level_bar(v / 100.0, charts::aqi_colour(band)));
                b.append(&widgets::text(advice(band), &["tile-sub"]));
                body.append(&today::section(t("European air quality index"), &b));
            }
            if let Some(v) = air.us_aqi {
                let (word, band) = units::usaqi_level(v);
                let b = gtk::Box::new(gtk::Orientation::Vertical, 8);
                b.append(&gtk::Label::builder().label(format!("{} · {}", v.round(), word)).xalign(0.0).css_classes(["tile-value-small"]).build());
                b.append(&charts::level_bar(v / 300.0, charts::aqi_colour(band)));
                body.append(&today::section(t("US air quality index"), &b));
            }
            let g = widgets::Group::new(Some(t("Pollutants"))).with_footer(t("In µg/m³ near the ground, from the Copernicus Atmosphere Monitoring Service (CAMS)."));
            for (name, long, v) in [
                ("PM2.5", t("Fine particles"), air.pm2_5),
                ("PM10", t("Coarse particles"), air.pm10),
                ("O₃", t("Ozone"), air.o3),
                ("NO₂", t("Nitrogen dioxide"), air.no2),
                ("SO₂", t("Sulphur dioxide"), air.so2),
                ("CO", t("Carbon monoxide"), air.co),
            ] {
                if let Some(v) = v {
                    let r = widgets::row(&format!("{name} · {long}"), None, None);
                    r.add_suffix(&gtk::Label::builder().label(format!("{} µg/m³", v.round())).css_classes(["numeric"]).build());
                    g.add(&r);
                }
            }
            body.append(&g.root);
            if !air.pollen.is_empty() {
                let g = widgets::Group::new(Some(t("Pollen"))).with_footer(t("Grains per m³ of air, forecast by CAMS for Europe. Levels are a rough guide; people react differently."));
                for (k, v) in &air.pollen {
                    let (word, band) = units::pollen_level(k, *v);
                    let r = widgets::row(units::pollen_name(k), Some(&format!("{} · {}", word, f("{n} grains/m³", &[("n", &v.round())]))), Some("sky-pollen-symbolic"));
                    let bar = charts::level_bar(band as f64 / 4.0, charts::aqi_colour(band.saturating_sub(0).min(4)));
                    bar.set_size_request(70, -1);
                    bar.set_hexpand(false);
                    r.add_suffix(&bar);
                    g.add(&r);
                }
                body.append(&g.root);
            } else {
                body.append(&widgets::text(t("No pollen forecast for this place right now. CAMS makes one for Europe only."), &["tile-sub", "group-footer"]));
            }
            if !air.daily.is_empty() {
                let g = widgets::Group::new(Some(t("Next days")));
                for (d, v) in &air.daily {
                    let (word, band) = units::eaqi_level(*v);
                    let r = widgets::row(&time::day_name(&zone, *d, now), Some(word), None);
                    let bar = charts::level_bar(v / 100.0, charts::aqi_colour(band));
                    bar.set_size_request(90, -1);
                    bar.set_hexpand(false);
                    r.add_suffix(&gtk::Label::builder().label(format!("{}", v.round())).css_classes(["numeric"]).build());
                    r.add_suffix(&bar);
                    g.add(&r);
                }
                body.append(&g.root);
            }
            if air.hourly.len() > 1 {
                let sc = gtk::ScrolledWindow::builder().vscrollbar_policy(gtk::PolicyType::Never).hscrollbar_policy(gtk::PolicyType::Automatic).child(&charts::aqi_hours(air.hourly.iter().take(72).cloned().collect(), zone.clone())).build();
                body.append(&today::section(t("European index, hour by hour"), &sc));
            }
        }
    }
    let (page, _) = widgets::page(t("Air quality"), &widgets::scroll(&body));
    win.push(&page);
}

fn advice(band: usize) -> &'static str {
    match band {
        0 => t("The air is good. Enjoy being outside."),
        1 => t("The air is fair. Fine for being outside."),
        2 => t("Moderate. Sensitive people may want to take it easier outside."),
        3 => t("Poor. Consider less strenuous activity outside, especially if you have breathing problems."),
        4 => t("Very poor. Reduce physical activity outside."),
        _ => t("Extremely poor. Avoid physical activity outside."),
    }
}

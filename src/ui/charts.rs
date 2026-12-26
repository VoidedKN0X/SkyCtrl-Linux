// SPDX-License-Identifier: GPL-3.0-only
//! Charts drawn with cairo: the hourly chart (temperature, precipitation, wind, UV, humidity,
//! pressure, clouds) that scrolls sideways, the next two hours' rain, the temperature range bars of
//! the daily list, the sun's arc, and small level bars.

use std::f64::consts::PI;
use std::rc::Rc;

use gtk::cairo::Context;
use gtk::pango;
use gtk::prelude::*;

use crate::model::{Hour, Minute};
use crate::time::{self, Zone};
use crate::units;

pub const COL: i32 = 56;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Temp,
    Precip,
    Wind,
    Uv,
    Humidity,
    Pressure,
    Cloud,
}

impl Kind {
    pub fn all() -> [Kind; 7] {
        [Kind::Temp, Kind::Precip, Kind::Wind, Kind::Uv, Kind::Humidity, Kind::Pressure, Kind::Cloud]
    }
    pub fn name(self) -> &'static str {
        use crate::i18n::t;
        match self {
            Kind::Temp => t("Temperature"),
            Kind::Precip => t("Precipitation"),
            Kind::Wind => t("Wind"),
            Kind::Uv => t("UV index"),
            Kind::Humidity => t("Humidity"),
            Kind::Pressure => t("Pressure"),
            Kind::Cloud => t("Cloud cover"),
        }
    }
}

type C = (f64, f64, f64);

fn fg(w: &gtk::DrawingArea) -> C {
    let c = w.color();
    (c.red() as f64, c.green() as f64, c.blue() as f64)
}

fn accent() -> C {
    let p = crate::theme::palette();
    (p.accent_text.0 as f64, p.accent_text.1 as f64, p.accent_text.2 as f64)
}

/// The chance of rain as text.
fn rain_text() -> C {
    let c = crate::theme::palette().rain_text;
    (c.0 as f64, c.1 as f64, c.2 as f64)
}

const RAIN: C = (0.376, 0.647, 0.98);
const GUST: C = (0.58, 0.64, 0.72);

fn set(cr: &Context, c: C, a: f64) {
    cr.set_source_rgba(c.0, c.1, c.2, a);
}

fn layout(w: &gtk::DrawingArea, text: &str, size_pt: f64, bold: bool) -> pango::Layout {
    let l = w.create_pango_layout(Some(text));
    let mut fd = pango::FontDescription::new();
    fd.set_size((size_pt * pango::SCALE as f64) as i32);
    if bold {
        fd.set_weight(pango::Weight::Semibold);
    }
    l.set_font_description(Some(&fd));
    l
}

/// How much larger than usual this phone's text is, at most twice. The charts with words in them grow by as much:
/// at a fixed size, large hours, values and rain chances ran over each other.
fn zoom() -> f64 {
    gtk::Settings::default().map_or(1.0, |s| s.gtk_xft_dpi() as f64 / 98_304.0).clamp(1.0, 2.0)
}

/// Text centred on x, with its top at y.
fn text_c(cr: &Context, w: &gtk::DrawingArea, s: &str, x: f64, y: f64, size: f64, bold: bool, c: C, a: f64) {
    let l = layout(w, s, size, bold);
    let (tw, _) = l.pixel_size();
    set(cr, c, a);
    cr.move_to(x - tw as f64 / 2.0, y);
    pangocairo::functions::show_layout(cr, &l);
}

/// UV index colours (WHO).
pub fn uv_colour(uv: f64) -> C {
    match uv.round() as i64 {
        i64::MIN..=2 => (0.30, 0.75, 0.40),
        3..=5 => (0.98, 0.80, 0.08),
        6..=7 => (0.98, 0.55, 0.15),
        8..=10 => (0.90, 0.20, 0.25),
        _ => (0.60, 0.30, 0.85),
    }
}

/// European AQI band colours (0-5).
pub fn aqi_colour(band: usize) -> C {
    [(0.31, 0.78, 0.47), (0.55, 0.80, 0.30), (0.98, 0.80, 0.08), (0.98, 0.50, 0.15), (0.88, 0.20, 0.25), (0.55, 0.20, 0.55)][band.min(5)]
}

/// A temperature's colour (blue when cold, through green and yellow, red when hot).
pub fn temp_colour(c: f64) -> C {
    let stops: [(f64, C); 6] = [(-15.0, (0.45, 0.45, 0.95)), (0.0, (0.35, 0.70, 0.98)), (10.0, (0.35, 0.80, 0.65)), (18.0, (0.75, 0.85, 0.30)), (26.0, (0.98, 0.65, 0.20)), (35.0, (0.93, 0.27, 0.27))];
    if c <= stops[0].0 {
        return stops[0].1;
    }
    for w in stops.windows(2) {
        let ((a, ca), (b, cb)) = (w[0], w[1]);
        if c <= b {
            let f = (c - a) / (b - a);
            return (ca.0 + (cb.0 - ca.0) * f, ca.1 + (cb.1 - ca.1) * f, ca.2 + (cb.2 - ca.2) * f);
        }
    }
    stops[5].1
}

fn smooth_line(cr: &Context, pts: &[(f64, f64)]) {
    if pts.is_empty() {
        return;
    }
    cr.move_to(pts[0].0, pts[0].1);
    for i in 1..pts.len() {
        let (x0, y0) = pts[i - 1];
        let (x1, y1) = pts[i];
        let mx = (x0 + x1) / 2.0;
        cr.curve_to(mx, y0, mx, y1, x1, y1);
    }
}

/// The hourly chart: one column of COL pixels per hour, sideways scrolling, for `kind`.
pub fn hourly(hours: Rc<Vec<Hour>>, zone: Zone, kind: Kind) -> gtk::DrawingArea {
    let n = hours.len() as i32;
    // The plot, the hour labels, the rain chances and, on a line of its own, the unit.
    let height = 242;
    let z = zoom();
    let d = gtk::DrawingArea::builder().content_width(((n * COL).max(COL) as f64 * z) as i32).content_height((height as f64 * z) as i32).build();
    d.update_property(&[gtk::accessible::Property::Label(kind.name())]);
    crate::theme::redraw_on_change(&d);
    d.set_draw_func(move |w, cr, _, h| {
        let h = h as f64 / z;
        cr.scale(z, z);
        let ink = fg(w);
        let acc = accent();
        let col = COL as f64;
        let top_icons = if kind == Kind::Temp { 40.0 } else { 0.0 };
        let label_h = 18.0;
        let bottom = h - 52.0; // hour labels, the rain chance and the unit below
        let plot_top = top_icons + label_h + 6.0;
        let plot_h = bottom - plot_top - 8.0;
        // Hour and day separators.
        for (i, hr) in hours.iter().enumerate() {
            let x = i as f64 * col + col / 2.0;
            let (_, _, _, hh, _, _) = zone.parts(hr.time);
            if hh == 0 && i > 0 {
                set(cr, ink, 0.12);
                cr.set_line_width(1.0);
                cr.move_to(i as f64 * col, 4.0);
                cr.line_to(i as f64 * col, bottom);
                let _ = cr.stroke();
                text_c(cr, w, time::weekday_short(zone.parts(hr.time + 3600).5), i as f64 * col + 18.0, 0.0, 8.0 / z, true, ink, 0.55);
            }
            text_c(cr, w, &time::hour(&zone, hr.time), x, bottom + 6.0, 9.0 / z, false, ink, 0.7);
            if kind == Kind::Temp {
                // Under the day's name at midnight, not through it.
                crate::ui::sky::art_on_card(cr, hr.cond, hr.day, x - 13.0, 12.0, 26.0);
            }
            if let Some(p) = hr.precip_prob.filter(|p| *p >= 10.0 && kind != Kind::Precip) {
                text_c(cr, w, &units::percent(p), x, bottom + 22.0, 8.0 / z, false, rain_text(), 1.0);
            }
        }
        let vals: Vec<f64> = hours
            .iter()
            .map(|h| match kind {
                Kind::Temp => units::temp_value(h.temp),
                Kind::Precip => units::precip_value(h.precip),
                Kind::Wind => units::wind_value(h.wind),
                Kind::Uv => h.uv.unwrap_or(0.0),
                Kind::Humidity => h.humidity.unwrap_or(0.0),
                Kind::Pressure => h.pressure.unwrap_or(0.0),
                Kind::Cloud => h.cloud.unwrap_or(0.0),
            })
            .collect();
        if vals.is_empty() {
            return;
        }
        let second: Vec<Option<f64>> = hours
            .iter()
            .map(|h| match kind {
                Kind::Temp => h.feels.map(units::temp_value),
                Kind::Wind => h.gust.map(units::wind_value),
                Kind::Precip => h.precip_prob,
                _ => None,
            })
            .collect();
        let mut lo = vals.iter().copied().fold(f64::MAX, f64::min);
        let mut hi = vals.iter().copied().fold(f64::MIN, f64::max);
        if kind != Kind::Precip {
            for v in second.iter().flatten() {
                lo = lo.min(*v);
                hi = hi.max(*v);
            }
        }
        match kind {
            Kind::Precip => {
                lo = 0.0;
                hi = hi.max(if units::precip_unit() == "in" { 0.2 } else { 4.0 });
            }
            Kind::Uv => {
                lo = 0.0;
                hi = hi.max(8.0);
            }
            Kind::Humidity | Kind::Cloud => {
                lo = 0.0;
                hi = 100.0;
            }
            Kind::Wind => lo = 0.0,
            _ => {}
        }
        if hi - lo < 1e-6 {
            hi = lo + 1.0;
        }
        let y_of = |v: f64| plot_top + plot_h - (v - lo) / (hi - lo) * plot_h;
        let x_of = |i: usize| i as f64 * col + col / 2.0;
        match kind {
            Kind::Precip | Kind::Uv | Kind::Cloud => {
                for (i, v) in vals.iter().enumerate() {
                    let x = x_of(i);
                    let y = y_of(*v);
                    let c = match kind {
                        Kind::Uv => uv_colour(*v),
                        Kind::Cloud => (0.62, 0.66, 0.74),
                        _ => RAIN,
                    };
                    set(cr, c, 0.85);
                    let bw = col * 0.5;
                    let bh = (plot_top + plot_h - y).max(if *v > 0.0 { 2.0 } else { 0.0 });
                    rounded_top(cr, x - bw / 2.0, plot_top + plot_h - bh, bw, bh, 5.0);
                    let _ = cr.fill();
                    let label = match kind {
                        Kind::Precip if hours[i].precip >= 0.05 => units::local(format!("{:.1}", v)),
                        Kind::Precip => String::new(),
                        Kind::Uv => format!("{}", v.round()),
                        _ => units::percent(*v),
                    };
                    if !label.is_empty() {
                        text_c(cr, w, &label, x, plot_top + plot_h - bh - label_h, 8.5 / z, true, ink, 0.9);
                    }
                }
                // The chance of rain as a line over the bars, on its own 0-100 scale.
                if kind == Kind::Precip {
                    let pts: Vec<(f64, f64)> = second.iter().enumerate().filter_map(|(i, p)| p.map(|p| (x_of(i), plot_top + plot_h - p / 100.0 * plot_h))).collect();
                    set(cr, acc, 0.9);
                    cr.set_line_width(2.0);
                    smooth_line(cr, &pts);
                    let _ = cr.stroke();
                    for (i, p) in second.iter().enumerate() {
                        if let Some(p) = p.filter(|p| *p >= 10.0) {
                            text_c(cr, w, &units::percent(p), x_of(i), bottom + 22.0, 8.0 / z, false, acc, 1.0);
                        }
                    }
                }
            }
            _ => {
                // The second line (feels like, gusts) thin and dashed underneath.
                let pts2: Vec<(f64, f64)> = second.iter().enumerate().filter_map(|(i, v)| v.map(|v| (x_of(i), y_of(v)))).collect();
                if pts2.len() > 1 {
                    set(cr, if kind == Kind::Wind { GUST } else { ink }, 0.45);
                    cr.set_line_width(1.5);
                    cr.set_dash(&[4.0, 4.0], 0.0);
                    smooth_line(cr, &pts2);
                    let _ = cr.stroke();
                    cr.set_dash(&[], 0.0);
                }
                let pts: Vec<(f64, f64)> = vals.iter().enumerate().map(|(i, v)| (x_of(i), y_of(*v))).collect();
                // A soft fill under the main line.
                smooth_line(cr, &pts);
                cr.line_to(pts.last().unwrap().0, plot_top + plot_h);
                cr.line_to(pts[0].0, plot_top + plot_h);
                cr.close_path();
                let g = gtk::cairo::LinearGradient::new(0.0, plot_top, 0.0, plot_top + plot_h);
                g.add_color_stop_rgba(0.0, acc.0, acc.1, acc.2, 0.28);
                g.add_color_stop_rgba(1.0, acc.0, acc.1, acc.2, 0.0);
                let _ = cr.set_source(&g);
                let _ = cr.fill();
                set(cr, acc, 1.0);
                cr.set_line_width(2.5);
                smooth_line(cr, &pts);
                let _ = cr.stroke();
                for (i, (x, y)) in pts.iter().enumerate() {
                    set(cr, acc, 1.0);
                    cr.arc(*x, *y, 3.0, 0.0, 2.0 * PI);
                    let _ = cr.fill();
                    let label = match kind {
                        Kind::Temp => units::temp(hours[i].temp),
                        Kind::Humidity => units::percent(vals[i]),
                        Kind::Pressure => format!("{}", match crate::data::prefs::load().pressure_unit.as_str() {
                            "inhg" => units::local(format!("{:.2}", vals[i] * 0.02953)),
                            "mmhg" => format!("{:.0}", vals[i] * 0.750062),
                            _ => format!("{:.0}", vals[i]),
                        }),
                        _ => format!("{}", vals[i].round()),
                    };
                    text_c(cr, w, &label, *x, y - label_h - 2.0, 9.0 / z, true, ink, 0.95);
                    // The wind's direction as a small arrow under the line (pointing where it blows to).
                    if kind == Kind::Wind {
                        if let Some(dir) = hours[i].wind_dir {
                            arrow(cr, *x, bottom - 10.0, 6.0, dir, ink);
                        }
                    }
                }
            }
        }
        // A short note of the unit, under the rain chances (beside them it ran into the first one).
        let unit = match kind {
            Kind::Temp => (if crate::data::prefs::load().temp_unit == "f" { "°F" } else { "°C" }).to_string(),
            Kind::Precip => units::precip_unit().to_string(),
            Kind::Wind => units::wind_unit().to_string(),
            Kind::Pressure => units::pressure(1000.0).split(' ').nth(1).unwrap_or("").to_string(),
            Kind::Humidity | Kind::Cloud => "%".into(),
            Kind::Uv => String::new(),
        };
        if !unit.is_empty() {
            let l = layout(w, &unit, 8.0 / z, false);
            set(cr, ink, 0.5);
            cr.move_to(18.0, h - 13.0);
            pangocairo::functions::show_layout(cr, &l);
        }
    });
    d
}

fn rounded_top(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(h).min(w / 2.0);
    cr.new_path();
    cr.move_to(x, y + h);
    cr.line_to(x, y + r);
    cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.arc(x + w - r, y + r, r, 1.5 * PI, 2.0 * PI);
    cr.line_to(x + w, y + h);
    cr.close_path();
}

/// An arrow centred on (x, y) showing where wind from `from_deg` blows to.
pub fn arrow(cr: &Context, x: f64, y: f64, r: f64, from_deg: f64, c: C) {
    let a = (from_deg + 180.0).to_radians();
    // Screen: 0° up, clockwise.
    let (dx, dy) = (a.sin(), -a.cos());
    set(cr, c, 0.75);
    cr.set_line_width(1.6);
    cr.move_to(x - dx * r, y - dy * r);
    cr.line_to(x + dx * r, y + dy * r);
    let _ = cr.stroke();
    let (px, py) = (-dy, dx);
    cr.move_to(x + dx * r, y + dy * r);
    cr.line_to(x + dx * (r - 4.0) + px * 3.5, y + dy * (r - 4.0) + py * 3.5);
    cr.line_to(x + dx * (r - 4.0) - px * 3.5, y + dy * (r - 4.0) - py * 3.5);
    cr.close_path();
    let _ = cr.fill();
}

/// A drawn wind arrow (compass needle) of `size` pixels.
pub fn wind_arrow(from_deg: f64, size: i32) -> crate::ui::flat::Flat {
    let d = gtk::DrawingArea::builder().content_width(size).content_height(size).valign(gtk::Align::Center).build();
    d.set_draw_func(move |w, cr, width, height| {
        let ink = fg(w);
        let (cx, cy) = (width as f64 / 2.0, height as f64 / 2.0);
        let r = cx.min(cy) - 2.0;
        set(cr, ink, 0.18);
        cr.set_line_width(1.5);
        cr.arc(cx, cy, r, 0.0, 2.0 * PI);
        let _ = cr.stroke();
        arrow(cr, cx, cy, r * 0.75, from_deg, accent());
    });
    crate::ui::flat::Flat::new(&d)
}

/// The next two hours' rain: one bar per 15 minutes.
pub fn nowcast(minutes: Vec<Minute>, zone: Zone) -> crate::ui::flat::Flat {
    let z = zoom();
    let d = gtk::DrawingArea::builder().hexpand(true).content_height((96.0 * z) as i32).build();
    crate::theme::redraw_on_change(&d);
    d.set_draw_func(move |w, cr, width, h| {
        let ink = fg(w);
        let (width, h) = (width as f64 / z, h as f64 / z);
        cr.scale(z, z);
        let n = minutes.len().max(1) as f64;
        let bottom = h - 20.0;
        // Rain rate per hour: light < 2.5 mm/h, moderate < 7.6, heavy above.
        let max = 10.0f64;
        set(cr, ink, 0.1);
        cr.rectangle(0.0, bottom, width, 1.0);
        let _ = cr.fill();
        for (i, m) in minutes.iter().enumerate() {
            let rate = m.precip * 4.0;
            let bw = width / n;
            let x = i as f64 * bw;
            let bh = ((rate / max).sqrt().min(1.0) * (bottom - 6.0)).max(if m.precip > 0.0 { 3.0 } else { 0.0 });
            set(cr, RAIN, 0.9);
            rounded_top(cr, x + bw * 0.15, bottom - bh, bw * 0.7, bh, 5.0);
            let _ = cr.fill();
            if i % 2 == 0 {
                text_c(cr, w, &time::clock(&zone, m.time), x + bw / 2.0, bottom + 4.0, 8.0 / z, false, ink, 0.6);
            }
        }
    });
    crate::ui::flat::Flat::new(&d)
}

/// The temperature range bar of a day: its low to high, on the scale of the whole list.
pub fn range_bar(lo: f64, hi: f64, all_lo: f64, all_hi: f64, now: Option<f64>) -> crate::ui::flat::Flat {
    let d = gtk::DrawingArea::builder().hexpand(true).content_height(8).valign(gtk::Align::Center).build();
    d.set_draw_func(move |w, cr, width, h| {
        let ink = fg(w);
        let (width, h) = (width as f64, h as f64);
        if width < h * 2.0 {
            return;
        }
        let span = (all_hi - all_lo).max(1.0);
        let r = h / 2.0;
        set(cr, ink, 0.1);
        pill(cr, 0.0, 0.0, width, h, r);
        let _ = cr.fill();
        let x0 = (lo - all_lo) / span * width;
        let x1 = ((hi - all_lo) / span * width).max(x0 + h);
        let g = gtk::cairo::LinearGradient::new(x0, 0.0, x1, 0.0);
        let (a, b) = (temp_colour(lo), temp_colour(hi));
        g.add_color_stop_rgb(0.0, a.0, a.1, a.2);
        g.add_color_stop_rgb(1.0, b.0, b.1, b.2);
        let _ = cr.set_source(&g);
        pill(cr, x0, 0.0, x1 - x0, h, r);
        let _ = cr.fill();
        if let Some(n) = now {
            let x = ((n - all_lo) / span * width).min(width - r).max(r);
            cr.set_source_rgb(1.0, 1.0, 1.0);
            cr.arc(x, r, r + 1.0, 0.0, 2.0 * PI);
            let _ = cr.fill();
            set(cr, (0.1, 0.1, 0.1), 0.8);
            cr.arc(x, r, r - 1.5, 0.0, 2.0 * PI);
            let _ = cr.fill();
        }
    });
    crate::ui::flat::Flat::new(&d)
}

fn pill(cr: &Context, x: f64, y: f64, w: f64, _h: f64, r: f64) {
    cr.new_path();
    cr.arc(x + r, y + r, r, 0.5 * PI, 1.5 * PI);
    cr.arc(x + w - r, y + r, r, 1.5 * PI, 0.5 * PI);
    cr.close_path();
}

/// A level bar (AQI, UV, pollen): `frac` filled in `colour`.
pub fn level_bar(frac: f64, colour: C) -> crate::ui::flat::Flat {
    let d = gtk::DrawingArea::builder().hexpand(true).content_height(6).valign(gtk::Align::Center).build();
    d.set_draw_func(move |w, cr, width, h| {
        let ink = fg(w);
        let (width, h) = (width as f64, h as f64);
        set(cr, ink, 0.1);
        pill(cr, 0.0, 0.0, width, h, h / 2.0);
        let _ = cr.fill();
        set(cr, colour, 1.0);
        pill(cr, 0.0, 0.0, (width * frac.clamp(0.0, 1.0)).max(h), h, h / 2.0);
        let _ = cr.fill();
    });
    crate::ui::flat::Flat::new(&d)
}

/// The sun's path over the day, with where it is now.
pub fn sun_arc(rise: i64, set_t: i64, now: i64) -> crate::ui::flat::Flat {
    let d = gtk::DrawingArea::builder().hexpand(true).content_height(92).build();
    crate::theme::redraw_on_change(&d);
    d.set_draw_func(move |w, cr, width, h| {
        let ink = fg(w);
        let (width, h) = (width as f64, h as f64);
        let base = h - 10.0;
        let (x0, x1) = (16.0, width - 16.0);
        let cx = (x0 + x1) / 2.0;
        let rx = (x1 - x0) / 2.0;
        let ry = base - 10.0;
        set(cr, ink, 0.15);
        cr.set_line_width(1.0);
        cr.move_to(4.0, base);
        cr.line_to(width - 4.0, base);
        let _ = cr.stroke();
        cr.set_dash(&[3.0, 4.0], 0.0);
        set(cr, ink, 0.35);
        cr.set_line_width(1.5);
        cr.save().ok();
        cr.translate(cx, base);
        cr.scale(rx, ry);
        cr.arc(0.0, 0.0, 1.0, PI, 2.0 * PI);
        cr.restore().ok();
        let _ = cr.stroke();
        cr.set_dash(&[], 0.0);
        let f = if set_t > rise { (now - rise) as f64 / (set_t - rise) as f64 } else { -1.0 };
        if (0.0..=1.0).contains(&f) {
            let a = PI + f * PI;
            let (sx, sy) = (cx + a.cos() * rx, base + a.sin() * ry);
            // The part of the path already travelled.
            set(cr, (0.99, 0.72, 0.07), 0.9);
            cr.set_line_width(2.5);
            cr.save().ok();
            cr.translate(cx, base);
            cr.scale(rx, ry);
            cr.arc(0.0, 0.0, 1.0, PI, a);
            cr.restore().ok();
            let _ = cr.stroke();
            let g = gtk::cairo::RadialGradient::new(sx, sy, 0.0, sx, sy, 18.0);
            g.add_color_stop_rgba(0.0, 0.99, 0.72, 0.07, 0.5);
            g.add_color_stop_rgba(1.0, 0.99, 0.72, 0.07, 0.0);
            let _ = cr.set_source(&g);
            cr.arc(sx, sy, 18.0, 0.0, 2.0 * PI);
            let _ = cr.fill();
            cr.set_source_rgb(0.99, 0.72, 0.07);
            cr.arc(sx, sy, 7.0, 0.0, 2.0 * PI);
            let _ = cr.fill();
        }
    });
    crate::ui::flat::Flat::new(&d)
}

/// The moon in its phase, as a small picture.
pub fn moon(phase: f64, size: i32) -> crate::ui::flat::Flat {
    let d = gtk::DrawingArea::builder().content_width(size).content_height(size).valign(gtk::Align::Center).build();
    d.set_draw_func(move |w, cr, width, height| {
        let ink = fg(w);
        let r = (width.min(height) as f64) / 2.0 - 1.0;
        crate::ui::sky::moon(cr, width as f64 / 2.0, height as f64 / 2.0, r, phase, if crate::theme::palette().dark { (0.93, 0.92, 0.86) } else { crate::ui::sky::hex(crate::ui::sky::MOON_ON_LIGHT) }, ink, 0.12);
    });
    crate::ui::flat::Flat::new(&d)
}

/// The air quality index for the next hours (European AQI), bars coloured by band.
pub fn aqi_hours(values: Vec<(i64, f64)>, zone: Zone) -> gtk::DrawingArea {
    let n = values.len() as i32;
    let z = zoom();
    let d = gtk::DrawingArea::builder().content_width(((n * 28).max(28) as f64 * z) as i32).content_height((130.0 * z) as i32).build();
    d.set_draw_func(move |w, cr, _, h| {
        let ink = fg(w);
        let h = h as f64 / z;
        cr.scale(z, z);
        let bottom = h - 20.0;
        let max = values.iter().map(|(_, v)| *v).fold(60.0, f64::max);
        for (i, (t, v)) in values.iter().enumerate() {
            let x = i as f64 * 28.0;
            let bh = (v / max * (bottom - 20.0)).max(2.0);
            set(cr, aqi_colour(units::eaqi_level(*v).1), 0.9);
            rounded_top(cr, x + 6.0, bottom - bh, 16.0, bh, 4.0);
            let _ = cr.fill();
            let (_, _, _, hh, _, _) = zone.parts(*t);
            if hh % 3 == 0 {
                text_c(cr, w, &time::hour(&zone, *t), x + 14.0, bottom + 4.0, 8.0 / z, false, ink, 0.6);
            }
            if hh % 6 == 0 {
                text_c(cr, w, &format!("{}", v.round()), x + 14.0, bottom - bh - 16.0, 8.0 / z, true, ink, 0.85);
            }
        }
    });
    d
}

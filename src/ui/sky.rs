// SPDX-License-Identifier: GPL-3.0-only
//! Weather drawn in code (no image files): the condition art (sun, moon, clouds, rain, snow,
//! lightning) in any size, the moon in its phase, and the animated sky behind the current weather.
//! The animation runs (20 frames a second for rain and snow, 10 for the rest) only while it's on screen; with
//! "Animated backgrounds" off it's one still picture.

use std::cell::Cell;
use std::f64::consts::PI;
use std::rc::Rc;

use gtk::cairo::Context;
use gtk::glib;
use gtk::prelude::*;

use crate::model::Cond;

type C = (f64, f64, f64);

fn hex(h: u32) -> C {
    (((h >> 16) & 0xFF) as f64 / 255.0, ((h >> 8) & 0xFF) as f64 / 255.0, (h & 0xFF) as f64 / 255.0)
}

fn set(cr: &Context, c: C, a: f64) {
    cr.set_source_rgba(c.0, c.1, c.2, a);
}

fn frac(x: f64) -> f64 {
    x - x.floor()
}

/// A puffy cloud with its middle at (cx, cy), `w` wide.
fn cloud(cr: &Context, cx: f64, cy: f64, w: f64, c: C, a: f64) {
    let r = w / 4.0;
    set(cr, c, a);
    cr.new_path();
    cr.arc(cx - r * 1.1, cy + r * 0.25, r * 0.85, 0.0, 2.0 * PI);
    cr.close_path();
    cr.arc(cx - r * 0.1, cy - r * 0.35, r * 1.15, 0.0, 2.0 * PI);
    cr.close_path();
    cr.arc(cx + r * 1.15, cy + r * 0.2, r * 0.9, 0.0, 2.0 * PI);
    cr.close_path();
    cr.rectangle(cx - r * 1.1, cy + r * 0.1, r * 2.25, r * 1.0);
    let _ = cr.fill();
}

fn sun(cr: &Context, cx: f64, cy: f64, r: f64, spin: f64) {
    let c = hex(0xFDB813);
    set(cr, c, 1.0);
    cr.set_line_width((r * 0.16).max(1.0));
    cr.set_line_cap(gtk::cairo::LineCap::Round);
    for i in 0..8 {
        let a = spin + i as f64 * PI / 4.0;
        cr.move_to(cx + a.cos() * r * 1.35, cy + a.sin() * r * 1.35);
        cr.line_to(cx + a.cos() * r * 1.75, cy + a.sin() * r * 1.75);
    }
    let _ = cr.stroke();
    cr.arc(cx, cy, r, 0.0, 2.0 * PI);
    let _ = cr.fill();
}

/// The moon as a lit disc in its phase (0 new, 0.5 full).
pub fn moon(cr: &Context, cx: f64, cy: f64, r: f64, phase: f64, lit: C, dark: C, dark_a: f64) {
    set(cr, dark, dark_a);
    cr.arc(cx, cy, r, 0.0, 2.0 * PI);
    let _ = cr.fill();
    let p = frac(phase);
    // The terminator is an ellipse with horizontal radius |cos(2πp)|·r.
    let k = (2.0 * PI * p).cos();
    let waxing = p < 0.5;
    set(cr, lit, 1.0);
    cr.new_path();
    // The lit limb: right half while waxing, left while waning.
    if waxing {
        cr.arc(cx, cy, r, -PI / 2.0, PI / 2.0);
    } else {
        cr.arc(cx, cy, r, PI / 2.0, 3.0 * PI / 2.0);
    }
    // Back along the terminator (bottom to top while waxing, top to bottom while waning).
    let steps = 32;
    for i in 0..=steps {
        let j = if waxing { i } else { steps - i };
        let a = PI / 2.0 - PI * j as f64 / steps as f64;
        let y = cy + a.sin() * r;
        let x_off = a.cos() * r * k;
        let x = if waxing { cx + x_off } else { cx - x_off };
        cr.line_to(x, y);
    }
    cr.close_path();
    let _ = cr.fill();
}

fn moon_icon(cr: &Context, cx: f64, cy: f64, r: f64) {
    // A crescent for "night" art.
    set(cr, hex(0xE5E7EB), 1.0);
    cr.new_path();
    cr.arc(cx, cy, r, 0.0, 2.0 * PI);
    cr.new_sub_path();
    cr.arc_negative(cx + r * 0.55, cy - r * 0.35, r * 0.85, 2.0 * PI, 0.0);
    cr.set_fill_rule(gtk::cairo::FillRule::EvenOdd);
    let _ = cr.fill();
    cr.set_fill_rule(gtk::cairo::FillRule::Winding);
}

fn drops(cr: &Context, x: f64, y: f64, s: f64, n: usize, c: C) {
    set(cr, c, 1.0);
    cr.set_line_width((s * 0.06).max(1.2));
    cr.set_line_cap(gtk::cairo::LineCap::Round);
    for i in 0..n {
        let dx = x + s * (0.28 + 0.2 * i as f64);
        let dy = y + if i % 2 == 0 { 0.0 } else { s * 0.08 };
        cr.move_to(dx, dy);
        cr.line_to(dx - s * 0.06, dy + s * 0.16);
    }
    let _ = cr.stroke();
}

fn flakes(cr: &Context, x: f64, y: f64, s: f64, n: usize, c: C) {
    set(cr, c, 1.0);
    for i in 0..n {
        let dx = x + s * (0.3 + 0.2 * i as f64);
        let dy = y + if i % 2 == 0 { s * 0.04 } else { s * 0.14 };
        cr.arc(dx, dy, s * 0.05, 0.0, 2.0 * PI);
        let _ = cr.fill();
    }
}

fn bolt(cr: &Context, x: f64, y: f64, s: f64) {
    set(cr, hex(0xFACC15), 1.0);
    cr.move_to(x + s * 0.52, y);
    cr.line_to(x + s * 0.38, y + s * 0.17);
    cr.line_to(x + s * 0.5, y + s * 0.17);
    cr.line_to(x + s * 0.4, y + s * 0.34);
    cr.line_to(x + s * 0.62, y + s * 0.12);
    cr.line_to(x + s * 0.5, y + s * 0.12);
    cr.line_to(x + s * 0.58, y);
    cr.close_path();
    let _ = cr.fill();
}

/// The condition art in a square at (x, y) of side `s`, on the sky.
pub fn art(cr: &Context, cond: Cond, day: bool, x: f64, y: f64, s: f64, spin: f64) {
    art_in(cr, cond, day, x, y, s, spin, false);
}

/// The condition art on a card: in the light look the clouds are a few tones darker, or white
/// clouds would vanish on the light card.
pub fn art_on_card(cr: &Context, cond: Cond, day: bool, x: f64, y: f64, s: f64) {
    art_in(cr, cond, day, x, y, s, 0.0, !crate::theme::palette().dark);
}

#[allow(clippy::too_many_arguments)]
fn art_in(cr: &Context, cond: Cond, day: bool, x: f64, y: f64, s: f64, spin: f64, on_light: bool) {
    let (light_cloud, grey_cloud, dark_cloud) = if on_light { (hex(0xB4BCCB), hex(0x8D96A8), hex(0x646D80)) } else { (hex(0xE8EBF2), hex(0xA9B1C2), hex(0x7B8496)) };
    let flake = if on_light { hex(0x7DA3D8) } else { hex(0xFFFFFF) };
    let rain = hex(0x60A5FA);
    let body = |cr: &Context, small: bool| {
        if day {
            sun(cr, x + s * if small { 0.36 } else { 0.5 }, y + s * if small { 0.36 } else { 0.5 }, s * if small { 0.16 } else { 0.22 }, spin);
        } else {
            moon_icon(cr, x + s * if small { 0.38 } else { 0.5 }, y + s * if small { 0.36 } else { 0.5 }, s * if small { 0.17 } else { 0.24 });
        }
    };
    match cond {
        Cond::Clear => body(cr, false),
        Cond::MostlyClear => {
            body(cr, true);
            cloud(cr, x + s * 0.62, y + s * 0.62, s * 0.42, light_cloud, 1.0);
        }
        Cond::PartlyCloudy => {
            body(cr, true);
            cloud(cr, x + s * 0.56, y + s * 0.58, s * 0.62, light_cloud, 1.0);
        }
        Cond::Cloudy => {
            cloud(cr, x + s * 0.62, y + s * 0.42, s * 0.5, grey_cloud, 1.0);
            cloud(cr, x + s * 0.46, y + s * 0.56, s * 0.66, light_cloud, 1.0);
        }
        Cond::Fog => {
            cloud(cr, x + s * 0.5, y + s * 0.4, s * 0.62, grey_cloud, 1.0);
            set(cr, light_cloud, 1.0);
            cr.set_line_width(s * 0.06);
            cr.set_line_cap(gtk::cairo::LineCap::Round);
            for (i, (a, b)) in [(0.18, 0.78), (0.26, 0.86), (0.14, 0.7)].iter().enumerate() {
                let yy = y + s * (0.66 + 0.1 * i as f64);
                cr.move_to(x + s * a, yy);
                cr.line_to(x + s * b, yy);
            }
            let _ = cr.stroke();
        }
        Cond::Drizzle | Cond::LightRain | Cond::Showers | Cond::FreezingDrizzle => {
            if cond == Cond::Showers {
                body(cr, true);
            }
            cloud(cr, x + s * 0.52, y + s * 0.48, s * 0.66, if cond == Cond::Showers { light_cloud } else { grey_cloud }, 1.0);
            drops(cr, x, y + s * 0.72, s, 2, if cond == Cond::FreezingDrizzle { hex(0xBAE6FD) } else { rain });
        }
        Cond::Rain | Cond::HeavyRain | Cond::FreezingRain => {
            cloud(cr, x + s * 0.52, y + s * 0.46, s * 0.7, if cond == Cond::HeavyRain { dark_cloud } else { grey_cloud }, 1.0);
            drops(cr, x - s * 0.06, y + s * 0.7, s, if cond == Cond::HeavyRain { 4 } else { 3 }, if cond == Cond::FreezingRain { hex(0xBAE6FD) } else { rain });
        }
        Cond::Sleet => {
            cloud(cr, x + s * 0.52, y + s * 0.46, s * 0.7, grey_cloud, 1.0);
            drops(cr, x - s * 0.06, y + s * 0.7, s, 1, rain);
            flakes(cr, x + s * 0.2, y + s * 0.72, s, 2, flake);
        }
        Cond::LightSnow | Cond::Snow | Cond::HeavySnow | Cond::SnowShowers => {
            if cond == Cond::SnowShowers {
                body(cr, true);
            }
            cloud(cr, x + s * 0.52, y + s * 0.46, s * 0.7, if cond == Cond::HeavySnow { dark_cloud } else { grey_cloud }, 1.0);
            flakes(cr, x - s * 0.04, y + s * 0.72, s, match cond {
                Cond::LightSnow => 2,
                Cond::HeavySnow => 4,
                _ => 3,
            }, flake);
        }
        Cond::Thunder | Cond::Hail => {
            cloud(cr, x + s * 0.52, y + s * 0.42, s * 0.72, dark_cloud, 1.0);
            bolt(cr, x, y + s * 0.62, s);
            if cond == Cond::Hail {
                set(cr, hex(0xE0F2FE), 1.0);
                for (dx, dy) in [(0.26, 0.74), (0.74, 0.7), (0.66, 0.88)] {
                    cr.arc(x + s * dx, y + s * dy, s * 0.045, 0.0, 2.0 * PI);
                    let _ = cr.fill();
                }
            } else {
                drops(cr, x + s * 0.22, y + s * 0.7, s, 1, rain);
            }
        }
    }
}

/// A small drawn weather icon.
pub fn icon(cond: Cond, day: bool, size: i32) -> gtk::DrawingArea {
    let d = gtk::DrawingArea::builder().content_width(size).content_height(size).valign(gtk::Align::Center).halign(gtk::Align::Center).build();
    d.update_property(&[gtk::accessible::Property::Label(cond.name())]);
    d.set_draw_func(move |_, cr, w, h| {
        let s = w.min(h) as f64;
        art_on_card(cr, cond, day, (w as f64 - s) / 2.0, (h as f64 - s) / 2.0, s);
    });
    d
}

/// The sky's two colours (top, bottom) for a condition, day or night.
pub fn gradient(cond: Cond, day: bool) -> (C, C) {
    let (a, b) = match (cond, day) {
        (Cond::Clear, true) => (0x2F6FE0, 0x6AA8F5),
        (Cond::Clear, false) => (0x0B1026, 0x2C2A6B),
        (Cond::MostlyClear | Cond::PartlyCloudy, true) => (0x3E73C8, 0x86AEE0),
        (Cond::MostlyClear | Cond::PartlyCloudy, false) => (0x141A33, 0x34386A),
        (Cond::Cloudy, true) => (0x5C6B82, 0x93A1B5),
        (Cond::Cloudy, false) => (0x1A1F2A, 0x363D4C),
        (Cond::Fog, true) => (0x6E7480, 0xA4A9B3),
        (Cond::Fog, false) => (0x24272E, 0x41454F),
        (Cond::Thunder | Cond::Hail, _) => (0x231F4A, 0x4A4F63),
        (c, true) if c.is_snowy() => (0x6F7F9C, 0xAEBBD0),
        (c, false) if c.is_snowy() => (0x1B2130, 0x3A4356),
        (_, true) => (0x3F4B5E, 0x67768C),
        (_, false) => (0x10151F, 0x262E3D),
    };
    (hex(a), hex(b))
}

/// The animated sky: a gradient for the weather, drifting clouds, falling rain or snow, twinkling
/// stars or a slowly turning sun, and the odd flash of lightning.
pub fn background(cond: Cond, day: bool) -> gtk::DrawingArea {
    let d = gtk::DrawingArea::builder().hexpand(true).vexpand(true).build();
    d.set_can_target(false);
    let t = Rc::new(Cell::new(0.0f64));
    let animate = crate::data::prefs::load().animations;
    {
        let t = t.clone();
        d.set_draw_func(move |_, cr, w, h| paint(cr, cond, day, w as f64, h as f64, t.get()));
    }
    if animate {
        // The timer runs only while the sky is on screen (mapped): no wake-ups on other tabs, on
        // pushed pages or with the window closed.
        let start = glib::monotonic_time();
        let timer: Rc<std::cell::RefCell<Option<glib::SourceId>>> = Rc::default();
        let tm = timer.clone();
        d.connect_map(move |d| {
            if tm.borrow().is_some() {
                return;
            }
            let (weak, t) = (d.downgrade(), t.clone());
            // Each frame redraws the page (and the blurred strip under the tab bar): about 2 % of a
            // core per frame a second on the phone. Rain, snow and lightning move fast and get 20
            // frames a second; drifting clouds, twinkling stars and the sun's glow look the same at 10.
            let fast = cond.is_wet() || cond.is_snowy() || matches!(cond, Cond::Thunder | Cond::Hail);
            let id = glib::timeout_add_local(std::time::Duration::from_millis(if fast { 50 } else { 100 }), move || {
                let Some(d) = weak.upgrade() else { return glib::ControlFlow::Break };
                t.set((glib::monotonic_time() - start) as f64 / 1_000_000.0);
                d.queue_draw();
                glib::ControlFlow::Continue
            });
            tm.replace(Some(id));
        });
        d.connect_unmap(move |_| {
            if let Some(id) = timer.borrow_mut().take() {
                id.remove();
            }
        });
    }
    d
}

fn paint(cr: &Context, cond: Cond, day: bool, w: f64, h: f64, t: f64) {
    let (top, bottom) = gradient(cond, day);
    let g = gtk::cairo::LinearGradient::new(0.0, 0.0, 0.0, h);
    g.add_color_stop_rgb(0.0, top.0, top.1, top.2);
    g.add_color_stop_rgb(1.0, bottom.0, bottom.1, bottom.2);
    let _ = cr.set_source(&g);
    let _ = cr.paint();
    let white = (1.0, 1.0, 1.0);
    // Clear night: stars.
    if !day && matches!(cond, Cond::Clear | Cond::MostlyClear | Cond::PartlyCloudy) {
        for i in 0..40 {
            let fi = i as f64;
            let x = frac(fi * 0.618_034 + 0.13) * w;
            let y = frac(fi * 0.414_214 + 0.07) * h * 0.85;
            let a = 0.35 + 0.45 * (0.5 + 0.5 * (t * (0.8 + frac(fi * 0.37)) + fi).sin());
            set(cr, white, a);
            cr.arc(x, y, 0.8 + frac(fi * 0.73) * 0.9, 0.0, 2.0 * PI);
            let _ = cr.fill();
        }
    }
    // Clear day: the sun's glow in the corner.
    if day && matches!(cond, Cond::Clear | Cond::MostlyClear) {
        let (cx, cy) = (w * 0.82, h * 0.18);
        let r = h * 0.9 * (1.0 + 0.03 * (t * 0.8).sin());
        let rg = gtk::cairo::RadialGradient::new(cx, cy, 0.0, cx, cy, r);
        rg.add_color_stop_rgba(0.0, 1.0, 0.92, 0.6, 0.55);
        rg.add_color_stop_rgba(1.0, 1.0, 0.92, 0.6, 0.0);
        let _ = cr.set_source(&rg);
        let _ = cr.paint();
    }
    // Clouds drifting by.
    let n_clouds = match cond {
        Cond::Clear => 0,
        Cond::MostlyClear => 1,
        Cond::PartlyCloudy => 3,
        Cond::Fog => 0,
        _ => 5,
    };
    for i in 0..n_clouds {
        let fi = i as f64;
        let speed = 6.0 + frac(fi * 0.53) * 8.0;
        let span = w + 260.0;
        let x = frac(fi * 0.31 + t * speed / span) * span - 130.0;
        let y = h * (0.12 + 0.5 * frac(fi * 0.47 + 0.1));
        let a = if day { 0.22 } else { 0.10 } + 0.08 * frac(fi * 0.71);
        cloud(cr, x, y, 120.0 + 70.0 * frac(fi * 0.29), white, a);
    }
    if cond == Cond::Fog {
        for i in 0..5 {
            let fi = i as f64;
            let y = h * (0.25 + 0.15 * fi);
            let x = (t * (4.0 + fi * 2.0) + fi * 40.0) % 80.0 - 40.0;
            set(cr, white, 0.10);
            cr.rectangle(x - 40.0, y, w + 120.0, 14.0 + 6.0 * frac(fi * 0.3));
            let _ = cr.fill();
        }
    }
    // Rain or snow.
    let (rainy, snowy) = (cond.is_wet() && !cond.is_snowy(), cond.is_snowy());
    if rainy {
        let n = match cond {
            Cond::HeavyRain | Cond::Thunder | Cond::Hail => 70,
            Cond::Rain | Cond::FreezingRain => 50,
            _ => 28,
        };
        cr.set_line_width(1.4);
        cr.set_line_cap(gtk::cairo::LineCap::Round);
        set(cr, (0.75, 0.85, 1.0), 0.45);
        for i in 0..n {
            let fi = i as f64;
            let x = frac(fi * 0.618_034) * (w + 40.0) - 20.0;
            let y = frac(fi * 0.271 + t * (0.9 + frac(fi * 0.37) * 0.5)) * (h + 30.0) - 15.0;
            cr.move_to(x, y);
            cr.line_to(x - 3.0, y + 12.0);
        }
        let _ = cr.stroke();
    }
    if snowy {
        let n = if cond == Cond::HeavySnow { 60 } else { 40 };
        for i in 0..n {
            let fi = i as f64;
            let y = frac(fi * 0.271 + t * (0.08 + frac(fi * 0.37) * 0.07)) * (h + 10.0) - 5.0;
            let x = frac(fi * 0.618_034) * w + 8.0 * (t * 0.8 + fi).sin();
            set(cr, white, 0.75);
            cr.arc(x, y, 1.4 + frac(fi * 0.53) * 1.6, 0.0, 2.0 * PI);
            let _ = cr.fill();
        }
    }
    // Lightning: a short flash every few seconds.
    if matches!(cond, Cond::Thunder | Cond::Hail) {
        let p = frac(t / 6.5);
        if p < 0.04 || (0.07..0.09).contains(&p) {
            set(cr, white, 0.28);
            let _ = cr.paint();
        }
    }
}

// SPDX-License-Identifier: GPL-3.0-only
//! Weather drawn in code (no image files): the condition art (sun, moon, clouds, rain, snow,
//! lightning) in any size, the moon in its phase, and the animated sky behind the current weather.
//! The animation runs (17 frames a second for rain and snow, 10 for clouds, 5 for stars and sun) only
//! while it's on screen, and comes to rest [REST_US] after the last touch; with "Animated
//! backgrounds" off it's one still picture.

use std::cell::Cell;
use std::f64::consts::PI;

use gtk::cairo::Context;
use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

use crate::model::Cond;

type C = (f64, f64, f64);

pub fn hex(h: u32) -> C {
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

/// The moon's colour on a light card: the pale one it has on the sky vanishes there.
pub const MOON_ON_LIGHT: u32 = 0x6B74A6;
const MOON: u32 = 0xE5E7EB;

fn moon_icon(cr: &Context, cx: f64, cy: f64, r: f64, c: C) {
    // A crescent for "night" art.
    set(cr, c, 1.0);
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
#[allow(dead_code)]
pub fn art(cr: &Context, cond: Cond, day: bool, x: f64, y: f64, s: f64, spin: f64) {
    art_in(cr, cond, day, x, y, s, spin, false, true);
}

/// The condition art on a card: in the light look the clouds are a few tones darker, or white
/// clouds would vanish on the light card.
pub fn art_on_card(cr: &Context, cond: Cond, day: bool, x: f64, y: f64, s: f64) {
    art_in(cr, cond, day, x, y, s, 0.0, !crate::theme::palette().dark, true);
}

#[allow(clippy::too_many_arguments)]
fn art_in(cr: &Context, cond: Cond, day: bool, x: f64, y: f64, s: f64, spin: f64, on_light: bool, with_body: bool) {
    let (light_cloud, grey_cloud, dark_cloud) = if on_light { (hex(0xB4BCCB), hex(0x8D96A8), hex(0x646D80)) } else { (hex(0xE8EBF2), hex(0xA9B1C2), hex(0x7B8496)) };
    let flake = if on_light { hex(0x7DA3D8) } else { hex(0xFFFFFF) };
    let rain = hex(0x60A5FA);
    let body = |cr: &Context, small: bool| {
        if !with_body {
            return;
        }
        if day {
            sun(cr, x + s * if small { 0.36 } else { 0.5 }, y + s * if small { 0.36 } else { 0.5 }, s * if small { 0.16 } else { 0.22 }, spin);
        } else {
            moon_icon(cr, x + s * if small { 0.38 } else { 0.5 }, y + s * if small { 0.36 } else { 0.5 }, s * if small { 0.17 } else { 0.24 }, hex(if on_light { MOON_ON_LIGHT } else { MOON }));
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
                set(cr, if on_light { flake } else { hex(0xE0F2FE) }, 1.0);
                for (dx, dy) in [(0.26, 0.74), (0.74, 0.7), (0.66, 0.88)] {
                    cr.arc(x + s * dx, y + s * dy, s * 0.045, 0.0, 2.0 * PI);
                    let _ = cr.fill();
                }
            } else {
                // One on each side of the bolt.
                drops(cr, x - s * 0.02, y + s * 0.7, s, 1, rain);
                drops(cr, x + s * 0.5, y + s * 0.74, s, 1, rain);
            }
        }
    }
}

/// A small drawn weather icon (kept as a texture: lists of them scroll without drawing them again).
pub fn icon(cond: Cond, day: bool, size: i32) -> crate::ui::flat::Flat {
    let d = gtk::DrawingArea::builder().content_width(size).content_height(size).valign(gtk::Align::Center).halign(gtk::Align::Center).build();
    d.update_property(&[gtk::accessible::Property::Label(cond.name())]);
    d.set_draw_func(move |_, cr, w, h| {
        let s = w.min(h) as f64;
        art_on_card(cr, cond, day, (w as f64 - s) / 2.0, (h as f64 - s) / 2.0, s);
    });
    crate::ui::flat::Flat::new(&d)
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
/// stars or a slowly breathing sun glow, and the odd flash of lightning. Built from render nodes: the
/// gradients are GPU gradients, each cloud and the rain drop are drawn once into a texture and only
/// moved, stars and snowflakes are small rounded colour nodes, so a frame costs a few dozen nodes
/// instead of painting the whole sky on the CPU and uploading it again.
pub fn background(cond: Cond, day: bool) -> SkyBg {
    let (cond, day) = test_sky().unwrap_or((cond, day));
    let d: SkyBg = glib::Object::new();
    d.set_hexpand(true);
    d.set_vexpand(true);
    d.set_can_target(false);
    let imp = d.imp();
    imp.cond.set(cond);
    imp.day.set(day);
    imp.animate.set(crate::data::prefs::load().animations);
    SKIES.with(|s| s.borrow_mut().push(d.downgrade()));
    d
}

/// Test builds: SKYCTRL_TEST_SKY=clear|cloudy|rain|snow, with "-night" after it for the night, to measure one.
fn test_sky() -> Option<(Cond, bool)> {
    let v = hook!("SKYCTRL_TEST_SKY").ok()?;
    let c = match v.trim_end_matches("-night") {
        "clear" => Cond::Clear,
        "cloudy" => Cond::PartlyCloudy,
        "rain" => Cond::Rain,
        "snow" => Cond::Snow,
        _ => return None,
    };
    Some((c, !v.ends_with("-night")))
}

/// Test builds: SKYCTRL_TEST_SKY_LOG=1 says when the animation starts, stops and rests.
fn log(what: &str, sky: &SkyBg) {
    if test_n("LOG").is_some() {
        eprintln!("TEST sky: {what} at {} ms, frame {}", glib::monotonic_time() / 1000, sky.imp().frame.get());
    }
}

/// Test builds: SKYCTRL_TEST_SKY_<name>=n.
fn test_n(name: &str) -> Option<u64> {
    hook!(format!("SKYCTRL_TEST_SKY_{name}")).ok()?.parse().ok()
}

// The sky animation's clock: when it last moved and its frame number.
thread_local! {
    static LAST_TICK: Cell<(i64, u64)> = const { Cell::new((0, 0)) };
    /// The sky that last moved runs at 17 frames a second (rain, snow), not 10.
    static FAST: Cell<bool> = const { Cell::new(false) };
}

/// Whether the sky that last moved runs at 17 frames a second (10 otherwise).
pub fn fast() -> bool {
    FAST.with(|f| f.get())
}

/// The animation rests this long after the last touch (µs): a phone that lies there showing the weather
/// doesn't draw for nothing.
const REST_US: i64 = 20_000_000;

thread_local! {
    static LAST_TOUCH: Cell<i64> = const { Cell::new(0) };
}

/// The screen was touched (or a key pressed, or the window came back): a sky at rest moves again.
pub fn touched() {
    LAST_TOUCH.with(|t| t.set(glib::monotonic_time()));
    let skies: Vec<SkyBg> = SKIES.with(|s| s.borrow().iter().filter_map(|x| x.upgrade()).collect());
    for sky in skies.iter().filter(|s| s.imp().resting.replace(false) && s.is_mapped()) {
        sky.start();
    }
}

/// Milliseconds between two frames.
fn interval(cond: Cond) -> u64 {
    if cond.is_wet() || cond.is_snowy() || matches!(cond, Cond::Thunder | Cond::Hail) {
        // Rain, snow and lightning move fast.
        60
    } else if cond == Cond::Clear {
        // Twinkling stars, the sun's glow and its slow turn: steps too small to see.
        200
    } else {
        // Clouds and fog drift 6 to 14 px a second.
        100
    }
}

/// When the sky last moved (µs, monotonic) and its frame number: the tab bar's blur uses it to tell
/// the sky's own frames from other changes under it.
pub fn last_tick() -> (i64, u64) {
    LAST_TICK.with(|t| t.get())
}

thread_local! {
    /// The skies on screen (for [under]).
    static SKIES: std::cell::RefCell<Vec<glib::WeakRef<SkyBg>>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Whether a moving sky lies under `w` (within a blur's reach of it).
pub fn under(w: &impl IsA<gtk::Widget>) -> bool {
    let w = w.as_ref();
    let area = gtk::graphene::Rect::new(-60.0, -60.0, w.width() as f32 + 120.0, w.height() as f32 + 120.0);
    SKIES.with(|s| {
        s.borrow_mut().retain(|x| x.upgrade().is_some());
        s.borrow().iter().filter_map(|x| x.upgrade()).any(|sky| sky.is_mapped() && sky.compute_bounds(w).and_then(|b| b.intersection(&area)).is_some())
    })
}

mod imp {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    pub struct SkyBg {
        pub cond: Cell<Cond>,
        pub day: Cell<bool>,
        pub animate: Cell<bool>,
        pub t: Cell<f64>,
        pub frame: Cell<u64>,
        pub timer: RefCell<Option<glib::SourceId>>,
        /// Came to rest ([super::REST_US]); the next touch starts it.
        pub resting: Cell<bool>,
        /// Clouds and the rain drop as textures, for a scale factor.
        pub layers: RefCell<Option<super::Layers>>,
        /// Widgets that move with the sky (redrawn on its frames).
        pub also: RefCell<Vec<glib::WeakRef<gtk::Widget>>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for SkyBg {
        const NAME: &'static str = "SkySkyBg";
        type Type = super::SkyBg;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for SkyBg {}

    impl WidgetImpl for SkyBg {
        fn snapshot(&self, s: &gtk::Snapshot) {
            self.obj().paint_nodes(s);
        }
        // The timer runs only while the sky is mapped: no wake-ups on other tabs, on pushed pages or
        // with the window closed.
        fn map(&self) {
            self.parent_map();
            super::touched();
            self.obj().start();
        }
        fn unmap(&self) {
            if let Some(id) = self.timer.take() {
                id.remove();
            }
            self.parent_unmap();
        }
        fn unrealize(&self) {
            self.layers.replace(None);
            self.parent_unrealize();
        }
    }
}

glib::wrapper! {
    pub struct SkyBg(ObjectSubclass<imp::SkyBg>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

/// The textures of a sky at one scale factor.
pub struct Layers {
    scale: i32,
    /// Per cloud: texture, and its box around the cloud's middle (x, y, w, h).
    clouds: Vec<(gtk::gdk::Texture, gtk::graphene::Rect)>,
    drop: Option<(gtk::gdk::Texture, gtk::graphene::Rect)>,
    /// A white disc in [DOTS] strengths (stars, snowflakes). As a texture: a clipped colour for each of 40
    /// dots cost twice as much as everything else in the frame.
    dots: Vec<gtk::gdk::Texture>,
}

/// Strengths of a dot, 1/DOTS to 1.
const DOTS: usize = 24;
/// The dot texture's radius, and its margin.
const DOT_R: f64 = 3.0;
const DOT_M: f64 = 1.0;

/// Draws `w`×`h` (logical px) with cairo at `scale` into a texture; `ox`, `oy`: where (0, 0) of the
/// drawing is in it.
fn texture(w: f64, h: f64, scale: i32, draw: impl FnOnce(&Context)) -> Option<gtk::gdk::Texture> {
    let s = scale.max(1) as f64;
    let (pw, ph) = ((w * s).ceil().max(1.0) as i32, (h * s).ceil().max(1.0) as i32);
    let mut surf = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, pw, ph).ok()?;
    {
        let cr = Context::new(&surf).ok()?;
        cr.scale(s, s);
        draw(&cr);
    }
    surf.flush();
    let stride = surf.stride() as usize;
    let data = surf.data().ok()?.to_vec();
    Some(gtk::gdk::MemoryTexture::new(pw, ph, gtk::gdk::MemoryFormat::B8g8r8a8Premultiplied, &glib::Bytes::from_owned(data), stride).upcast())
}

/// Lightning lights up the sky at `t` seconds.
fn flash(cond: Cond, t: f64) -> bool {
    let p = frac(t / 6.5);
    matches!(cond, Cond::Thunder | Cond::Hail) && (p < 0.04 || (0.07..0.09).contains(&p))
}

/// How many clouds drift over the sky.
fn n_clouds(cond: Cond) -> usize {
    match cond {
        Cond::Clear => 0,
        Cond::MostlyClear => 1,
        Cond::PartlyCloudy => 3,
        Cond::Fog => 0,
        _ => 5,
    }
}

fn cloud_width(i: usize) -> f64 {
    120.0 + 70.0 * frac(i as f64 * 0.29)
}

impl SkyBg {
    /// `w` moves with the sky: redrawn on the sky's frames.
    pub fn add_mover(&self, w: &impl IsA<gtk::Widget>) {
        self.imp().also.borrow_mut().push(w.as_ref().downgrade());
    }

    fn start(&self) {
        let imp = self.imp();
        if !imp.animate.get() || imp.timer.borrow().is_some() {
            return;
        }
        let cond = imp.cond.get();
        // (Every frame is a whole frame of the window
        // for GTK, about 5 ms of a small core on the phone, so the rate is what the animation costs:
        // at 17 a second, rain stays under a tenth of a small core.)
        let ms = test_n("MS").unwrap_or(interval(cond));
        let fast = ms < 100;
        // Half a second without a frame.
        let stalls = (500 / ms.max(1)).max(2) as u32;
        let start = glib::monotonic_time() - (imp.t.get() * 1_000_000.0) as i64;
        let weak = self.downgrade();
        log("moves", self);
        // (frame counter at the last tick, ticks in a row that asked for a frame and got none)
        let stalled = Cell::new((-1i64, 0u32));
        let id = glib::timeout_add_local(std::time::Duration::from_millis(ms), move || {
            let Some(d) = weak.upgrade() else { return glib::ControlFlow::Break };
            let imp = d.imp();
            let now = glib::monotonic_time();
            imp.t.set((now - start) as f64 / 1_000_000.0);
            // Scrolled out of sight: nothing to draw.
            if !d.on_screen() {
                stalled.set((-1, 0));
                return glib::ControlFlow::Continue;
            }
            // Asked for frames and none came for half a second: the window is covered by another
            // app or the screen is off. The timer stops (no wake-ups in the background) and starts
            // again with the window's next frame.
            if let Some(clock) = d.frame_clock() {
                let counter = clock.frame_counter();
                let (last, n) = stalled.get();
                let n = if counter == last { n + 1 } else { 0 };
                stalled.set((counter, n));
                if n >= stalls {
                    log("no frames", &d);
                    imp.timer.take();
                    d.add_tick_callback(|d, _| {
                        touched();
                        d.start();
                        glib::ControlFlow::Break
                    });
                    return glib::ControlFlow::Break;
                }
            }
            // Nobody touched the phone for a while: rest here (never in the middle of a flash).
            if now - LAST_TOUCH.with(|t| t.get()) > test_n("REST").map_or(REST_US, |s| s as i64 * 1_000_000) && !flash(cond, imp.t.get()) {
                log("rests", &d);
                imp.timer.take();
                imp.resting.set(true);
                return glib::ControlFlow::Break;
            }
            let n = imp.frame.get() + 1;
            imp.frame.set(n);
            LAST_TICK.with(|t| t.set((now, n)));
            FAST.with(|f| f.set(fast));
            d.queue_draw();
            imp.also.borrow_mut().retain(|w| match w.upgrade() {
                Some(w) => {
                    w.queue_draw();
                    true
                }
                None => false,
            });
            glib::ControlFlow::Continue
        });
        imp.timer.replace(Some(id));
    }

    /// Seconds since the animation started (for what moves with it).
    pub fn time(&self) -> f64 {
        self.imp().t.get()
    }

    /// Some of it is inside the window (not scrolled out of sight).
    fn on_screen(&self) -> bool {
        let Some(root) = self.root() else { return false };
        let Some(b) = self.compute_bounds(&root) else { return false };
        let (rw, rh) = (root.width() as f32, root.height() as f32);
        b.x() < rw && b.y() < rh && b.x() + b.width() > 0.0 && b.y() + b.height() > 0.0
    }

    fn layers(&self) -> std::cell::Ref<'_, Option<Layers>> {
        let imp = self.imp();
        let scale = self.scale_factor();
        if imp.layers.borrow().as_ref().is_none_or(|l| l.scale != scale) {
            let cond = imp.cond.get();
            let white = (1.0, 1.0, 1.0);
            let clouds = (0..n_clouds(cond))
                .filter_map(|i| {
                    // cloud() reaches 1.95 r left, 2.05 r right, 1.5 r up and 1.1 r down of its middle.
                    let w = cloud_width(i);
                    let r = w / 4.0;
                    let rect = gtk::graphene::Rect::new((-2.0 * r - 1.0) as f32, (-1.55 * r - 1.0) as f32, (4.1 * r + 2.0) as f32, (2.7 * r + 2.0) as f32);
                    let tex = texture(rect.width() as f64, rect.height() as f64, scale, |cr| cloud(cr, -rect.x() as f64, -rect.y() as f64, w, white, 1.0))?;
                    Some((tex, rect))
                })
                .collect();
            let drop = (cond.is_wet() && !cond.is_snowy())
                .then(|| {
                    let rect = gtk::graphene::Rect::new(-4.0, -1.0, 6.0, 14.0);
                    let tex = texture(6.0, 14.0, scale, |cr| {
                        cr.set_line_width(1.4);
                        cr.set_line_cap(gtk::cairo::LineCap::Round);
                        set(cr, (0.75, 0.85, 1.0), 0.45);
                        cr.move_to(4.0, 1.0);
                        cr.line_to(1.0, 13.0);
                        let _ = cr.stroke();
                    })?;
                    Some((tex, rect))
                })
                .flatten();
            let night = !imp.day.get() && matches!(cond, Cond::Clear | Cond::MostlyClear | Cond::PartlyCloudy);
            let dots = if night || cond.is_snowy() {
                let side = 2.0 * (DOT_R + DOT_M);
                (1..=DOTS)
                    .filter_map(|n| {
                        texture(side, side, scale, |cr| {
                            set(cr, white, n as f64 / DOTS as f64);
                            cr.arc(side / 2.0, side / 2.0, DOT_R, 0.0, 2.0 * PI);
                            let _ = cr.fill();
                        })
                    })
                    .collect()
            } else {
                vec![]
            };
            imp.layers.replace(Some(Layers { scale, clouds, drop, dots }));
        }
        imp.layers.borrow()
    }

    fn paint_nodes(&self, s: &gtk::Snapshot) {
        use gtk::gdk::RGBA;
        use gtk::graphene::{Point, Rect};
        use gtk::gsk::ColorStop;
        let imp = self.imp();
        let (cond, day, t) = (imp.cond.get(), imp.day.get(), imp.t.get());
        let (w, h) = (self.width() as f64, self.height() as f64);
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let rgba = |c: C, a: f64| RGBA::new(c.0 as f32, c.1 as f32, c.2 as f32, a as f32);
        let all = Rect::new(0.0, 0.0, w as f32, h as f32);
        let (top, bottom) = gradient(cond, day);
        s.append_linear_gradient(&all, &Point::new(0.0, 0.0), &Point::new(0.0, h as f32), &[ColorStop::new(0.0, rgba(top, 1.0)), ColorStop::new(1.0, rgba(bottom, 1.0))]);
        let white = (1.0, 1.0, 1.0);
        let layers = self.layers();
        let Some(layers) = layers.as_ref() else { return };
        let dot = |x: f64, y: f64, r: f64, a: f64| {
            let n = ((a * DOTS as f64).round() as usize).clamp(1, DOTS);
            if let Some(tex) = layers.dots.get(n - 1) {
                let r = r * (DOT_R + DOT_M) / DOT_R;
                s.append_texture(tex, &Rect::new((x - r) as f32, (y - r) as f32, (2.0 * r) as f32, (2.0 * r) as f32));
            }
        };
        // Clear night: stars.
        if !day && matches!(cond, Cond::Clear | Cond::MostlyClear | Cond::PartlyCloudy) {
            for i in 0..test_n("STARS").unwrap_or(40) {
                let fi = i as f64;
                let x = frac(fi * 0.618_034 + 0.13) * w;
                let y = frac(fi * 0.414_214 + 0.07) * h * 0.85;
                let a = 0.35 + 0.45 * (0.5 + 0.5 * (t * (0.8 + frac(fi * 0.37)) + fi).sin());
                dot(x, y, 0.8 + frac(fi * 0.73) * 0.9, a);
            }
        }
        // Clear day: the sun's glow in the corner.
        if day && matches!(cond, Cond::Clear | Cond::MostlyClear) {
            let (cx, cy) = (w * 0.82, h * 0.18);
            let r = (h * 0.9 * (1.0 + 0.03 * (t * 0.8).sin())) as f32;
            let glow = RGBA::new(1.0, 0.92, 0.6, 0.55);
            s.append_radial_gradient(&all, &Point::new(cx as f32, cy as f32), r, r, 0.0, 1.0, &[ColorStop::new(0.0, glow), ColorStop::new(1.0, RGBA::new(1.0, 0.92, 0.6, 0.0))]);
        }
        // Clouds drifting by.
        for (i, (tex, rect)) in layers.clouds.iter().enumerate() {
            let fi = i as f64;
            let speed = 6.0 + frac(fi * 0.53) * 8.0;
            let span = w + 260.0;
            let x = frac(fi * 0.31 + t * speed / span) * span - 130.0;
            let y = h * (0.12 + 0.5 * frac(fi * 0.47 + 0.1));
            let a = if day { 0.22 } else { 0.10 } + 0.08 * frac(fi * 0.71);
            s.push_opacity(a);
            s.append_texture(tex, &Rect::new(x as f32 + rect.x(), y as f32 + rect.y(), rect.width(), rect.height()));
            s.pop();
        }
        if cond == Cond::Fog {
            for i in 0..5 {
                let fi = i as f64;
                let y = h * (0.25 + 0.15 * fi);
                let x = (t * (4.0 + fi * 2.0) + fi * 40.0) % 80.0 - 40.0;
                s.append_color(&rgba(white, 0.10), &Rect::new((x - 40.0) as f32, y as f32, (w + 120.0) as f32, (14.0 + 6.0 * frac(fi * 0.3)) as f32));
            }
        }
        // Rain or snow.
        if let Some((tex, rect)) = &layers.drop {
            let n = match cond {
                Cond::HeavyRain | Cond::Thunder | Cond::Hail => 70,
                Cond::Rain | Cond::FreezingRain => 50,
                _ => 28,
            };
            for i in 0..n {
                let fi = i as f64;
                let x = frac(fi * 0.618_034) * (w + 40.0) - 20.0;
                let y = frac(fi * 0.271 + t * (0.9 + frac(fi * 0.37) * 0.5)) * (h + 30.0) - 15.0;
                s.append_texture(tex, &Rect::new(x as f32 + rect.x(), y as f32 + rect.y(), rect.width(), rect.height()));
            }
        }
        if cond.is_snowy() {
            let n = if cond == Cond::HeavySnow { 60 } else { 40 };
            for i in 0..n {
                let fi = i as f64;
                let y = frac(fi * 0.271 + t * (0.08 + frac(fi * 0.37) * 0.07)) * (h + 10.0) - 5.0;
                let x = frac(fi * 0.618_034) * w + 8.0 * (t * 0.8 + fi).sin();
                dot(x, y, 1.4 + frac(fi * 0.53) * 1.6, 0.75);
            }
        }
        // Lightning: a short flash every few seconds.
        if flash(cond, t) {
            s.append_color(&rgba(white, 0.28), &all);
        }
    }
}


/// Where the sun or moon of the condition art sits in a square of side `s`: centre and whether it's
/// the small one (next to a cloud).
fn body_at(cond: Cond, s: f64) -> (f64, f64, bool) {
    let small = cond != Cond::Clear;
    let c = s * if small { 0.36 } else { 0.5 };
    (c, c, small)
}

/// The hero's big condition art. With animations on, a sun turns slowly with the sky's clock: the art
/// is two textures (the sun or moon, and the clouds and rain over it), the sun's only turned.
pub fn hero_art(cond: Cond, day: bool, size: i32, clock: Option<&SkyBg>) -> HeroArt {
    let a: HeroArt = glib::Object::new();
    a.set_size_request(size, size);
    a.set_valign(gtk::Align::Start);
    a.update_property(&[gtk::accessible::Property::Label(cond.name())]);
    let imp = a.imp();
    imp.cond.set(cond);
    imp.day.set(day);
    let has_sun = day && matches!(cond, Cond::Clear | Cond::MostlyClear | Cond::PartlyCloudy | Cond::Showers | Cond::SnowShowers);
    if let Some(c) = clock.filter(|_| has_sun) {
        c.add_mover(&a);
        imp.clock.set(Some(c));
    }
    a
}

/// The hero art's textures: scale, side, the sun or moon, the rest.
type ArtTextures = (i32, i32, Option<gtk::gdk::Texture>, Option<gtk::gdk::Texture>);

mod hero_imp {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    pub struct HeroArt {
        pub cond: Cell<Cond>,
        pub day: Cell<bool>,
        pub clock: glib::WeakRef<super::SkyBg>,
        pub tex: RefCell<Option<super::ArtTextures>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for HeroArt {
        const NAME: &'static str = "SkyHeroArt";
        type Type = super::HeroArt;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for HeroArt {}

    impl WidgetImpl for HeroArt {
        fn snapshot(&self, sn: &gtk::Snapshot) {
            let obj = self.obj();
            let side = obj.width().min(obj.height());
            if side <= 0 {
                return;
            }
            let scale = obj.scale_factor();
            let (cond, day) = (self.cond.get(), self.day.get());
            if self.tex.borrow().as_ref().is_none_or(|t| t.0 != scale || t.1 != side) {
                let s = side as f64;
                let has_body = matches!(cond, Cond::Clear | Cond::MostlyClear | Cond::PartlyCloudy | Cond::Showers | Cond::SnowShowers);
                let body = has_body.then(|| texture(s, s, scale, |cr| {
                    let (cx, cy, small) = body_at(cond, s);
                    if day {
                        sun(cr, cx, cy, s * if small { 0.16 } else { 0.22 }, 0.0);
                    } else {
                        moon_icon(cr, if small { s * 0.38 } else { cx }, cy, s * if small { 0.17 } else { 0.24 }, hex(MOON));
                    }
                })).flatten();
                let rest = texture(s, s, scale, |cr| art_in(cr, cond, day, 0.0, 0.0, s, 0.0, false, false));
                self.tex.replace(Some((scale, side, body, rest)));
            }
            let tex = self.tex.borrow();
            let Some((_, _, body, rest)) = tex.as_ref() else { return };
            let s = side as f32;
            let r = gtk::graphene::Rect::new(0.0, 0.0, s, s);
            if let Some(b) = body {
                let spin = self.clock.upgrade().map_or(0.0, |c| c.time() * 0.1);
                if spin != 0.0 {
                    let (cx, cy, _) = body_at(cond, side as f64);
                    sn.save();
                    sn.translate(&gtk::graphene::Point::new(cx as f32, cy as f32));
                    sn.rotate((spin.to_degrees() % 360.0) as f32);
                    sn.translate(&gtk::graphene::Point::new(-cx as f32, -cy as f32));
                    sn.append_texture(b, &r);
                    sn.restore();
                } else {
                    sn.append_texture(b, &r);
                }
            }
            if let Some(rest) = rest {
                sn.append_texture(rest, &r);
            }
        }
        fn unrealize(&self) {
            self.tex.replace(None);
            self.parent_unrealize();
        }
    }
}

glib::wrapper! {
    pub struct HeroArt(ObjectSubclass<hero_imp::HeroArt>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

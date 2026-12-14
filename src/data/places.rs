// SPDX-License-Identifier: GPL-3.0-only
//! Your places: the ones you added from search, in your order, and "Current location" at the top
//! while you let SkyCtrl use where you are. Kept in ~/.config/skyctrl/places.json (only readable by you).

use std::cell::RefCell;
use std::rc::Rc;

use serde::{Deserialize, Serialize};

pub const HERE: &str = "here";
pub const MAX_PLACES: usize = 30;

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Place {
    pub id: String,
    pub name: String,
    /// Province and district ("Vlaams Gewest, Oost-Vlaanderen").
    pub region: String,
    /// Every administrative name above the place, to match warnings by area name.
    pub admins: Vec<String>,
    pub country: String,
    pub country_code: String,
    pub lat: f64,
    pub lon: f64,
    /// IANA time zone; empty for the current location (the phone's own).
    pub tz: String,
    pub population: i64,
    /// The NUTS 3 region (EU), looked up once, to match MeteoAlarm warnings.
    pub nuts: Option<String>,
    /// Your own name for it ("Home").
    pub nickname: Option<String>,
}

impl Place {
    pub fn is_here(&self) -> bool {
        self.id == HERE
    }
    pub fn title(&self) -> String {
        if let Some(n) = self.nickname.as_deref().filter(|n| !n.trim().is_empty()) {
            return n.to_string();
        }
        if self.is_here() && self.name.is_empty() {
            return crate::i18n::t("Current location").to_string();
        }
        self.name.clone()
    }
    /// "Oost-Vlaanderen, België" (or "Current location" for the place where you are).
    pub fn subtitle(&self) -> String {
        if self.is_here() {
            return crate::i18n::t("Current location").to_string();
        }
        let mut parts: Vec<&str> = vec![];
        if let Some(r) = self.admins.get(1).or(self.admins.first()) {
            if *r != self.name {
                parts.push(r);
            }
        }
        if !self.country.is_empty() {
            parts.push(&self.country);
        }
        parts.join(", ")
    }
    pub fn zone(&self) -> crate::time::Zone {
        if self.tz.is_empty() { crate::time::Zone::local() } else { crate::time::Zone::new(&self.tz, 0) }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Places {
    pub places: Vec<Place>,
    /// The place the Today, Hourly and Daily tabs show.
    pub selected: String,
}

fn path() -> std::path::PathBuf {
    crate::data::prefs::dir().join("places.json")
}

thread_local! {
    static CACHE: RefCell<Option<Places>> = const { RefCell::new(None) };
    static WATCHERS: RefCell<Vec<(gtk::glib::WeakRef<gtk::Widget>, Rc<dyn Fn()>)>> = const { RefCell::new(Vec::new()) };
}

pub fn read_file() -> Places {
    std::fs::read(path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn get() -> Places {
    if let Some(p) = CACHE.with(|c| c.borrow().clone()) {
        return p;
    }
    let p = read_file();
    CACHE.with(|c| c.replace(Some(p.clone())));
    p
}

pub fn update(f: impl FnOnce(&mut Places)) -> Places {
    let mut p = get();
    f(&mut p);
    // "Current location" always first; at most MAX_PLACES; the selection points at one of them.
    p.places.sort_by_key(|x| !x.is_here());
    p.places.truncate(MAX_PLACES);
    if !p.places.iter().any(|x| x.id == p.selected) {
        p.selected = p.places.first().map(|x| x.id.clone()).unwrap_or_default();
    }
    if let Ok(j) = serde_json::to_vec_pretty(&p) {
        crate::data::prefs::write_private(&path(), &j);
    }
    CACHE.with(|c| c.replace(Some(p.clone())));
    let list: Vec<_> = WATCHERS.with(|w| {
        let mut w = w.borrow_mut();
        w.retain(|(r, _)| r.upgrade().is_some());
        w.iter().map(|(_, f)| f.clone()).collect()
    });
    for f in list {
        f();
    }
    p
}

/// Calls `f` after every change while `owner` is alive.
pub fn watch(owner: &impl gtk::prelude::IsA<gtk::Widget>, f: impl Fn() + 'static) {
    use gtk::prelude::*;
    let weak = owner.upcast_ref::<gtk::Widget>().downgrade();
    let slot = crate::ui::widgets::release_when_closed(owner.upcast_ref(), std::rc::Rc::new(f) as std::rc::Rc<dyn Fn()>);
    WATCHERS.with(|w| {
        w.borrow_mut().push((
            weak,
            std::rc::Rc::new(move || {
                // No borrow is held while it runs.
                let f = slot.borrow().clone();
                if let Some(f) = f {
                    f();
                }
            }),
        ))
    });
}

pub fn find(id: &str) -> Option<Place> {
    get().places.into_iter().find(|p| p.id == id)
}

/// The place the tabs show.
pub fn selected() -> Option<Place> {
    let p = get();
    p.places.iter().find(|x| x.id == p.selected).or(p.places.first()).cloned()
}

pub fn select(id: &str) {
    let id = id.to_string();
    update(|p| p.selected = id);
}

/// Adds a place from search (or moves to it when it's already there) and shows it.
pub fn add(place: Place) {
    update(|p| {
        if !p.places.iter().any(|x| x.id == place.id) {
            p.places.push(place.clone());
        }
        p.selected = place.id.clone();
    });
}

pub fn remove(id: &str) {
    let id = id.to_string();
    update(|p| p.places.retain(|x| x.id != id));
    crate::weather::forget(&id);
}

/// Moves a place up (-1) or down (+1); "Current location" stays first.
pub fn shift(id: &str, by: i32) {
    let id = id.to_string();
    update(|p| {
        let Some(i) = p.places.iter().position(|x| x.id == id) else { return };
        let j = i as i32 + by;
        if j < 0 || j as usize >= p.places.len() || p.places[j as usize].is_here() || p.places[i].is_here() {
            return;
        }
        p.places.swap(i, j as usize);
    });
}

/// Turns the "Current location" entry on (with its last known position, if any) or off.
pub fn set_here(on: bool) {
    update(|p| {
        let has = p.places.iter().any(|x| x.is_here());
        if on && !has {
            p.places.insert(0, Place { id: HERE.into(), ..Default::default() });
        } else if !on {
            p.places.retain(|x| !x.is_here());
        }
    });
    if !on {
        crate::weather::forget(HERE);
    }
}

/// Moves "Current location" to a new fix (rounded to about 100 m: it's never kept more exactly).
pub fn move_here(lat: f64, lon: f64) -> bool {
    let (lat, lon) = ((lat * 1000.0).round() / 1000.0, (lon * 1000.0).round() / 1000.0);
    let Some(old) = find(HERE) else { return false };
    let moved = crate::data::places::distance_m(old.lat, old.lon, lat, lon) > 1000.0 || (old.lat == 0.0 && old.lon == 0.0);
    if !moved {
        return false;
    }
    update(|p| {
        if let Some(h) = p.places.iter_mut().find(|x| x.is_here()) {
            h.lat = lat;
            h.lon = lon;
            // Looked up again for the new spot.
            h.nuts = None;
            h.country_code.clear();
            h.admins.clear();
            h.name.clear();
        }
    });
    true
}

pub fn set_nickname(id: &str, name: Option<String>) {
    let id = id.to_string();
    update(|p| {
        if let Some(x) = p.places.iter_mut().find(|x| x.id == id) {
            x.nickname = name.filter(|n| !n.trim().is_empty());
        }
    });
}

/// Great-circle distance in metres.
pub fn distance_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = 6_371_000.0;
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dp = (lat2 - lat1).to_radians();
    let dl = (lon2 - lon1).to_radians();
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * r * a.sqrt().asin()
}

// SPDX-License-Identifier: GPL-3.0-only
//! Your places: the ones you added from search, in your order, and "Current location" at the top
//! while you let SkyCtrl use where you are. Kept in ~/.config/skyctrl/places.json, encrypted at
//! rest ([crate::data::sealed]) as on Android.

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

#[cfg(test)]
thread_local! {
    static TEST_FILE: RefCell<Option<std::path::PathBuf>> = const { RefCell::new(None) };
}

pub fn path() -> std::path::PathBuf {
    #[cfg(test)]
    if let Some(f) = TEST_FILE.with(|f| f.borrow().clone()) {
        return f;
    }
    crate::data::prefs::dir().join("places.json")
}

thread_local! {
    static CACHE: RefCell<Option<Places>> = const { RefCell::new(None) };
    static WATCHERS: RefCell<Vec<(gtk::glib::WeakRef<gtk::Widget>, Rc<dyn Fn()>)>> = const { RefCell::new(Vec::new()) };
    /// Since when the file is sealed and the keyring can't be reached: nothing is written until
    /// it opens (places added meanwhile stay in memory and join the list then).
    static LOCKED: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
    /// The next look asks the keyring again at once.
    static TRY_NOW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The file's places; None while it can't be opened.
fn read_file() -> Option<Places> {
    match crate::data::sealed::read(&path()) {
        crate::data::sealed::Read::Data(b) => Some(crate::intact::parse(&path(), &b).0),
        crate::data::sealed::Read::Missing => Some(Places::default()),
        crate::data::sealed::Read::Locked => None,
    }
}

fn write_file(p: &Places) -> bool {
    crate::saved::json(p, |b| crate::data::sealed::write(&path(), b))
}

/// "Current location" always first; at most MAX_PLACES; the selection points at one of them.
fn tidy(p: &mut Places) {
    p.places.sort_by_key(|x| !x.is_here());
    p.places.truncate(MAX_PLACES);
    if !p.places.iter().any(|x| x.id == p.selected) {
        p.selected = p.places.first().map(|x| x.id.clone()).unwrap_or_default();
    }
}

pub fn get() -> Places {
    let cached = CACHE.with(|c| c.borrow().clone());
    if let Some(p) = cached {
        // The keyring may answer by now: the saved places come back, with the ones added meanwhile.
        if LOCKED.with(|l| l.get()).is_some_and(|t| t.elapsed() > std::time::Duration::from_secs(30)) || TRY_NOW.with(|t| t.take()) {
            match read_file() {
                Some(mut disk) => {
                    LOCKED.with(|l| l.set(None));
                    for x in &p.places {
                        match disk.places.iter_mut().find(|d| d.id == x.id) {
                            Some(d) => *d = x.clone(),
                            None => disk.places.push(x.clone()),
                        }
                    }
                    if !p.selected.is_empty() {
                        disk.selected = p.selected.clone();
                    }
                    tidy(&mut disk);
                    if !p.places.is_empty() {
                        write_file(&disk);
                    }
                    CACHE.with(|c| c.replace(Some(disk.clone())));
                    return disk;
                }
                None => LOCKED.with(|l| l.set(Some(std::time::Instant::now()))),
            }
        }
        return p;
    }
    let p = read_file().unwrap_or_else(|| {
        LOCKED.with(|l| l.set(Some(std::time::Instant::now())));
        Places::default()
    });
    CACHE.with(|c| c.replace(Some(p.clone())));
    p
}

/// False: it couldn't be saved (said by saved.rs), so it's only there until the app closes.
pub fn update(f: impl FnOnce(&mut Places)) -> bool {
    let mut p = get();
    f(&mut p);
    tidy(&mut p);
    let ok = LOCKED.with(|l| l.get()).is_some() || write_file(&p);
    CACHE.with(|c| c.replace(Some(p)));
    tell();
    ok
}

/// The saved places can't be opened now: [get] has only what was added meanwhile.
pub fn locked() -> bool {
    get();
    LOCKED.with(|l| l.get()).is_some()
}

/// [locked], because the keyring doesn't answer.
pub fn silent() -> bool {
    locked() && crate::data::sealed::silent()
}

/// (Called by sealed.rs.) The keyring answered after all: the saved places are back.
#[cfg_attr(test, allow(dead_code))]
pub fn opened() {
    if LOCKED.with(|l| l.get()).is_some() {
        TRY_NOW.with(|t| t.set(true));
        get();
        tell();
    }
}

fn tell() {
    let list: Vec<_> = WATCHERS.with(|w| {
        let mut w = w.borrow_mut();
        w.retain(|(r, _)| r.upgrade().is_some());
        w.iter().map(|(_, f)| f.clone()).collect()
    });
    for f in list {
        f();
    }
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
pub fn add(place: Place) -> bool {
    update(|p| {
        if !p.places.iter().any(|x| x.id == place.id) {
            p.places.push(place.clone());
        }
        p.selected = place.id.clone();
    })
}

pub fn remove(id: &str) {
    let id = id.to_string();
    // (Not saved: the place is back at the next start, and so keeps its weather.)
    if update(|p| p.places.retain(|x| x.id != id)) {
        crate::weather::forget(&id);
    }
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

#[cfg(test)]
mod sealed_tests {
    use super::*;
    use crate::data::sealed;

    fn place(id: &str, name: &str) -> Place {
        Place { id: id.into(), name: name.into(), lat: 51.0, lon: 4.0, ..Default::default() }
    }

    #[test]
    fn sealed_on_disk_moved_from_plain_and_kept_while_locked() {
        let d = std::env::temp_dir().join(format!("skyctrl-places-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        TEST_FILE.with(|f| f.replace(Some(d.join("places.json"))));
        // Places from before encryption: read, and sealed in place.
        std::fs::write(path(), br#"{"places":[{"id":"1","name":"Hometown","lat":51.05,"lon":3.72,"nickname":"Home"}],"selected":"1"}"#).unwrap();
        let p = get();
        assert_eq!((p.places.len(), p.selected.as_str(), p.places[0].title().as_str()), (1, "1", "Home"));
        let disk = std::fs::read(path()).unwrap();
        assert!(sealed::is_sealed(&disk));
        assert!(!disk.windows(8).any(|w| w == b"Hometown"));
        // Changes are written sealed and read back.
        add(place("2", "Seaside"));
        let disk = std::fs::read(path()).unwrap();
        assert!(sealed::is_sealed(&disk) && !disk.windows(7).any(|w| w == b"Seaside"));
        CACHE.with(|c| c.replace(None));
        let p = get();
        assert_eq!(p.places.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["Hometown", "Seaside"]);
        assert_eq!(p.selected, "2");
        // The keyring can't be reached: the file stays as it is; a place added meanwhile is kept.
        CACHE.with(|c| c.replace(None));
        sealed::TEST_KEY.with(|k| k.set(None));
        assert!(get().places.is_empty());
        add(place("3", "Mountain"));
        assert_eq!(std::fs::read(path()).unwrap(), disk);
        // It answers again: the saved places are back, with the new one, and on disk.
        sealed::TEST_KEY.with(|k| k.set(Some([7; 32])));
        LOCKED.with(|l| l.set(Some(std::time::Instant::now() - std::time::Duration::from_secs(60))));
        let p = get();
        assert_eq!(p.places.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["Hometown", "Seaside", "Mountain"]);
        assert_eq!(p.selected, "3");
        CACHE.with(|c| c.replace(None));
        assert_eq!(get().places.len(), 3);
        std::fs::remove_dir_all(&d).ok();
    }
}

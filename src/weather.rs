// SPDX-License-Identifier: GPL-3.0-only
//! Forecasts for your places: the last one of each is kept in ~/.cache/skyctrl (so it shows offline
//! and at once on start), and fetched again when it's older than 15 minutes or you ask. One refresh
//! gets the forecast from the source you picked, air quality and pollen from Open-Meteo, and
//! warnings from MeteoAlarm.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::api;
use crate::data::places::{self, Place};
use crate::data::prefs;
use crate::model::Forecast;
use crate::rt;

/// Fetched again when older than this (when you look at it).
pub const FRESH_SECS: i64 = 15 * 60;

#[derive(Clone, Debug, Default)]
pub struct State {
    pub forecast: Option<Rc<Forecast>>,
    pub loading: bool,
    /// The last refresh failed: why (the older forecast, if any, still shows).
    pub error: Option<String>,
}

thread_local! {
    static STATES: RefCell<HashMap<String, State>> = RefCell::new(HashMap::new());
    static WATCHERS: RefCell<Vec<(gtk::glib::WeakRef<gtk::Widget>, Rc<dyn Fn(&str)>)>> = const { RefCell::new(Vec::new()) };
    static RUNNING: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

fn dir() -> std::path::PathBuf {
    gtk::glib::user_cache_dir().join("skyctrl").join("forecasts")
}

/// The kept forecast's file. Its name is made with the data key, so the folder doesn't list the
/// saved places by their ids; a file still named after the id (before 1.0.4) is renamed.
fn file(id: &str) -> std::path::PathBuf {
    let safe: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    let plain = dir().join(format!("{safe}.json"));
    match crate::data::sealed::opaque_name(id) {
        Some(name) => {
            let hidden = dir().join(format!("{name}.json"));
            if plain.exists() && std::fs::rename(&plain, &hidden).is_err() {
                let _ = std::fs::remove_file(&plain);
            }
            hidden
        }
        None => plain,
    }
}

/// The kept forecast, encrypted at rest ([crate::data::sealed]); none while it can't be opened.
fn load_cached(id: &str) -> Option<Forecast> {
    let crate::data::sealed::Read::Data(b) = crate::data::sealed::read(&file(id)) else { return None };
    serde_json::from_slice::<Forecast>(&b).ok().map(|mut f| {
        f.sanitize();
        f
    })
}

fn save_cached(id: &str, f: &Forecast) {
    if let Ok(j) = serde_json::to_vec(f) {
        // A forecast can be fetched again, so this one does replace a file that can't be opened.
        let _ = crate::data::sealed::write(&file(id), &j);
    }
}

/// What's known for place `id` (the cached forecast is read the first time).
pub fn state(id: &str) -> State {
    if let Some(s) = STATES.with(|s| s.borrow().get(id).cloned()) {
        return s;
    }
    let s = State { forecast: load_cached(id).map(Rc::new), ..Default::default() };
    STATES.with(|m| m.borrow_mut().insert(id.to_string(), s.clone()));
    s
}

pub fn forecast(id: &str) -> Option<Rc<Forecast>> {
    state(id).forecast
}

fn set(id: &str, f: impl FnOnce(&mut State)) {
    let _ = state(id);
    STATES.with(|m| {
        if let Some(s) = m.borrow_mut().get_mut(id) {
            f(s);
        }
    });
    let list: Vec<_> = WATCHERS.with(|w| {
        let mut w = w.borrow_mut();
        w.retain(|(r, _)| r.upgrade().is_some());
        w.iter().map(|(_, f)| f.clone()).collect()
    });
    for f in list {
        f(id);
    }
}

/// Calls `f(place id)` whenever a place's forecast or state changes, while `owner` is alive.
pub fn watch(owner: &impl gtk::prelude::IsA<gtk::Widget>, f: impl Fn(&str) + 'static) {
    use gtk::prelude::*;
    let weak = owner.upcast_ref::<gtk::Widget>().downgrade();
    let slot = crate::ui::widgets::release_when_closed(owner.upcast_ref(), std::rc::Rc::new(f) as std::rc::Rc<dyn Fn(&str)>);
    WATCHERS.with(|w| {
        w.borrow_mut().push((
            weak,
            std::rc::Rc::new(move |x: &str| {
                // No borrow is held while it runs.
                let f = slot.borrow().clone();
                if let Some(f) = f {
                    f(x);
                }
            }),
        ))
    });
}

/// Forgets a removed place's forecast.
pub fn forget(id: &str) {
    crate::data::sealed::delete(&file(id));
    STATES.with(|m| m.borrow_mut().remove(id));
}

/// Clears every kept forecast (Settings → "Clear saved forecasts").
pub fn clear_all() {
    let _ = std::fs::remove_dir_all(dir());
    STATES.with(|m| m.borrow_mut().clear());
}

pub fn is_stale(id: &str) -> bool {
    let s = state(id);
    let src = prefs::load().source;
    match s.forecast {
        Some(f) => crate::time::now() - f.fetched > FRESH_SECS || f.source != src,
        None => true,
    }
}

/// Refreshes when stale (or always with `force`). `done(ok)` runs afterwards on the main thread.
pub fn refresh(id: &str, force: bool, done: impl FnOnce(bool) + 'static) {
    if !force && !is_stale(id) {
        done(true);
        return;
    }
    if RUNNING.with(|r| !r.borrow_mut().insert(id.to_string())) {
        done(true);
        return;
    }
    let id = id.to_string();
    set(&id, |s| s.loading = true);
    rt::spawn_local(async move {
        let r = fetch_place(&id).await;
        RUNNING.with(|r| r.borrow_mut().remove(&id));
        match r {
            Ok(f) => {
                save_cached(&id, &f);
                set(&id, |s| {
                    s.forecast = Some(Rc::new(f));
                    s.loading = false;
                    s.error = None;
                });
                done(true);
            }
            Err(e) => {
                let msg = api::humanize(&e);
                set(&id, |s| {
                    s.loading = false;
                    s.error = Some(msg);
                });
                done(false);
            }
        }
    });
}

/// Finds out where you are for "Current location" (when you allow it), moving it when you've moved.
async fn locate_here() -> anyhow::Result<()> {
    if !prefs::load().use_location {
        return api::fail(0, crate::i18n::t("Location is off for SkyCtrl"));
    }
    match crate::location::current().await {
        crate::location::Fix::At(lat, lon) => {
            places::move_here(lat, lon);
            Ok(())
        }
        crate::location::Fix::Off => api::fail(0, crate::i18n::t("Location is turned off on this phone")),
        crate::location::Fix::NoFix => {
            // The last known spot still works.
            match places::find(places::HERE) {
                Some(p) if p.lat != 0.0 || p.lon != 0.0 => Ok(()),
                _ => api::fail(0, crate::i18n::t("Couldn't find your location")),
            }
        }
    }
}

/// Looks up what warnings need (the NUTS region, and the country for "Current location").
async fn fill_region(p: &Place) -> Place {
    let mut p = p.clone();
    let europe = p.country_code.is_empty() || api::meteoalarm::feed_for(&p.country_code).is_some();
    if p.nuts.is_none() && europe {
        let (lat, lon) = (p.lat, p.lon);
        let found = rt::run(async move { api::geocode::nuts(lat, lon).await }).await;
        // Outside the EU's regions: remember that it was looked up (an empty code).
        let found = match found {
            Ok(None) => Ok(Some(String::new())),
            r => r,
        };
        if let Ok(Some(n)) = found {
            if p.country_code.is_empty() && n.len() >= 2 {
                p.country_code = match &n[..2] {
                    "EL" => "GR".into(),
                    "UK" => "GB".into(),
                    c => c.into(),
                };
            }
            p.nuts = Some(n.clone());
            let (id, nuts, cc) = (p.id.clone(), n, p.country_code.clone());
            places::update(|ps| {
                if let Some(x) = ps.places.iter_mut().find(|x| x.id == id) {
                    x.nuts = Some(nuts);
                    x.country_code = cc;
                }
            });
        }
    }
    p
}

async fn fetch_place(id: &str) -> anyhow::Result<Forecast> {
    if id == places::HERE {
        locate_here().await?;
    }
    let Some(place) = places::find(id) else { return api::fail(0, crate::i18n::t("This place is gone")) };
    if place.is_here() && place.lat == 0.0 && place.lon == 0.0 {
        return api::fail(0, crate::i18n::t("Couldn't find your location"));
    }
    let place = fill_region(&place).await;
    let p = prefs::load();
    let lang = crate::i18n::language();
    let (lat, lon, tz) = (place.lat, place.lon, place.tz.clone());
    let src = p.source.clone();
    let want_air = p.air_quality;
    let want_alerts = p.alerts_shown;
    let old = forecast(id);
    let place2 = place.clone();
    let mut f = rt::run(async move {
        let main = async {
            if src == "met" {
                let mut f = api::met::forecast(lat, lon, tz).await?;
                f.minutely = api::met::nowcast(lat, lon).await.unwrap_or_default();
                Ok::<Forecast, anyhow::Error>(f)
            } else {
                api::openmeteo::forecast(lat, lon).await
            }
        };
        let air = async {
            if want_air { api::openmeteo::air(lat, lon).await.ok() } else { None }
        };
        let alerts = async {
            if want_alerts { Some(api::meteoalarm::alerts(place2, lang).await) } else { Some(Ok(vec![])) }
        };
        let (f, air, alerts) = tokio::join!(main, air, alerts);
        let mut f = f?;
        f.air = air;
        match alerts {
            Some(Ok(a)) => f.alerts = a,
            _ => f.alerts_failed = true,
        }
        Ok::<Forecast, anyhow::Error>(f)
    })
    .await?;
    // A failed alert check keeps the warnings we had.
    if f.alerts_failed {
        if let Some(o) = old {
            f.alerts = o.alerts.clone();
        }
    }
    if f.tz.is_empty() && !place.tz.is_empty() {
        f.tz = place.tz.clone();
    }
    f.sanitize();
    Ok(f)
}

/// The place's time zone, preferring the forecast's own.
pub fn zone(place: &Place) -> crate::time::Zone {
    match forecast(&place.id) {
        Some(f) if !f.tz.is_empty() => crate::time::Zone::new(&f.tz, f.utc_offset),
        _ => place.zone(),
    }
}

/// For the background check: refreshes one place and hands back its new forecast.
pub async fn refresh_now(id: &str) -> Option<Rc<Forecast>> {
    let (tx, rx) = async_channel::bounded::<bool>(1);
    refresh(id, true, move |ok| {
        let _ = tx.try_send(ok);
    });
    let _ = rx.recv().await;
    forecast(id)
}

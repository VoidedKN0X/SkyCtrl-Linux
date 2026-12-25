// SPDX-License-Identifier: GPL-3.0-only
//! Backup and restore: your places (without "Current location") and the plain settings, as JSON.
//! Never the app lock's PIN or keys, and never where you are.

use serde::{Deserialize, Serialize};

use crate::data::places::{Place, Places};
use crate::data::prefs::Prefs;

const APP: &str = "SkyCtrl";
const FORMAT: i64 = 1;
pub const MAX_BYTES: usize = 512 * 1024;

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct ExportedSettings {
    pub theme: Option<String>,
    pub wallpaper_colour: Option<bool>,
    pub reduce_transparency: Option<bool>,
    pub source: Option<String>,
    pub temp_unit: Option<String>,
    pub wind_unit: Option<String>,
    pub precip_unit: Option<String>,
    pub pressure_unit: Option<String>,
    pub distance_unit: Option<String>,
    pub clock: Option<String>,
    pub animations: Option<bool>,
    pub air_quality: Option<bool>,
    pub alerts_shown: Option<bool>,
    pub refresh_minutes: Option<u32>,
    pub notify_alerts: Option<bool>,
    pub notify_alert_level: Option<u8>,
    pub notify_daily: Option<bool>,
    pub daily_time: Option<String>,
    pub notify_current: Option<bool>,
    pub notify_rain: Option<bool>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct SettingsExport {
    pub app: String,
    pub format: i64,
    pub created: Option<String>,
    pub app_version: Option<String>,
    pub places: Vec<Place>,
    pub settings: ExportedSettings,
}

impl Default for SettingsExport {
    fn default() -> Self {
        Self { app: APP.into(), format: FORMAT, created: None, app_version: None, places: vec![], settings: ExportedSettings::default() }
    }
}

pub fn export(places: &Places, p: &Prefs, created: String) -> String {
    let e = SettingsExport {
        created: Some(created),
        app_version: Some(env!("CARGO_PKG_VERSION").into()),
        places: places.places.iter().filter(|x| !x.is_here()).cloned().collect(),
        settings: ExportedSettings {
            theme: Some(p.theme.clone()),
            wallpaper_colour: Some(p.wallpaper_colour),
            reduce_transparency: Some(p.reduce_transparency),
            source: Some(p.source.clone()),
            temp_unit: Some(p.temp_unit.clone()),
            wind_unit: Some(p.wind_unit.clone()),
            precip_unit: Some(p.precip_unit.clone()),
            pressure_unit: Some(p.pressure_unit.clone()),
            distance_unit: Some(p.distance_unit.clone()),
            clock: Some(p.clock.clone()),
            animations: Some(p.animations),
            air_quality: Some(p.air_quality),
            alerts_shown: Some(p.alerts_shown),
            refresh_minutes: Some(p.refresh_minutes),
            notify_alerts: Some(p.notify_alerts),
            notify_alert_level: Some(p.notify_alert_level),
            notify_daily: Some(p.notify_daily),
            daily_time: Some(p.daily_time.clone()),
            notify_current: Some(p.notify_current),
            notify_rain: Some(p.notify_rain),
        },
        ..Default::default()
    };
    serde_json::to_string_pretty(&e).unwrap_or_default()
}

#[derive(Debug, PartialEq)]
pub enum ImportError {
    NotValid,
    TooNew,
}

fn plausible(p: &Place) -> bool {
    !p.is_here()
        && !p.id.is_empty()
        && p.id.len() <= 40
        && !p.name.trim().is_empty()
        && p.name.chars().count() <= 200
        && (-90.0..=90.0).contains(&p.lat)
        && (-180.0..=180.0).contains(&p.lon)
        && p.tz.len() <= 64
}

/// Reads and checks an export. Nothing changes here.
pub fn parse(text: &str) -> Result<SettingsExport, ImportError> {
    let e: SettingsExport = serde_json::from_str(text).map_err(|_| ImportError::NotValid)?;
    if e.app != APP {
        return Err(ImportError::NotValid);
    }
    if e.format > FORMAT {
        return Err(ImportError::TooNew);
    }
    if e.places.len() > crate::data::places::MAX_PLACES || !e.places.iter().all(plausible) {
        return Err(ImportError::NotValid);
    }
    Ok(e)
}

/// Your places that the export doesn't have: restoring removes them. None are removed by one without places.
pub fn removed<'a>(d: &'a Places, e: &SettingsExport) -> Vec<&'a Place> {
    if e.places.is_empty() {
        return vec![];
    }
    d.places.iter().filter(|x| !x.is_here() && !e.places.iter().any(|p| p.id == x.id)).collect()
}

/// Your places become the export's ("Current location" stays as it is). One without places changes none: files made
/// while the places couldn't be read look like that.
pub fn apply_places(d: &mut Places, e: &SettingsExport) {
    if e.places.is_empty() {
        return;
    }
    let mut list: Vec<Place> = d.places.iter().filter(|x| x.is_here()).cloned().collect();
    for p in &e.places {
        if !list.iter().any(|x| x.id == p.id) {
            list.push(p.clone());
        }
    }
    d.places = list;
}

fn one_of(v: &Option<String>, allowed: &[&str]) -> Option<String> {
    v.as_ref().filter(|x| allowed.contains(&x.as_str())).cloned()
}

fn keys(a: &[(&'static str, &'static str)]) -> Vec<&'static str> {
    a.iter().map(|(k, _)| *k).collect()
}

/// The settings with the export's; anything missing or unknown keeps its value.
pub fn apply_settings(p: &mut Prefs, s: &ExportedSettings) {
    use crate::units::{DISTANCE, PRECIP, PRESSURE, TEMP, WIND};
    if let Some(v) = one_of(&s.theme, &["system", "light", "dark", "black"]) {
        p.theme = v;
    }
    if let Some(v) = one_of(&s.source, &["open-meteo", "met"]) {
        p.source = v;
    }
    if let Some(v) = one_of(&s.temp_unit, &keys(&TEMP)) {
        p.temp_unit = v;
    }
    if let Some(v) = one_of(&s.wind_unit, &keys(&WIND)) {
        p.wind_unit = v;
    }
    if let Some(v) = one_of(&s.precip_unit, &keys(&PRECIP)) {
        p.precip_unit = v;
    }
    if let Some(v) = one_of(&s.pressure_unit, &keys(&PRESSURE)) {
        p.pressure_unit = v;
    }
    if let Some(v) = one_of(&s.distance_unit, &keys(&DISTANCE)) {
        p.distance_unit = v;
    }
    if let Some(v) = one_of(&s.clock, &["system", "24", "12"]) {
        p.clock = v;
    }
    if let Some(v) = s.daily_time.as_ref().filter(|t| crate::notify::parse_hm(t).is_some()) {
        p.daily_time = v.clone();
    }
    if let Some(v) = s.refresh_minutes.filter(|m| crate::notify::INTERVALS.contains(m)) {
        p.refresh_minutes = v;
    }
    if let Some(v) = s.notify_alert_level.filter(|l| (2..=4).contains(l)) {
        p.notify_alert_level = v;
    }
    for (src, dst) in [
        (s.wallpaper_colour, &mut p.wallpaper_colour),
        (s.reduce_transparency, &mut p.reduce_transparency),
        (s.animations, &mut p.animations),
        (s.air_quality, &mut p.air_quality),
        (s.alerts_shown, &mut p.alerts_shown),
        (s.notify_alerts, &mut p.notify_alerts),
        (s.notify_daily, &mut p.notify_daily),
        (s.notify_current, &mut p.notify_current),
        (s.notify_rain, &mut p.notify_rain),
    ] {
        if let Some(v) = src {
            *dst = v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let mut d = Places::default();
        d.places.push(Place { id: "here".into(), lat: 1.0, lon: 2.0, ..Default::default() });
        d.places.push(Place { id: "g2800866".into(), name: "Brussels".into(), lat: 50.85, lon: 4.35, tz: "Europe/Brussels".into(), ..Default::default() });
        let mut p = Prefs::default();
        p.temp_unit = "f".into();
        let text = export(&d, &p, "2026-12-14T12:00:00+01:00".into());
        // Never where you are.
        assert!(!text.contains("\"here\""));
        let e = parse(&text).unwrap();
        assert_eq!(e.places.len(), 1);
        let mut q = Prefs::default();
        apply_settings(&mut q, &e.settings);
        assert_eq!(q.temp_unit, "f");
        assert_eq!(parse("{\"app\":\"SkyCtrl\",\"format\":2}").err(), Some(ImportError::TooNew));
        assert_eq!(parse("{\"app\":\"Other\"}").err(), Some(ImportError::NotValid));
    }

    #[test]
    fn a_backup_without_places_removes_none() {
        let place = |id: &str, name: &str| Place { id: id.into(), name: name.into(), ..Default::default() };
        let here = || Places { places: vec![place(crate::data::places::HERE, ""), place("1", "Hometown"), place("2", "Seaside")], selected: "2".into() };
        let names = |d: &Places| d.places.iter().map(|x| x.name.clone()).collect::<Vec<_>>();
        // (As one written while the places couldn't be read.)
        let mut d = here();
        let empty = SettingsExport::default();
        assert!(removed(&d, &empty).is_empty());
        apply_places(&mut d, &empty);
        assert_eq!(names(&d), ["", "Hometown", "Seaside"]);
        // One with places says which of yours it doesn't have.
        let some = SettingsExport { places: vec![place("1", "Hometown"), place("3", "Mountain")], ..Default::default() };
        assert_eq!(removed(&d, &some).iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["Seaside"]);
        apply_places(&mut d, &some);
        assert_eq!(names(&d), ["", "Hometown", "Mountain"]);
    }
}

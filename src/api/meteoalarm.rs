// SPDX-License-Identifier: GPL-3.0-only
//! Official weather warnings in Europe from MeteoAlarm (feeds.meteoalarm.org), the feed every
//! national weather service sends its warnings to (in Belgium the KMI/IRM). A warning counts for a
//! place when the place lies in one of its areas: inside its polygon, in its NUTS region, or in an
//! area with the same name as the place's province or municipality.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde::Deserialize;

use crate::data::places::Place;
use crate::model::Alert;

/// MeteoAlarm members: ISO country code → feed name.
const FEEDS: [(&str, &str); 38] = [
    ("AT", "austria"),
    ("BE", "belgium"),
    ("BA", "bosnia-herzegovina"),
    ("BG", "bulgaria"),
    ("HR", "croatia"),
    ("CY", "cyprus"),
    ("CZ", "czechia"),
    ("DK", "denmark"),
    ("EE", "estonia"),
    ("FI", "finland"),
    ("FR", "france"),
    ("DE", "germany"),
    ("GR", "greece"),
    ("HU", "hungary"),
    ("IS", "iceland"),
    ("IE", "ireland"),
    ("IL", "israel"),
    ("IT", "italy"),
    ("LV", "latvia"),
    ("LT", "lithuania"),
    ("LU", "luxembourg"),
    ("MT", "malta"),
    ("MD", "moldova"),
    ("ME", "montenegro"),
    ("NL", "netherlands"),
    ("MK", "republic-of-north-macedonia"),
    ("NO", "norway"),
    ("PL", "poland"),
    ("PT", "portugal"),
    ("RO", "romania"),
    ("RS", "serbia"),
    ("SK", "slovakia"),
    ("SI", "slovenia"),
    ("ES", "spain"),
    ("SE", "sweden"),
    ("CH", "switzerland"),
    ("UA", "ukraine"),
    ("GB", "united-kingdom"),
];

pub fn feed_for(country_code: &str) -> Option<&'static str> {
    let cc = country_code.to_ascii_uppercase();
    FEEDS.iter().find(|(c, _)| *c == cc).map(|(_, f)| *f)
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct Feed {
    warnings: Vec<Warning>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct Warning {
    alert: Cap,
    uuid: String,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
struct Cap {
    identifier: String,
    msg_type: String,
    info: Vec<Info>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct Info {
    language: String,
    area: Vec<Area>,
    event: String,
    headline: String,
    description: String,
    instruction: String,
    onset: String,
    effective: String,
    expires: String,
    #[serde(rename = "senderName")]
    sender_name: String,
    web: String,
    parameter: Vec<NameValue>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct Area {
    #[serde(rename = "areaDesc")]
    area_desc: String,
    geocode: Vec<NameValue>,
    polygon: Vec<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct NameValue {
    #[serde(rename = "valueName")]
    value_name: String,
    value: String,
}

static CACHE: Mutex<Option<HashMap<&'static str, (i64, Arc<Feed>)>>> = Mutex::new(None);

/// Tests: forget the cached feeds.
#[cfg(all(test, feature = "testhooks"))]
pub fn clear_cache() {
    if let Ok(mut c) = CACHE.lock() {
        *c = None;
    }
}

async fn feed(name: &'static str) -> anyhow::Result<Arc<Feed>> {
    let now = crate::time::now();
    if let Some((at, f)) = CACHE.lock().ok().and_then(|c| c.as_ref().and_then(|m| m.get(name).cloned())) {
        if now - at < 600 {
            return Ok(f);
        }
    }
    let f: Feed = super::get_json(&super::url("feeds.meteoalarm.org", &format!("/api/v1/warnings/feeds-{name}"))).await?;
    let f = Arc::new(f);
    if let Ok(mut c) = CACHE.lock() {
        c.get_or_insert_with(HashMap::new).insert(name, (now, f.clone()));
    }
    Ok(f)
}

fn time(s: &str) -> i64 {
    gtk::glib::DateTime::from_iso8601(s, None).map(|d| d.to_unix()).unwrap_or(0)
}

/// "3; orange; Severe" → 3.
fn level(info: &Info) -> u8 {
    info.parameter.iter().find(|p| p.value_name == "awareness_level").and_then(|p| p.value.split(';').next()).and_then(|n| n.trim().parse().ok()).unwrap_or(0)
}

fn in_polygon(lat: f64, lon: f64, poly: &str) -> bool {
    let pts: Vec<(f64, f64)> = poly
        .split_whitespace()
        .filter_map(|p| {
            let (a, b) = p.split_once(',')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        })
        .collect();
    if pts.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (yi, xi) = pts[i];
        let (yj, xj) = pts[j];
        if ((yi > lat) != (yj > lat)) && (lon < (xj - xi) * (lat - yi) / (yj - yi) + xi) {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn norm(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            '-' | '\'' | '’' => ' ',
            c => c,
        })
        .collect::<String>()
        .split_whitespace()
        .filter(|w| !["province", "provincie", "de", "du", "of", "la", "le", "kreis", "landkreis", "stadt", "region", "gewest", "région", "regio", "département"].contains(w))
        .collect::<Vec<_>>()
        .join(" ")
}

fn area_matches(a: &Area, place: &Place) -> bool {
    if a.polygon.iter().any(|p| in_polygon(place.lat, place.lon, p)) {
        return true;
    }
    if let Some(nuts) = place.nuts.as_deref() {
        if a.geocode.iter().any(|g| g.value_name.to_ascii_uppercase().starts_with("NUTS") && g.value.len() >= 3 && nuts.starts_with(&g.value)) {
            return true;
        }
    }
    // Areas without a shape or a NUTS code: by name (province, district, municipality).
    if a.polygon.is_empty() {
        let d = norm(&a.area_desc);
        if !d.is_empty() && place.admins.iter().chain(std::iter::once(&place.name)).any(|n| norm(n) == d) {
            return true;
        }
    }
    false
}

/// The warnings for `place` that are on now or coming, in the app's language where the service sends
/// it (most send their own languages and English). Green ("no particular awareness") ones are left out.
pub async fn alerts(place: Place, lang: &'static str) -> anyhow::Result<Vec<Alert>> {
    let Some(name) = feed_for(&place.country_code) else { return Ok(vec![]) };
    let feed = feed(name).await?;
    let now = crate::time::now();
    let mut out: Vec<Alert> = vec![];
    for w in &feed.warnings {
        if w.alert.msg_type.eq_ignore_ascii_case("cancel") || w.alert.info.is_empty() {
            continue;
        }
        let matched = w.alert.info.iter().any(|i| i.area.iter().any(|a| area_matches(a, &place)));
        if !matched {
            continue;
        }
        let pick = w
            .alert
            .info
            .iter()
            .find(|i| i.language.to_lowercase().starts_with(lang))
            .or_else(|| w.alert.info.iter().find(|i| i.language.to_lowercase().starts_with("en")))
            .unwrap_or(&w.alert.info[0]);
        let lvl = level(pick);
        let expires = time(&pick.expires);
        if lvl < 2 || (expires > 0 && expires < now) {
            continue;
        }
        let area = pick.area.iter().find(|a| area_matches(a, &place)).or(pick.area.first()).map(|a| a.area_desc.clone()).unwrap_or_default();
        let onset = if pick.onset.is_empty() { time(&pick.effective) } else { time(&pick.onset) };
        let id = if w.uuid.is_empty() { w.alert.identifier.clone() } else { w.uuid.clone() };
        let a = Alert {
            id,
            event: pick.event.clone(),
            headline: pick.headline.clone(),
            description: pick.description.clone(),
            instruction: pick.instruction.clone(),
            level: lvl.min(4),
            onset,
            expires,
            sender: pick.sender_name.clone(),
            web: pick.web.clone(),
            area,
        };
        // The same warning is often sent again as an update: keep one per event and time.
        if !out.iter().any(|o| o.event == a.event && o.onset == a.onset && o.expires == a.expires) {
            out.push(a);
        }
    }
    out.sort_by(|a, b| b.level.cmp(&a.level).then(a.onset.cmp(&b.onset)));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching() {
        let p = Place { name: "Brussels".into(), lat: 50.8467, lon: 4.3525, nuts: Some("BE100".into()), admins: vec!["Brussels Capital".into()], country_code: "BE".into(), ..Default::default() };
        let a = Area { area_desc: "Brussel".into(), geocode: vec![NameValue { value_name: "NUTS2".into(), value: "BE10".into() }], polygon: vec![] };
        assert!(area_matches(&a, &p));
        let b = Area { area_desc: "Luik".into(), geocode: vec![NameValue { value_name: "NUTS2".into(), value: "BE33".into() }], polygon: vec![] };
        assert!(!area_matches(&b, &p));
        let poly = Area { area_desc: "X".into(), geocode: vec![], polygon: vec!["50.0,4.0 51.0,4.0 51.0,5.0 50.0,5.0 50.0,4.0".into()] };
        assert!(area_matches(&poly, &p));
        let name = Area { area_desc: "Province of Brussels-Capital".into(), geocode: vec![], polygon: vec![] };
        // By name when there is no shape or region code.
        assert!(area_matches(&name, &p));
        assert_eq!(feed_for("be"), Some("belgium"));
    }
}

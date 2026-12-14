// SPDX-License-Identifier: GPL-3.0-only
//! Finding places by name (Open-Meteo's geocoding, from GeoNames), and which statistical region
//! (NUTS) a place is in, from the EU's GISCO service, to match MeteoAlarm warnings.

use serde::Deserialize;

use crate::data::places::Place;

#[derive(Deserialize, Default)]
#[serde(default)]
struct Results {
    results: Vec<Hit>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Hit {
    id: i64,
    name: String,
    latitude: f64,
    longitude: f64,
    country_code: String,
    country: String,
    timezone: String,
    admin1: String,
    admin2: String,
    admin3: String,
    admin4: String,
    population: Option<i64>,
}

/// Places called `name`, in the app's language.
pub async fn search(name: String, lang: &'static str) -> anyhow::Result<Vec<Place>> {
    let u = super::url("geocoding-api.open-meteo.com", &format!("/v1/search?name={}&count=20&language={lang}&format=json", super::enc(name.trim())));
    let r: Results = super::get_json(&u).await?;
    Ok(r
        .results
        .into_iter()
        .map(|h| Place {
            id: format!("g{}", h.id),
            name: h.name,
            region: [h.admin1.clone(), h.admin2.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "),
            admins: [h.admin1, h.admin2, h.admin3, h.admin4].into_iter().filter(|s| !s.is_empty()).collect(),
            country: h.country,
            country_code: h.country_code,
            lat: h.latitude,
            lon: h.longitude,
            tz: h.timezone,
            population: h.population.unwrap_or(0),
            ..Default::default()
        })
        .collect())
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Nuts {
    features: Vec<NutsFeature>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct NutsFeature {
    id: String,
}

/// The NUTS 3 region holding the point ("BE100"), or None outside the EU's regions.
pub async fn nuts(lat: f64, lon: f64) -> anyhow::Result<Option<String>> {
    let u = super::url("gisco-services.ec.europa.eu", &format!("/id/nuts?x={lon:.4}&y={lat:.4}&proj=4326&geometry=N&year=2021"));
    let r: Nuts = super::get_json(&u).await?;
    Ok(r.features.into_iter().map(|f| f.id).filter(|id| id.len() >= 2).max_by_key(|id| id.len()))
}

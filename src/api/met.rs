// SPDX-License-Identifier: GPL-3.0-only
//! MET Norway's Locationforecast 2.0 (api.met.no, CC BY 4.0, no key): about 10 days, hourly for the
//! first two and a half, then every 6 hours. Days are put together from those hours in the place's
//! time zone.

use serde_json::Value;

use crate::model::{Cond, Current, Forecast, Hour, Minute};
use crate::time::Zone;

fn f(v: &Value, path: &[&str]) -> Option<f64> {
    let mut x = v;
    for p in path {
        x = x.get(*p)?;
    }
    x.as_f64()
}

fn s<'a>(v: &'a Value, path: &[&str]) -> Option<&'a str> {
    let mut x = v;
    for p in path {
        x = x.get(*p)?;
    }
    x.as_str()
}

fn parse_time(iso: &str) -> Option<i64> {
    gtk::glib::DateTime::from_iso8601(iso, None).ok().map(|d| d.to_unix())
}

pub async fn forecast(lat: f64, lon: f64, tz: String) -> anyhow::Result<Forecast> {
    // MET asks for at most 4 decimals.
    let q = format!("/weatherapi/locationforecast/2.0/complete?lat={lat:.4}&lon={lon:.4}");
    let v: Value = super::get_json(&super::url("api.met.no", &q)).await?;
    let zone = if tz.is_empty() { Zone::local() } else { Zone::new(&tz, 0) };
    let series = v.pointer("/properties/timeseries").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let mut hourly: Vec<Hour> = vec![];
    let mut all: Vec<Hour> = vec![];
    let mut extremes: Vec<(i64, f64, f64)> = vec![];
    for e in &series {
        let Some(time) = s(e, &["time"]).and_then(parse_time) else { continue };
        let d = e.get("data").cloned().unwrap_or(Value::Null);
        let inst = d.pointer("/instant/details").cloned().unwrap_or(Value::Null);
        let Some(temp) = f(&inst, &["air_temperature"]) else { continue };
        let one = d.get("next_1_hours");
        let six = d.get("next_6_hours");
        let block = one.or(six);
        let symbol = block.and_then(|b| s(b, &["summary", "symbol_code"])).unwrap_or("cloudy");
        let alt = crate::astro::sun_altitude(time + if one.is_some() { 1800 } else { 3 * 3600 }, lat, lon);
        let h = Hour {
            time,
            temp,
            feels: None,
            precip: block.and_then(|b| f(b, &["details", "precipitation_amount"])).unwrap_or(0.0),
            precip_prob: block.and_then(|b| f(b, &["details", "probability_of_precipitation"])),
            cond: Cond::from_met(symbol),
            day: alt > -0.833,
            wind: f(&inst, &["wind_speed"]).unwrap_or(0.0) * 3.6,
            gust: f(&inst, &["wind_speed_of_gust"]).map(|g| g * 3.6),
            wind_dir: f(&inst, &["wind_from_direction"]),
            humidity: f(&inst, &["relative_humidity"]),
            dew_point: f(&inst, &["dew_point_temperature"]),
            pressure: f(&inst, &["air_pressure_at_sea_level"]),
            cloud: f(&inst, &["cloud_area_fraction"]),
            visibility: None,
            uv: f(&inst, &["ultraviolet_index_clear_sky"]),
        };
        if let Some(six) = six {
            if let (Some(mx), Some(mn)) = (f(six, &["details", "air_temperature_max"]), f(six, &["details", "air_temperature_min"])) {
                extremes.push((zone.day_start(time + 3 * 3600), mx, mn));
            }
        }
        if one.is_some() {
            hourly.push(h.clone());
        }
        all.push(h);
    }
    if hourly.is_empty() {
        return super::fail(0, crate::i18n::t("The weather service sent something unexpected"));
    }
    // Days: hourly entries while there are any, the 6-hour ones after.
    let last_hourly = hourly.last().map(|h| h.time).unwrap_or(0);
    let mut for_days: Vec<Hour> = hourly.clone();
    for h in &all {
        if h.time > last_hourly {
            for_days.push(h.clone());
        }
    }
    let mut daily = crate::model::days_from_hours(&for_days, &zone);
    for d in &mut daily {
        for (day, mx, mn) in &extremes {
            if *day == d.time {
                d.max = d.max.max(*mx);
                d.min = d.min.min(*mn);
            }
        }
    }
    let now = crate::time::now();
    let cur = hourly.iter().rev().find(|h| h.time <= now).or(hourly.first()).cloned().unwrap_or_default();
    let current = Current {
        time: cur.time,
        temp: cur.temp,
        // MET's "apparent_air_temperature" isn't in every answer: work it out.
        feels: feels_like(cur.temp, cur.wind, cur.humidity),
        humidity: cur.humidity,
        dew_point: cur.dew_point,
        pressure: cur.pressure,
        wind: cur.wind,
        wind_dir: cur.wind_dir,
        gust: cur.gust,
        cloud: cur.cloud,
        visibility: None,
        uv: cur.uv,
        precip: cur.precip,
        cond: cur.cond,
        day: cur.day,
    };
    for h in &mut hourly {
        h.feels = Some(feels_like(h.temp, h.wind, h.humidity));
    }
    Ok(Forecast {
        source: "met".into(),
        fetched: now,
        tz: tz.clone(),
        utc_offset: zone.at(now).map(|d| d.utc_offset().as_seconds()).unwrap_or(0),
        lat,
        lon,
        elevation: v.pointer("/geometry/coordinates/2").and_then(|x| x.as_f64()),
        current,
        minutely: vec![],
        hourly,
        daily,
        air: None,
        alerts: vec![],
        alerts_failed: false,
    })
}

/// The next two hours from Open-Meteo, to go with MET Norway's forecast (MET's own nowcast only
/// covers the Nordic countries).
pub async fn nowcast(lat: f64, lon: f64) -> anyhow::Result<Vec<Minute>> {
    let q = format!("/v1/forecast?latitude={lat:.4}&longitude={lon:.4}&minutely_15=precipitation&forecast_minutely_15=8&timeformat=unixtime");
    let v: Value = super::get_json(&super::url("api.open-meteo.com", &q)).await?;
    let t = v.pointer("/minutely_15/time").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let p = v.pointer("/minutely_15/precipitation").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    Ok(t.iter().zip(p.iter()).filter_map(|(t, p)| Some(Minute { time: t.as_i64()?, precip: p.as_f64()? })).collect())
}

/// Apparent temperature: wind chill when cold and windy, heat index when hot and humid (°C, km/h).
pub fn feels_like(t: f64, wind_kmh: f64, rh: Option<f64>) -> f64 {
    if t <= 10.0 && wind_kmh > 4.8 {
        let v = wind_kmh.powf(0.16);
        return 13.12 + 0.6215 * t - 11.37 * v + 0.3965 * t * v;
    }
    if let Some(rh) = rh.filter(|_| t >= 27.0) {
        let tf = t * 9.0 / 5.0 + 32.0;
        let hi = -42.379 + 2.04901523 * tf + 10.14333127 * rh - 0.22475541 * tf * rh - 0.00683783 * tf * tf - 0.05481717 * rh * rh + 0.00122874 * tf * tf * rh + 0.00085282 * tf * rh * rh - 0.00000199 * tf * tf * rh * rh;
        return (hi - 32.0) * 5.0 / 9.0;
    }
    t
}

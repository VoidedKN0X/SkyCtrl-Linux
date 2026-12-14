// SPDX-License-Identifier: GPL-3.0-only
//! Open-Meteo (open-meteo.com, CC BY 4.0, no key): the forecast (best model for the place, 16 days),
//! the next two hours in 15-minute steps, and air quality with pollen (CAMS).

use serde_json::Value;

use crate::model::{Air, Cond, Current, Day, Forecast, Hour, Minute};

const CURRENT: &str = "temperature_2m,relative_humidity_2m,apparent_temperature,is_day,precipitation,weather_code,cloud_cover,pressure_msl,wind_speed_10m,wind_direction_10m,wind_gusts_10m,dew_point_2m,visibility,uv_index";
const HOURLY: &str = "temperature_2m,apparent_temperature,precipitation_probability,precipitation,weather_code,is_day,wind_speed_10m,wind_gusts_10m,wind_direction_10m,relative_humidity_2m,dew_point_2m,pressure_msl,cloud_cover,visibility,uv_index";
const DAILY: &str = "weather_code,temperature_2m_max,temperature_2m_min,precipitation_sum,precipitation_probability_max,precipitation_hours,wind_speed_10m_max,wind_gusts_10m_max,wind_direction_10m_dominant,uv_index_max";
const AIR: &str = "european_aqi,us_aqi,pm10,pm2_5,nitrogen_dioxide,ozone,sulphur_dioxide,carbon_monoxide,alder_pollen,birch_pollen,grass_pollen,mugwort_pollen,olive_pollen,ragweed_pollen";
pub const POLLEN: [&str; 6] = ["alder", "birch", "grass", "mugwort", "olive", "ragweed"];

fn col(v: &Value, block: &str, name: &str) -> Vec<Option<f64>> {
    let mut c: Vec<Option<f64>> = v.get(block).and_then(|b| b.get(name)).and_then(|a| a.as_array()).map(|a| a.iter().map(|x| x.as_f64()).collect()).unwrap_or_default();
    // Times (unix seconds) only between 1970 and 2100: anything else is broken data.
    if name == "time" {
        for t in &mut c {
            *t = t.filter(|t| (0.0..4.1e9).contains(t));
        }
    }
    c
}

fn num(v: &Value, block: &str, name: &str) -> Option<f64> {
    v.get(block).and_then(|b| b.get(name)).and_then(|x| x.as_f64())
}

fn at(c: &[Option<f64>], i: usize) -> Option<f64> {
    c.get(i).copied().flatten()
}

pub async fn forecast(lat: f64, lon: f64) -> anyhow::Result<Forecast> {
    let q = format!(
        "/v1/forecast?latitude={lat:.4}&longitude={lon:.4}&current={CURRENT}&minutely_15=precipitation&forecast_minutely_15=8&hourly={HOURLY}&daily={DAILY}&timezone=auto&forecast_days=16&timeformat=unixtime"
    );
    let v: Value = super::get_json(&super::url("api.open-meteo.com", &q)).await?;
    let mut f = Forecast {
        source: "open-meteo".into(),
        fetched: crate::time::now(),
        tz: v.get("timezone").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        utc_offset: v.get("utc_offset_seconds").and_then(|x| x.as_i64()).unwrap_or(0),
        lat,
        lon,
        elevation: v.get("elevation").and_then(|x| x.as_f64()),
        ..Default::default()
    };
    let n = |name: &str| num(&v, "current", name);
    f.current = Current {
        time: n("time").unwrap_or(0.0) as i64,
        temp: n("temperature_2m").unwrap_or(0.0),
        feels: n("apparent_temperature").or(n("temperature_2m")).unwrap_or(0.0),
        humidity: n("relative_humidity_2m"),
        dew_point: n("dew_point_2m"),
        pressure: n("pressure_msl"),
        wind: n("wind_speed_10m").unwrap_or(0.0),
        wind_dir: n("wind_direction_10m"),
        gust: n("wind_gusts_10m"),
        cloud: n("cloud_cover"),
        visibility: n("visibility"),
        uv: n("uv_index"),
        precip: n("precipitation").unwrap_or(0.0),
        cond: Cond::from_wmo(n("weather_code").unwrap_or(3.0) as i64),
        day: n("is_day").unwrap_or(1.0) > 0.5,
    };
    let mt = col(&v, "minutely_15", "time");
    let mp = col(&v, "minutely_15", "precipitation");
    for (i, t) in mt.iter().enumerate() {
        if let (Some(t), Some(p)) = (t, at(&mp, i)) {
            f.minutely.push(Minute { time: *t as i64, precip: p });
        }
    }
    let ht = col(&v, "hourly", "time");
    let cols: Vec<Vec<Option<f64>>> = HOURLY.split(',').map(|c| col(&v, "hourly", c)).collect();
    let h = |name: &str, i: usize| HOURLY.split(',').position(|c| c == name).and_then(|k| at(&cols[k], i));
    for (i, t) in ht.iter().enumerate() {
        let Some(t) = t else { continue };
        let Some(temp) = h("temperature_2m", i) else { continue };
        f.hourly.push(Hour {
            time: *t as i64,
            temp,
            feels: h("apparent_temperature", i),
            precip: h("precipitation", i).unwrap_or(0.0),
            precip_prob: h("precipitation_probability", i),
            cond: Cond::from_wmo(h("weather_code", i).unwrap_or(3.0) as i64),
            day: h("is_day", i).unwrap_or(1.0) > 0.5,
            wind: h("wind_speed_10m", i).unwrap_or(0.0),
            gust: h("wind_gusts_10m", i),
            wind_dir: h("wind_direction_10m", i),
            humidity: h("relative_humidity_2m", i),
            dew_point: h("dew_point_2m", i),
            pressure: h("pressure_msl", i),
            cloud: h("cloud_cover", i),
            visibility: h("visibility", i),
            uv: h("uv_index", i),
        });
    }
    let dt = col(&v, "daily", "time");
    let dcols: Vec<Vec<Option<f64>>> = DAILY.split(',').map(|c| col(&v, "daily", c)).collect();
    let d = |name: &str, i: usize| DAILY.split(',').position(|c| c == name).and_then(|k| at(&dcols[k], i));
    for (i, t) in dt.iter().enumerate() {
        let Some(t) = t else { continue };
        let (Some(max), Some(min)) = (d("temperature_2m_max", i), d("temperature_2m_min", i)) else { continue };
        f.daily.push(Day {
            time: *t as i64,
            cond: Cond::from_wmo(d("weather_code", i).unwrap_or(3.0) as i64),
            max,
            min,
            precip: d("precipitation_sum", i).unwrap_or(0.0),
            precip_prob: d("precipitation_probability_max", i),
            precip_hours: d("precipitation_hours", i),
            wind: d("wind_speed_10m_max", i).unwrap_or(0.0),
            gust: d("wind_gusts_10m_max", i),
            wind_dir: d("wind_direction_10m_dominant", i),
            uv: d("uv_index_max", i),
        });
    }
    if f.hourly.is_empty() {
        return super::fail(0, crate::i18n::t("The weather service sent something unexpected"));
    }
    Ok(f)
}

/// Air quality and pollen for the next days (CAMS Europe, with CAMS global as a fallback when the
/// European data is missing). Pollen only in Europe.
pub async fn air(lat: f64, lon: f64) -> anyhow::Result<Air> {
    let base = format!("/v1/air-quality?latitude={lat:.4}&longitude={lon:.4}&hourly={AIR}&forecast_days=5&timezone=auto&timeformat=unixtime");
    let v: Value = super::get_json(&super::url("air-quality-api.open-meteo.com", &base)).await?;
    let mut a = parse_air(&v);
    // CAMS Europe sometimes sends only zeros for a while (an impossible index of 0): then the global model.
    let broken = a.eu_aqi.is_none_or(|x| x <= 0.0) && a.pm2_5.is_none_or(|x| x <= 0.0) && a.pm10.is_none_or(|x| x <= 0.0);
    if broken {
        if let Ok(g) = super::get_json::<Value>(&super::url("air-quality-api.open-meteo.com", &format!("{base}&domains=cams_global"))).await {
            let mut b = parse_air(&g);
            if b.eu_aqi.is_some_and(|x| x > 0.0) {
                b.pollen = a.pollen.clone();
                a = b;
            }
        }
    }
    Ok(a)
}

fn parse_air(v: &Value) -> Air {
    let offset = v.get("utc_offset_seconds").and_then(|x| x.as_i64()).unwrap_or(0);
    let tz = v.get("timezone").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let zone = crate::time::Zone::new(&tz, offset);
    let times: Vec<Option<f64>> = col(v, "hourly", "time");
    let c = |name: &str| col(v, "hourly", name);
    let eu = c("european_aqi");
    let now = crate::time::now();
    // The latest hour that has started and has values (the newest hours can be empty).
    let idx = (0..times.len()).rev().find(|&i| times[i].is_some_and(|t| (t as i64) <= now) && at(&eu, i).is_some()).or_else(|| (0..times.len()).find(|&i| at(&eu, i).is_some()));
    let mut a = Air::default();
    if let Some(i) = idx {
        a.time = times[i].unwrap_or(0.0) as i64;
        a.eu_aqi = at(&eu, i);
        a.us_aqi = at(&c("us_aqi"), i);
        a.pm10 = at(&c("pm10"), i);
        a.pm2_5 = at(&c("pm2_5"), i);
        a.no2 = at(&c("nitrogen_dioxide"), i);
        a.o3 = at(&c("ozone"), i);
        a.so2 = at(&c("sulphur_dioxide"), i);
        a.co = at(&c("carbon_monoxide"), i);
        for k in POLLEN {
            let col = c(&format!("{k}_pollen"));
            // Pollen is sometimes missing for the latest hours: look a few hours back.
            let val = (0..=i).rev().take(6).find_map(|j| at(&col, j));
            if let Some(p) = val {
                a.pollen.push((k.to_string(), p));
            }
        }
    }
    let mut daily: Vec<(i64, f64)> = vec![];
    for (i, t) in times.iter().enumerate() {
        let (Some(t), Some(e)) = (t, at(&eu, i)) else { continue };
        let t = *t as i64;
        if t.saturating_add(3600) > now {
            a.hourly.push((t, e));
        }
        let d = zone.day_start(t);
        match daily.last_mut() {
            Some((day, m)) if *day == d => *m = m.max(e),
            _ => daily.push((d, e)),
        }
    }
    a.daily = daily.into_iter().filter(|(d, _)| d.saturating_add(86400) > now).collect();
    a
}

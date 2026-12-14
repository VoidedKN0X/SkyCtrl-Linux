// SPDX-License-Identifier: GPL-3.0-only
//! Hostile server data: every weather service answer replaced by errors, rate limits, broken bodies
//! and recorded answers with fields made null, of the wrong type, huge or very long. Fetching,
//! parsing and everything the screens work out from a forecast must fail gracefully, never panic.
//! `cargo test --features testhooks`; `FUZZ_RECORD=src/fuzz-fixtures` records fresh answers.

use crate::fuzzmock::{mutate, plain_cases, Mock, Rng};
use crate::model::Forecast;
use serde_json::Value;

const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/fuzz-fixtures");

fn exercise(fc: &Forecast) {
    // As fetch_place does with every answer.
    let mut fc = fc.clone();
    fc.sanitize();
    let fc = &fc;
    let now = crate::time::now();
    let z = crate::time::Zone::new(&fc.tz, fc.utc_offset);
    let _ = crate::model::days_from_hours(&fc.hourly, &z);
    for h in fc.hours_from(now).iter().take(60) {
        let _ = (crate::units::temp(h.temp), crate::units::wind(h.wind), crate::units::precip(h.precip));
        let _ = (h.wind_dir.map(crate::units::compass), h.uv.map(crate::units::uv_level), h.pressure.map(crate::units::pressure), h.visibility.map(crate::units::distance));
        let _ = (crate::time::hour(&z, h.time), z.day_start(h.time), z.parts(h.time));
    }
    for d in fc.days_from(now) {
        let _ = (crate::units::temp(d.max), crate::units::temp(d.min), z.parts(d.time));
        let _ = crate::astro::sun(d.time + 43200, fc.lat, fc.lon);
        let _ = crate::astro::moon_times(d.time, fc.lat, fc.lon);
    }
    let _ = fc.today(now);
    let _ = fc.active_alerts(now);
    let _ = crate::astro::moon_phase(now);
}

#[test]
fn hostile_answers_never_panic() {
    let tmp = std::env::temp_dir().join(format!("skyctrl-fuzz-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&tmp);
    // Never touch the real settings or caches.
    unsafe {
        std::env::set_var("HOME", &tmp);
        std::env::set_var("XDG_CONFIG_HOME", tmp.join("config"));
        std::env::set_var("XDG_CACHE_HOME", tmp.join("cache"));
        std::env::set_var("XDG_DATA_HOME", tmp.join("data"));
    }
    let mock = Mock::start();
    unsafe { std::env::set_var("SKYCTRL_TEST_BASE", &mock.base) };
    let rt = crate::rt::rt();
    let place = || crate::data::places::Place { id: "p".into(), name: "Gent".into(), country_code: "BE".into(), lat: 51.05, lon: 3.72, tz: "Europe/Brussels".into(), ..Default::default() };
    // Each endpoint: (fixture name, call).
    type Call = Box<dyn Fn() -> Option<Forecast>>;
    let calls: Vec<(&str, Call)> = vec![
        ("_api_open_meteo_com_v1_forecast", Box::new(move || rt.block_on(crate::api::openmeteo::forecast(51.05, 3.72)).ok())),
        ("_air_quality_api_open_meteo_com_v1_air_quality", Box::new(move || {
            let _ = rt.block_on(crate::api::openmeteo::air(51.05, 3.72));
            None
        })),
        ("_api_met_no_weatherapi_locationforecast_2_0_complete", Box::new(move || rt.block_on(crate::api::met::forecast(51.05, 3.72, "Europe/Brussels".into())).ok())),
        ("_geocoding_api_open_meteo_com_v1_search", Box::new(move || {
            if let Ok(ps) = rt.block_on(crate::api::geocode::search("Gent".into(), "nl")) {
                for p in ps {
                    let _ = (p.title(), p.zone());
                    let _ = crate::astro::sun(crate::time::now(), p.lat, p.lon);
                }
            }
            None
        })),
        ("_gisco_services_ec_europa_eu_id_nuts", Box::new(move || {
            let _ = rt.block_on(crate::api::geocode::nuts(51.05, 3.72));
            None
        })),
        ("_feeds_meteoalarm_org_api_v1_warnings_feeds_belgium", Box::new(move || {
            crate::api::meteoalarm::clear_cache();
            if let Ok(a) = rt.block_on(crate::api::meteoalarm::alerts(place(), "nl")) {
                let fc = Forecast { alerts: a, ..Default::default() };
                return Some(fc);
            }
            None
        })),
    ];
    if let Ok(dir) = std::env::var("FUZZ_RECORD") {
        let _ = std::fs::create_dir_all(&dir);
        for (_, c) in &calls {
            c();
        }
        return;
    }
    let mut rng = Rng::new(7);
    for (name, call) in &calls {
        for (st, body, trunc) in plain_cases() {
            mock.answer(st, body, trunc);
            if let Some(fc) = call() {
                exercise(&fc);
            }
        }
        let Ok(text) = std::fs::read_to_string(format!("{FIX}/{name}.json")) else { panic!("no fixture {name}") };
        let base: Value = serde_json::from_str(&text).unwrap();
        mock.answer(200, text.clone(), false);
        assert!(name.contains("air") || name.contains("gisco") || name.contains("geocoding") || call().is_some(), "{name}: the recorded answer must parse");
        mock.answer(200, text.clone(), true);
        let _ = call();
        for i in 0..250 {
            let m = mutate(&base, &mut rng, 1 + i % 6);
            mock.answer(200, serde_json::to_vec(&m).unwrap(), false);
            if let Some(fc) = call() {
                exercise(&fc);
            }
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
}

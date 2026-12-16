// SPDX-License-Identifier: GPL-3.0-only
//! Units you picked in Settings, and how values are written in them. Forecasts are kept in °C, km/h,
//! mm, hPa and metres.

use crate::data::prefs::{self, Prefs};
use crate::i18n::t;

pub const TEMP: [(&str, &str); 2] = [("c", "°C"), ("f", "°F")];
pub const WIND: [(&str, &str); 5] = [("kmh", "km/h"), ("ms", "m/s"), ("mph", "mph"), ("kn", "kn"), ("bft", "Bft")];
pub const PRECIP: [(&str, &str); 2] = [("mm", "mm"), ("in", "in")];
pub const PRESSURE: [(&str, &str); 3] = [("hpa", "hPa"), ("inhg", "inHg"), ("mmhg", "mmHg")];
pub const DISTANCE: [(&str, &str); 2] = [("km", "km"), ("mi", "mi")];

fn p() -> Prefs {
    prefs::load()
}

pub fn temp_value(c: f64) -> f64 {
    if p().temp_unit == "f" { c * 9.0 / 5.0 + 32.0 } else { c }
}

/// "9°" (the unit is in Settings; weather apps leave it out).
pub fn temp(c: f64) -> String {
    let v = temp_value(c).round();
    // No "-0°".
    format!("{}°", if v == 0.0 { 0.0 } else { v })
}

pub fn wind_unit() -> &'static str {
    let u = p().wind_unit;
    WIND.iter().find(|(k, _)| *k == u).map(|(_, l)| *l).unwrap_or("km/h")
}

pub fn beaufort(kmh: f64) -> u8 {
    const LIMITS: [f64; 12] = [1.0, 6.0, 12.0, 20.0, 29.0, 39.0, 50.0, 62.0, 75.0, 89.0, 103.0, 118.0];
    LIMITS.iter().position(|l| kmh < *l).unwrap_or(12) as u8
}

pub fn wind_value(kmh: f64) -> f64 {
    match p().wind_unit.as_str() {
        "ms" => kmh / 3.6,
        "mph" => kmh / 1.609_344,
        "kn" => kmh / 1.852,
        "bft" => beaufort(kmh) as f64,
        _ => kmh,
    }
}

/// "21 km/h".
/// Kept on one line: "gusts 49 km/h" wrapped as "49 km/" and "h" on a narrow tile.
pub fn wind(kmh: f64) -> String {
    format!("{}\u{a0}{}", wind_value(kmh).round(), wind_unit().replace('/', "/\u{2060}"))
}

/// A formatted number with the decimal sign of the app's language: "0,4 mm" in Dutch, French and
/// German, "0.4 mm" in English.
pub fn local(s: String) -> String {
    if matches!(crate::i18n::language(), "nl" | "fr" | "de") { s.replace('.', ",") } else { s }
}

pub fn precip_unit() -> &'static str {
    if p().precip_unit == "in" { "in" } else { "mm" }
}

pub fn precip_value(mm: f64) -> f64 {
    if p().precip_unit == "in" { mm / 25.4 } else { mm }
}

/// "1.2 mm", "0.05 in".
pub fn precip(mm: f64) -> String {
    if p().precip_unit == "in" {
        local(format!("{:.2} in", mm / 25.4))
    } else if mm >= 10.0 {
        format!("{:.0} mm", mm)
    } else {
        local(format!("{:.1} mm", mm))
    }
}

pub fn pressure(hpa: f64) -> String {
    match p().pressure_unit.as_str() {
        "inhg" => local(format!("{:.2} inHg", hpa * 0.029_53)),
        "mmhg" => format!("{:.0} mmHg", hpa * 0.750_062),
        _ => format!("{:.0} hPa", hpa),
    }
}

pub fn distance(m: f64) -> String {
    if p().distance_unit == "mi" {
        let mi = m / 1609.344;
        if mi >= 10.0 { format!("{mi:.0} mi") } else { local(format!("{mi:.1} mi")) }
    } else {
        let km = m / 1000.0;
        if km >= 10.0 { format!("{km:.0} km") } else { local(format!("{km:.1} km")) }
    }
}

pub fn percent(v: f64) -> String {
    format!("{}%", v.round())
}

/// "SW" for 225°.
pub fn compass(deg: f64) -> &'static str {
    const N: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let i = (((deg % 360.0 + 360.0) % 360.0 + 22.5) / 45.0) as usize % 8;
    match N[i] {
        "N" => t("N"),
        "NE" => t("NE"),
        "E" => t("E"),
        "SE" => t("SE"),
        "S" => t("S"),
        "SW" => t("SW"),
        "W" => t("W"),
        _ => t("NW"),
    }
}

/// The UV index in words (WHO).
pub fn uv_level(uv: f64) -> &'static str {
    match uv.round() as i64 {
        i64::MIN..=2 => t("Low"),
        3..=5 => t("Moderate"),
        6..=7 => t("High"),
        8..=10 => t("Very high"),
        _ => t("Extreme"),
    }
}

/// The European AQI in words, with its band (0-5) for the colour.
pub fn eaqi_level(v: f64) -> (&'static str, usize) {
    match v {
        v if v <= 20.0 => (t("Good"), 0),
        v if v <= 40.0 => (t("Fair"), 1),
        v if v <= 60.0 => (t("Moderate"), 2),
        v if v <= 80.0 => (t("Poor"), 3),
        v if v <= 100.0 => (t("Very poor"), 4),
        _ => (t("Extremely poor"), 5),
    }
}

/// The US AQI in words, with its band (0-5).
pub fn usaqi_level(v: f64) -> (&'static str, usize) {
    match v {
        v if v <= 50.0 => (t("Good"), 0),
        v if v <= 100.0 => (t("Moderate"), 1),
        v if v <= 150.0 => (t("Unhealthy for sensitive groups"), 2),
        v if v <= 200.0 => (t("Unhealthy"), 3),
        v if v <= 300.0 => (t("Very unhealthy"), 4),
        _ => (t("Hazardous"), 5),
    }
}

/// Pollen in grains/m³ in words (rough thresholds used by European pollen services), band 0-3.
pub fn pollen_level(kind: &str, v: f64) -> (&'static str, usize) {
    let (low, mid, high) = match kind {
        "grass" => (5.0, 30.0, 80.0),
        "birch" | "alder" | "olive" => (10.0, 50.0, 200.0),
        _ => (5.0, 20.0, 50.0),
    };
    match v {
        v if v < 1.0 => (t("None"), 0),
        v if v < low => (t("Low"), 1),
        v if v < mid => (t("Moderate"), 2),
        v if v < high => (t("High"), 3),
        _ => (t("Very high"), 4),
    }
}

pub fn pollen_name(kind: &str) -> &'static str {
    match kind {
        "alder" => t("Alder"),
        "birch" => t("Birch"),
        "grass" => t("Grass"),
        "mugwort" => t("Mugwort"),
        "olive" => t("Olive"),
        _ => t("Ragweed"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales() {
        assert_eq!(beaufort(0.5), 0);
        assert_eq!(beaufort(25.0), 4);
        assert_eq!(beaufort(130.0), 12);
        assert_eq!(compass(225.0), "SW");
        assert_eq!(compass(359.0), "N");
        assert_eq!(eaqi_level(35.0).1, 1);
    }
}

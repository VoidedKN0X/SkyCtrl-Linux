// SPDX-License-Identifier: GPL-3.0-only
//! Sun and moon, worked out on the phone (the formulas of Vladimir Agafonkin's SunCalc, after Jean
//! Meeus's "Astronomical Algorithms"): sunrise and sunset, moonrise and moonset, and the moon's phase.
//! Accurate to a minute or two, which is plenty, and works offline for any source.

use std::f64::consts::PI;

const RAD: f64 = PI / 180.0;
const DAY: f64 = 86400.0;
const J1970: f64 = 2440588.0;
const J2000: f64 = 2451545.0;
const E: f64 = RAD * 23.4397;

fn to_julian(t: f64) -> f64 {
    t / DAY - 0.5 + J1970
}
fn from_julian(j: f64) -> f64 {
    (j + 0.5 - J1970) * DAY
}
fn to_days(t: f64) -> f64 {
    to_julian(t) - J2000
}
fn right_ascension(l: f64, b: f64) -> f64 {
    (l.sin() * E.cos() - b.tan() * E.sin()).atan2(l.cos())
}
fn declination(l: f64, b: f64) -> f64 {
    (b.sin() * E.cos() + b.cos() * E.sin() * l.sin()).asin()
}
fn altitude(h: f64, phi: f64, dec: f64) -> f64 {
    (phi.sin() * dec.sin() + phi.cos() * dec.cos() * h.cos()).asin()
}
fn sidereal_time(d: f64, lw: f64) -> f64 {
    RAD * (280.16 + 360.985_623_5 * d) - lw
}
fn astro_refraction(h: f64) -> f64 {
    let h = h.max(0.0);
    0.0002967 / (h + 0.00312536 / (h + 0.08901179)).tan()
}
fn solar_mean_anomaly(d: f64) -> f64 {
    RAD * (357.5291 + 0.985_600_28 * d)
}
fn ecliptic_longitude(m: f64) -> f64 {
    let c = RAD * (1.9148 * m.sin() + 0.02 * (2.0 * m).sin() + 0.0003 * (3.0 * m).sin());
    m + c + RAD * 102.9372 + PI
}
fn sun_coords(d: f64) -> (f64, f64) {
    let l = ecliptic_longitude(solar_mean_anomaly(d));
    (declination(l, 0.0), right_ascension(l, 0.0))
}

const J0: f64 = 0.0009;
fn julian_cycle(d: f64, lw: f64) -> f64 {
    (d - J0 - lw / (2.0 * PI)).round()
}
fn approx_transit(ht: f64, lw: f64, n: f64) -> f64 {
    J0 + (ht + lw) / (2.0 * PI) + n
}
fn solar_transit_j(ds: f64, m: f64, l: f64) -> f64 {
    J2000 + ds + 0.0053 * m.sin() - 0.0069 * (2.0 * l).sin()
}
fn hour_angle(h: f64, phi: f64, d: f64) -> f64 {
    ((h.sin() - phi.sin() * d.sin()) / (phi.cos() * d.cos())).acos()
}

/// What the sun does on the day around `t` (Unix seconds): rise and set, or always up / always down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SunDay {
    RiseSet { rise: i64, set: i64, noon: i64 },
    AlwaysUp,
    AlwaysDown,
}

/// Sunrise and sunset for the day holding `noon_hint` (pass local noon).
pub fn sun(noon_hint: i64, lat: f64, lon: f64) -> SunDay {
    let lw = RAD * -lon;
    let phi = RAD * lat;
    let d = to_days(noon_hint as f64);
    let n = julian_cycle(d, lw);
    let ds = approx_transit(0.0, lw, n);
    let m = solar_mean_anomaly(ds);
    let l = ecliptic_longitude(m);
    let dec = declination(l, 0.0);
    let jnoon = solar_transit_j(ds, m, l);
    let h0 = -0.833 * RAD;
    let w = hour_angle(h0, phi, dec);
    if w.is_nan() {
        // The sun's height at noon says which.
        let noon_alt = altitude(0.0, phi, dec);
        return if noon_alt > 0.0 { SunDay::AlwaysUp } else { SunDay::AlwaysDown };
    }
    let a = approx_transit(w, lw, n);
    let jset = solar_transit_j(a, m, l);
    let jrise = jnoon - (jset - jnoon);
    SunDay::RiseSet { rise: from_julian(jrise) as i64, set: from_julian(jset) as i64, noon: from_julian(jnoon) as i64 }
}

/// The sun's height above the horizon, in degrees.
pub fn sun_altitude(t: i64, lat: f64, lon: f64) -> f64 {
    let lw = RAD * -lon;
    let phi = RAD * lat;
    let d = to_days(t as f64);
    let (dec, ra) = sun_coords(d);
    let h = sidereal_time(d, lw) - ra;
    altitude(h, phi, dec) / RAD
}

fn moon_coords(d: f64) -> (f64, f64, f64) {
    let l = RAD * (218.316 + 13.176_396 * d);
    let m = RAD * (134.963 + 13.064_993 * d);
    let f = RAD * (93.272 + 13.229_350 * d);
    let lon = l + RAD * 6.289 * m.sin();
    let lat = RAD * 5.128 * f.sin();
    let dist = 385001.0 - 20905.0 * m.cos();
    (right_ascension(lon, lat), declination(lon, lat), dist)
}

fn moon_altitude(t: f64, lat: f64, lon: f64) -> f64 {
    let lw = RAD * -lon;
    let phi = RAD * lat;
    let d = to_days(t);
    let (ra, dec, _) = moon_coords(d);
    let h = sidereal_time(d, lw) - ra;
    let alt = altitude(h, phi, dec);
    alt + astro_refraction(alt)
}

/// Moonrise and moonset in the 24 hours from `midnight` (either can be missing that day).
pub fn moon_times(midnight: i64, lat: f64, lon: f64) -> (Option<i64>, Option<i64>) {
    let t0 = midnight as f64;
    let hc = 0.133 * RAD;
    let at = |hours: f64| moon_altitude(t0 + hours * 3600.0, lat, lon) - hc;
    let mut h0 = at(0.0);
    let (mut rise, mut set) = (None::<f64>, None::<f64>);
    let mut i = 1.0;
    while i <= 24.0 {
        let h1 = at(i);
        let h2 = at(i + 1.0);
        let a = (h0 + h2) / 2.0 - h1;
        let b = (h2 - h0) / 2.0;
        let xe = -b / (2.0 * a);
        let ye = (a * xe + b) * xe + h1;
        let d = b * b - 4.0 * a * h1;
        let mut roots = 0;
        let (mut x1, mut x2) = (0.0, 0.0);
        if d >= 0.0 {
            let dx = d.sqrt() / (a.abs() * 2.0);
            x1 = xe - dx;
            x2 = xe + dx;
            if x1.abs() <= 1.0 {
                roots += 1;
            }
            if x2.abs() <= 1.0 {
                roots += 1;
            }
            if x1 < -1.0 {
                x1 = x2;
            }
        }
        if roots == 1 {
            if h0 < 0.0 {
                rise = rise.or(Some(i + x1));
            } else {
                set = set.or(Some(i + x1));
            }
        } else if roots == 2 {
            rise = rise.or(Some(i + if ye < 0.0 { x2 } else { x1 }));
            set = set.or(Some(i + if ye < 0.0 { x1 } else { x2 }));
        }
        if rise.is_some() && set.is_some() {
            break;
        }
        h0 = h2;
        i += 2.0;
    }
    (rise.map(|h| (t0 + h * 3600.0) as i64), set.map(|h| (t0 + h * 3600.0) as i64))
}

/// The moon at `t`: (illuminated fraction 0-1, phase 0-1 where 0 is new, 0.5 full, waxing below 0.5).
pub fn moon_phase(t: i64) -> (f64, f64) {
    let d = to_days(t as f64);
    let (s_dec, s_ra) = sun_coords(d);
    let (m_ra, m_dec, m_dist) = moon_coords(d);
    let sdist = 149_598_000.0;
    let phi = (s_dec.sin() * m_dec.sin() + s_dec.cos() * m_dec.cos() * (s_ra - m_ra).cos()).acos();
    let inc = (sdist * phi.sin()).atan2(m_dist - sdist * phi.cos());
    let angle = (s_dec.cos() * (s_ra - m_ra).sin()).atan2(s_dec.sin() * m_dec.cos() - s_dec.cos() * m_dec.sin() * (s_ra - m_ra).cos());
    let fraction = (1.0 + inc.cos()) / 2.0;
    let phase = 0.5 + 0.5 * inc * (if angle < 0.0 { -1.0 } else { 1.0 }) / PI;
    (fraction, phase)
}

/// The phase in words.
pub fn phase_name(phase: f64) -> &'static str {
    use crate::i18n::t;
    match phase {
        p if !(0.03..0.97).contains(&p) => t("New moon"),
        p if p < 0.22 => t("Waxing crescent"),
        p if p < 0.28 => t("First quarter"),
        p if p < 0.47 => t("Waxing gibbous"),
        p if p < 0.53 => t("Full moon"),
        p if p < 0.72 => t("Waning gibbous"),
        p if p < 0.78 => t("Last quarter"),
        _ => t("Waning crescent"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brussels_sun() {
        // 21 June 2026, local noon in Brussels (10:00 UTC): sunrise about 05:30, sunset about 22:00 (CEST).
        let noon = 1782036000;
        match sun(noon, 50.8467, 4.3525) {
            SunDay::RiseSet { rise, set, .. } => {
                let rise_h = ((rise % 86400) as f64 / 3600.0) + 2.0;
                let set_h = ((set % 86400) as f64 / 3600.0) + 2.0;
                assert!((5.2..5.8).contains(&rise_h), "{rise_h}");
                assert!((21.8..22.3).contains(&set_h), "{set_h}");
            }
            o => panic!("{o:?}"),
        }
        // Tromsø in December: polar night.
        assert_eq!(sun(1797246000, 69.65, 18.96), SunDay::AlwaysDown);
    }

    #[test]
    fn full_moon() {
        // Full moon on 24 December 2026 around 01:28 UTC.
        let (frac, phase) = moon_phase(1797998880);
        assert!(frac > 0.98, "{frac}");
        assert!((0.45..0.55).contains(&phase), "{phase}");
    }
}

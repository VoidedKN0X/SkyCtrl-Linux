// SPDX-License-Identifier: GPL-3.0-only
//! One forecast, whatever the source: what's happening now, the next two hours in 15-minute steps
//! (when the source has them), every hour, every day, air quality and pollen, and weather alerts.
//! Everything is kept in metric units (°C, km/h, mm, hPa, m) and Unix seconds; units.rs converts for
//! display. Saved as JSON in the cache, so the last forecast shows offline.

use serde::{Deserialize, Serialize};

/// The weather in one word, from WMO codes (Open-Meteo) or MET Norway's symbols.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Cond {
    #[default]
    Clear,
    MostlyClear,
    PartlyCloudy,
    Cloudy,
    Fog,
    Drizzle,
    FreezingDrizzle,
    LightRain,
    Rain,
    HeavyRain,
    FreezingRain,
    Showers,
    Sleet,
    LightSnow,
    Snow,
    HeavySnow,
    SnowShowers,
    Thunder,
    Hail,
}

impl Cond {
    /// WMO weather interpretation codes (Open-Meteo's `weather_code`).
    pub fn from_wmo(code: i64) -> Cond {
        match code {
            0 => Cond::Clear,
            1 => Cond::MostlyClear,
            2 => Cond::PartlyCloudy,
            3 => Cond::Cloudy,
            45 | 48 => Cond::Fog,
            51 | 53 | 55 => Cond::Drizzle,
            56 | 57 => Cond::FreezingDrizzle,
            61 => Cond::LightRain,
            63 => Cond::Rain,
            65 => Cond::HeavyRain,
            66 | 67 => Cond::FreezingRain,
            71 => Cond::LightSnow,
            73 | 77 => Cond::Snow,
            75 => Cond::HeavySnow,
            80 | 81 => Cond::Showers,
            82 => Cond::HeavyRain,
            85 | 86 => Cond::SnowShowers,
            95 => Cond::Thunder,
            96 | 99 => Cond::Hail,
            _ => Cond::Cloudy,
        }
    }

    /// MET Norway's symbol codes ("lightrainshowers_day", "heavysnowandthunder").
    pub fn from_met(symbol: &str) -> Cond {
        let s = symbol.split('_').next().unwrap_or(symbol);
        if s.contains("thunder") {
            return Cond::Thunder;
        }
        match s {
            "clearsky" => Cond::Clear,
            "fair" => Cond::MostlyClear,
            "partlycloudy" => Cond::PartlyCloudy,
            "cloudy" => Cond::Cloudy,
            "fog" => Cond::Fog,
            "lightrain" => Cond::LightRain,
            "rain" => Cond::Rain,
            "heavyrain" => Cond::HeavyRain,
            "lightrainshowers" | "rainshowers" => Cond::Showers,
            "heavyrainshowers" => Cond::HeavyRain,
            s if s.contains("sleet") => Cond::Sleet,
            "lightsnow" => Cond::LightSnow,
            "snow" => Cond::Snow,
            "heavysnow" => Cond::HeavySnow,
            s if s.contains("snowshowers") => Cond::SnowShowers,
            _ => Cond::Cloudy,
        }
    }

    /// How bad it is, to pick the day's symbol from its hours.
    pub fn weight(self) -> u8 {
        match self {
            Cond::Clear => 0,
            Cond::MostlyClear => 1,
            Cond::PartlyCloudy => 2,
            Cond::Cloudy => 3,
            Cond::Fog => 4,
            Cond::Drizzle => 5,
            Cond::LightRain => 6,
            Cond::Showers => 7,
            Cond::Rain => 8,
            Cond::LightSnow => 9,
            Cond::SnowShowers => 10,
            Cond::Sleet => 11,
            Cond::FreezingDrizzle => 12,
            Cond::Snow => 13,
            Cond::HeavyRain => 14,
            Cond::FreezingRain => 15,
            Cond::HeavySnow => 16,
            Cond::Thunder => 17,
            Cond::Hail => 18,
        }
    }

    pub fn is_wet(self) -> bool {
        self.weight() >= 5 && self != Cond::Fog
    }

    pub fn is_snowy(self) -> bool {
        matches!(self, Cond::LightSnow | Cond::Snow | Cond::HeavySnow | Cond::SnowShowers | Cond::Sleet)
    }

    pub fn name(self) -> &'static str {
        use crate::i18n::t;
        match self {
            Cond::Clear => t("Clear"),
            Cond::MostlyClear => t("Mostly clear"),
            Cond::PartlyCloudy => t("Partly cloudy"),
            Cond::Cloudy => t("Cloudy"),
            Cond::Fog => t("Fog"),
            Cond::Drizzle => t("Drizzle"),
            Cond::FreezingDrizzle => t("Freezing drizzle"),
            Cond::LightRain => t("Light rain"),
            Cond::Rain => t("Rain"),
            Cond::HeavyRain => t("Heavy rain"),
            Cond::FreezingRain => t("Freezing rain"),
            Cond::Showers => t("Showers"),
            Cond::Sleet => t("Sleet"),
            Cond::LightSnow => t("Light snow"),
            Cond::Snow => t("Snow"),
            Cond::HeavySnow => t("Heavy snow"),
            Cond::SnowShowers => t("Snow showers"),
            Cond::Thunder => t("Thunderstorm"),
            Cond::Hail => t("Thunderstorm with hail"),
        }
    }

    /// A symbolic icon from the phone's theme (notifications, small places).
    pub fn icon(self, day: bool) -> &'static str {
        match self {
            Cond::Clear => if day { "weather-clear-symbolic" } else { "weather-clear-night-symbolic" },
            Cond::MostlyClear | Cond::PartlyCloudy => if day { "weather-few-clouds-symbolic" } else { "weather-few-clouds-night-symbolic" },
            Cond::Cloudy => "weather-overcast-symbolic",
            Cond::Fog => "weather-fog-symbolic",
            Cond::Drizzle | Cond::LightRain | Cond::Showers => "weather-showers-scattered-symbolic",
            Cond::Rain | Cond::HeavyRain | Cond::FreezingRain | Cond::FreezingDrizzle => "weather-showers-symbolic",
            Cond::Sleet | Cond::LightSnow | Cond::Snow | Cond::HeavySnow | Cond::SnowShowers => "weather-snow-symbolic",
            Cond::Thunder | Cond::Hail => "weather-storm-symbolic",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Current {
    pub time: i64,
    pub temp: f64,
    pub feels: f64,
    pub humidity: Option<f64>,
    pub dew_point: Option<f64>,
    pub pressure: Option<f64>,
    pub wind: f64,
    pub wind_dir: Option<f64>,
    pub gust: Option<f64>,
    pub cloud: Option<f64>,
    pub visibility: Option<f64>,
    pub uv: Option<f64>,
    pub precip: f64,
    pub cond: Cond,
    pub day: bool,
}

/// 15 minutes of the next two hours.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Minute {
    pub time: i64,
    /// mm in these 15 minutes.
    pub precip: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Hour {
    pub time: i64,
    pub temp: f64,
    pub feels: Option<f64>,
    pub precip: f64,
    pub precip_prob: Option<f64>,
    pub cond: Cond,
    pub day: bool,
    pub wind: f64,
    pub gust: Option<f64>,
    pub wind_dir: Option<f64>,
    pub humidity: Option<f64>,
    pub dew_point: Option<f64>,
    pub pressure: Option<f64>,
    pub cloud: Option<f64>,
    pub visibility: Option<f64>,
    pub uv: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Day {
    /// Local midnight.
    pub time: i64,
    pub cond: Cond,
    pub max: f64,
    pub min: f64,
    pub precip: f64,
    pub precip_prob: Option<f64>,
    pub precip_hours: Option<f64>,
    pub wind: f64,
    pub gust: Option<f64>,
    pub wind_dir: Option<f64>,
    pub uv: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Air {
    pub time: i64,
    /// European AQI (0-100+), Europe; US AQI elsewhere too.
    pub eu_aqi: Option<f64>,
    pub us_aqi: Option<f64>,
    pub pm10: Option<f64>,
    pub pm2_5: Option<f64>,
    pub no2: Option<f64>,
    pub o3: Option<f64>,
    pub so2: Option<f64>,
    pub co: Option<f64>,
    /// (key, grains/m³): alder, birch, grass, mugwort, olive, ragweed. Europe only.
    pub pollen: Vec<(String, f64)>,
    /// The European AQI for the coming days (local midnight, highest of the day).
    pub daily: Vec<(i64, f64)>,
    /// The European AQI per hour (for the chart on the air page).
    pub hourly: Vec<(i64, f64)>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Alert {
    pub id: String,
    pub event: String,
    pub headline: String,
    pub description: String,
    pub instruction: String,
    /// 2 yellow, 3 orange, 4 red (MeteoAlarm's awareness levels; green ones are left out).
    pub level: u8,
    pub onset: i64,
    pub expires: i64,
    pub sender: String,
    pub web: String,
    pub area: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Forecast {
    /// "open-meteo" or "met".
    pub source: String,
    pub fetched: i64,
    /// The IANA time zone of the place ("Europe/Brussels").
    pub tz: String,
    pub utc_offset: i64,
    pub lat: f64,
    pub lon: f64,
    pub elevation: Option<f64>,
    pub current: Current,
    pub minutely: Vec<Minute>,
    pub hourly: Vec<Hour>,
    pub daily: Vec<Day>,
    pub air: Option<Air>,
    pub alerts: Vec<Alert>,
    /// The alerts couldn't be checked this time (shown as such, older ones kept).
    pub alerts_failed: bool,
}

/// Times a forecast can hold (1970 to 2100): anything else is broken data.
fn sane_time(t: i64) -> bool {
    (0..4_102_444_800).contains(&t)
}

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    if v.is_finite() { v.clamp(lo, hi) } else { 0.0 }
}

fn clamp_opt(v: Option<f64>, lo: f64, hi: f64) -> Option<f64> {
    v.filter(|x| x.is_finite()).map(|x| x.clamp(lo, hi))
}

impl Forecast {
    /// Drops entries with impossible times and keeps numbers in a range the screens can show, so a
    /// broken answer from a weather service can't produce absurd text or overflowing sums.
    pub fn sanitize(&mut self) {
        self.utc_offset = self.utc_offset.clamp(-14 * 3600, 14 * 3600);
        if !sane_time(self.current.time) {
            self.current.time = 0;
        }
        let c = &mut self.current;
        c.temp = clamp(c.temp, -100.0, 70.0);
        c.feels = clamp(c.feels, -100.0, 70.0);
        c.wind = clamp(c.wind, 0.0, 500.0);
        c.precip = clamp(c.precip, 0.0, 1000.0);
        c.gust = clamp_opt(c.gust, 0.0, 500.0);
        c.humidity = clamp_opt(c.humidity, 0.0, 100.0);
        c.cloud = clamp_opt(c.cloud, 0.0, 100.0);
        c.uv = clamp_opt(c.uv, 0.0, 20.0);
        c.pressure = clamp_opt(c.pressure, 800.0, 1100.0);
        c.visibility = clamp_opt(c.visibility, 0.0, 1_000_000.0);
        c.dew_point = clamp_opt(c.dew_point, -100.0, 70.0);
        c.wind_dir = clamp_opt(c.wind_dir, 0.0, 360.0);
        self.minutely.retain(|m| sane_time(m.time));
        for m in &mut self.minutely {
            m.precip = clamp(m.precip, 0.0, 1000.0);
        }
        self.hourly.retain(|h| sane_time(h.time));
        for h in &mut self.hourly {
            h.temp = clamp(h.temp, -100.0, 70.0);
            h.feels = clamp_opt(h.feels, -100.0, 70.0);
            h.precip = clamp(h.precip, 0.0, 1000.0);
            h.precip_prob = clamp_opt(h.precip_prob, 0.0, 100.0);
            h.wind = clamp(h.wind, 0.0, 500.0);
            h.gust = clamp_opt(h.gust, 0.0, 500.0);
            h.wind_dir = clamp_opt(h.wind_dir, 0.0, 360.0);
            h.humidity = clamp_opt(h.humidity, 0.0, 100.0);
            h.dew_point = clamp_opt(h.dew_point, -100.0, 70.0);
            h.pressure = clamp_opt(h.pressure, 800.0, 1100.0);
            h.cloud = clamp_opt(h.cloud, 0.0, 100.0);
            h.visibility = clamp_opt(h.visibility, 0.0, 1_000_000.0);
            h.uv = clamp_opt(h.uv, 0.0, 20.0);
        }
        self.daily.retain(|d| sane_time(d.time));
        for d in &mut self.daily {
            d.max = clamp(d.max, -100.0, 70.0);
            d.min = clamp(d.min, -100.0, 70.0);
            d.precip = clamp(d.precip, 0.0, 5000.0);
            d.precip_prob = clamp_opt(d.precip_prob, 0.0, 100.0);
            d.precip_hours = clamp_opt(d.precip_hours, 0.0, 24.0);
            d.wind = clamp(d.wind, 0.0, 500.0);
            d.gust = clamp_opt(d.gust, 0.0, 500.0);
            d.wind_dir = clamp_opt(d.wind_dir, 0.0, 360.0);
            d.uv = clamp_opt(d.uv, 0.0, 20.0);
        }
        // At most 16 days of hours and days, in order.
        self.hourly.sort_by_key(|h| h.time);
        self.hourly.truncate(24 * 17);
        self.daily.sort_by_key(|d| d.time);
        self.daily.truncate(17);
        self.minutely.truncate(96);
        for a in &mut self.alerts {
            if !sane_time(a.onset) {
                a.onset = 0;
            }
            if !sane_time(a.expires) {
                a.expires = 0;
            }
        }
        self.alerts.truncate(50);
        if let Some(a) = &mut self.air {
            for v in [&mut a.eu_aqi, &mut a.us_aqi] {
                *v = clamp_opt(*v, 0.0, 999.0);
            }
            for v in [&mut a.pm10, &mut a.pm2_5, &mut a.no2, &mut a.o3, &mut a.so2, &mut a.co] {
                *v = clamp_opt(*v, 0.0, 99_999.0);
            }
            for p in &mut a.pollen {
                p.1 = clamp(p.1, 0.0, 99_999.0);
            }
            a.daily.retain(|d| sane_time(d.0));
            a.hourly.retain(|d| sane_time(d.0));
            for d in a.daily.iter_mut().chain(a.hourly.iter_mut()) {
                d.1 = clamp(d.1, 0.0, 999.0);
            }
        }
    }

    /// The hours from the current one on.
    pub fn hours_from(&self, now: i64) -> &[Hour] {
        let i = self.hourly.iter().position(|h| h.time.saturating_add(3600) > now).unwrap_or(self.hourly.len());
        &self.hourly[i..]
    }
    /// Today (the day that contains `now`) and the days after it.
    pub fn days_from(&self, now: i64) -> &[Day] {
        let i = self.daily.iter().position(|d| d.time.saturating_add(86400) > now).unwrap_or(self.daily.len());
        &self.daily[i..]
    }
    pub fn today(&self, now: i64) -> Option<&Day> {
        self.days_from(now).first()
    }
    /// Alerts that haven't expired.
    pub fn active_alerts(&self, now: i64) -> Vec<&Alert> {
        let mut v: Vec<&Alert> = self.alerts.iter().filter(|a| a.expires == 0 || a.expires > now).collect();
        v.sort_by(|a, b| b.level.cmp(&a.level).then(a.onset.cmp(&b.onset)));
        v
    }
}

/// Builds days from hours (for sources without daily values): local days in the place's time zone.
pub fn days_from_hours(hours: &[Hour], tz: &crate::time::Zone) -> Vec<Day> {
    let mut out: Vec<Day> = vec![];
    let mut cur: Vec<&Hour> = vec![];
    let mut cur_day = i64::MIN;
    let flush = |out: &mut Vec<Day>, day: i64, hs: &[&Hour]| {
        // Only whole-ish days (the last one is often a few hours).
        if hs.len() < 4 {
            return;
        }
        let max = hs.iter().map(|h| h.temp).fold(f64::MIN, f64::max);
        let min = hs.iter().map(|h| h.temp).fold(f64::MAX, f64::min);
        // The day's symbol: the worst weather in the daytime hours (all hours when there are none).
        let daytime: Vec<&&Hour> = hs.iter().filter(|h| h.day).collect();
        let pool: Vec<&Hour> = if daytime.is_empty() { hs.to_vec() } else { daytime.into_iter().copied().collect() };
        let mut cond = pool.iter().map(|h| h.cond).max_by_key(|c| c.weight()).unwrap_or_default();
        // One wet hour doesn't make a rainy day: then the most common condition.
        let wet = pool.iter().filter(|h| h.cond.is_wet()).count();
        if cond.is_wet() && wet < 2 {
            cond = pool.iter().map(|h| h.cond).filter(|c| !c.is_wet()).max_by_key(|c| c.weight()).unwrap_or(cond);
        }
        let probs: Vec<f64> = hs.iter().filter_map(|h| h.precip_prob).collect();
        out.push(Day {
            time: day,
            cond,
            max,
            min,
            precip: hs.iter().map(|h| h.precip).sum(),
            precip_prob: probs.iter().copied().reduce(f64::max),
            precip_hours: Some(hs.iter().filter(|h| h.precip >= 0.1).count() as f64),
            wind: hs.iter().map(|h| h.wind).fold(0.0, f64::max),
            gust: hs.iter().filter_map(|h| h.gust).reduce(f64::max),
            wind_dir: hs.iter().max_by(|a, b| a.wind.total_cmp(&b.wind)).and_then(|h| h.wind_dir),
            uv: hs.iter().filter_map(|h| h.uv).reduce(f64::max),
        });
    };
    for h in hours {
        let d = tz.day_start(h.time);
        if d != cur_day {
            if cur_day != i64::MIN {
                flush(&mut out, cur_day, &cur);
            }
            cur.clear();
            cur_day = d;
        }
        cur.push(h);
    }
    if cur_day != i64::MIN {
        flush(&mut out, cur_day, &cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes() {
        assert_eq!(Cond::from_wmo(0), Cond::Clear);
        assert_eq!(Cond::from_wmo(65), Cond::HeavyRain);
        assert_eq!(Cond::from_wmo(99), Cond::Hail);
        assert_eq!(Cond::from_met("lightrainshowers_day"), Cond::Showers);
        assert_eq!(Cond::from_met("heavysnowandthunder"), Cond::Thunder);
        assert_eq!(Cond::from_met("partlycloudy_night"), Cond::PartlyCloudy);
        assert_eq!(Cond::from_met("lightsleetshowers_day"), Cond::Sleet);
    }
}

#[cfg(test)]
mod day_tests {
    use super::*;

    #[test]
    fn days_from_hours_groups_local_days() {
        let z = crate::time::Zone::new("Europe/Brussels", 0);
        // 14 Dec 2026 00:00 Brussels = 13 Dec 23:00 UTC.
        let start = 1797202800;
        let hours: Vec<Hour> = (0..48)
            .map(|i| Hour { time: start + i * 3600, temp: (i % 24) as f64, precip: if i == 30 { 2.0 } else { 0.0 }, cond: if i == 30 { Cond::Rain } else { Cond::Cloudy }, day: (8..17).contains(&(i % 24)), wind: 10.0, ..Default::default() })
            .collect();
        let days = days_from_hours(&hours, &z);
        assert_eq!(days.len(), 2);
        assert_eq!(days[0].time, start);
        assert_eq!(days[0].max, 23.0);
        assert_eq!(days[1].precip, 2.0);
        // One rainy hour doesn't make a rainy day.
        assert_eq!(days[1].cond, Cond::Cloudy);
    }
}

#[cfg(test)]
mod sanitize_tests {
    use super::*;

    #[test]
    fn broken_values_are_dropped_or_clamped() {
        let mut f = Forecast { utc_offset: i64::MAX, ..Default::default() };
        f.hourly.push(Hour { time: i64::MAX, ..Default::default() });
        f.hourly.push(Hour { time: 1_800_000_000, temp: 1e300, humidity: Some(-5.0), ..Default::default() });
        f.daily.push(Day { time: -1, ..Default::default() });
        f.air = Some(Air { eu_aqi: Some(1e300), daily: vec![(i64::MIN, 5.0)], ..Default::default() });
        f.sanitize();
        assert_eq!(f.utc_offset, 14 * 3600);
        assert_eq!(f.hourly.len(), 1);
        assert_eq!(f.hourly[0].temp, 70.0);
        assert_eq!(f.hourly[0].humidity, Some(0.0));
        assert!(f.daily.is_empty());
        let a = f.air.unwrap();
        assert_eq!(a.eu_aqi, Some(999.0));
        assert!(a.daily.is_empty());
        // Hours near the end of time don't overflow.
        assert!(Forecast { hourly: vec![Hour { time: i64::MAX, ..Default::default() }], ..Default::default() }.hours_from(0).len() == 1);
    }
}

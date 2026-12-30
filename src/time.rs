// SPDX-License-Identifier: GPL-3.0-only
//! Times in a place's own time zone (GLib's time zones, from the phone's tzdata), and how they're
//! written: 24 or 12 hours, weekday and month names in the app's language.

use gtk::glib;

use crate::i18n::t;

pub fn now() -> i64 {
    glib::real_time() / 1_000_000
}

/// A place's time zone. Falls back to a fixed offset when the name is unknown.
#[derive(Clone)]
pub struct Zone(glib::TimeZone);

impl Zone {
    pub fn new(name: &str, fallback_offset: i64) -> Zone {
        if !name.is_empty() {
            if let Ok(z) = glib::TimeZone::from_identifier(Some(name)).ok_or(()) {
                return Zone(z);
            }
        }
        if name.is_empty() && fallback_offset == 0 {
            return Zone(glib::TimeZone::local());
        }
        Zone(glib::TimeZone::from_offset(fallback_offset as i32))
    }
    pub fn local() -> Zone {
        Zone(glib::TimeZone::local())
    }
    pub fn at(&self, t: i64) -> Option<glib::DateTime> {
        glib::DateTime::from_unix_utc(t).ok()?.to_timezone(&self.0).ok()
    }
    /// Local midnight of the day holding `t`.
    pub fn day_start(&self, t: i64) -> i64 {
        let Some(d) = self.at(t) else { return t.div_euclid(86400).saturating_mul(86400) };
        glib::DateTime::new(&self.0, d.year(), d.month(), d.day_of_month(), 0, 0, 0.0).map(|m| m.to_unix()).unwrap_or(t.div_euclid(86400).saturating_mul(86400))
    }
    /// (year, month, day, hour, minute, weekday 1 = Monday).
    pub fn parts(&self, t: i64) -> (i32, i32, i32, i32, i32, i32) {
        match self.at(t) {
            Some(d) => (d.year(), d.month(), d.day_of_month(), d.hour(), d.minute(), d.day_of_week()),
            None => (1970, 1, 1, 0, 0, 4),
        }
    }
    /// The unix time of a local wall-clock time.
    pub fn make(&self, y: i32, mo: i32, d: i32, h: i32, mi: i32) -> Option<i64> {
        glib::DateTime::new(&self.0, y, mo, d, h, mi, 0.0).ok().map(|x| x.to_unix())
    }
}

/// 24-hour clock unless you chose 12 hours (or the phone uses 12 hours and you left it on "System").
pub fn use_24h() -> bool {
    match crate::data::prefs::load().clock.as_str() {
        "12" => false,
        "24" => true,
        _ => {
            let Some(src) = gtk::gio::SettingsSchemaSource::default() else { return true };
            if src.lookup("org.gnome.desktop.interface", true).is_none() {
                return true;
            }
            use gtk::prelude::*;
            gtk::gio::Settings::new("org.gnome.desktop.interface").string("clock-format") != "12h"
        }
    }
}

/// "14:05" or "2:05 PM".
pub fn clock(z: &Zone, t: i64) -> String {
    let (_, _, _, h, m, _) = z.parts(t);
    if use_24h() {
        format!("{h:02}:{m:02}")
    } else {
        let (hh, ap) = (if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" });
        format!("{hh}:{m:02} {ap}")
    }
}

/// "14" or "2 PM", for the hourly strip.
pub fn hour(z: &Zone, t: i64) -> String {
    let (_, _, _, h, _, _) = z.parts(t);
    if use_24h() {
        format!("{h:02}")
    } else {
        format!("{}{}", if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { " AM" } else { " PM" })
    }
}

pub fn weekday_short(wd: i32) -> &'static str {
    match wd {
        1 => t("Mon"),
        2 => t("Tue"),
        3 => t("Wed"),
        4 => t("Thu"),
        5 => t("Fri"),
        6 => t("Sat"),
        _ => t("Sun"),
    }
}

pub fn weekday_long(wd: i32) -> &'static str {
    match wd {
        1 => t("Monday"),
        2 => t("Tuesday"),
        3 => t("Wednesday"),
        4 => t("Thursday"),
        5 => t("Friday"),
        6 => t("Saturday"),
        _ => t("Sunday"),
    }
}

/// German writes a dot after the day: 30. Dezember.
fn dot() -> &'static str {
    if crate::i18n::language() == "de" { "." } else { "" }
}

pub fn month_short(m: i32) -> &'static str {
    match m {
        1 => t("Jan"),
        2 => t("Feb"),
        3 => t("Mar"),
        4 => t("Apr"),
        5 => t("May"),
        6 => t("Jun"),
        7 => t("Jul"),
        8 => t("Aug"),
        9 => t("Sep"),
        10 => t("Oct"),
        11 => t("Nov"),
        _ => t("Dec"),
    }
}

/// "Today", "Tomorrow" or the weekday.
pub fn day_name(z: &Zone, day: i64, now: i64) -> String {
    let today = z.day_start(now);
    if day == today {
        return t("Today").into();
    }
    if z.day_start(today + 36 * 3600) == day {
        return t("Tomorrow").into();
    }
    weekday_long(z.parts(day + 12 * 3600).5).into()
}

/// "14 Dec".
pub fn date_short(z: &Zone, t: i64) -> String {
    let (_, m, d, _, _, _) = z.parts(t);
    format!("{d}{} {}", dot(), month_short(m))
}

/// "Mon 14 Dec, 14:05".
pub fn date_time(z: &Zone, t: i64) -> String {
    let (_, m, d, _, _, wd) = z.parts(t);
    format!("{} {d}{} {}, {}", weekday_short(wd), dot(), month_short(m), clock(z, t))
}

/// "5 min ago", "2 h ago", or the date.
/// [ago] in the middle of a sentence ("updated just now"): a capital first letter made small.
pub fn ago_inline(at: i64) -> String {
    let s = ago(at);
    let mut c = s.chars();
    match c.next() {
        // Not an abbreviation (two capitals); "À l'instant" has a space second.
        Some(f) if f.is_uppercase() && c.clone().next().is_some_and(|n| !n.is_uppercase()) => f.to_lowercase().chain(c).collect(),
        _ => s,
    }
}

pub fn ago(t: i64) -> String {
    let d = (now() - t).max(0);
    if d < 60 {
        crate::i18n::t("Just now").to_string()
    } else if d < 3600 {
        crate::i18n::f("{n} min ago", &[("n", &(d / 60))])
    } else if d < 86400 {
        crate::i18n::f("{n} h ago", &[("n", &(d / 3600))])
    } else {
        date_time(&Zone::local(), t)
    }
}



/// "9 h 12 min".
pub fn duration(secs: i64) -> String {
    let m = (secs.max(0) + 30) / 60;
    crate::i18n::f("{h} h {m} min", &[("h", &(m / 60)), ("m", &(m % 60))])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_start_across_daylight_saving() {
        let z = Zone::new("Europe/Brussels", 0);
        // 29 March 2026, 12:00 UTC (summer time began at 01:00 UTC): midnight was 23:00 UTC the day before.
        assert_eq!(z.day_start(1_774_785_600), 1_774_738_800);
        // 25 October 2026, 12:00 UTC (back to winter time): midnight was 22:00 UTC the day before.
        assert_eq!(z.day_start(1_792_929_600), 1_792_879_200);
        assert_eq!(z.parts(1_792_929_600).3, 13);
        // A day is 23 or 25 hours long then.
        assert_eq!(z.make(2026, 3, 30, 0, 0).unwrap() - z.make(2026, 3, 29, 0, 0).unwrap(), 23 * 3600);
        assert_eq!(z.make(2026, 10, 26, 0, 0).unwrap() - z.make(2026, 10, 25, 0, 0).unwrap(), 25 * 3600);
    }

    #[test]
    fn broken_zones_fall_back() {
        // An unknown name with an offset: that offset; nonsense times don't panic.
        let z = Zone::new("Not/AZone", 3600);
        assert_eq!(z.parts(0).3, 1);
        let _ = (z.day_start(i64::MAX), z.day_start(i64::MIN), z.parts(i64::MAX), z.make(2026, 13, 40, 25, 61));
    }
}

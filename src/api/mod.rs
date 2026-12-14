// SPDX-License-Identifier: GPL-3.0-only
//! The weather services SkyCtrl talks to, all public and without an account:
//! - Open-Meteo (open-meteo.com): forecasts, the next two hours in 15-minute steps, air quality and
//!   pollen, and place search;
//! - MET Norway (api.met.no), when you pick it as the source;
//! - MeteoAlarm (meteoalarm.org) for official warnings in Europe, with the EU's GISCO service to
//!   find which region a place is in.
//!
//! One HTTPS-only client, no redirects to other schemes, answers capped in size, read only.

pub mod geocode;
pub mod met;
pub mod meteoalarm;
pub mod openmeteo;

use std::sync::OnceLock;
use std::time::Duration;

use crate::i18n::t;

pub const USER_AGENT: &str = concat!("SkyCtrl/", env!("CARGO_PKG_VERSION"), " (Linux phone weather app)");

/// Most a JSON answer may be (a big country's MeteoAlarm feed is ~11 MB unpacked).
pub const MAX_BYTES: usize = 24 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct ApiError {
    #[allow(dead_code)]
    pub code: u16,
    pub message: String,
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for ApiError {}

pub fn fail<T>(code: u16, message: impl Into<String>) -> anyhow::Result<T> {
    Err(ApiError { code, message: message.into() }.into())
}

/// The failure in plain words.
pub fn humanize(err: &anyhow::Error) -> String {
    if let Some(a) = err.downcast_ref::<ApiError>() {
        return a.message.clone();
    }
    for c in err.chain() {
        if let Some(r) = c.downcast_ref::<reqwest::Error>() {
            if r.is_timeout() {
                return t("The weather service took too long to answer").into();
            }
            if r.is_connect() {
                return t("Can't reach the weather service. Check your connection.").into();
            }
            return t("Network error").into();
        }
        if c.downcast_ref::<serde_json::Error>().is_some() {
            return t("The weather service sent something unexpected").into();
        }
    }
    t("Something went wrong").into()
}

/// For tests: SKYCTRL_TEST_BASE=http://127.0.0.1:PORT sends every request to a local test server
/// (the path keeps the real host's name as its first part). Never set in normal use.
pub fn test_base() -> Option<&'static str> {
    static B: OnceLock<Option<String>> = OnceLock::new();
    B.get_or_init(|| std::env::var("SKYCTRL_TEST_BASE").ok().filter(|s| s.starts_with("http://127.0.0.1") || s.starts_with("http://localhost"))).as_deref()
}

pub fn client() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    C.get_or_init(|| {
        let mut b = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(40))
            .redirect(reqwest::redirect::Policy::limited(3))
            .gzip(true);
        if test_base().is_none() {
            b = b.https_only(true);
        }
        b.build().expect("http client")
    })
}

/// `https://host/path` (or the test server).
pub fn url(host: &str, path_and_query: &str) -> String {
    match test_base() {
        Some(b) => format!("{b}/{host}{path_and_query}"),
        None => format!("https://{host}{path_and_query}"),
    }
}

/// GETs JSON, refusing big or non-2xx answers.
pub async fn get_json<T: serde::de::DeserializeOwned>(url: &str) -> anyhow::Result<T> {
    let mut r = client().get(url).header("Accept", "application/json").send().await?;
    let status = r.status();
    if let Some(len) = r.content_length() {
        if len as usize > MAX_BYTES {
            return fail(0, t("The weather service sent too much data"));
        }
    }
    let mut body: Vec<u8> = Vec::new();
    while let Some(chunk) = r.chunk().await? {
        body.extend_from_slice(&chunk);
        if body.len() > MAX_BYTES {
            return fail(0, t("The weather service sent too much data"));
        }
    }
    if !status.is_success() {
        // Open-Meteo explains in {"reason": "..."}.
        let reason = serde_json::from_slice::<serde_json::Value>(&body).ok().and_then(|v| v.get("reason").and_then(|r| r.as_str()).map(str::to_string));
        return fail(status.as_u16(), match status.as_u16() {
            429 => t("The weather service is busy. Try again in a minute.").to_string(),
            s if s >= 500 => t("The weather service has a problem right now. Try again later.").to_string(),
            _ => reason.unwrap_or_else(|| format!("HTTP {}", status.as_u16())),
        });
    }
    Ok(serde_json::from_slice(&body)?)
}

/// Percent-encodes a query value.
pub fn enc(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => o.push(b as char),
            _ => o.push_str(&format!("%{b:02X}")),
        }
    }
    o
}

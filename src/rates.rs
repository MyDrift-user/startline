//! Exchange rates for the calculator: the euro reference rates the European Central Bank publishes each working day,
//! for 30 currencies. They're read only once a currency is asked for and the calculator's currencies are on, at most
//! twice a day, and kept on disk so they work offline and from the first key press after a restart. Nothing is ever
//! waited for: until rates arrive, currencies just aren't answered, and the search is asked again when they come.

use crate::calc::Rates;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{LazyLock, RwLock};
use std::time::Duration;

const ADDRESS: &str = "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml";
/// Rates this old are read again; the bank publishes once each working day.
const FRESH: Duration = Duration::from_secs(12 * 3600);
/// After a failed try, the next one waits this long.
const RETRY: Duration = Duration::from_secs(30 * 60);

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Kept {
    /// The day the bank set them, as it writes it: 2026-12-04.
    pub day: String,
    /// When they were read, in seconds since 1970.
    pub read: u64,
    /// How many of each currency one euro buys.
    pub per_euro: HashMap<String, f64>,
}

static KEPT: LazyLock<RwLock<Option<Kept>>> = LazyLock::new(|| RwLock::new(load()));
static GENERATION: AtomicU64 = AtomicU64::new(0);
static FETCHING: AtomicBool = AtomicBool::new(false);
static LAST_TRY: AtomicU64 = AtomicU64::new(0);
/// Woken when new rates arrive, so the search shown is worked out again.
static WAKE: RwLock<Option<egui::Context>> = RwLock::new(None);

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn file() -> std::path::PathBuf {
    crate::config::data_dir().join("rates.json")
}

fn load() -> Option<Kept> {
    serde_json::from_slice(&std::fs::read(file()).ok()?).ok()
}

/// Changes whenever other rates arrive, so a kept answer is worked out again.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

pub fn wake_with(ctx: &egui::Context) {
    *WAKE.write().unwrap() = Some(ctx.clone());
}

/// The rates in the bank's daily file: `<Cube time='2026-12-04'>` and a `<Cube currency='USD' rate='1.0512'/>` each.
pub fn parse(xml: &str) -> Option<Kept> {
    static DAY: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r#"time=['"](\d{4}-\d{2}-\d{2})['"]"#).unwrap());
    static RATE: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r#"currency=['"]([A-Z]{3})['"]\s+rate=['"]([0-9.]+)['"]"#).unwrap());
    let day = DAY.captures(xml)?[1].to_string();
    let mut per_euro: HashMap<String, f64> = RATE.captures_iter(xml).filter_map(|c| Some((c[1].to_string(), c[2].parse::<f64>().ok().filter(|r| *r > 0.0)?))).collect();
    if per_euro.is_empty() {
        return None;
    }
    per_euro.insert("EUR".into(), 1.0); // i18n-ignore: a currency code
    Some(Kept { day, read: now(), per_euro })
}

/// Reads the rates in the background when there are none or they're old, unless a try is under way or failed lately.
fn refresh_if_old() {
    let fresh = KEPT.read().unwrap().as_ref().is_some_and(|k| now().saturating_sub(k.read) < FRESH.as_secs());
    if fresh || now().saturating_sub(LAST_TRY.load(Ordering::Relaxed)) < RETRY.as_secs() || FETCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    LAST_TRY.store(now(), Ordering::Relaxed);
    let _ = std::thread::Builder::new().name("rates".into()).spawn(|| {
        crate::platform::com_init();
        let read = crate::m365::graph::http("GET", ADDRESS, &[], None).ok().filter(|(status, _)| *status == 200).and_then(|(_, body)| parse(&body));
        if let Some(kept) = read {
            if let Ok(text) = serde_json::to_vec(&kept) {
                let _ = std::fs::write(file(), text);
            }
            *KEPT.write().unwrap() = Some(kept);
            GENERATION.fetch_add(1, Ordering::Relaxed);
            if let Some(ctx) = WAKE.read().unwrap().as_ref() {
                ctx.request_repaint();
            }
        }
        FETCHING.store(false, Ordering::SeqCst);
    });
}

/// The bank's rates, as the calculator asks for them.
pub struct Ecb;

impl Rates for Ecb {
    fn per_euro(&self, code: &str) -> Option<f64> {
        refresh_if_old();
        KEPT.read().unwrap().as_ref()?.per_euro.get(code).copied()
    }

    fn day(&self) -> Option<String> {
        let kept = KEPT.read().unwrap();
        let day = &kept.as_ref()?.day;
        let mut parts = day.split('-').map(|p| p.parse::<u32>().ok());
        let (year, month, date) = (parts.next()??, parts.next()??, parts.next()??);
        Some(crate::i18n::fmt_date(year as i32, month, date))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_banks_file_is_read() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<gesmes:Envelope xmlns:gesmes="http://www.gesmes.org/xml/2002-08-01" xmlns="http://www.ecb.int/vocabulary/2002-08-01/eurofxref">
	<gesmes:subject>Reference rates</gesmes:subject>
	<Cube>
		<Cube time='2026-12-04'>
			<Cube currency='USD' rate='1.0512'/>
			<Cube currency='JPY' rate='158.33'/>
			<Cube currency='CHF' rate='0.9345'/>
		</Cube>
	</Cube>
</gesmes:Envelope>"#;
        let kept = parse(xml).unwrap();
        assert_eq!(kept.day, "2026-12-04");
        assert_eq!(kept.per_euro["USD"], 1.0512);
        assert_eq!(kept.per_euro["CHF"], 0.9345);
        assert_eq!(kept.per_euro["EUR"], 1.0);
        assert_eq!(parse("<html>Service unavailable</html>"), None);
    }
}

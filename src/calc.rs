//! The calculator in search. Sums, functions, constants, number bases and conversions between any units fend knows
//! (length, area, volume, speed, energy, data, temperature and hundreds more, with their prefixes) come from the
//! fend-core crate; currencies too, at the European Central Bank's rates (see rates.rs). Dates such as "today + 30
//! days" and times in other zones such as "time in tokyo" or "15:00 new york in zurich" come from the jiff crate and
//! its time zone database. What's here only reads the search in each language and shows the answer the way that
//! language writes numbers and dates.

use crate::i18n::{Lang, tr, tx};
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Span, ZonedDateTime as Zoned};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

/// What a search worked out to.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    /// What's shown: "5 km = 3.1068559612 mi" or "= 84".
    pub shown: String,
    /// What Enter copies: the number or date alone.
    pub copy: String,
    /// What was worked out, in words: "Calculator", "Conversion", "Date".
    pub kind: String,
}

/// Works the search out, if it's a sum, a conversion, a date or a time somewhere else. Plain numbers and words aren't.
/// The last answer is kept, as the menu asks again for the same search while drawing it.
pub fn answer(query: &str, currency: bool) -> Option<Answer> {
    thread_local! {
        static LAST: std::cell::RefCell<Option<(String, bool, Lang, u64, Option<Answer>)>> = const { std::cell::RefCell::new(None) };
    }
    let (lang, rates) = (crate::i18n::current(), crate::rates::generation());
    if let Some(answer) = LAST.with_borrow(|last| last.as_ref().filter(|l| l.0 == query && l.1 == currency && l.2 == lang && l.3 == rates).map(|l| l.4.clone())) {
        return answer;
    }
    let answer = answer_in(lang, query, &Zoned::now(), currency.then_some(&crate::rates::Ecb as &dyn Rates));
    LAST.with_borrow_mut(|last| *last = Some((query.to_string(), currency, lang, rates, answer.clone())));
    answer
}

/// Exchange rates, as many of a currency as one euro buys.
pub trait Rates: Sync {
    fn per_euro(&self, code: &str) -> Option<f64>;
    /// The day they're from, as the language writes it.
    fn day(&self) -> Option<String>;
}

pub fn answer_in(lang: Lang, query: &str, now: &Zoned, rates: Option<&'static dyn Rates>) -> Option<Answer> {
    let text = query.trim();
    if text.is_empty() || text.chars().count() > 200 {
        return None;
    }
    date(lang, text, now.date()).or_else(|| zone_time(lang, text, now)).or_else(|| math(lang, text, rates))
}

// ---- Numbers ----

/// A number as typed: "1.5" and "1,5" are both one and a half; "1,000.5", "1.000,5" and "1'000" keep their thousands.
fn number(text: &str) -> String {
    let text: String = text.chars().filter(|c| *c != '\'' && *c != '_').collect();
    let (dots, commas) = (text.matches('.').count(), text.matches(',').count());
    match (dots, commas) {
        (0, 0) | (1, 0) => text,
        (_, 0) => text.replace('.', ""),
        (0, 1) => text.replace(',', "."),
        (0, _) => text.replace(',', ""),
        // Both: whichever comes last is the decimal mark.
        _ if text.rfind('.') > text.rfind(',') => text.replace(',', ""),
        _ => text.replace('.', "").replace(',', "."),
    }
}

/// A number fend wrote ("-1234567.5", "1e20") the way the language writes it: "-1.234.567,5" in German. Digits are
/// only moved, never rounded again.
fn localize(lang: Lang, number: &str, group: bool) -> String {
    let (decimal, thousands) = if lang == Lang::En { ('.', ',') } else { (',', '.') };
    let (mantissa, exponent) = number.split_once(['e', 'E']).map_or((number, None), |(m, e)| (m, Some(e)));
    let (sign, digits) = mantissa.strip_prefix('-').map_or(("", mantissa), |d| ("-", d));
    let (whole, part) = digits.split_once('.').map_or((digits, None), |(w, p)| (w, Some(p)));
    let mut out = sign.to_string();
    for (at, c) in whole.chars().enumerate() {
        // Four digits stay together, as 1234 reads better than 1,234 in all three languages.
        if group && at > 0 && (whole.len() - at) % 3 == 0 && whole.len() > 4 {
            out.push(thousands);
        }
        out.push(c);
    }
    if let Some(part) = part {
        out.push(decimal);
        out.push_str(part);
    }
    if let Some(exponent) = exponent {
        out.push('e');
        out.push_str(exponent);
    }
    out
}

// ---- Sums, units and currencies, by fend ----

/// The words between what's converted and what into, in each language, as fend's "to".
const JOINERS: [&str; 9] = ["in", "to", "into", "as", "nach", "zu", "a", "->", "="]; // i18n-ignore: words between units
/// "15 % von 80" is "15% of 80".
const OF: [&str; 3] = ["of", "von", "di"]; // i18n-ignore: words for of

static NUMBER: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"\d[\d.,'_]*\d|\d").unwrap());
/// A bare c or f after a number or before a joiner's other side is a temperature, not the speed of light or a farad.
static DEGREES: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?i)(\d\s*|\bto\s+)(c|f)\b").unwrap());
/// "3 x 4": an x between numbers is times.
static TIMES: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(\d)\s*[x×]\s*(\d)").unwrap());

/// Gives up on anything that takes longer than a key press may: 9^9^9^9 has no answer worth waiting for.
struct Deadline(Instant);

impl fend_core::Interrupt for Deadline {
    fn should_interrupt(&self) -> bool {
        self.0.elapsed() > Duration::from_millis(40)
    }
}

/// Hands fend the rates kept, never waiting on the network: with none yet, currencies just aren't answered.
struct Currencies(&'static dyn Rates);

impl fend_core::ExchangeRateFnV2 for Currencies {
    fn relative_to_base_currency(&self, code: &str, _: &fend_core::ExchangeRateFnV2Options) -> Result<f64, Box<dyn std::error::Error + Send + Sync + 'static>> {
        self.0.per_euro(code).ok_or_else(|| format!("no rate for {code}").into()) // i18n-ignore: an error fend keeps to itself
    }
}

/// The search in fend's words: numbers with a dot for decimals, "to" between units, degrees for a bare c or f.
fn for_fend(text: &str) -> String {
    let text = NUMBER.replace_all(text, |m: &regex::Captures| number(&m[0]));
    let text = TIMES.replace_all(&text, "$1 * $2");
    let words: Vec<&str> = text.split_whitespace().collect();
    // The last joiner splits what from into what: "5 in in cm" is inches in centimetres.
    let split = words.iter().rposition(|w| JOINERS.contains(&w.to_lowercase().as_str())).filter(|at| *at > 0 && *at + 1 < words.len());
    let mut out: Vec<String> = Vec::new();
    for (at, word) in words.iter().enumerate() {
        let lower = word.to_lowercase();
        if Some(at) == split {
            out.push("to".into()); // i18n-ignore: fend's own word
        } else if OF.contains(&lower.as_str()) && out.last().is_some_and(|w| w.ends_with('%')) {
            out.push("of".into()); // i18n-ignore: fend's own word
        } else if lower.len() == 3 && word.chars().all(|c| c.is_ascii_alphabetic()) && is_currency(&lower.to_uppercase()) {
            // Currency codes in any case: "chf", "Usd".
            out.push(lower.to_uppercase());
        } else if lower == "in" && out.last().is_some_and(|w| w.ends_with(|c: char| c.is_ascii_digit())) {
            // "12 in" after a number is inches; fend reads "in" as its word for converting.
            out.push("inch".into()); // i18n-ignore: a unit fend knows
        } else if let Some(unit) = data_unit(&lower) {
            out.push(unit);
        } else {
            out.push(word.to_string());
        }
    }
    DEGREES.replace_all(&out.join(" "), |m: &regex::Captures| format!("{}°{}", &m[1], m[2].to_uppercase())).into_owned()
}

/// Sizes of data as people type them, whatever the case, in fend's spelling: "gb" is gigabytes, not gram-bytes, and
/// "mbit" megabits.
fn data_unit(word: &str) -> Option<String> {
    const PREFIXES: [(char, &str); 6] = [('k', "kilo"), ('m', "mega"), ('g', "giga"), ('t', "tera"), ('p', "peta"), ('e', "exa")]; // i18n-ignore: unit prefixes
    let mut chars = word.chars();
    let (prefix, rest) = (chars.next()?, chars.as_str());
    let (_, long) = PREFIXES.iter().find(|(p, _)| *p == prefix)?;
    match rest {
        "b" | "ib" => Some(format!("{}{}B", if prefix == 'k' { 'k' } else { prefix.to_ascii_uppercase() }, &rest[..rest.len() - 1])),
        "bit" | "bits" => Some(format!("{long}bit")),
        _ => None,
    }
}

/// The codes the European Central Bank publishes rates for, and the euro.
pub const CURRENCIES: [&str; 31] = [
    "EUR", "USD", "JPY", "BGN", "CZK", "DKK", "GBP", "HUF", "PLN", "RON", "SEK", "CHF", "ISK", "NOK", "TRY", "AUD", // i18n-ignore: currency codes
    "BRL", "CAD", "CNY", "HKD", "IDR", "ILS", "INR", "KRW", "MXN", "MYR", "NZD", "PHP", "SGD", "THB", "ZAR", // i18n-ignore: currency codes
];

fn is_currency(code: &str) -> bool {
    CURRENCIES.contains(&code)
}

fn math(lang: Lang, text: &str, rates: Option<&'static dyn Rates>) -> Option<Answer> {
    // Something to work out: a digit, or a conversion such as "usd to chf" or "mile in km".
    let fend_text = for_fend(text);
    let converts = fend_text.split_whitespace().any(|w| w == "to");
    // Numbers side by side with nothing between them are a phone number or an id, not a product: "079 555 12 34".
    if fend_text.split_whitespace().count() > 1 && fend_text.split_whitespace().all(|w| w.chars().any(|c| c.is_ascii_digit()) && w.chars().all(|c| c.is_ascii_digit() || c == '+')) {
        return None;
    }
    if !text.chars().any(|c| c.is_ascii_digit()) && !converts {
        return None;
    }
    let mut context = fend_core::Context::new();
    let uses_currency = fend_text.split_whitespace().any(|w| is_currency(w.trim_matches(|c: char| !c.is_ascii_alphabetic()))) || text.contains(['$', '€', '£', '¥']);
    if let Some(rates) = rates {
        context.set_exchange_rate_handler_v2(Currencies(rates));
    }
    // Money in cents.
    let asked = if uses_currency && converts { format!("{fend_text} to 2 dp") } else { fend_text.clone() }; // i18n-ignore: fend's own words
    let result = fend_core::evaluate_preview_with_interrupt(&asked, &context, &Deadline(Instant::now()));
    if result.output_is_empty() {
        return None;
    }
    let mut shown = String::new();
    let mut first_number = None;
    for span in result.get_main_result_spans() {
        match span.kind() {
            fend_core::SpanKind::Number => {
                // Exact answers can run to many decimals ("931.322574615478515625"): ten are plenty to read.
                let digits = match span.string().split_once('.') {
                    Some((_, part)) if part.len() > 10 && !span.string().contains(['e', 'x']) => span.string().parse::<f64>().map_or(span.string().to_string(), |v| format!("{v:.10}").trim_end_matches('0').to_string()),
                    _ => span.string().to_string(),
                };
                first_number.get_or_insert_with(|| localize(lang, &digits, false));
                shown.push_str(&localize(lang, &digits, true));
            }
            // A function or a text is not an answer: "3d print" reads as one.
            fend_core::SpanKind::BuiltInFunction | fend_core::SpanKind::String | fend_core::SpanKind::Boolean => return None,
            _ => shown.push_str(span.string()),
        }
    }
    let shown = shown.trim_start_matches("approx.").trim().to_string(); // i18n-ignore: fend's own word
    let copy = first_number?;
    if shown.contains('\\') || shown.replace(' ', "") == fend_text.replace(' ', "") {
        // Nothing worked out: "42" or "5 km" alone.
        return None;
    }
    let kind = if uses_currency && converts {
        match rates.and_then(|r| r.day()) {
            Some(day) => crate::trf!("Currency, rates of {day}", day = day),
            None => tr("Currency").to_string(),
        }
    } else if converts {
        tr("Conversion").to_string()
    } else {
        tr("Calculator").to_string()
    };
    if !converts {
        return Some(Answer { shown: format!("= {shown}"), copy, kind });
    }
    let input = show_input(lang, text, &fend_text);
    // "2 in 1" converts nothing into nothing.
    (input != shown).then(|| Answer { shown: format!("{input} = {shown}"), copy, kind })
}

/// What was converted, as typed but with its numbers the way the language writes them: "5 km" of "5 km in mi".
fn show_input(lang: Lang, text: &str, fend_text: &str) -> String {
    let from = fend_text.rsplit_once(" to ").map_or(fend_text, |(from, _)| from); // i18n-ignore: fend's own word
    let from = NUMBER.replace_all(from, |m: &regex::Captures| localize(lang, &m[0], true)).into_owned();
    if from.trim().is_empty() { text.to_string() } else { from }
}

// ---- Dates ----

const WEEKDAYS: [&str; 7] = [tx("Monday"), tx("Tuesday"), tx("Wednesday"), tx("Thursday"), tx("Friday"), tx("Saturday"), tx("Sunday")];

/// Units of time in German and Italian, as jiff reads them.
const UNIT_WORDS: [(&str, &str); 18] = [
    ("tag", "days"), ("tage", "days"), ("tagen", "days"), ("giorno", "days"), ("giorni", "days"), // i18n-ignore: date words
    ("woche", "weeks"), ("wochen", "weeks"), ("settimana", "weeks"), ("settimane", "weeks"), // i18n-ignore: date words
    ("monat", "months"), ("monate", "months"), ("monaten", "months"), ("mese", "months"), ("mesi", "months"), // i18n-ignore: date words
    ("jahr", "years"), ("jahre", "years"), ("jahren", "years"), ("anni", "years"), // i18n-ignore: date words
];

/// "today + 30 days", "tomorrow", "heute - 2 wochen", "oggi + 1 mese 3 giorni", counted from `today`.
pub fn date_from(text: &str, today: Date) -> Option<Date> {
    let lower = text.to_lowercase().replace('+', " + ").replace('-', " - ");
    let mut words = lower.split_whitespace();
    let mut day = match words.next()? {
        "today" | "now" | "heute" | "jetzt" | "oggi" | "adesso" => today, // i18n-ignore: date words
        "tomorrow" | "morgen" | "domani" => today.tomorrow().ok()?, // i18n-ignore: date words
        "yesterday" | "gestern" | "ieri" => today.yesterday().ok()?, // i18n-ignore: date words
        _ => return None,
    };
    // Each + or - starts a span of its own: "today + 1 month - 2 days".
    let mut sign = None;
    let mut span = Vec::new();
    let finish = |sign: Option<i32>, span: &mut Vec<String>, day: &mut Date| -> Option<()> {
        if span.is_empty() {
            return if sign.is_none() { Some(()) } else { None };
        }
        let parsed: Span = span.join(" ").parse().ok()?;
        *day = day.checked_add(if sign == Some(-1) { parsed.negate() } else { parsed }).ok()?;
        span.clear();
        Some(())
    };
    for word in words {
        match word {
            "+" | "plus" | "und" | "and" | "e" | "più" => { // i18n-ignore: date words
                finish(sign, &mut span, &mut day)?;
                sign = Some(1);
            }
            "-" | "minus" | "meno" => { // i18n-ignore: date words
                finish(sign, &mut span, &mut day)?;
                sign = Some(-1);
            }
            word => {
                sign?;
                span.push(UNIT_WORDS.iter().find(|(w, _)| *w == word).map_or(word, |(_, en)| en).to_string());
            }
        }
    }
    finish(sign, &mut span, &mut day)?;
    Some(day)
}

fn date(lang: Lang, text: &str, today: Date) -> Option<Answer> {
    let day = date_from(text, today)?;
    // A word alone like "today" is a search too, unless it's worked out.
    if !text.contains(['+', '-']) && !text.chars().any(|c| c.is_ascii_digit()) && day == today {
        return None;
    }
    let shown = crate::i18n::fmt_date_in(lang, day.year().into(), day.month() as u32, day.day() as u32);
    let between = (day - today).get_days().unsigned_abs() as usize;
    let ago = if day >= today { crate::trn!(between, "in {n} day", "in {n} days") } else { crate::trn!(between, "{n} day ago", "{n} days ago") };
    let weekday = WEEKDAYS[day.weekday().to_monday_zero_offset() as usize];
    Some(Answer { shown: format!("{}, {shown} ({ago})", crate::i18n::tr_in(lang, weekday)), copy: shown, kind: tr("Date").to_string() })
}

// ---- Time zones ----

/// A place in the time zone database by its city or its whole name, whatever the case and with spaces for the
/// underscores: "tokyo", "new york", "america/new_york", "utc".
fn zone(name: &str) -> Option<TimeZone> {
    let wanted = name.trim().to_lowercase().replace(' ', "_");
    if wanted.len() < 3 {
        return None;
    }
    if wanted == "utc" || wanted == "gmt" {
        return Some(TimeZone::UTC);
    }
    let db = jiff::tz::db();
    let found = db.available().find(|n| {
        let lower = n.as_str().to_lowercase();
        lower == wanted || lower.rsplit('/').next() == Some(wanted.as_str())
    })?;
    db.get(found.as_str()).ok()
}

/// "time in tokyo", "zeit in tokyo", "ora a tokyo", "15:00 in tokyo", "15:00 new york in zurich", "9:30 utc to berlin".
fn zone_time(lang: Lang, text: &str, now: &Zoned) -> Option<Answer> {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    let split = words.iter().rposition(|w| JOINERS.contains(w)).filter(|at| *at > 0 && *at + 1 < words.len())?;
    let to = zone(&words[split + 1..].join(" "))?;
    let before = &words[..split];
    let (clock, from) = match before.first().copied() {
        Some("time" | "zeit" | "ora" | "uhrzeit" | "now" | "jetzt" | "adesso") if before.len() == 1 => (None, now.time_zone().clone()), // i18n-ignore: time words
        Some(first) => {
            let clock = crate::m365::calendar::parse_clock(first).filter(|_| first.contains([':', '.']))?;
            let from = if before.len() > 1 { zone(&before[1..].join(" "))? } else { now.time_zone().clone() };
            (Some(clock), from)
        }
        None => return None,
    };
    let moment = match clock {
        None => now.with_time_zone(to.clone()),
        Some(minute) => {
            let day = now.with_time_zone(from.clone()).date();
            day.at((minute / 60) as i8, (minute % 60) as i8, 0, 0).to_zoned_datetime(from.clone()).ok()?.with_time_zone(to.clone())
        }
    };
    let time = crate::i18n::fmt_time(moment.hour() as u32, moment.minute() as u32);
    let place = words[split + 1..].join(" ");
    let place = to.iana_name().map_or(place.clone(), |n| n.rsplit('/').next().unwrap_or(n).replace('_', " "));
    let day = if moment.date() == now.with_time_zone(from).date() {
        String::new()
    } else {
        format!(", {}", crate::i18n::tr_in(lang, WEEKDAYS[moment.date().weekday().to_monday_zero_offset() as usize]))
    };
    let offset = moment.offset().seconds();
    let utc = format!("UTC{}{:02}:{:02}", if offset < 0 { '-' } else { '+' }, offset.abs() / 3600, offset.abs() % 3600 / 60); // i18n-ignore: an offset
    Some(Answer { shown: crate::trf!("{time} in {place}{day}", time = time, place = place, day = day), copy: time, kind: crate::trf!("Time zone, {offset}", offset = utc) })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed;

    impl Rates for Fixed {
        fn per_euro(&self, code: &str) -> Option<f64> {
            match code {
                "EUR" => Some(1.0),
                "USD" => Some(1.25),
                "CHF" => Some(0.5),
                _ => None,
            }
        }

        fn day(&self) -> Option<String> {
            Some("2026-12-04".into())
        }
    }

    fn now() -> Zoned {
        "2026-01-31T10:00:00[Europe/Zurich]".parse().unwrap()
    }

    fn value(text: &str) -> Option<String> {
        answer_in(Lang::En, text, &now(), Some(&Fixed)).map(|a| a.copy)
    }

    fn shown(text: &str) -> Option<String> {
        answer_in(Lang::En, text, &now(), Some(&Fixed)).map(|a| a.shown)
    }

    #[test]
    fn sums_are_worked_out_and_plain_searches_left_alone() {
        assert_eq!(value("2 + 3 * 4"), Some("14".into()));
        assert_eq!(value("12*7+3"), Some("87".into()), "without spaces too");
        assert_eq!(value("(2 + 3) * 4"), Some("20".into()));
        assert_eq!(value("10 / 4"), Some("2.5".into()));
        assert_eq!(value("1,5 * 2"), Some("3".into()), "a comma is a decimal mark too");
        assert_eq!(value("1,000.5 + 1"), Some("1001.5".into()));
        assert_eq!(value("15% of 80"), Some("12".into()));
        assert_eq!(value("15 % von 80"), Some("12".into()));
        assert_eq!(value("3 x 4"), Some("12".into()));
        assert_eq!(value("sqrt(16) + 1"), Some("5".into()));
        assert_eq!(value("sin(30°)"), Some("0.5".into()));
        assert_eq!(value("0xff to decimal"), Some("255".into()), "other bases");
        assert_eq!(value("255 to hex"), Some("ff".into()));
        assert_eq!(value("2^64"), Some("18446744073709551616".into()), "exact, however big");
        assert_eq!(shown("12 * 1000"), Some("= 12,000".into()));
        for search in ["42", "-5", "report 2024", "notepad", "c++", "3d print", "1/2 note", "x", "e", "pi", "*.pdf", "5 km", "1 / 0", "2 in 1", "win 11", "q3 2026", "079 555 12 34", "+41 44 123 45 67"] {
            assert_eq!(answer_in(Lang::En, search, &now(), None), None, "{search}");
        }
        assert_eq!(answer_in(Lang::En, "9^9^9^9^9", &now(), None), None, "gives up rather than hang");
    }

    #[test]
    fn units_convert_with_any_prefix() {
        let close = |text: &str, want: f64| {
            let got: f64 = value(text).unwrap_or_else(|| panic!("{text}")).parse().unwrap();
            assert!((got - want).abs() < want.abs() * 1e-6 + 1e-9, "{text}: {got} not {want}");
        };
        close("5 km in mi", 3.10685596);
        close("5km to m", 5000.0);
        close("12 in in cm", 30.48);
        close("1 lb in g", 453.59237);
        close("100 f in c", 37.7777778);
        close("-40 c in f", -40.0);
        close("2 gib in mb", 2147.483648);
        close("100 mbit in mb", 12.5);
        close("1 week in hours", 168.0);
        close("3,5 kg nach lb", 7.71617917);
        close("100 mph to km/h", 160.9344);
        close("1 acre to m^2", 4046.8564224);
        close("60 W * 3 h to kWh", 0.18);
        close("1 lightyear in km", 9460730472580.8);
        assert_eq!(answer_in(Lang::En, "5 km in kg", &now(), None), None, "length isn't weight");
        assert_eq!(answer_in(Lang::En, "cats in hats", &now(), None), None);
        let temperature = answer_in(Lang::En, "100 f in c", &now(), None).unwrap();
        assert_eq!(temperature.kind, "Conversion");
        assert!(temperature.shown.starts_with("100 °F = 37.7"), "{}", temperature.shown);
    }

    #[test]
    fn currencies_use_the_rates_kept() {
        assert_eq!(value("10 usd to chf"), Some("4".into()));
        assert_eq!(value("1 gb in mb"), Some("1000".into()), "lower case data sizes are bytes");
        assert_eq!(value("10 EUR in USD"), Some("12.5".into()));
        let answer = answer_in(Lang::En, "10 usd to chf", &now(), Some(&Fixed)).unwrap();
        assert_eq!(answer.kind, "Currency, rates of 2026-12-04");
        assert_eq!(answer_in(Lang::En, "10 usd to chf", &now(), None), None, "without rates, nothing");
        assert_eq!(value("10 usd to jpy"), None, "a currency without a rate");
    }

    #[test]
    fn dates_are_counted_from_today() {
        let today = Date::constant(2026, 1, 31);
        assert_eq!(date_from("today + 30 days", today), Some(Date::constant(2026, 3, 2)));
        assert_eq!(date_from("today+1 month", today), Some(Date::constant(2026, 2, 28)), "the end of a shorter month");
        assert_eq!(date_from("today - 2 weeks", today), Some(Date::constant(2026, 1, 17)));
        assert_eq!(date_from("tomorrow", today), Some(Date::constant(2026, 2, 1)));
        assert_eq!(date_from("heute + 1 jahr", today), Some(Date::constant(2027, 1, 31)));
        assert_eq!(date_from("oggi + 1 mese + 3 giorni", today), Some(Date::constant(2026, 3, 3)));
        assert_eq!(date_from("today + 1 month - 2 days", today), Some(Date::constant(2026, 2, 26)));
        assert_eq!(date_from("today + many days", today), None);
        assert_eq!(date_from("todays news", today), None);
        assert_eq!(date_from("today + 99999999999999999 days", today), None, "nothing overflows");
        assert!(answer_in(Lang::En, "today", &now(), None).is_none(), "a word alone stays a search");
        let answer = answer_in(Lang::De, "heute + 3 tage", &now(), None).unwrap();
        assert_eq!(answer.copy, "03.02.2026");
    }

    #[test]
    fn times_elsewhere() {
        let answer = answer_in(Lang::En, "time in tokyo", &now(), None).unwrap();
        assert_eq!(answer.copy, "18:00");
        assert_eq!(answer.kind, "Time zone, UTC+09:00");
        assert_eq!(answer_in(Lang::En, "15:00 in new york", &now(), None).unwrap().copy, "09:00");
        assert_eq!(answer_in(Lang::En, "9:30 utc to berlin", &now(), None).unwrap().copy, "10:30");
        let late = answer_in(Lang::En, "23:00 to tokyo", &now(), None).unwrap();
        assert!(late.shown.ends_with("Sunday"), "the next day says so: {}", late.shown);
        assert_eq!(answer_in(Lang::En, "time in atlantis", &now(), None), None);
    }

    #[test]
    fn numbers_are_shown_the_way_each_language_writes_them() {
        assert_eq!(localize(Lang::De, "1234567.5", true), "1.234.567,5");
        assert_eq!(localize(Lang::It, "1234.5", true), "1234,5", "four digits stay together");
        assert_eq!(localize(Lang::De, "1234567.5", false), "1234567,5");
        assert_eq!(localize(Lang::En, "-1234567.5", true), "-1,234,567.5");
        assert_eq!(answer_in(Lang::De, "1,5 * 3", &now(), None).unwrap().shown, "= 4,5");
    }
}

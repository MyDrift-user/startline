//! Calendars people subscribe to by their address, beside or without Microsoft 365: a published ICS file (https:// or
//! webcal://, such as a Google or Outlook calendar's secret address, or a list of holidays), or a CalDAV calendar,
//! which serves all its events as one ICS file (Radicale and most servers to a plain address, Nextcloud with ?export
//! at its end). A user name and password can go with an address; the password is kept encrypted for this Windows
//! account. The icalendar crate reads the files, and its rrule crate works out repeating events.
//!
//! The files are read in the background, at most every 15 minutes and only while a calendar is shown, and kept on disk
//! encrypted, so the menu shows them at once and offline.

use crate::m365::calendar::{Answer, Day, Event, When};
use chrono::TimeZone as _;
use icalendar::{Component, EventLike};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

/// How often a calendar is read again.
const REFRESH: Duration = Duration::from_secs(15 * 60);
/// The days kept worked out around today; the panel can go further, and finds nothing there.
const BEFORE: i64 = 31;
const AFTER: i64 = 92;

/// One calendar, as saved: "Name|Address" or "Name|Address|User name".
#[derive(Clone, Debug, PartialEq)]
pub struct Feed {
    pub name: String,
    pub url: String,
    pub user: String,
}

/// A line of the setting or the policy, if it holds a name and a web address.
pub fn feed_of(line: &str) -> Option<Feed> {
    let mut parts = line.split('|').map(str::trim);
    let (name, url, user) = (parts.next()?, parts.next()?, parts.next().unwrap_or(""));
    let lower = url.to_ascii_lowercase();
    let web = ["https://", "http://", "webcal://", "webcals://"].iter().any(|scheme| lower.starts_with(scheme)); // i18n-ignore: address schemes
    (web && !name.is_empty() && !url.contains(char::is_whitespace)).then(|| Feed { name: name.to_string(), url: url.to_string(), user: user.to_string() })
}

pub fn line_of(feed: &Feed) -> String {
    if feed.user.is_empty() { format!("{}|{}", feed.name, feed.url) } else { format!("{}|{}|{}", feed.name, feed.url, feed.user) }
}

/// webcal:// is https:// that a calendar app is meant to open.
pub fn web_address(url: &str) -> String {
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("webcals://") {
        format!("https://{}", &url[10..])
    } else if lower.starts_with("webcal://") {
        format!("https://{}", &url[9..])
    } else {
        url.to_string()
    }
}

/// A calendar being added in Settings.
#[derive(Clone, Debug, Default)]
pub struct Draft {
    pub name: String,
    pub url: String,
    pub user: String,
    pub password: String,
}

impl Draft {
    /// The calendar it adds, if the name and address will do.
    pub fn feed(&self) -> Option<Feed> {
        feed_of(&format!("{}|{}|{}", self.name.trim().replace('|', " "), self.url.trim(), self.user.trim().replace('|', " ")))
    }
}

// ---- Reading ICS ----

/// TZID values the time zone database doesn't know, such as Outlook's "W. Europe Standard Time", are left out: the
/// times are then read on this PC's clock, which is where such a calendar almost always comes from.
fn known_zones_only(ics: &str) -> String {
    static TZID: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r#";TZID=("[^"]*"|[^:;]*)"#).unwrap());
    TZID.replace_all(ics, |c: &regex::Captures| {
        let name = c[1].trim_matches('"');
        if jiff::tz::db().get(name).is_ok() { c[0].to_string() } else { String::new() }
    })
    .into_owned()
}

/// A link to an online meeting in what an event says about itself: Teams, Zoom, Google Meet or Webex.
fn meeting_link(text: &str) -> Option<String> {
    static LINK: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r#"https://[^\s"<>\\]*(teams\.microsoft\.com/l/meetup-join|zoom\.us/j/|meet\.google\.com/|webex\.com/)[^\s"<>\\]*"#).unwrap());
    LINK.find(text).map(|m| m.as_str().to_string())
}

fn naive(at: &icalendar::CalendarDateTime) -> chrono::NaiveDateTime {
    match at {
        icalendar::CalendarDateTime::Floating(naive) => *naive,
        icalendar::CalendarDateTime::Utc(utc) => utc.naive_utc(),
        icalendar::CalendarDateTime::WithTimezone { date_time, .. } => *date_time,
    }
}

/// The events of an ICS file between two moments (seconds since 1970), each repeat on its own, with times on this
/// PC's clock through `to_local`. All-day events keep their dates.
pub fn events_between(ics: &str, from: i64, to: i64, to_local: &dyn Fn(i64) -> When) -> Vec<Event> {
    let Ok(calendar) = known_zones_only(ics).parse::<icalendar::Calendar>() else { return Vec::new() };
    let (Some(start), Some(end)) = (icalendar::rrule::Tz::UTC.timestamp_opt(from, 0).single(), icalendar::rrule::Tz::UTC.timestamp_opt(to, 0).single()) else { return Vec::new() };
    // A changed repeat comes as an event of its own with the same UID and the moment it replaces, written the way the
    // repeating event's own start is.
    let moved: Vec<(String, String)> = calendar.events().filter_map(|e| Some((e.get_uid()?.to_string(), e.properties().get("RECURRENCE-ID")?.value().trim_end_matches('Z').to_string()))).collect();
    let mut out = Vec::new();
    for event in calendar.events() {
        if event.get_status() == Some(icalendar::EventStatus::Cancelled) {
            continue;
        }
        let Some(first) = event.get_start() else { continue };
        let all_day = matches!(first, icalendar::DatePerhapsTime::Date(_));
        let length = match (&first, event.get_end()) {
            (icalendar::DatePerhapsTime::Date(a), Some(icalendar::DatePerhapsTime::Date(b))) => (b - *a).num_days().max(1) * 86_400,
            (icalendar::DatePerhapsTime::Date(_), _) => 86_400,
            (icalendar::DatePerhapsTime::DateTime(a), Some(icalendar::DatePerhapsTime::DateTime(b))) => (naive(&b) - naive(a)).num_seconds().max(0),
            _ => event.property_value("DURATION").and_then(|d| d.parse::<jiff::SignedDuration>().ok()).map_or(0, |d| d.as_secs().max(0)),
        };
        // A year at most: a file can say anything, and a length past what dates can hold would end the program.
        let length = length.clamp(0, 366 * 86_400);
        let Ok(set) = event.get_recurrence() else { continue };
        let uid = event.get_uid().unwrap_or("").to_string();
        let replaced = event.properties().contains_key("RECURRENCE-ID");
        // Starts a little before the window too, so an event running into it is found.
        let found = set.after(start - chrono::Duration::seconds(length.max(1))).before(end).all(500).dates;
        let location = event.get_location().unwrap_or("").trim().to_string();
        let url = event.get_url().unwrap_or("").trim().to_string();
        let join = meeting_link(&url).or_else(|| meeting_link(&location)).or_else(|| meeting_link(event.get_description().unwrap_or(""))).unwrap_or_default();
        for occurrence in found {
            let at = occurrence.timestamp();
            let stamp = occurrence.format(if all_day { "%Y%m%d" } else { "%Y%m%dT%H%M%S" }).to_string();
            if !replaced && moved.iter().any(|(id, when)| *id == uid && *when == stamp) {
                continue;
            }
            let (start, end) = if all_day {
                let date = occurrence.date_naive();
                let day = Day { year: chrono::Datelike::year(&date), month: chrono::Datelike::month(&date), day: chrono::Datelike::day(&date) };
                (When { day, minute: 0 }, When { day: day.offset(length / 86_400), minute: 0 })
            } else {
                (to_local(at), to_local(at + length))
            };
            out.push(Event {
                id: String::new(),
                subject: event.get_summary().unwrap_or("").trim().to_string(),
                start,
                end: end.max(start),
                all_day,
                location: location.clone(),
                web_link: if url.starts_with("https://") || url.starts_with("http://") { url.clone() } else { String::new() },
                join_url: join.clone(),
                answer: Answer::None,
                organizer: true,
                cancelled: false,
            });
        }
    }
    out.sort_by_key(|e| (!e.all_day, e.start, e.end));
    out
}

// ---- Keeping them ----

/// What's kept of each calendar: when it was read, and its file.
type Files = HashMap<String, (u64, String)>;

#[derive(Default)]
struct State {
    files: Files,
    /// The events worked out from the files, for the days around `around`.
    events: Vec<Event>,
    around: Option<Day>,
    /// Bumped whenever the events change.
    generation: u64,
    reading: bool,
    last_try: Option<Instant>,
    /// Why a calendar couldn't be read, by its address.
    problems: HashMap<String, String>,
}

/// The subscribed calendars, read in the background.
#[derive(Clone, Default)]
pub struct Calendars {
    state: Arc<Mutex<State>>,
    loaded: Arc<std::sync::atomic::AtomicBool>,
}

fn store_file() -> std::path::PathBuf {
    crate::config::data_dir().join("calendars.bin")
}

fn secrets_file() -> std::path::PathBuf {
    crate::config::data_dir().join("calendar-passwords.bin")
}

pub(crate) fn read_sealed<T: serde::de::DeserializeOwned + Default>(path: &std::path::Path) -> T {
    std::fs::read(path).ok().and_then(|sealed| crate::m365::auth::unprotect(&sealed)).and_then(|plain| serde_json::from_slice(&plain).ok()).unwrap_or_default()
}

pub(crate) fn write_sealed<T: serde::Serialize>(path: &std::path::Path, value: &T) {
    if let Some(sealed) = serde_json::to_vec(value).ok().and_then(|plain| crate::m365::auth::protect(&plain)) {
        crate::config::write_atomic(path, &sealed);
    }
}

const SECRET_KIND: &str = "calendar";

/// Passwords an older copy kept in a file of its own move into Credential Manager, once.
fn migrate_passwords() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| crate::secrets::migrate_sealed_file(&secrets_file(), SECRET_KIND));
}

/// The password kept for a calendar's address, in Credential Manager.
fn password(url: &str) -> Option<String> {
    migrate_passwords();
    crate::secrets::get(SECRET_KIND, url)
}

/// Keeps a calendar's password, or forgets it when empty.
pub fn set_password(url: &str, password: &str) {
    migrate_passwords();
    crate::secrets::set(SECRET_KIND, url, password);
}

/// Whether a password, key or token may go to this address: only encrypted, or to this PC itself.
pub(crate) fn safe_for_password(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    let host = lower.strip_prefix("http://").map(|rest| rest.split(['/', '?', '#']).next().unwrap_or(""));
    match host {
        None => true,
        Some(host) => {
            let name = host.rsplit_once('@').map_or(host, |(_, h)| h);
            let name = if name.starts_with('[') { name.split(']').next().map(|n| &n[1..]).unwrap_or("") } else { name.split(':').next().unwrap_or("") };
            ["localhost", "127.0.0.1", "::1"].contains(&name)
        }
    }
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn local(secs: i64) -> When {
    let local = crate::platform::local_time(u64::try_from(secs).unwrap_or(0));
    When { day: Day { year: local.year, month: local.month, day: local.day }, minute: local.hour * 60 + local.minute }
}

/// Reads one calendar's file: the status and the text.
fn fetch(feed: &Feed) -> Result<String, String> {
    let mut headers: Vec<(&str, String)> = vec![("Accept", "text/calendar".into())]; // i18n-ignore: an HTTP header
    if !feed.user.is_empty() {
        let address = web_address(&feed.url);
        if !safe_for_password(&address) {
            return Err(crate::i18n::tr("A password is only sent to an https:// address.").into());
        }
        let pair = format!("{}:{}", feed.user, password(&feed.url).unwrap_or_default());
        let mut encoded = crate::m365::auth::base64url(pair.as_bytes()).replace('-', "+").replace('_', "/");
        while encoded.len() % 4 != 0 {
            encoded.push('=');
        }
        headers.push(("Authorization", format!("Basic {encoded}"))); // i18n-ignore: an HTTP header
    }
    let headers: Vec<(&str, &str)> = headers.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let (status, body) = crate::m365::graph::http("GET", &web_address(&feed.url), &headers, None)?;
    match status {
        200..=299 if body.contains("BEGIN:VCALENDAR") => Ok(body),
        200..=299 => Err(crate::i18n::tr("The address doesn't hold a calendar.").into()),
        401 | 403 => Err(crate::i18n::tr("The user name or password isn't right.").into()),
        _ => Err(crate::trf!("The server answered {status}.", status = status)),
    }
}

impl Calendars {
    /// Takes in the copy kept on disk, once.
    fn load(&self) {
        if !self.loaded.swap(true, std::sync::atomic::Ordering::SeqCst) {
            let files: Files = read_sealed(&store_file());
            let mut state = self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            state.files = files;
            state.around = None;
        }
    }

    /// Reads the calendars that are due, works their events out again when the files or the day changed, and drops
    /// what's kept of calendars no longer subscribed. Cheap when nothing is due: call it every frame a calendar shows.
    pub fn tick(&self, feeds: &[Feed], ctx: &egui::Context) {
        self.load();
        let today = Day::today();
        let mut state = self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let before = state.files.len();
        state.files.retain(|url, _| feeds.iter().any(|f| f.url == *url));
        let dropped = state.files.len() != before;
        if dropped {
            write_sealed(&store_file(), &state.files);
        }
        if dropped || state.around != Some(today) {
            state.around = Some(today);
            state.events = state.files.values().flat_map(|(_, ics)| work_out(ics, today)).collect();
            state.generation += 1;
        }
        let due: Vec<Feed> = feeds.iter().filter(|f| state.files.get(&f.url).is_none_or(|(read, _)| now().saturating_sub(*read) > REFRESH.as_secs())).cloned().collect();
        if due.is_empty() || state.reading || state.last_try.is_some_and(|at| at.elapsed() < Duration::from_secs(60)) {
            return;
        }
        state.reading = true;
        state.last_try = Some(Instant::now());
        drop(state);
        let (shared, ctx) = (self.state.clone(), ctx.clone());
        let _ = std::thread::Builder::new().name("calendars".into()).spawn(move || {
            crate::platform::com_init();
            let read: Vec<(Feed, Result<String, String>)> = due.into_iter().map(|feed| {
                let answer = fetch(&feed);
                (feed, answer)
            }).collect();
            let mut state = shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            for (feed, answer) in read {
                match answer {
                    Ok(ics) => {
                        state.problems.remove(&feed.url);
                        state.files.insert(feed.url.clone(), (now(), ics));
                    }
                    Err(problem) => {
                        state.problems.insert(feed.url.clone(), problem);
                    }
                }
            }
            write_sealed(&store_file(), &state.files);
            let today = Day::today();
            state.around = Some(today);
            state.events = state.files.values().flat_map(|(_, ics)| work_out(ics, today)).collect();
            state.generation += 1;
            state.reading = false;
            ctx.request_repaint();
        });
    }

    /// Reads every calendar again now, as after one was added or its password changed.
    pub fn read_again(&self) {
        let mut state = self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        state.files.values_mut().for_each(|(read, _)| *read = 0);
        state.last_try = None;
    }

    /// The events on a day, all-day ones first.
    pub fn on(&self, day: Day) -> Vec<Event> {
        let state = self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        state.events.iter().filter(|e| e.start.day <= day && (day < e.end.day || e.start.day == day || (!e.all_day && e.end.day == day && e.end.minute > 0))).cloned().collect()
    }

    pub fn problem(&self, url: &str) -> Option<String> {
        self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).problems.get(url).cloned()
    }

    /// For a picture: these events, as if a calendar had them.
    pub fn show(&self, events: Vec<Event>) {
        self.loaded.store(true, std::sync::atomic::Ordering::SeqCst);
        let mut state = self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        state.events = events;
        state.around = Some(Day::today());
        state.files.insert("demo".into(), (now(), String::new()));
    }

    /// Forgets everything kept, on disk too: no calendar is subscribed any more.
    pub fn clear(&self) {
        let mut state = self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !state.files.is_empty() {
            state.files.clear();
            state.events.clear();
            state.generation += 1;
            let _ = std::fs::remove_file(store_file());
        }
    }
}

fn work_out(ics: &str, today: Day) -> Vec<Event> {
    let Some((from, _)) = crate::m365::calendar::day_bounds(today.offset(-BEFORE)) else { return Vec::new() };
    let Some((to, _)) = crate::m365::calendar::day_bounds(today.offset(AFTER)) else { return Vec::new() };
    events_between(ics, from as i64, to as i64, &local)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UTC as the clock, so the test reads the same anywhere.
    fn utc(secs: i64) -> When {
        let day = Day { year: 1970, month: 1, day: 1 }.offset(secs.div_euclid(86_400));
        When { day, minute: (secs.rem_euclid(86_400) / 60) as u32 }
    }

    fn secs(year: i32, month: u32, day: u32) -> i64 {
        crate::m365::calendar::days_from_civil(year, month, day) * 86_400
    }

    const ICS: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//EN\r\n\
BEGIN:VEVENT\r\nUID:standup\r\nDTSTART;TZID=Europe/Zurich:20261130T091500\r\nDTEND;TZID=Europe/Zurich:20261130T093000\r\nRRULE:FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR\r\nEXDATE;TZID=Europe/Zurich:20261202T091500\r\nSUMMARY:Stand-up\r\nLOCATION:https://teams.microsoft.com/l/meetup-join/abc\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:standup\r\nRECURRENCE-ID;TZID=Europe/Zurich:20261203T091500\r\nDTSTART;TZID=Europe/Zurich:20261203T110000\r\nDTEND;TZID=Europe/Zurich:20261203T111500\r\nSUMMARY:Stand-up (moved)\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:holiday\r\nDTSTART;VALUE=DATE:20261208\r\nDTEND;VALUE=DATE:20261209\r\nSUMMARY:Holiday\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:outlook\r\nDTSTART;TZID=W. Europe Standard Time:20261204T140000\r\nDTEND;TZID=W. Europe Standard Time:20261204T150000\r\nSUMMARY:From Outlook\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:gone\r\nDTSTART:20261204T080000Z\r\nDTEND:20261204T090000Z\r\nSTATUS:CANCELLED\r\nSUMMARY:Cancelled\r\nEND:VEVENT\r\n\
END:VCALENDAR\r\n";

    #[test]
    fn repeats_exceptions_and_all_day_events_are_worked_out() {
        let events = events_between(ICS, secs(2026, 11, 30), secs(2026, 12, 10), &utc);
        let titles = |day: (i32, u32, u32)| {
            let day = Day { year: day.0, month: day.1, day: day.2 };
            events.iter().filter(|e| e.start.day == day).map(|e| (e.subject.clone(), e.start.minute)).collect::<Vec<_>>()
        };
        assert_eq!(titles((2026, 11, 30)), [("Stand-up".to_string(), 8 * 60 + 15)], "09:15 in Zurich is 08:15 UTC");
        assert!(titles((2026, 12, 2)).is_empty(), "the day left out");
        assert_eq!(titles((2026, 12, 3)), [("Stand-up (moved)".to_string(), 10 * 60)], "the moved one, not the original");
        assert_eq!(titles((2026, 12, 4)).len(), 2, "the stand-up and the Outlook one; the cancelled one isn't there");
        assert!(titles((2026, 12, 5)).is_empty(), "no stand-up at the weekend");
        let holiday = events.iter().find(|e| e.subject == "Holiday").unwrap();
        assert!(holiday.all_day && holiday.start.day == Day { year: 2026, month: 12, day: 8 } && holiday.end.day == Day { year: 2026, month: 12, day: 9 });
        let standup = events.iter().find(|e| e.subject == "Stand-up").unwrap();
        assert_eq!(standup.join_url, "https://teams.microsoft.com/l/meetup-join/abc");
        assert_eq!(standup.end.minute - standup.start.minute, 15);
        assert!(events_between("not a calendar", 0, 1, &utc).is_empty());
    }

    #[test]
    fn addresses_are_checked() {
        assert_eq!(feed_of("Holidays|webcal://example.com/h.ics"), Some(Feed { name: "Holidays".into(), url: "webcal://example.com/h.ics".into(), user: String::new() }));
        assert_eq!(feed_of("Team|https://dav.example.com/cal/team/|sam").unwrap().user, "sam");
        assert_eq!(feed_of("Bad|file:///c:/x.ics"), None);
        assert_eq!(feed_of("|https://example.com/x.ics"), None);
        assert_eq!(web_address("webcal://example.com/h.ics"), "https://example.com/h.ics");
        assert_eq!(line_of(&feed_of("A|https://x.test/a.ics|me").unwrap()), "A|https://x.test/a.ics|me");
        // A password never travels unencrypted, except to this PC.
        assert!(safe_for_password("https://dav.example.com/cal"));
        assert!(!safe_for_password("http://dav.example.com/cal"));
        assert!(!safe_for_password("HTTP://localhost.evil.example/cal"));
        assert!(!safe_for_password("http://localhost@evil.example/cal"));
        assert!(safe_for_password("http://localhost:5232/cal"));
        assert!(safe_for_password("http://user@127.0.0.1/cal"));
        assert!(safe_for_password("http://[::1]:5232/"));
    }
}

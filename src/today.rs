//! Two optional sections of the menu: Today, the day's events from the Microsoft 365 calendar and the subscribed
//! calendars, and Mail, the newest unread messages of the Microsoft 365 inbox. Both are read in the background and
//! only drawn from what's already there, so opening the menu never waits for them.

use crate::config::SectionKind;
use crate::i18n::tr;
use crate::m365::calendar::{Day, Event};
use crate::m365::graph::{self, GraphError, Message};
use crate::m365::{Feature, Session};
use crate::ui::{Intent, Menu, NavEntry, NavKind};
use crate::widgets::*;
use egui::*;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How many unread messages the section lists.
const MESSAGES: usize = 5;
/// How often the inbox is read while the menu is open, and how old it may be when the menu opens.
const REFRESH: Duration = Duration::from_secs(120);

/// The unread mail, kept in memory only.
#[derive(Default)]
pub struct Inbox {
    pub messages: Vec<Message>,
    answered: Arc<Mutex<Option<Result<Vec<Message>, GraphError>>>>,
    loading: bool,
    last_read: Option<Instant>,
    pub problem: Option<String>,
}

impl Inbox {
    /// The menu opened: read again if what's shown is older than a moment.
    pub fn opened(&mut self) {
        if self.last_read.is_some_and(|at| at.elapsed() > Duration::from_secs(30)) {
            self.last_read = None;
        }
    }

    pub fn tick(&mut self, session: &Arc<Session>, ctx: &Context) {
        if let Some(answer) = self.answered.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take() {
            self.loading = false;
            match answer {
                Ok(messages) => {
                    self.messages = messages;
                    self.problem = None;
                }
                Err(error) => self.problem = Some(crate::m365::panel::problem_text(&error)),
            }
        }
        if self.loading || self.last_read.is_some_and(|at| at.elapsed() < REFRESH) {
            return;
        }
        self.loading = true;
        self.last_read = Some(Instant::now());
        ctx.request_repaint_after(REFRESH);
        let (session, slot, ctx) = (session.clone(), self.answered.clone(), ctx.clone());
        std::thread::spawn(move || {
            crate::platform::com_init();
            *slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(session.graph.get(&graph::unread_path(MESSAGES), &[]).map(|json| graph::parse_mail(&json)));
            ctx.request_repaint();
        });
    }

    /// Example messages for a picture, without an account.
    pub fn demo(&mut self) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let message = |subject: &str, from: &str, ago: u64| Message { subject: subject.into(), from: from.into(), received: now - ago, web_link: "https://outlook.office.com/mail".into() };
        self.messages = vec![
            message(tr("Agenda for Thursday's review"), "Megan Bowen", 12 * 60), // i18n-ignore: an example name for pictures
            message(tr("Updated budget figures"), "Nestor Wilke", 95 * 60), // i18n-ignore: an example name for pictures
            message(tr("Lunch on Friday?"), "Sam Rivera", 26 * 3600), // i18n-ignore: an example name for pictures
        ];
        self.last_read = Some(Instant::now());
    }
}

/// What a section needs before it has anything to show.
pub fn section_ready(menu: &Menu, kind: SectionKind) -> bool {
    match kind {
        SectionKind::Today => crate::m365::has_calendar(&menu.cfg),
        SectionKind::Mail => crate::m365::feature_on(&menu.cfg, Feature::Mail),
        _ => true,
    }
}

impl Menu {
    /// Keeps the subscribed calendars and the inbox read while something shows them.
    pub(crate) fn keep_today(&mut self, ctx: &Context) {
        let shows = |kind: SectionKind| self.cfg.sections.iter().any(|s| s.kind == kind && s.visible) && matches!(self.look.experience, crate::styles::Experience::Windows11 | crate::styles::Experience::Startline);
        let (today, mail) = (shows(SectionKind::Today), shows(SectionKind::Mail));
        if self.is_shot() {
            return;
        }
        let feeds: Vec<crate::calendars::Feed> = self.cfg.calendars.iter().filter_map(|line| crate::calendars::feed_of(line)).collect();
        if feeds.is_empty() {
            self.calendars.clear();
        } else if today || crate::m365::panel_shown(&self.cfg) {
            self.calendars.tick(&feeds, ctx);
        }
        match self.m365.clone() {
            Some(session) if mail && crate::m365::feature_on(&self.cfg, Feature::Mail) && self.shared.visible.load(std::sync::atomic::Ordering::SeqCst) => self.inbox.tick(&session, ctx),
            Some(_) => {}
            None => self.inbox = Inbox::default(),
        }
    }

    /// Today's events: from Microsoft 365 and the subscribed calendars, all-day ones first.
    fn todays_events(&self) -> Vec<Event> {
        let today = Day::today();
        let mut events: Vec<Event> = if crate::m365::feature_on(&self.cfg, Feature::Calendar) { self.calendar.today.as_ref().filter(|c| c.day == today).map(|c| c.events.clone()).unwrap_or_default() } else { Vec::new() };
        events.extend(self.calendars.on(today));
        events.retain(|e| !e.cancelled);
        events.sort_by_key(|e| (!e.all_day, e.start, e.end));
        events
    }

    pub(crate) fn draw_today(&mut self, ui: &mut Ui, pal: Pal) {
        let events = self.todays_events();
        section_title(ui, tr("Today"), pal);
        if events.is_empty() {
            ui.label(RichText::new(tr("Nothing planned")).size(13.0).color(pal.sub));
            return;
        }
        let now = crate::platform::local_time(crate::platform::unix_now() as u64);
        let minute = now.hour * 60 + now.minute;
        let today = Day::today();
        let width = ui.available_width();
        for (at, event) in events.iter().enumerate() {
            let ended = !event.all_day && event.end.minutes_from(today) <= i64::from(minute);
            let running = !event.all_day && !ended && event.start.minutes_from(today) <= i64::from(minute);
            let when = if event.all_day {
                tr("All day").to_string()
            } else {
                crate::i18n::fmt_time(event.start.minute / 60, event.start.minute % 60)
            };
            let mut detail = if event.all_day { String::new() } else { format!("{}-{}", crate::i18n::fmt_time(event.start.minute / 60, event.start.minute % 60), crate::i18n::fmt_time(event.end.minute / 60, event.end.minute % 60)) };
            if !event.location.is_empty() && !event.location.starts_with("https://") {
                detail = if detail.is_empty() { event.location.clone() } else { format!("{detail}, {}", event.location) };
            }
            let subject = if event.subject.is_empty() { tr("(no title)").to_string() } else { event.subject.clone() };
            let join = (!event.join_url.is_empty() && !ended).then(|| crate::m365::teams_link(&event.join_url, self.teams_installed));
            let open = if event.web_link.is_empty() { join.clone() } else { Some(event.web_link.clone()) };
            self.list_line(ui, ("today", at), width, &when, &subject, &detail, open, join.map(|link| ('\u{E714}', tr("Join"), link)), ended, running, pal);
        }
    }

    pub(crate) fn draw_mail(&mut self, ui: &mut Ui, pal: Pal) {
        section_title(ui, tr("Unread mail"), pal);
        if self.inbox.messages.is_empty() {
            let note = match &self.inbox.problem {
                Some(problem) => problem.clone(),
                None => tr("Nothing unread").to_string(),
            };
            ui.label(RichText::new(note).size(13.0).color(pal.sub));
            return;
        }
        let today = Day::today();
        let width = ui.available_width();
        for (at, message) in self.inbox.messages.clone().iter().enumerate() {
            let local = crate::platform::local_time(message.received);
            let when = if (local.year, local.month, local.day) == (today.year, today.month, today.day) {
                crate::i18n::fmt_time(local.hour, local.minute)
            } else {
                let day = Day { year: local.year, month: local.month, day: local.day };
                if day == today.offset(-1) { tr("Yesterday").to_string() } else { crate::i18n::fmt_date(local.year, local.month, local.day) }
            };
            let subject = if message.subject.is_empty() { tr("(no subject)").to_string() } else { message.subject.clone() };
            self.list_line(ui, ("mail", at), width, &when, &message.from, &subject, Some(message.web_link.clone()), None, false, false, pal);
        }
    }

    /// One line of the Today or Mail section: a short time on the left, a title and a quieter line beside it, and an
    /// optional button at the end. Past ones are quieter, one going on now has a mark.
    #[allow(clippy::too_many_arguments)]
    fn list_line(&mut self, ui: &mut Ui, key: (&str, usize), width: f32, when: &str, title: &str, detail: &str, open: Option<String>, button: Option<(char, &str, String)>, quiet: bool, now: bool, pal: Pal) {
        let compact = self.cfg.compact_rows;
        let height = if compact || detail.is_empty() { 34.0 } else { 44.0 };
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let id = Id::unique((key.0, key.1, title));
        let response = ui.interact(rect, id, Sense::click());
        if let Some(link) = &open {
            self.nav_next.push(NavEntry { id, rect, kind: NavKind::Intent(Intent::Link(link.clone())) });
        }
        let selected = self.selected == Some(id);
        if selected && self.scroll_to_selected {
            ui.scroll_to_rect(rect, None);
            self.scroll_to_selected = false;
        }
        if !ui.is_rect_visible(rect) {
            return;
        }
        if selected {
            paint_selection(ui, rect, pal);
        } else if response.hovered() && open.is_some() {
            ui.painter().rect_filled(rect, pal.radius, pal.hover);
        }
        if now {
            ui.painter().vline(rect.left() + 2.0, rect.top() + 8.0..=rect.bottom() - 8.0, Stroke::new(3.0, pal.accent));
        }
        let (ink, sub) = if quiet { (pal.sub, pal.sub) } else { (pal.text, pal.sub) };
        let time_width = 70.0;
        let time = line_galley(ui, when, FontId::proportional(12.5), sub, time_width - 8.0);
        let first_y = if compact || detail.is_empty() { rect.center().y } else { rect.top() + 14.0 };
        ui.painter().galley(pos2(rect.left() + 10.0, first_y - time.size().y / 2.0), time, sub);
        let text_left = rect.left() + 10.0 + time_width;
        let mut text_right = rect.right() - 8.0;
        let mut pressed = false;
        if let Some((glyph, tip, link)) = &button {
            let size = 28.0;
            let area = Rect::from_center_size(pos2(rect.right() - 6.0 - size / 2.0, rect.center().y), vec2(size, size));
            text_right = area.left() - 4.0;
            let press = ui.interact(area, id.with("button"), Sense::click()).on_hover_text(*tip);
            if press.hovered() {
                ui.painter().rect_filled(area, pal.radius.min(4), pal.hover);
            }
            ui.painter().text(area.center(), Align2::CENTER_CENTER, *glyph, icon_font(14.0), pal.accent);
            if press.clicked() {
                self.intents.push(Intent::Link(link.clone()));
                pressed = true;
            }
        }
        let room = (text_right - text_left).max(20.0);
        if compact && !detail.is_empty() {
            // One line: the title, then the detail after it, quieter.
            let name = line_galley(ui, title, FontId::proportional(14.0), ink, room * 0.6);
            let name_w = name.size().x;
            ui.painter().galley(pos2(text_left, rect.center().y - name.size().y / 2.0), name, ink);
            let rest = room - name_w - 10.0;
            if rest > 30.0 {
                let more = line_galley(ui, detail, FontId::proportional(12.0), sub, rest);
                ui.painter().galley(pos2(text_left + name_w + 10.0, rect.center().y - more.size().y / 2.0), more, sub);
            }
        } else if detail.is_empty() {
            let name = line_galley(ui, title, FontId::proportional(14.0), ink, room);
            ui.painter().galley(pos2(text_left, rect.center().y - name.size().y / 2.0), name, ink);
        } else {
            let name = line_galley(ui, title, FontId::proportional(14.0), ink, room);
            ui.painter().galley(pos2(text_left, first_y - name.size().y / 2.0), name, ink);
            let more = line_galley(ui, detail, FontId::proportional(12.0), sub, room);
            ui.painter().galley(pos2(text_left, rect.bottom() - 12.0 - more.size().y / 2.0), more, sub);
        }
        if response.clicked() && !pressed {
            if let Some(link) = open {
                self.intents.push(Intent::Link(link));
            }
        }
    }
}

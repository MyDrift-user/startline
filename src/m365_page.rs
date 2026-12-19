//! The Microsoft 365 page of Settings, and keeping the account, its sign-in and the calendar in step with the settings.

use super::auth::SignInError;
use super::graph::{GraphError, Me};
use super::{Feature, Session, Store};
use crate::customize::{card, heading, page_header};
use crate::i18n::tr;
use crate::search_page::switch_line;
use crate::ui::Menu;
use crate::widgets::*;
use egui::*;
use std::sync::{Arc, Mutex};

/// Why signing in didn't work, as the page shows it.
#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    /// An administrator has to approve Startline for the organization.
    AdminConsent,
    /// The organization's access rules stop this sign-in: Microsoft's reason.
    Blocked(String),
    Message(String),
}

#[derive(Default)]
pub struct M365Ui {
    signing_in: bool,
    /// Ends a browser sign-in the person gave up on.
    cancel: Arc<std::sync::atomic::AtomicBool>,
    signed: Arc<Mutex<Option<Result<String, SignInError>>>>,
    pub problem: Option<Problem>,
    /// Who's signed in, or why Graph wouldn't say: asked once per session and after the features change.
    who: Arc<Mutex<Option<Result<Me, GraphError>>>>,
    shown: Option<Result<Me, GraphError>>,
    asked_for: Option<Vec<&'static str>>,
    copied: bool,
    /// The app registration and tenant as typed, taken in when the box is left or Enter pressed.
    client_text: Option<String>,
    tenant_text: Option<String>,
}

impl M365Ui {
    /// For a picture: shows this account as signed in.
    pub fn show_demo(&mut self, me: Me) {
        self.shown = Some(Ok(me));
    }
}

/// What the page says about the account, on the row with its button.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    NoRegistration,
    SignedOut,
    SigningIn,
    SignedIn(Option<Me>),
    /// Signed in, but a permission switched on since needs the person.
    SignInNeeded,
    AdminConsent,
    Blocked(String),
    Failed(String),
}

/// The state from what's known: a problem wins over being signed in, as nothing works until it's solved.
pub fn state(available: bool, signed_in: bool, signing_in: bool, problem: Option<&Problem>, shown: Option<&Result<Me, GraphError>>) -> State {
    if !available {
        return State::NoRegistration;
    }
    if signing_in {
        return State::SigningIn;
    }
    match problem {
        Some(Problem::AdminConsent) => return State::AdminConsent,
        Some(Problem::Blocked(reason)) => return State::Blocked(reason.clone()),
        Some(Problem::Message(message)) if !signed_in => return State::Failed(message.clone()),
        _ => {}
    }
    if !signed_in {
        return State::SignedOut;
    }
    match shown {
        Some(Ok(me)) => State::SignedIn(Some(me.clone())),
        Some(Err(GraphError::SignInNeeded)) => State::SignInNeeded,
        Some(Err(GraphError::AdminConsent)) => State::AdminConsent,
        Some(Err(GraphError::Blocked(reason))) => State::Blocked(reason.clone()),
        _ => State::SignedIn(None),
    }
}

impl Menu {
    /// Opens the session the settings describe, closes one they no longer allow, and takes in sign-in answers.
    pub(crate) fn keep_m365(&mut self, ctx: &Context) {
        if let Some(answer) = self.m365_ui.signed.lock().unwrap_or_else(|e| e.into_inner()).take() {
            self.m365_ui.signing_in = false;
            match answer {
                Ok(account) => {
                    self.cfg.m365_account_id = account;
                    self.m365_ui.problem = None;
                    // A new sign-in: who it is, and whether it works now, is asked again.
                    self.m365_ui.asked_for = None;
                }
                Err(SignInError::Cancelled) => {}
                Err(SignInError::AdminConsent) => self.m365_ui.problem = Some(Problem::AdminConsent),
                Err(SignInError::Blocked(reason)) => self.m365_ui.problem = Some(Problem::Blocked(reason)),
                Err(SignInError::NoBroker) => self.m365_ui.problem = Some(Problem::Message(tr("Windows couldn't sign in, and neither could the browser.").into())),
                Err(SignInError::Failed(message)) => self.m365_ui.problem = Some(Problem::Message(message)),
            }
        }
        if self.is_shot() {
            return;
        }
        let wanted = super::signed_in(&self.cfg);
        let fits = self.m365.as_ref().is_some_and(|s| s.fits(&self.cfg));
        if wanted && !fits {
            self.m365 = Session::open(&self.cfg, Store::app()).map(Arc::new);
            self.calendar = super::panel::Calendar::default();
            self.m365_ui.asked_for = None;
            // What was typed before the account was ready is looked for among people and mail now.
            if self.m365.is_some() && !self.query.trim().is_empty() {
                self.ask_providers(Some(crate::config::Category::People));
                self.ask_providers(Some(crate::config::Category::Mail));
            }
        } else if !wanted && self.m365.is_some() {
            self.m365 = None;
            self.calendar = super::panel::Calendar::default();
        }
        if let Some(session) = self.m365.clone() {
            session.set_scopes(&self.cfg);
            // Ask who's signed in again whenever what's asked for changes: a new permission may need the person.
            let scopes = session.scopes();
            if self.m365_ui.asked_for.as_ref() != Some(&scopes) {
                self.m365_ui.asked_for = Some(scopes);
                *session.me.lock().unwrap_or_else(|e| e.into_inner()) = None;
                let (slot, ctx) = (self.m365_ui.who.clone(), ctx.clone());
                std::thread::spawn(move || {
                    crate::platform::com_init();
                    *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(session.who());
                    ctx.request_repaint();
                });
            }
            if let Some(answer) = self.m365_ui.who.lock().unwrap_or_else(|e| e.into_inner()).take() {
                match &answer {
                    Err(GraphError::AdminConsent) => self.m365_ui.problem = Some(Problem::AdminConsent),
                    Err(GraphError::Blocked(reason)) => self.m365_ui.problem = Some(Problem::Blocked(reason.clone())),
                    // Approved or allowed since: the page no longer waits for it.
                    Ok(_) => self.m365_ui.problem = None,
                    _ => {}
                }
                self.m365_ui.shown = Some(answer);
            }
        }
        // Read and redrawn only while the menu shows: out of sight it neither wakes up nor asks Microsoft.
        if super::feature_on(&self.cfg, Feature::Calendar) && self.shared.visible.load(std::sync::atomic::Ordering::SeqCst) {
            let session = self.m365.clone();
            self.calendar.tick(session.as_ref(), ctx);
        }
    }

    fn m365_sign_in(&mut self, ctx: &Context) {
        if self.m365_ui.signing_in {
            return;
        }
        self.m365_ui.signing_in = true;
        self.m365_ui.problem = None;
        self.m365_ui.copied = false;
        let hwnd = crate::platform::window_by_title(tr(crate::customize::WINDOW_TITLE)).unwrap_or_else(|| self.shared.window_id());
        // A flag of its own for each attempt, so cancelling one never touches the next.
        self.m365_ui.cancel = Arc::default();
        let (cfg, slot, ctx, cancel) = (self.cfg.clone(), self.m365_ui.signed.clone(), ctx.clone(), self.m365_ui.cancel.clone());
        std::thread::spawn(move || {
            crate::platform::com_init();
            *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(super::sign_in(hwnd, &cfg, &Store::app(), &cancel));
            ctx.request_repaint();
        });
    }

    /// Forgets the account and everything of its sign-in.
    pub(crate) fn m365_sign_out(&mut self) {
        match self.m365.take() {
            Some(session) => session.sign_out(&mut self.cfg),
            None => super::forget_everything(&mut self.cfg, &Store::app()),
        }
        self.calendar = super::panel::Calendar::default();
        self.m365_ui = M365Ui::default();
        // People and mail already found go too.
        use crate::providers::Provider;
        self.providers.people.clear();
        self.providers.mail.clear();
        self.assemble_rows();
    }
}

const WARNING: char = '\u{E7BA}';

/// A short state with a warning icon before it, its reason in the tooltip.
fn warned(ui: &mut Ui, text: &str, reason: &str, pal: Pal) {
    let icon = ui.label(RichText::new(WARNING.to_string()).font(icon_font(13.0)).color(warning_color()));
    let label = ui.label(RichText::new(text).size(13.5).color(pal.text));
    icon.union(label).on_hover_text(reason);
}

pub fn warning_color() -> Color32 {
    Color32::from_rgb(222, 120, 96)
}

/// One line of the Advanced card: a title with its tooltip, and a box for a value that's taken in when it's left or
/// Enter is pressed, if it's empty or `valid`. The new value, when there is one.
#[allow(clippy::too_many_arguments)]
fn value_line(ui: &mut Ui, title: &str, about: &str, typed: &mut Option<String>, saved: &str, hint: &str, valid: fn(&str) -> bool, invalid: &str, pal: Pal) -> Option<String> {
    let mut taken = None;
    ui.horizontal(|ui| {
        ui.set_min_height(34.0);
        ui.label(RichText::new(title).size(13.5).color(pal.text)).on_hover_text(about);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let text = typed.get_or_insert_with(|| saved.to_string());
            let response = text_box(ui, None, TextEdit::singleline(text).hint_text(hint).desired_width(300.0));
            let trimmed = text.trim().to_string();
            let wrong = !trimmed.is_empty() && !valid(&trimmed);
            // Inside the box at its end, so nothing moves: shown only while what's typed can't be used.
            if wrong {
                let spot = Rect::from_center_size(pos2(response.rect.right() - 14.0, response.rect.center().y), vec2(18.0, 18.0));
                ui.painter().text(spot.center(), Align2::CENTER_CENTER, WARNING, icon_font(13.0), warning_color());
                ui.interact(spot, ui.scope_id().with(title), Sense::hover()).on_hover_text(invalid);
            }
            let leave = response.lost_focus();
            if leave && !wrong && trimmed != saved {
                taken = Some(trimmed);
            }
            if !response.has_focus() && !leave && !wrong {
                // Changed elsewhere (a policy, a reset): the box follows.
                *typed = None;
            }
        });
    });
    taken
}

pub fn draw(menu: &mut Menu, ui: &mut Ui, pal: Pal) {
    let policy = menu.policy.clone();
    page_header(ui, tr("Microsoft 365"), tr("An optional work or school account: your calendar beside the menu, and people and mail in search. Off until you turn it on."), pal);

    heading(ui, tr("Account"), pal);
    let ctx = ui.ctx().clone();
    card(ui, pal, |ui| {
        policy.lock(ui, &["M365Account"], |ui| {
            switch_line(ui, tr("Use a Microsoft 365 account"), tr("Sign in with a work or school account. Windows keeps the sign-in where it can, and otherwise Startline keeps it encrypted for your Windows account. Startline talks only to Microsoft's sign-in and to Microsoft Graph."), &mut menu.cfg.m365, pal)
        });
        if !menu.cfg.m365 {
            return;
        }
        ui.separator();
        let available = super::available(&menu.cfg);
        let signed_in = super::signed_in(&menu.cfg);
        let now = state(available, signed_in, menu.m365_ui.signing_in, menu.m365_ui.problem.as_ref(), menu.m365_ui.shown.as_ref());
        ui.horizontal(|ui| {
            ui.set_min_height(34.0);
            match &now {
                State::NoRegistration => warned(ui, tr("No app registration"), tr("Enter an app registration under Advanced, or ask your administrator."), pal),
                State::SignedOut => {
                    ui.label(RichText::new(tr("Not signed in")).size(13.5).color(pal.text));
                }
                State::SigningIn => {
                    ui.add(Spinner::new().size(14.0).color(pal.sub));
                    ui.label(RichText::new(tr("Signing in")).size(13.5).color(pal.text)).on_hover_text(tr("Signing in... Finish in the window that opened."));
                }
                State::SignedIn(me) => {
                    let text = match me {
                        Some(me) if !me.mail.is_empty() => crate::trf!("Signed in as {name} ({mail})", name = me.name, mail = me.mail),
                        Some(me) => crate::trf!("Signed in as {name}", name = me.name),
                        None => tr("Signed in").to_string(),
                    };
                    ui.add(Label::new(RichText::new(text).size(13.5).color(pal.text)).truncate());
                }
                State::SignInNeeded => warned(ui, tr("Sign-in needed"), tr("Microsoft 365 needs you to sign in again, to allow what's switched on."), pal),
                State::AdminConsent => warned(ui, tr("Needs your organization's approval"), tr("Your organization has to approve Startline before you can use it. Send your administrator the approval link; once they've approved it, sign in again."), pal),
                State::Blocked(reason) => warned(ui, tr("Blocked by your organization's sign-in rules"), &crate::trf!("Your organization's sign-in rules, such as Conditional Access, don't allow this sign-in on this PC or for this account. Your IT can tell what's needed. Microsoft said: {reason}", reason = reason), pal),
                State::Failed(message) => warned(ui, tr("Sign-in failed"), &crate::trf!("The sign-in didn't work: {message}", message = message), pal),
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| match &now {
                State::NoRegistration => {
                    ui.add_enabled(false, Button::new(tr("Sign in")));
                }
                State::SigningIn => {
                    // The browser was closed, or the wrong one opened: no five minutes of waiting.
                    if ui.button(tr("Cancel")).clicked() {
                        menu.m365_ui.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
                    }
                }
                State::SignedOut | State::Failed(_) => {
                    if ui.button(tr("Sign in")).clicked() {
                        menu.m365_sign_in(&ctx);
                    }
                }
                State::SignedIn(_) => {
                    if ui.button(tr("Sign out")).clicked() {
                        menu.m365_sign_out();
                    }
                }
                State::SignInNeeded | State::AdminConsent | State::Blocked(_) => {
                    // Sign out forgets the attempt and any account; signing in again is for once it's solved.
                    let out = ui.button(tr("Sign out")).clicked();
                    let again = ui.button(tr("Sign in again")).clicked();
                    let copy = now == State::AdminConsent && super::admin_consent_link(&menu.cfg).is_some() && ui.button(if menu.m365_ui.copied { tr("Copied") } else { tr("Copy the approval link") }).clicked();
                    if out {
                        menu.m365_sign_out();
                    } else if again {
                        menu.m365_sign_in(&ctx);
                    } else if copy {
                        if let Some(link) = super::admin_consent_link(&menu.cfg) {
                            menu.m365_ui.copied = crate::platform::copy_text(&link).is_ok();
                        }
                    }
                }
            });
        });
    });

    heading(ui, tr("What Startline may use"), pal);
    let on = menu.cfg.m365;
    let mut off = false;
    card(ui, pal, |ui| {
        ui.add_enabled_ui(on, |ui| {
            policy.lock(ui, &["M365Calendar"], |ui| switch_line(ui, tr("Calendar"), tr("Your calendar beside the menu and in its Today section, with Join, answers to invitations and new events. Settings > Start menu places it."), if on { &mut menu.cfg.m365_calendar } else { &mut off }, pal));
            policy.lock(ui, &["M365People"], |ui| switch_line(ui, tr("People in search"), tr("Colleagues in search: Enter starts a Teams chat, and buttons call or mail them."), if on { &mut menu.cfg.m365_people } else { &mut off }, pal));
            policy.lock(ui, &["M365Mail"], |ui| switch_line(ui, tr("Mail"), tr("Your mail in search, by subject, and your newest unread mail in the menu's Unread mail section. Enter opens it in Outlook on the web."), if on { &mut menu.cfg.m365_mail } else { &mut off }, pal));
        });
    });

    heading(ui, tr("Advanced"), pal);
    let (mut client, mut tenant) = (None, None);
    card(ui, pal, |ui| {
        // What's used while the box is empty, or else the shape of what goes in.
        let fallback_client = super::fallback_client_id().unwrap_or_else(|| "00000000-0000-0000-0000-000000000000".into());
        let fallback_tenant = super::fallback_tenant();
        let any = if fallback_tenant == super::ANY_TENANT { tr("Any work or school account").to_string() } else { fallback_tenant };
        client = policy.lock(ui, &["M365ClientId"], |ui| {
            value_line(ui, tr("App registration (client ID)"), tr("The application (client) ID of the Microsoft Entra app registration to sign in with. Empty uses the one Startline comes with."), &mut menu.m365_ui.client_text, &menu.cfg.m365_client_id, &fallback_client, super::is_guid, tr("Not a client ID, which looks like 00000000-0000-0000-0000-000000000000."), pal)
        });
        tenant = policy.lock(ui, &["M365TenantId"], |ui| {
            value_line(ui, tr("Tenant"), tr("Your organization's tenant ID or domain, such as contoso.onmicrosoft.com. Only its accounts can sign in. Empty lets any work or school account."), &mut menu.m365_ui.tenant_text, &menu.cfg.m365_tenant, &any, super::is_tenant, tr("Not a tenant ID or domain."), pal)
        });
    });
    // Another registration or tenant is another sign-in: the one before is signed out cleanly first.
    if client.is_some() || tenant.is_some() {
        if super::signed_in(&menu.cfg) || !menu.cfg.m365_account_id.is_empty() {
            menu.m365_sign_out();
        }
        if let Some(value) = client {
            menu.cfg.m365_client_id = value;
        }
        if let Some(value) = tenant {
            menu.cfg.m365_tenant = value;
        }
    }
}

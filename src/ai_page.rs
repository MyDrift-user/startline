//! The AI page of Settings: the switch, the keyword, and the profiles questions go to.

use crate::ai::{self, Auth, Profile, Provider};
use crate::customize::{card, heading, page_header};
use crate::i18n::tr;
use crate::ui::Menu;
use crate::widgets::*;
use egui::*;

/// A profile being added.
#[derive(Clone, Debug)]
pub struct Draft {
    pub name: String,
    pub provider: Provider,
    pub model: String,
    pub address: String,
    pub key: String,
    pub web: bool,
    /// Signs in to an organization's endpoint with the Microsoft 365 account instead of a key.
    pub entra: bool,
    /// What the token is for; empty asks for Azure AI's.
    pub scope: String,
}

impl Default for Draft {
    fn default() -> Self {
        Draft { name: String::new(), provider: Provider::Anthropic, model: Provider::Anthropic.default_model().into(), address: String::new(), key: String::new(), web: false, entra: false, scope: String::new() }
    }
}

impl Draft {
    pub fn profile(&self) -> Option<Profile> {
        let name = if self.name.trim().is_empty() { tr(self.provider.label()).to_string() } else { self.name.trim().to_string() };
        let scope = if self.scope.trim().is_empty() { ai::AZURE_AI_SCOPE.to_string() } else { self.scope.trim().to_string() };
        let auth = if self.entra { Auth::Entra(scope) } else { Auth::Key };
        ai::profile_of(&ai::line_of(&Profile { name, provider: self.provider, model: self.model.trim().to_string(), address: self.address.trim().to_string(), web: self.web, auth, org: false }))
    }
}

/// A profile whose key is being given or changed, by name.
#[derive(Clone, Debug, Default)]
pub struct KeyEdit {
    pub name: String,
    pub key: String,
}

/// A title with its explanation in a tooltip, and a switch.
fn toggle(ui: &mut Ui, title: &str, tip: &str, value: &mut bool, pal: Pal) {
    ui.horizontal(|ui| {
        ui.set_min_height(34.0);
        ui.label(RichText::new(title).size(13.5).color(pal.text)).on_hover_text(tip);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| switch(ui, value, pal));
    });
}

pub fn draw(menu: &mut Menu, ui: &mut Ui, pal: Pal) {
    let policy = menu.policy.clone();
    page_header(ui, tr("AI"), tr("Questions answered by an AI of your choice, in place of the results. A question and its conversation go only to the provider of the profile in use. Off until you turn it on."), pal);
    heading(ui, tr("Questions"), pal);
    card(ui, pal, |ui| {
        policy.lock(ui, &["AiAssistant"], |ui| toggle(ui, tr("Questions for an AI"), tr("Start a search with the keyword and press Enter: the question goes to the profile in use, and the answer fills the menu. Nothing is sent while you type."), &mut menu.cfg.ai, pal));
        let on = menu.cfg.ai;
        let mut off = false;
        ui.add_enabled_ui(on, |ui| {
            policy.lock(ui, &["AiKeyword"], |ui| {
                ui.horizontal(|ui| {
                    ui.set_min_height(34.0);
                    ui.label(RichText::new(tr("Keyword")).size(13.5).color(pal.text)).on_hover_text(tr("What a search starts with to be a question, such as ? or ai:."));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        text_box(ui, None, TextEdit::singleline(&mut menu.cfg.ai_keyword).desired_width(80.0));
                    });
                });
            });
            policy.lock(ui, &["AiAskRow"], |ui| toggle(ui, tr("Ask row under the results"), tr("Every search gets a row at the end of its results that asks the AI about it. Nothing is sent until you click it or press Enter on it."), if on { &mut menu.cfg.ai_ask_row } else { &mut off }, pal));
        });
    });

    heading(ui, tr("Profiles"), pal);
    let profiles = ai::profiles(&menu.cfg, &policy);
    let in_use = ai::active(&menu.cfg, &policy).map(|p| p.name);
    let own_allowed = policy.allows("AiOwnProfiles");
    card(ui, pal, |ui| {
        let mut remove = None;
        let mut pick = None;
        for profile in &profiles {
            ui.horizontal(|ui| {
                ui.set_min_height(34.0);
                let chosen = in_use.as_deref() == Some(profile.name.as_str());
                // One radio mark on every row: a ring, filled for the profile questions go to.
                let (mark_rect, mark) = ui.allocate_exact_size(vec2(18.0, 24.0), Sense::click());
                let ring = if chosen { pal.accent } else { pal.sub };
                ui.painter().circle_stroke(mark_rect.center(), 6.5, Stroke::new(1.5, ring));
                if chosen {
                    ui.painter().circle_filled(mark_rect.center(), 3.5, pal.accent);
                }
                if mark.on_hover_text(if chosen { tr("Questions go to this profile") } else { tr("Send questions to this profile") }).clicked() {
                    pick = Some(profile.name.clone());
                }
                let name = ui.add(Label::new(RichText::new(&profile.name).size(13.5).color(pal.text)).sense(Sense::click()));
                if name.clicked() {
                    pick = Some(profile.name.clone());
                }
                let mut detail = format!("{}, {}", tr(profile.provider.label()), profile.model);
                if profile.web {
                    detail = crate::trf!("{detail}, searches the web", detail = detail);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    // Three slots of one size each, so the icons of every row line up whatever a row has.
                    let slot = |ui: &mut Ui, glyph: Option<char>, color: Color32, button: bool, tip: &str| -> bool {
                        let (rect, response) = ui.allocate_exact_size(vec2(24.0, 24.0), if button { Sense::click() } else { Sense::hover() });
                        let Some(glyph) = glyph else { return false };
                        if button && response.hovered() {
                            ui.painter().rect_filled(rect, pal.radius.min(4), pal.hover);
                        }
                        ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, icon_font(12.0), color);
                        response.on_hover_text(tip).clicked()
                    };
                    if profile.org {
                        slot(ui, Some('\u{E72E}'), pal.sub, false, tr("Set by your organization"));
                    } else if slot(ui, Some('\u{E74D}'), pal.text, true, tr("Remove")) {
                        remove = Some(profile.name.clone());
                    }
                    // The key on every row; dimmed where the organization's endpoint takes the Microsoft 365 sign-in.
                    let warning = match &profile.auth {
                        Auth::Entra(_) => {
                            slot(ui, Some('\u{E8D7}'), ui.visuals().weak_text_color().gamma_multiply(0.6), false, tr("Signs in with your Microsoft 365 account"));
                            (!crate::m365::signed_in(&menu.cfg)).then(|| tr("Signs in with your Microsoft 365 account: sign in on the Microsoft 365 page first."))
                        }
                        Auth::Key => {
                            if slot(ui, Some('\u{E8D7}'), pal.text, true, tr("API key")) {
                                menu.ai_key_edit = Some(crate::ai_page::KeyEdit { name: profile.name.clone(), key: String::new() });
                            }
                            ai::needs_key(profile).then(|| tr("No API key yet: give one with the key button."))
                        }
                    };
                    slot(ui, warning.map(|_| '\u{E7BA}'), crate::m365::page::warning_color(), false, warning.unwrap_or(""));
                    ui.add(Label::new(RichText::new(detail).size(12.0).color(pal.sub)).truncate());
                });
            });
            if menu.ai_key_edit.as_ref().is_some_and(|edit| edit.name == profile.name) {
                let mut done = false;
                ui.horizontal(|ui| {
                    ui.add_space(22.0);
                    let edit = menu.ai_key_edit.as_mut().expect("checked above");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(tr("Cancel")).clicked() {
                            done = true;
                        }
                        let has = ai::has_key(&profile.name);
                        if has && ui.button(tr("Remove the key")).clicked() {
                            ai::set_key(&profile.name, "");
                            done = true;
                        }
                        let save = ui.add_enabled(!edit.key.trim().is_empty(), Button::new(tr("Save"))).clicked();
                        let typed = text_box(ui, None, TextEdit::singleline(&mut edit.key).password(true).hint_text(if has { tr("A new key") } else { tr("API key") }).desired_width(ui.available_width()));
                        if save || (typed.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !edit.key.trim().is_empty()) {
                            ai::set_key(&profile.name, &edit.key);
                            done = true;
                        }
                    });
                });
                if done {
                    menu.ai_key_edit = None;
                }
            }
        }
        if let Some(name) = pick {
            menu.cfg.ai_default = name;
        }
        if let Some(name) = remove {
            menu.cfg.ai_profiles.retain(|line| ai::profile_of(line).is_none_or(|p| p.name != name));
            ai::set_key(&name, "");
            if menu.cfg.ai_default == name {
                menu.cfg.ai_default.clear();
            }
        }
        if !own_allowed {
            return;
        }
        let allowed: Vec<Provider> = Provider::ALL.into_iter().filter(|p| policy.allows(p.policy_id())).collect();
        let web_allowed = policy.allows("AiWebSearch");
        let mut close = false;
        match menu.ai_draft.as_mut() {
            None => {
                if !allowed.is_empty() && pill_button(ui, tr("Add a profile"), pal, false).clicked() {
                    let mut draft = Draft::default();
                    if !allowed.contains(&draft.provider) {
                        draft.provider = allowed[0];
                        draft.model = draft.provider.default_model().into();
                    }
                    menu.ai_draft = Some(draft);
                }
            }
            Some(draft) => {
                let label = |ui: &mut Ui, text: &str, tip: &str| {
                    let response = ui.add_sized([110.0, 24.0], Label::new(RichText::new(text).size(13.0).color(pal.text)));
                    if !tip.is_empty() {
                        response.on_hover_text(tip);
                    }
                };
                Frame::NONE.fill(mix(pal.surface, pal.bg, 0.3)).corner_radius(pal.radius.min(6)).inner_margin(8.0).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        label(ui, tr("Provider"), "");
                        let names: Vec<&str> = allowed.iter().map(|p| tr(p.label())).collect();
                        let now = allowed.iter().position(|p| *p == draft.provider).unwrap_or(0);
                        if let Some(i) = segmented(ui, "ai-provider", &names, now, ui.available_width().min(460.0), pal) {
                            draft.provider = allowed[i];
                            draft.model = draft.provider.default_model().into();
                        }
                    });
                    ui.horizontal(|ui| {
                        label(ui, tr("Name"), "");
                        text_box(ui, None, TextEdit::singleline(&mut draft.name).desired_width(ui.available_width()));
                    });
                    ui.horizontal(|ui| {
                        label(ui, tr("Model"), tr("The model's id at the provider."));
                        text_box(ui, None, TextEdit::singleline(&mut draft.model).desired_width(ui.available_width()));
                    });
                    let models = draft.provider.models();
                    if !models.is_empty() {
                        ui.horizontal(|ui| {
                            ui.add_space(118.0);
                            for model in models {
                                if pill_button(ui, model, pal, draft.model == *model).clicked() {
                                    draft.model = model.to_string();
                                }
                            }
                        });
                    }
                    if draft.provider == Provider::Compatible {
                        ui.horizontal(|ui| {
                            label(ui, tr("Address"), tr("The endpoint's address, such as http://localhost:11434/v1 for Ollama or http://localhost:1234/v1 for LM Studio."));
                            text_box(ui, None, TextEdit::singleline(&mut draft.address).desired_width(ui.available_width()));
                        });
                    }
                    if draft.provider == Provider::Compatible {
                        toggle(ui, tr("Sign in with Microsoft 365"), tr("For your organization's own endpoint or gateway, such as Azure OpenAI or API Management, that takes your Microsoft 365 sign-in instead of a key. Needs an https:// address."), &mut draft.entra, pal);
                    } else {
                        draft.entra = false;
                    }
                    if draft.entra {
                        ui.horizontal(|ui| {
                            label(ui, tr("Token for"), tr("The scope the endpoint wants a token for, such as api://contoso-ai/.default. Empty asks for Azure AI services."));
                            text_box(ui, None, TextEdit::singleline(&mut draft.scope).hint_text(ai::AZURE_AI_SCOPE).desired_width(ui.available_width()));
                        });
                    } else {
                        ui.horizontal(|ui| {
                            label(ui, tr("API key"), tr("Kept in Windows Credential Manager, for your Windows account only."));
                            text_box(ui, None, TextEdit::singleline(&mut draft.key).password(true).desired_width(ui.available_width()));
                        });
                    }
                    if draft.provider.searches_web() && web_allowed {
                        toggle(ui, tr("Search the web"), tr("The provider searches the web itself, so links and pictures in answers are real. It may cost more and take longer."), &mut draft.web, pal);
                    }
                    ui.horizontal(|ui| {
                        let profile = draft.profile().filter(|p| !profiles.iter().any(|o| o.name == p.name));
                        if ui.add_enabled(profile.is_some(), Button::new(tr("Add"))).clicked() {
                            if let Some(profile) = profile {
                                if !draft.entra {
                                    ai::set_key(&profile.name, &draft.key);
                                }
                                menu.cfg.ai_profiles.push(ai::line_of(&profile));
                                close = true;
                            }
                        }
                        if ui.button(tr("Cancel")).clicked() {
                            close = true;
                        }
                    });
                });
            }
        }
        if close {
            menu.ai_draft = None;
        }
    });
}

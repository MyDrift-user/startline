//! The Quick actions section of the menu: one click to Phone Link and other things Windows has no button for in the
//! menu, such as a screenshot, the clipboard history or emoji. Nothing here repeats Windows' own quick settings
//! (Wi-Fi, Bluetooth, volume): those stay one click away on the taskbar, and in search.

use crate::actions::Do;
use crate::i18n::tx;

/// What an action does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Run {
    /// Opens an address an app or Windows takes: ms-phone:, ms-screenclip:.
    Link(&'static str),
    /// Presses Start with this key in the window that was in front.
    Start(u16),
    /// Starts a program of Windows'.
    Program(&'static str),
    Do(Do),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shortcut {
    /// How the setting and the policy name it.
    pub id: &'static str,
    pub name: &'static str,
    pub tip: &'static str,
    pub glyph: char,
    pub run: Run,
    /// The app it needs, by the links it takes; empty when Windows always has it.
    pub needs: &'static str,
}

pub const ALL: [Shortcut; 9] = [
    Shortcut { id: "phone", name: tx("Phone Link"), tip: tx("Your phone's messages, calls, photos and notifications on this PC."), glyph: '\u{E8EA}', run: Run::Link("ms-phone:"), needs: "ms-phone" }, // i18n-ignore: ids and links
    Shortcut { id: "mobile", name: tx("Mobile devices"), tip: tx("Which phones this PC knows, and what they may do: use the phone's camera, send files, and more."), glyph: '\u{E772}', run: Run::Link("ms-settings:mobile-devices"), needs: "" }, // i18n-ignore: ids and links
    Shortcut { id: "screenshot", name: tx("Screenshot"), tip: tx("Snip part of the screen, a window or all of it."), glyph: '\u{E722}', run: Run::Link("ms-screenclip:"), needs: "ms-screenclip" }, // i18n-ignore: ids and links
    Shortcut { id: "clipboard", name: tx("Clipboard"), tip: tx("What you copied lately, to paste again. Start + V."), glyph: '\u{E77F}', run: Run::Start(0x56), needs: "" }, // i18n-ignore: ids
    Shortcut { id: "emoji", name: tx("Emoji"), tip: tx("Emoji, symbols and GIFs for where you type. Start + ."), glyph: '\u{E76E}', run: Run::Start(0xBE), needs: "" }, // i18n-ignore: ids
    Shortcut { id: "cast", name: tx("Cast"), tip: tx("Show this screen on a wireless display. Start + K."), glyph: '\u{EC15}', run: Run::Start(0x4B), needs: "" }, // i18n-ignore: ids
    Shortcut { id: "project", name: tx("Project"), tip: tx("Duplicate or extend to a second screen. Start + P."), glyph: '\u{E7F4}', run: Run::Start(0x50), needs: "" }, // i18n-ignore: ids
    Shortcut { id: "taskmgr", name: tx("Task Manager"), tip: tx("What's running and how much it uses."), glyph: '\u{E9D9}', run: Run::Program("taskmgr.exe"), needs: "" }, // i18n-ignore: ids and programs
    Shortcut { id: "lock", name: tx("Lock"), tip: tx("Lock the PC. Start + L."), glyph: '\u{E72E}', run: Run::Do(Do::Lock), needs: "" }, // i18n-ignore: ids
];

/// The actions shown at first, when the section is switched on.
pub fn defaults() -> Vec<String> {
    ["phone", "screenshot", "clipboard", "emoji", "cast", "lock"].iter().map(|s| s.to_string()).collect() // i18n-ignore: ids
}

pub fn by_id(id: &str) -> Option<&'static Shortcut> {
    ALL.iter().find(|s| s.id.eq_ignore_ascii_case(id.trim()))
}

/// The actions to show, in their order, without those whose app isn't on this PC. `has` tells whether an app takes a
/// kind of link.
pub fn shown(ids: &[String], has: &dyn Fn(&str) -> bool) -> Vec<&'static Shortcut> {
    let mut out: Vec<&'static Shortcut> = Vec::new();
    for shortcut in ALL.iter().filter(|s| ids.iter().any(|id| id.eq_ignore_ascii_case(s.id))) {
        if (shortcut.needs.is_empty() || has(shortcut.needs)) && !out.contains(&shortcut) {
            out.push(shortcut);
        }
    }
    out
}

/// A phone number as typed, ready for a tel: link: "+41 44 123 45 67", "(044) 123-45-67". Seven to fifteen digits,
/// starting with + or 0 or a bracket, so a sum, a date or a year never is one.
pub fn phone_number(text: &str) -> Option<String> {
    let text = text.trim();
    let first = text.chars().next()?;
    let digits = text.chars().filter(char::is_ascii_digit).count();
    let allowed = text.chars().all(|c| c.is_ascii_digit() || " +-()/".contains(c));
    if !allowed {
        return None;
    }
    let plus_only_first = !text[1..].contains('+');
    ((first == '+' || first == '0' || first == '(') && (7..=15).contains(&digits) && allowed && plus_only_first)
        .then(|| text.chars().filter(|c| c.is_ascii_digit() || *c == '+').collect())
}

impl crate::ui::Menu {
    /// The section: a row of plain icons with their names, as many to a row as the pinned apps.
    pub(crate) fn draw_shortcuts(&mut self, ui: &mut egui::Ui, pal: crate::widgets::Pal) {
        use crate::widgets::*;
        use egui::*;
        let actions = shown(&self.cfg.quick_actions, &crate::platform::has_protocol);
        let actions: Vec<&Shortcut> = actions.into_iter().filter(|s| !matches!(s.run, Run::Do(what) if !self.policy.allows_do(what))).collect();
        if actions.is_empty() {
            return;
        }
        section_title(ui, crate::i18n::tr("Quick actions"), pal);
        // As many to a row as fit with their names whole, six at most.
        let columns = ((ui.available_width() / 96.0).floor() as usize).clamp(3, 6);
        let width = ui.available_width() / columns as f32;
        for row in actions.chunks(columns) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                for shortcut in row {
                    let (rect, _) = ui.allocate_exact_size(vec2(width, 64.0), Sense::hover());
                    let id = Id::unique(("shortcut", shortcut.id));
                    let response = ui.interact(rect.shrink(2.0), id, Sense::click()).on_hover_text(crate::i18n::tr(shortcut.tip));
                    let intent = crate::ui::Intent::Shortcut(shortcut.id);
                    self.nav_next.push(crate::ui::NavEntry { id, rect, kind: crate::ui::NavKind::Intent(intent.clone()) });
                    let selected = self.selected == Some(id);
                    if selected || response.hovered() {
                        ui.painter().rect_filled(rect.shrink(2.0), pal.radius + 2, if selected { pal.selected } else { pal.hover });
                    }
                    ui.painter().text(pos2(rect.center().x, rect.top() + 22.0), Align2::CENTER_CENTER, shortcut.glyph, icon_font(18.0), pal.text);
                    let name = line_galley(ui, crate::i18n::tr(shortcut.name), FontId::proportional(12.0), pal.text, rect.width() - 8.0);
                    ui.painter().galley(pos2(rect.center().x - name.size().x / 2.0, rect.top() + 40.0), name, pal.text);
                    if response.clicked() {
                        self.intents.push(intent);
                    }
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_show_in_their_order_and_only_with_their_app() {
        let ids: Vec<String> = ["lock", "phone", "screenshot", "nonsense", "phone"].iter().map(|s| s.to_string()).collect();
        let all = shown(&ids, &|_| true);
        assert_eq!(all.iter().map(|s| s.id).collect::<Vec<_>>(), ["phone", "screenshot", "lock"], "one order, no doubles, unknown ones left out");
        let without_phone_link = shown(&ids, &|scheme| scheme != "ms-phone");
        assert_eq!(without_phone_link.iter().map(|s| s.id).collect::<Vec<_>>(), ["screenshot", "lock"]);
        assert!(defaults().iter().all(|id| by_id(id).is_some()));
    }

    #[test]
    fn phone_numbers_are_told_from_sums_and_years() {
        assert_eq!(phone_number("+41 44 123 45 67").as_deref(), Some("+41441234567"));
        assert_eq!(phone_number("(044) 123-45-67").as_deref(), Some("0441234567"));
        assert_eq!(phone_number("079 555 12 34").as_deref(), Some("0795551234"));
        for not in ["2026", "12 * 7", "1234567", "+1 2", "0800 abc", "05.12.2026", "+41 44 + 1234567", ""] {
            assert_eq!(phone_number(not), None, "{not}");
        }
    }
}

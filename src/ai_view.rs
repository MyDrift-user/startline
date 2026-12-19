//! Where an AI answer is shown: a WebView2 (through the wry crate) laid over the menu below the search box, in place
//! of the results. egui can't show HTML; WebView2 is part of Windows 10 and 11.
//!
//! The page is Startline's own: a strict Content Security Policy (nothing loaded from anywhere, not even pictures, no
//! scripts from the page, no frames, no forms), a stylesheet in the menu's colors, and the answer put in as HTML that
//! ai::sanitize already cleaned. Pictures would load by themselves, and an address can carry the conversation to
//! whoever a web page told the model to send it to: they're links instead. Links never open inside the menu: they go
//! to the default browser.

use crate::widgets::Pal;
use egui::{Color32, Rect};
use std::sync::{Arc, Mutex};

/// What the page asks of the menu.
#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    /// A link was clicked: open it in the browser.
    Open(String),
    /// Esc was pressed in the page.
    Escape,
}

#[derive(Default)]
pub struct View {
    webview: Option<wry::WebView>,
    context: Option<wry::WebContext>,
    /// The page's colors, to make it again when they change.
    theme: Option<[Color32; 5]>,
    shown: String,
    bounds: Option<[i32; 4]>,
    visible: bool,
    pub asked: Arc<Mutex<Vec<Asked>>>,
    /// Why there's no view, such as WebView2 missing.
    pub problem: Option<String>,
}

/// The menu's window, for the view to sit in.
struct Parent(isize);

impl raw_window_handle::HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        let hwnd = std::num::NonZeroIsize::new(self.0).ok_or(raw_window_handle::HandleError::Unavailable)?;
        let raw = raw_window_handle::RawWindowHandle::Win32(raw_window_handle::Win32WindowHandle::new(hwnd));
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(raw) })
    }
}

fn css(color: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
}

/// The page around the answer: its policy, its look in the menu's colors, and the one function that puts the answer
/// in, which only Startline calls.
fn shell(pal: &Pal) -> String {
    let (bg, surface, text, sub, accent, line) = (css(pal.bg), css(pal.surface), css(pal.text), css(pal.sub), css(pal.accent), css(pal.line));
    format!(
        r#"<!DOCTYPE html><!-- // i18n-ignore: the page around an answer --><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src 'none'; style-src 'unsafe-inline'; script-src 'none'; frame-src 'none'; form-action 'none'; base-uri 'none'">
<meta name="referrer" content="no-referrer">
<style>
html,body{{margin:0;background:{bg};color:{text};font:14px/1.5 "Segoe UI Variable Text","Segoe UI",sans-serif;-webkit-user-select:text;}}
main{{padding:4px 6px 16px;overflow-wrap:anywhere;}}
.q{{color:{sub};font-size:12.5px;margin:0 0 6px;}}
h1,h2,h3,h4{{font-family:"Segoe UI Variable Display","Segoe UI",sans-serif;font-weight:600;line-height:1.25;margin:14px 0 6px;}}
h1,h2,h3{{font-size:17px;}} h4{{font-size:15px;}}
p{{margin:0 0 9px;}} ul,ol{{margin:0 0 9px;padding-left:22px;}} li{{margin:2px 0;}}
a{{color:{accent};text-decoration:none;}} a:hover{{text-decoration:underline;}} a:not([href]){{color:inherit;}}
table{{border-collapse:collapse;margin:0 0 10px;font-size:13px;}} th,td{{border-bottom:1px solid {line};padding:4px 10px 4px 0;text-align:left;vertical-align:top;}} th{{color:{sub};font-weight:600;}}
code{{font-family:"Cascadia Mono",Consolas,monospace;font-size:12.5px;background:{surface};padding:1px 4px;border-radius:4px;}}
pre{{background:{surface};padding:8px 10px;border-radius:6px;overflow:auto;}} pre code{{padding:0;background:none;}}
blockquote{{margin:0 0 9px;padding-left:10px;border-left:3px solid {line};color:{sub};}}
.by{{color:{sub};font-size:11.5px;margin-top:12px;}}
.problem{{color:#de7860;}}
.wait{{display:flex;gap:5px;padding:6px 0;}} .wait i{{width:6px;height:6px;border-radius:3px;background:{sub};animation:p 1s infinite ease-in-out;}}
.wait i:nth-child(2){{animation-delay:.15s}} .wait i:nth-child(3){{animation-delay:.3s}}
@keyframes p{{0%,100%{{opacity:.25}}50%{{opacity:1}}}}
::-webkit-scrollbar{{width:8px}} ::-webkit-scrollbar-thumb{{background:{line};border-radius:4px}}
</style></head><body><main id="answer"></main></body></html>"#
    )
}

/// Startline's own script in the page: how the answer gets in, and Esc reaching the menu. The page's policy keeps any
/// other script out.
const SCRIPT: &str = r#"// i18n-ignore: Startline's own script in the page
window.__startlineShow = function (html, follow) {
  var main = document.getElementById('answer');
  var atEnd = window.innerHeight + window.scrollY >= document.body.scrollHeight - 24;
  main.innerHTML = html;
  if (follow && atEnd) { window.scrollTo(0, document.body.scrollHeight); }
};
document.addEventListener('keydown', function (e) {
  if (e.key === 'Escape') { e.preventDefault(); window.ipc.postMessage('escape'); }
});
"#;

/// The address a link may open in the browser.
fn openable(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("mailto:")
}

impl View {
    /// Shows `html` over `area` (in the window's pixels), or hides the view without one. Made the first time it's needed.
    pub fn show(&mut self, hwnd: isize, area: Option<[i32; 4]>, html: &str, pal: &Pal) {
        let Some(area) = area.filter(|a| a[2] > 0 && a[3] > 0 && hwnd != 0) else {
            if self.visible {
                if let Some(view) = &self.webview {
                    let _ = view.set_visible(false);
                    let _ = view.focus_parent();
                }
                self.visible = false;
            }
            return;
        };
        let theme = [pal.bg, pal.surface, pal.text, pal.sub, pal.accent];
        if self.theme != Some(theme) {
            self.webview = None;
            self.shown.clear();
            self.theme = Some(theme);
        }
        let bounds = wry::Rect { position: wry::dpi::PhysicalPosition::new(area[0], area[1]).into(), size: wry::dpi::PhysicalSize::new(area[2] as u32, area[3] as u32).into() };
        if self.webview.is_none() && self.problem.is_none() {
            match self.make(hwnd, bounds, pal) {
                Ok(view) => {
                    self.webview = Some(view);
                    self.bounds = Some(area);
                    self.visible = true;
                }
                Err(e) => self.problem = Some(crate::trf!("Answers can't be shown: {message}", message = e)),
            }
        }
        let Some(view) = &self.webview else { return };
        if self.bounds != Some(area) {
            let _ = view.set_bounds(bounds);
            self.bounds = Some(area);
        }
        if !self.visible {
            let _ = view.set_visible(true);
            self.visible = true;
        }
        if self.shown != html {
            let follow = html.starts_with(&self.shown) || self.shown.is_empty();
            let script = format!("window.__startlineShow && window.__startlineShow({}, {follow})", serde_json::to_string(html).unwrap_or_default());
            if view.evaluate_script(&script).is_ok() {
                self.shown = html.to_string();
            }
        }
    }

    fn make(&mut self, hwnd: isize, bounds: wry::Rect, pal: &Pal) -> Result<wry::WebView, String> {
        use wry::WebViewBuilderExtWindows;
        // The menu's own drawing leaves the page alone, rather than painting over it.
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{GWL_STYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_CLIPCHILDREN};
            let parent = windows::Win32::Foundation::HWND(hwnd as *mut std::ffi::c_void);
            let style = GetWindowLongPtrW(parent, GWL_STYLE);
            SetWindowLongPtrW(parent, GWL_STYLE, style | WS_CLIPCHILDREN.0 as isize);
        }
        let context = self.context.get_or_insert_with(|| wry::WebContext::new(Some(crate::config::data_dir().join("WebView2"))));
        let (links, keys) = (self.asked.clone(), self.asked.clone());
        let windows = self.asked.clone();
        let builder = wry::WebViewBuilder::new_with_web_context(context)
            .with_bounds(bounds)
            .with_html(shell(pal))
            .with_initialization_script(SCRIPT)
            .with_background_color((pal.bg.r(), pal.bg.g(), pal.bg.b(), 255))
            .with_devtools(false)
            .with_focused(false)
            .with_clipboard(true)
            .with_incognito(true)
            .with_default_context_menus(false)
            .with_browser_accelerator_keys(false)
            // The page itself, and nothing else: a link goes to the browser.
            .with_navigation_handler(move |url| {
                if openable(&url) {
                    links.lock().unwrap_or_else(|e| e.into_inner()).push(Asked::Open(url));
                    return false;
                }
                url.starts_with("about:") || url.starts_with("data:")
            })
            .with_new_window_req_handler(move |url, _| {
                if openable(&url) {
                    windows.lock().unwrap_or_else(|e| e.into_inner()).push(Asked::Open(url));
                }
                wry::NewWindowResponse::Deny
            })
            .with_ipc_handler(move |request| {
                if request.body() == "escape" {
                    keys.lock().unwrap_or_else(|e| e.into_inner()).push(Asked::Escape);
                }
            });
        builder.build_as_child(&Parent(hwnd)).map_err(|e| e.to_string())
    }

    /// Takes the keyboard back for the menu, after a click in the page.
    pub fn give_back_focus(&self) {
        if let Some(view) = &self.webview {
            let _ = view.focus_parent();
        }
    }
}

/// The page's answer for a conversation: what was asked, the answer so far, and who answered.
pub fn answer_html(question: &str, answer: &str, done: bool, problem: Option<&str>, profile: &str) -> String {
    let escape = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let mut html = format!(r#"<p class="q">{}</p>"#, escape(question));
    html.push_str(&crate::ai::sanitize(answer));
    if let Some(problem) = problem {
        html.push_str(&format!(r#"<p class="problem">{}</p>"#, escape(problem)));
    } else if !done {
        html.push_str(r#"<div class="wait"><i></i><i></i><i></i></div>"#); // i18n-ignore: markup
    } else {
        html.push_str(&format!(r#"<p class="by">{}</p>"#, escape(&crate::trf!("Answered by {profile}", profile = profile))));
    }
    html
}

/// The answer area in the window's pixels.
pub fn pixels(rect: Rect, pixels_per_point: f32) -> [i32; 4] {
    let p = |v: f32| (v * pixels_per_point).round() as i32;
    [p(rect.left()), p(rect.top()), p(rect.width()), p(rect.height())]
}

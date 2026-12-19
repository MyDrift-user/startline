//! The system connection: makes the Start key and Start button open this menu, shows the
//! tray icon, and places the window. One thread watches the keyboard and mouse and does
//! nothing else, so Windows always gets its answer in time; a second one moves the window.

use crate::config::{HAnchor, VAnchor};
use crate::i18n::tr;
use crate::platform;
use crate::styles::NativeCorner;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Opened {
    Menu,
    Search,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Command {
    Open(Opened),
    Customize,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Placement {
    pub h: HAnchor,
    pub v: VAnchor,
    pub width: f32,
    pub height: f32,
    pub margin: f32,
    /// A menu floats above everything; the settings window is a normal window.
    pub on_top: bool,
    /// Opens where Windows' own Start menu would, against the taskbar, `margin` away from it; `h` and `v` don't count.
    pub taskbar: bool,
}

const EXPLORER_ADVANCED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced";

/// Where the taskbar on this monitor is: the main one as the shell reports it, the others from their windows. A
/// taskbar that hides itself is reported where it hides, mostly off the screen.
fn taskbar_on(monitor: HMONITOR) -> Option<RECT> {
    unsafe {
        let mut data = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() };
        let main = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).ok();
        for bar in taskbars() {
            if MonitorFromWindow(bar, MONITOR_DEFAULTTONEAREST) != monitor {
                continue;
            }
            if Some(bar) == main && SHAppBarMessage(ABM_GETTASKBARPOS, &mut data) != 0 {
                return Some(data.rc);
            }
            let mut rect = RECT::default();
            if GetWindowRect(bar, &mut rect).is_ok() && rect.right > rect.left && rect.bottom > rect.top {
                return Some(rect);
            }
        }
        None
    }
}

/// The outline of the window itself.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shape {
    /// Corner size in points at the app's own zoom. Zero is square.
    pub corner: f32,
    pub round_bottom: bool,
    /// Windows rounds the window. Otherwise our shape cuts the window to size.
    pub native: Option<NativeCorner>,
}

/// Everything shared between the menu and the system thread.
pub struct Shared {
    hwnd: AtomicIsize,
    pub visible: AtomicBool,
    pub take_start: AtomicBool,
    pub take_search: AtomicBool,
    /// While a dialog of our own is open, losing focus must not close the menu.
    pub hold_open: AtomicBool,
    ctx: OnceLock<egui::Context>,
    commands: Mutex<VecDeque<Command>>,
    placement: Mutex<Placement>,
    start_buttons: Mutex<Vec<RECT>>,
    /// The taskbar search buttons and boxes, on every taskbar.
    search_buttons: Mutex<Vec<RECT>>,
    /// When the menu last opened: focus moving about just after is Windows settling, not the person moving on.
    opened_at: Mutex<Option<Instant>>,
    native_until: Mutex<Option<Instant>>,
    shape: Mutex<Shape>,
    hidden_at: Mutex<Option<Instant>>,
    /// Bumped by every open and close, so an older fade knows to stop.
    fade_generation: AtomicU64,
    /// The window that had the focus before the menu opened.
    previous_foreground: AtomicIsize,
    pub accept_injected: AtomicBool,
    /// Policies can fix the Start key setting and remove things from the tray menu.
    pub tray_fixed_start: AtomicBool,
    pub tray_no_settings: AtomicBool,
    pub tray_no_native: AtomicBool,
    pub tray_no_quit: AtomicBool,
}

impl Shared {
    pub fn new(placement: Placement, take_start: bool, take_search: bool) -> Arc<Shared> {
        Arc::new(Shared {
            hwnd: AtomicIsize::new(0),
            visible: AtomicBool::new(true),
            take_start: AtomicBool::new(take_start),
            take_search: AtomicBool::new(take_search),
            hold_open: AtomicBool::new(false),
            ctx: OnceLock::new(),
            commands: Mutex::new(VecDeque::new()),
            placement: Mutex::new(placement),
            start_buttons: Mutex::new(Vec::new()),
            search_buttons: Mutex::new(Vec::new()),
            opened_at: Mutex::new(None),
            native_until: Mutex::new(None),
            shape: Mutex::new(Shape { corner: 0.0, round_bottom: true, native: None }),
            hidden_at: Mutex::new(None),
            fade_generation: AtomicU64::new(0),
            previous_foreground: AtomicIsize::new(0),
            accept_injected: AtomicBool::new(false),
            tray_fixed_start: AtomicBool::new(false),
            tray_no_settings: AtomicBool::new(false),
            tray_no_native: AtomicBool::new(false),
            tray_no_quit: AtomicBool::new(false),
        })
    }

    /// The window's handle as a plain number, for dialogs to open in front of it.
    pub fn window_id(&self) -> isize {
        self.hwnd.load(Ordering::SeqCst)
    }

    pub fn attach(&self, hwnd: isize, ctx: egui::Context) {
        stop_raw_keyboard();
        self.hwnd.store(hwnd, Ordering::SeqCst);
        let _ = self.ctx.set(ctx);
    }

    fn window(&self) -> Option<HWND> {
        match self.hwnd.load(Ordering::SeqCst) {
            0 => None,
            raw => Some(HWND(raw as *mut c_void)),
        }
    }

    pub fn take_commands(&self) -> Vec<Command> {
        self.commands.lock().unwrap().drain(..).collect()
    }

    pub fn push(&self, command: Command) {
        self.commands.lock().unwrap().push_back(command);
        if let Some(ctx) = self.ctx.get() {
            ctx.request_repaint();
        }
    }

    pub fn set_placement(&self, placement: Placement) {
        let changed = {
            let mut current = self.placement.lock().unwrap();
            let changed = *current != placement;
            *current = placement;
            changed
        };
        if changed && self.visible.load(Ordering::SeqCst) {
            self.place_window(false);
        }
    }

    /// Moves the window to its spot: when it opens, on the monitor where the pointer is (the one whose Start button or
    /// taskbar was clicked); placed again while it's open, on the monitor it's already on.
    pub fn place_window(&self, show: bool) {
        let Some(hwnd) = self.window() else { return };
        let placement = *self.placement.lock().unwrap();
        unsafe {
            let mut cursor = POINT::default();
            let _ = GetCursorPos(&mut cursor);
            let open = show || !IsWindowVisible(hwnd).as_bool();
            let monitor = if open { MonitorFromPoint(cursor, MONITOR_DEFAULTTOPRIMARY) } else { MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY) };
            let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if !GetMonitorInfoW(monitor, &mut info).as_bool() {
                return;
            }
            let (mut dpi_x, mut dpi_y) = (96u32, 96u32);
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
            let scale = dpi_x as f32 / 96.0;
            let flags = if show { SWP_SHOWWINDOW } else { SWP_NOACTIVATE };
            let layer = if placement.on_top { HWND_TOPMOST } else { HWND_NOTOPMOST };
            // Crossing to a monitor of another scale makes the window library resize the window for it. Done in the same
            // move as our own size, which is already for that scale, it would be scaled twice: so it crosses over first.
            if MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) != monitor {
                let _ = SetWindowPos(hwnd, None, info.rcWork.left, info.rcWork.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
            if placement.taskbar {
                // Where Windows' own Start menu would be: against this monitor's taskbar, at its start or its middle.
                let rect = |r: RECT| [r.left, r.top, r.right, r.bottom];
                let start = crate::taskbar::at_start(crate::settings::reg_dword(EXPLORER_ADVANCED, "TaskbarAl"), platform::windows_build() >= 22000);
                let size = [(placement.width * scale) as i32, (placement.height * scale) as i32];
                let [x, y, w, h] = crate::taskbar::spot(rect(info.rcMonitor), rect(info.rcWork), taskbar_on(monitor).map(rect), start, size, (placement.margin * scale) as i32);
                let _ = SetWindowPos(hwnd, Some(layer), x, y, w, h, flags);
                cut_to_shape(hwnd, *self.shape.lock().unwrap(), w, h, scale);
                return;
            }
            let area = info.rcWork;
            let (area_w, area_h) = (area.right - area.left, area.bottom - area.top);
            let margin = (placement.margin * scale) as i32;
            let w = ((placement.width * scale) as i32).min(area_w - margin * 2);
            let h = ((placement.height * scale) as i32).min(area_h - margin * 2);
            let x = match placement.h {
                HAnchor::Left => area.left + margin,
                HAnchor::Center => area.left + (area_w - w) / 2,
                HAnchor::Right => area.right - w - margin,
                HAnchor::FollowStart => {
                    let button = self.start_buttons.lock().unwrap().iter().find(|r| r.left >= area.left && r.right <= area.right).copied();
                    button.map_or(area.left, |r| r.left).clamp(area.left, (area.right - w).max(area.left))
                }
            };
            let y = match placement.v {
                VAnchor::Bottom => area.bottom - h - margin,
                VAnchor::Middle => area.top + (area_h - h) / 2,
                VAnchor::Top => area.top + margin,
            };
            let _ = SetWindowPos(hwnd, Some(layer), x, y, w, h, flags);
            cut_to_shape(hwnd, *self.shape.lock().unwrap(), w, h, scale);
        }
    }

    /// Changes the window's outline. Placing the window cuts it again at any new size.
    pub fn set_shape(&self, shape: Shape) {
        *self.shape.lock().unwrap() = shape;
        let Some(hwnd) = self.window() else { return };
        set_window_corners(hwnd, shape.native);
        self.place_window(false);
    }

    pub fn open(&self, how: Opened) {
        let Some(hwnd) = self.window() else { return };
        let before = unsafe { GetForegroundWindow() };
        if before != hwnd && !before.0.is_null() {
            self.previous_foreground.store(before.0 as isize, Ordering::SeqCst);
        }
        // A fade still running stops here, and the window comes back fully solid.
        self.fade_generation.fetch_add(1, Ordering::SeqCst);
        set_window_alpha(hwnd, None);
        self.visible.store(true, Ordering::SeqCst);
        *self.opened_at.lock().unwrap() = Some(Instant::now());
        // A centered taskbar's Start button moves as windows come and go: looked for again for the next time.
        BUTTONS_STALE.store(true, Ordering::SeqCst);
        self.push(Command::Open(how));
        let started = Instant::now();
        self.place_window(true);
        let placed = started.elapsed();
        force_foreground(hwnd);
        log_if_testing(self, &format!("opened: placing took {placed:?}, focus took {:?}", started.elapsed() - placed)); // i18n-ignore: test log
        if let Some(ctx) = self.ctx.get() {
            ctx.request_repaint();
        }
    }

    /// Closes the menu with a short fade and hands the focus back to what had it before.
    pub fn hide(self: &Arc<Self>) {
        self.fade_out(true);
    }

    /// The same when something was just launched: its new window should get the focus.
    pub fn hide_for_launch(self: &Arc<Self>) {
        self.fade_out(false);
    }

    fn fade_out(self: &Arc<Self>, give_focus_back: bool) {
        let Some(hwnd) = self.window() else { return };
        if !self.visible.swap(false, Ordering::SeqCst) {
            return;
        }
        if give_focus_back && unsafe { GetForegroundWindow() } == hwnd {
            let previous = HWND(self.previous_foreground.load(Ordering::SeqCst) as *mut c_void);
            if !previous.0.is_null() && unsafe { IsWindow(Some(previous)) }.as_bool() {
                let _ = unsafe { SetForegroundWindow(previous) };
            }
        }
        *self.hidden_at.lock().unwrap() = Some(Instant::now());
        let generation = self.fade_generation.fetch_add(1, Ordering::SeqCst) + 1;
        let raw = hwnd.0 as isize;
        let shared = self.clone();
        std::thread::spawn(move || {
            let hwnd = HWND(raw as *mut c_void);
            let started = Instant::now();
            loop {
                if shared.fade_generation.load(Ordering::SeqCst) != generation {
                    return;
                }
                let done = started.elapsed().as_secs_f32() / FADE_SECONDS;
                if done >= 1.0 {
                    break;
                }
                // Starts gently and speeds up, which reads as smooth at this short length.
                set_window_alpha(hwnd, Some((255.0 * (1.0 - done * done)) as u8));
                std::thread::sleep(Duration::from_millis(8));
            }
            let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
            set_window_alpha(hwnd, None);
        });
    }

    /// Closes the menu at once, for when something else is taking its place right away.
    pub fn hide_now(&self) {
        let Some(hwnd) = self.window() else { return };
        self.visible.store(false, Ordering::SeqCst);
        *self.hidden_at.lock().unwrap() = Some(Instant::now());
        self.fade_generation.fetch_add(1, Ordering::SeqCst);
        let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
        set_window_alpha(hwnd, None);
    }

    pub fn toggle(self: &Arc<Self>, how: Opened) {
        let is_foreground = self.window().is_some_and(|w| unsafe { GetForegroundWindow() } == w);
        log_if_testing(self, &format!("toggle visible={} foreground={is_foreground}", self.visible.load(Ordering::SeqCst))); // i18n-ignore: test log
        if self.visible.load(Ordering::SeqCst) && is_foreground {
            self.hide();
        } else {
            self.open(how);
        }
    }

    /// Lets the real Start menu through once.
    pub fn open_native_start(&self) {
        *self.native_until.lock().unwrap() = Some(Instant::now() + Duration::from_millis(1500));
        self.hide_now();
        // Windows ignores the Start key while Shift is down, so let go of it first.
        let mut keys: Vec<(u16, bool)> = Vec::new();
        for shift in [VK_LSHIFT.0, VK_RSHIFT.0] {
            if unsafe { GetAsyncKeyState(shift as i32) } as u16 & 0x8000 != 0 {
                keys.push((shift, true));
            }
        }
        keys.extend([(VK_LWIN.0, false), (VK_LWIN.0, true)]);
        press_keys(&keys);
    }

    /// Frosted glass behind the window, where Windows allows it.
    pub fn set_blur(&self, on: bool, tint: [u8; 3], alpha: f32) {
        let Some(hwnd) = self.window() else { return };
        set_blur(hwnd, on, tint, alpha);
    }

    /// The menu closed a moment ago, so a Windows menu showing up now is not a request to open it.
    fn just_hidden(&self) -> bool {
        self.hidden_at.lock().unwrap().is_some_and(|at| at.elapsed() < Duration::from_millis(900))
    }

    /// The menu opened less than a second ago.
    fn just_opened(&self) -> bool {
        self.opened_at.lock().unwrap().is_some_and(|at| at.elapsed() < Duration::from_millis(1000))
    }

    fn native_allowed(&self) -> bool {
        self.native_until.lock().unwrap().is_some_and(|until| Instant::now() < until)
    }
}

/// The window library signs up for raw keyboard input, which nothing here uses. While it is
/// on, Windows stops calling the keyboard watcher once this window has had the focus, until
/// another program takes it: keys then go straight past, and a Start key press opens the
/// real menu. Seen in test runs and gone with this; see shots/test-start-key.ps1.
fn stop_raw_keyboard() {
    use windows::Win32::UI::Input::{RAWINPUTDEVICE, RIDEV_REMOVE, RegisterRawInputDevices};
    const GENERIC_DESKTOP: u16 = 1;
    const KEYBOARD: u16 = 6;
    let keyboard = RAWINPUTDEVICE { usUsagePage: GENERIC_DESKTOP, usUsage: KEYBOARD, dwFlags: RIDEV_REMOVE, hwndTarget: HWND::default() };
    let _ = unsafe { RegisterRawInputDevices(&[keyboard], std::mem::size_of::<RAWINPUTDEVICE>() as u32) };
}

fn force_foreground(hwnd: HWND) {
    unsafe {
        // Windows only lets the app with the newest input take focus. Tapping a harmless key
        // makes that us, and briefly sharing input with the current window covers the rest.
        press_keys(&[(MASK_KEY, false), (MASK_KEY, true)]);
        let foreground = GetForegroundWindow();
        let their_thread = GetWindowThreadProcessId(foreground, None);
        let my_thread = GetCurrentThreadId();
        let attached = their_thread != 0 && their_thread != my_thread && AttachThreadInput(my_thread, their_thread, true).as_bool();
        let _ = BringWindowToTop(hwnd);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
        if attached {
            let _ = AttachThreadInput(my_thread, their_thread, false);
        }
    }
}

/// A key code Windows leaves unassigned. Tapping it makes this program the one with the
/// newest input, which Windows requires before it lets a window take focus.
const MASK_KEY: u16 = 0xE8;

/// Marks key presses this program sends, so its own keyboard watcher can tell them apart.
const OWN_KEYS: usize = 0x5354_4C4E;

const FADE_SECONDS: f32 = 0.14;

/// Sets how see-through the whole window is. `None` is the normal, solid window.
fn set_window_alpha(hwnd: HWND, alpha: Option<u8>) {
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let layered = WS_EX_LAYERED.0 as isize;
        match alpha {
            Some(alpha) => {
                if style & layered == 0 {
                    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | layered);
                }
                let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA);
            }
            None => {
                if style & layered != 0 {
                    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style & !layered);
                }
            }
        }
    }
}

fn stroke(vk: u16, up: bool, scan: u16, extended: bool) -> INPUT {
    let mut flags = if up { KEYEVENTF_KEYUP } else { Default::default() };
    if extended || vk == VK_LWIN.0 || vk == VK_RWIN.0 {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: flags, dwExtraInfo: OWN_KEYS, ..Default::default() },
        },
    }
}

/// How many of them Windows took: fewer when it turned them away, as for a window with higher rights in front.
fn send_strokes(inputs: &[INPUT]) -> usize {
    unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) as usize }
}

/// Presses Start with another key for the window in front, as Windows' own shortcuts expect: Start + V for the
/// clipboard history, Start + . for emoji. The keyboard watcher knows these as its own and lets them through.
pub fn press_start_with(vk: u16) {
    let win = VK_LWIN.0;
    press_keys(&[(win, false), (vk, false), (vk, true), (win, true)]);
}

fn press_keys(keys: &[(u16, bool)]) {
    let inputs: Vec<INPUT> = keys.iter().map(|&(vk, up)| stroke(vk, up, 0, false)).collect();
    let _ = send_strokes(&inputs);
}

// ---- The Start key decision, kept free of Windows calls so it can be tested ----

/// Every key reaches Windows and the other programs watching the keyboard just as it was pressed, the Start key's
/// press included, so Start + E and every other shortcut stays theirs. Only the release of a lone Start press is
/// taken: it is held back and handed on with an unassigned key tapped before it, so Windows sees a shortcut it has no
/// use for instead of a lone press, and doesn't open its own menu. The same as AutoHotkey's menu mask.
#[derive(Default)]
pub struct WinKeyMachine {
    win_down: bool,
    /// Another key, a mouse button or Ctrl or Alt came with the Start key: a shortcut, Windows' business.
    shortcut: bool,
    /// Shift was held: the person asked for the real Start menu.
    native: bool,
    /// Start + S opened the search, so the release should do nothing more.
    consumed: bool,
    /// A key whose press was held back, so its release is held back too. Only that one release.
    swallow_up: Option<u16>,
    last_win_event: u32,
}

#[derive(Default, Debug, PartialEq)]
pub struct KeyDecision {
    /// Keep this key event from reaching Windows.
    pub swallow: bool,
    /// Hand Windows the Start key's release with the mask key tapped first, so its own menu stays shut.
    pub masked_release: bool,
    pub open: Option<Opened>,
    pub open_native: bool,
}

const VK_S: u16 = 0x53;

/// Longer than this without any Start key event, and its release was missed (say, it was let
/// go on the lock screen). A key held down keeps repeating well within this time.
const WIN_KEY_STALE_MS: u32 = 2000;

fn is_modifier(vk: u16) -> bool {
    [VK_SHIFT, VK_LSHIFT, VK_RSHIFT, VK_CONTROL, VK_LCONTROL, VK_RCONTROL, VK_MENU, VK_LMENU, VK_RMENU].iter().any(|k| k.0 == vk)
}

impl WinKeyMachine {
    #[allow(clippy::too_many_arguments)]
    pub fn on_key(&mut self, vk: u16, down: bool, shift: bool, ctrl_or_alt: bool, take_start: bool, take_search: bool, time: u32) -> KeyDecision {
        let mut decision = KeyDecision::default();
        if vk == VK_LWIN.0 || vk == VK_RWIN.0 {
            if down {
                let new_press = !self.win_down || time.wrapping_sub(self.last_win_event) > WIN_KEY_STALE_MS;
                self.last_win_event = time;
                if new_press {
                    self.win_down = true;
                    self.consumed = false;
                    self.native = shift && !ctrl_or_alt;
                    // Ctrl or Alt first means a shortcut, such as switching desktops.
                    self.shortcut = ctrl_or_alt;
                }
            } else if std::mem::take(&mut self.win_down) && !self.shortcut {
                if self.consumed {
                    decision.swallow = true;
                    decision.masked_release = true;
                } else if self.native || shift {
                    decision.swallow = true;
                    decision.masked_release = true;
                    decision.open_native = true;
                } else if take_start {
                    decision.swallow = true;
                    decision.masked_release = true;
                    decision.open = Some(Opened::Menu);
                }
                // Not taking the Start key over: the release goes through and Windows opens its own menu.
            }
            return decision;
        }
        if self.swallow_up == Some(vk) {
            // Its own release, or a new press of it that wasn't held back: either way the old press is over.
            self.swallow_up = None;
            if !down {
                decision.swallow = true;
                return decision;
            }
        }
        if self.win_down && !self.shortcut && down {
            if time.wrapping_sub(self.last_win_event) > WIN_KEY_STALE_MS {
                // Its release was missed. This is ordinary typing, not a shortcut.
                self.win_down = false;
                return decision;
            }
            if is_modifier(vk) {
                return decision;
            }
            if vk == VK_S && self.consumed {
                // S held down or tapped again: our search is open already, and Windows' own must not open behind it. A key
                // held down repeats, so this keeps the Start press current too.
                self.last_win_event = time;
                self.swallow_up = Some(vk);
                decision.swallow = true;
                return decision;
            }
            if vk == VK_S && take_search && !shift && !ctrl_or_alt && !self.consumed {
                self.consumed = true;
                self.swallow_up = Some(vk);
                decision.swallow = true;
                decision.open = Some(Opened::Search);
            } else if !self.consumed {
                self.shortcut = true;
            }
        }
        decision
    }

    /// A key another program sent, such as a remapper turning Start + X into something else, or a program that keeps
    /// Start + E for itself and sends keys of its own instead. It tells what became of the person's keys, and is never
    /// held back: a key sent while Start is down makes it a shortcut, a Start release sent means Start is up.
    pub fn on_injected_key(&mut self, vk: u16, down: bool, time: u32) {
        if vk == VK_LWIN.0 || vk == VK_RWIN.0 {
            if !down {
                self.win_down = false;
            }
            return;
        }
        let current = time.wrapping_sub(self.last_win_event) <= WIN_KEY_STALE_MS;
        if down && self.win_down && current && !self.consumed && !is_modifier(vk) {
            self.shortcut = true;
        }
    }

    /// The screen went to the lock screen, a UAC prompt or Ctrl+Alt+Del. Keys let go there never
    /// reach the hook, so nothing held before can be trusted to still be down.
    pub fn forget_held_keys(&mut self) {
        *self = WinKeyMachine::default();
    }

    /// A mouse button or wheel used with Start, as in Start + scroll: a shortcut.
    pub fn on_mouse(&mut self) {
        if self.win_down && !self.consumed {
            self.shortcut = true;
        }
    }
}

// ---- Hooks ----

static SHARED: OnceLock<Arc<Shared>> = OnceLock::new();
static MACHINE: Mutex<Option<WinKeyMachine>> = Mutex::new(None);
/// Which taskbar button's press was kept from Explorer, so its release is kept too: none, Start or search.
static CLICK_SWALLOWED: AtomicU8 = AtomicU8::new(0);
const CLICKED_START: u8 = 1;
const CLICKED_SEARCH: u8 = 2;

/// What a left press at `point` on a taskbar opens instead of Windows's own menu: the Start button the menu, the search
/// button or box the search, each only while Startline takes it over.
pub fn taskbar_target(start: &[RECT], search: &[RECT], point: POINT, take_start: bool, take_search: bool) -> Option<Opened> {
    let inside = |r: &RECT| point.x >= r.left && point.x < r.right && point.y >= r.top && point.y < r.bottom;
    if take_start && start.iter().any(inside) {
        Some(Opened::Menu)
    } else if take_search && search.iter().any(inside) {
        Some(Opened::Search)
    } else {
        None
    }
}

static SYSTEM_WINDOW: AtomicIsize = AtomicIsize::new(0);
/// Set when the screen goes to the lock screen, a UAC prompt or Ctrl+Alt+Del. Windows doesn't show a
/// Start key held back by the hook as down to GetAsyncKeyState, so this is how the hook learns that a
/// release may have happened where it couldn't see it.
static DESKTOP_SWITCHED: AtomicBool = AtomicBool::new(false);
/// Windows said its look changed: light or dark mode, the accent color.
static LOOK_CHANGED: AtomicBool = AtomicBool::new(false);
/// The message Explorer sends every top-level window when it has made a new taskbar.
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
/// The Start and search buttons may be somewhere new: the taskbar was made again, the monitors or settings changed, or
/// the menu opened. True at first, so they are looked for at once.
static BUTTONS_STALE: AtomicBool = AtomicBool::new(true);

/// The keyboard and mouse hooks, kept so they can be taken off and put on again.
static KEYBOARD_HOOK: AtomicIsize = AtomicIsize::new(0);
static MOUSE_HOOK: AtomicIsize = AtomicIsize::new(0);
/// The thread the hooks run on, which does nothing else.
static HOOK_THREAD: AtomicU32 = AtomicU32::new(0);
/// When either hook was last called, in GetTickCount time.
static HOOK_CALLED: AtomicU32 = AtomicU32::new(0);
const WM_APP_REHOOK: u32 = WM_APP + 5;
/// Input this much newer than the hooks' last call means Windows took them off, as it does without a word when a hook
/// once answers too slowly.
const HOOK_SILENT_MS: u32 = 2000;

/// Whether the hooks were lost: input came that neither hook was called for. Asked once per loss: after hooking again,
/// input that never reaches the hooks (a window with higher rights in front) asks again only once a hook was called
/// since. Hooking again on a guess would put Startline ahead of remote desktops and VMs that hook the Start key too.
fn hooks_lost(last_input: u32, hook_called: u32, called_at_rehook: Option<u32>) -> bool {
    last_input.wrapping_sub(hook_called) as i32 > HOOK_SILENT_MS as i32 && called_at_rehook != Some(hook_called)
}

/// Asks the hook thread to take both hooks off and put them on again.
fn rehook() {
    let thread = HOOK_THREAD.load(Ordering::SeqCst);
    if thread != 0 {
        let _ = unsafe { PostThreadMessageW(thread, WM_APP_REHOOK, WPARAM(0), LPARAM(0)) };
    }
}

fn install_hooks() {
    unsafe {
        let instance = GetModuleHandleW(None).map(|m| HINSTANCE(m.0)).unwrap_or_default();
        for (slot, kind, proc) in [(&KEYBOARD_HOOK, WH_KEYBOARD_LL, keyboard_proc as HookProc), (&MOUSE_HOOK, WH_MOUSE_LL, mouse_proc as HookProc)] {
            let old = slot.swap(0, Ordering::SeqCst);
            if old != 0 {
                let _ = UnhookWindowsHookEx(HHOOK(old as *mut c_void));
            }
            let new = SetWindowsHookExW(kind, Some(proc), Some(instance), 0).map_or(0, |hook| hook.0 as isize);
            slot.store(new, Ordering::SeqCst);
        }
    }
}

type HookProc = unsafe extern "system" fn(i32, WPARAM, LPARAM) -> LRESULT;

/// Runs the keyboard and mouse hooks and nothing else, so Windows always gets its answer in time.
fn hook_thread() {
    unsafe {
        // The keyboard must never lag because the machine is busy.
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        let mut message = MSG::default();
        // Makes the thread's message queue, so it can be asked to hook again.
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
        HOOK_CALLED.store(windows::Win32::System::SystemInformation::GetTickCount(), Ordering::SeqCst);
        install_hooks();
        HOOK_THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            if message.hwnd.is_invalid() && message.message == WM_APP_REHOOK {
                install_hooks();
            }
        }
    }
}

/// Puts the hooks on again when input came that they never heard of.
fn check_hooks(called_at_rehook: &mut Option<u32>) {
    let mut input = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if !unsafe { GetLastInputInfo(&mut input) }.as_bool() {
        return;
    }
    let called = HOOK_CALLED.load(Ordering::SeqCst);
    let missing = KEYBOARD_HOOK.load(Ordering::SeqCst) == 0 || MOUSE_HOOK.load(Ordering::SeqCst) == 0;
    if HOOK_THREAD.load(Ordering::SeqCst) != 0 && (missing || hooks_lost(input.dwTime, called, *called_at_rehook)) {
        *called_at_rehook = Some(called);
        if let Some(shared) = SHARED.get() {
            log_if_testing(shared, "hooks lost: hooking again"); // i18n-ignore: test log
        }
        rehook();
    }
}

/// Whether Windows' look changed since the last time this was asked.
pub fn take_look_changed() -> bool {
    LOOK_CHANGED.swap(false, Ordering::SeqCst)
}

/// The Start key state, with anything held before a desktop switch forgotten.
fn machine() -> std::sync::MutexGuard<'static, Option<WinKeyMachine>> {
    let mut guard = MACHINE.lock().unwrap_or_else(PoisonError::into_inner);
    let machine = guard.get_or_insert_with(WinKeyMachine::default);
    if DESKTOP_SWITCHED.swap(false, Ordering::SeqCst) {
        machine.forget_held_keys();
    }
    guard
}

unsafe extern "system" fn desktop_switched(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    DESKTOP_SWITCHED.store(true, Ordering::SeqCst);
}

const WM_APP_OPEN_MENU: u32 = WM_APP + 1;
const WM_APP_TRAY: u32 = WM_APP + 3;
const WM_APP_QUIT: u32 = WM_APP + 4;

/// During a test run, notes what happened and when, for comparing with what the screen did.
fn test_log(line: &str) {
    use std::io::Write;
    static STARTED: OnceLock<Instant> = OnceLock::new();
    let at = STARTED.get_or_init(Instant::now).elapsed().as_millis();
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(std::env::temp_dir().join("startline-test.log")) {
        let _ = writeln!(file, "{at:>7} {line}");
    }
}

fn log_if_testing(shared: &Shared, line: &str) {
    if shared.accept_injected.load(Ordering::Relaxed) {
        test_log(line);
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        HOOK_CALLED.store(windows::Win32::System::SystemInformation::GetTickCount(), Ordering::Relaxed);
        if code as u32 == HC_ACTION {
            let info = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
            let shared = SHARED.get();
            let injected = info.flags.0 & LLKHF_INJECTED.0 != 0;
            let accept_injected = shared.is_some_and(|s| s.accept_injected.load(Ordering::Relaxed));
            let own_keys = info.dwExtraInfo == OWN_KEYS;
            if let (Some(shared), false) = (shared, own_keys) {
                let take_start = shared.take_start.load(Ordering::Relaxed);
                let take_search = shared.take_search.load(Ordering::Relaxed);
                let down = wparam.0 as u32 == WM_KEYDOWN || wparam.0 as u32 == WM_SYSKEYDOWN;
                let vk = info.vkCode as u16;
                if (take_start || take_search) && injected && !accept_injected {
                    // Another program's keys only tell what became of the person's: never held back.
                    machine().as_mut().unwrap().on_injected_key(vk, down, info.time);
                } else if take_start || take_search {
                    let held = |vk: VIRTUAL_KEY| GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000 != 0;
                    let decision = machine().as_mut().unwrap().on_key(
                        vk,
                        down,
                        held(VK_SHIFT),
                        held(VK_CONTROL) || held(VK_MENU),
                        take_start,
                        take_search,
                        info.time,
                    );
                    if accept_injected && (vk == VK_LWIN.0 || vk == VK_RWIN.0) {
                        test_log(&format!(
                            "key {vk:#x} down={down} injected={injected} shift={} ctrl_alt={} -> {decision:?}",
                            held(VK_SHIFT),
                            held(VK_CONTROL) || held(VK_MENU)
                        ));
                    }
                    let mut held_back = decision.swallow;
                    if decision.masked_release {
                        // One SendInput, so nothing can come between the mask key and the release.
                        let extended = info.flags.0 & LLKHF_EXTENDED.0 != 0;
                        let strokes = [stroke(MASK_KEY, false, 0, false), stroke(MASK_KEY, true, 0, false), stroke(vk, true, info.scanCode as u16, extended)];
                        if send_strokes(&strokes) != strokes.len() {
                            // Windows turned them away: the real release goes on, so Start isn't left held down.
                            held_back = false;
                        }
                    }
                    if decision.open_native {
                        send_job(Job::OpenNative);
                    }
                    match decision.open {
                        Some(Opened::Menu) => send_job(Job::Toggle),
                        Some(Opened::Search) => send_job(Job::Open),
                        None => {}
                    }
                    if held_back {
                        return LRESULT(1);
                    }
                }
            }
        }
        CallNextHookEx(None, code, wparam, lparam)
    }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        HOOK_CALLED.store(windows::Win32::System::SystemInformation::GetTickCount(), Ordering::Relaxed);
        if code as u32 == HC_ACTION {
            let message = wparam.0 as u32;
            if matches!(message, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_MOUSEWHEEL | WM_MOUSEHWHEEL) {
                if let Some(machine) = machine().as_mut() {
                    machine.on_mouse();
                }
            }
            if message == WM_LBUTTONDOWN || message == WM_LBUTTONUP {
                let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
                if let Some(shared) = SHARED.get() {
                    // Explorer never sees a click on the Start or search button, so neither Windows menu starts.
                    if message == WM_LBUTTONDOWN {
                        let target = taskbar_target(
                            &shared.start_buttons.lock().unwrap_or_else(PoisonError::into_inner),
                            &shared.search_buttons.lock().unwrap_or_else(PoisonError::into_inner),
                            info.pt,
                            shared.take_start.load(Ordering::Relaxed),
                            shared.take_search.load(Ordering::Relaxed),
                        );
                        // Only where the taskbar really is on top: a full-screen app, a video or a full-screen remote
                        // desktop over it keeps its clicks there (#4).
                        if let Some(target) = target.filter(|_| taskbar_under(info.pt)) {
                            CLICK_SWALLOWED.store(if target == Opened::Menu { CLICKED_START } else { CLICKED_SEARCH }, Ordering::SeqCst);
                            return LRESULT(1);
                        }
                    } else {
                        match CLICK_SWALLOWED.swap(0, Ordering::SeqCst) {
                            CLICKED_START => {
                                send_job(Job::Toggle);
                                return LRESULT(1);
                            }
                            CLICKED_SEARCH => {
                                send_job(Job::ToggleSearch);
                                return LRESULT(1);
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        CallNextHookEx(None, code, wparam, lparam)
    }
}

fn process_name(hwnd: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 512];
        let mut size = buffer.len() as u32;
        let result = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut size);
        let _ = CloseHandle(process);
        result.ok()?;
        let path = String::from_utf16_lossy(&buffer[..size as usize]);
        path.rsplit('\\').next().map(|s| s.to_ascii_lowercase())
    }
}

/// Catches every other way the real menus can open (Ctrl+Esc, a touch swipe, a stale
/// button position), and closes our menu when the person moves on to something else.
unsafe extern "system" fn foreground_changed(_: HWINEVENTHOOK, _: u32, hwnd: HWND, _: i32, _: i32, _: u32, _: u32) {
    send_job(Job::Foreground(hwnd.0 as isize));
}

/// Work for the window thread. The thread that watches the keyboard must never do any of
/// this itself: if it is busy when a key comes, Windows stops waiting for its answer and
/// hands the key straight on.
enum Job {
    Toggle,
    /// The taskbar search button: opens the search, or closes it when it's in front.
    ToggleSearch,
    Open,
    OpenNative,
    Foreground(isize),
}

static JOBS: OnceLock<Sender<Job>> = OnceLock::new();

fn send_job(job: Job) {
    if let Some(jobs) = JOBS.get() {
        let _ = jobs.send(job);
    }
}

fn window_thread(shared: Arc<Shared>, jobs: Receiver<Job>) {
    for job in jobs {
        let started = Instant::now();
        match job {
            Job::Toggle => shared.toggle(Opened::Menu),
            Job::ToggleSearch => shared.toggle(Opened::Search),
            Job::Open => shared.open(Opened::Search),
            Job::OpenNative => shared.open_native_start(),
            Job::Foreground(raw) => on_foreground(&shared, HWND(raw as *mut c_void)),
        }
        if started.elapsed() > Duration::from_millis(100) {
            log_if_testing(&shared, &format!("a window job took {:?}", started.elapsed())); // i18n-ignore: test log
        }
    }
}

fn on_foreground(shared: &Arc<Shared>, hwnd: HWND) {
    let ours = shared.window();
    if ours == Some(hwnd) || hwnd.0.is_null() {
        return;
    }
    let name = process_name(hwnd).unwrap_or_default();
    log_if_testing(shared, &format!("foreground -> {name} (menu visible={})", shared.visible.load(Ordering::SeqCst))); // i18n-ignore: test log
    let native_start = name == "startmenuexperiencehost.exe";
    let native_search = name == "searchhost.exe" || name == "searchapp.exe";
    if native_search && shared.take_search.load(Ordering::Relaxed) && !shared.native_allowed() {
        // Windows Search got past the button (a touch, a button not found yet). The Escape goes to its own window, so it
        // can't land in the menu, and whatever Windows focuses as it closes doesn't count as moving on.
        close_window_with_escape(hwnd);
        if !shared.just_hidden() {
            shared.open(Opened::Search);
        }
        return;
    }
    if native_start && shared.take_start.load(Ordering::Relaxed) && !shared.native_allowed() {
        // Our menu has search built in, so this is always the same menu, and a press
        // that just closed it must leave it closed.
        press_keys(&[(VK_ESCAPE.0, false), (VK_ESCAPE.0, true)]);
        if !shared.just_hidden() {
            shared.open(Opened::Menu);
        }
        return;
    }
    if !shared.visible.load(Ordering::SeqCst) || shared.hold_open.load(Ordering::SeqCst) {
        return;
    }
    if shared.just_opened() {
        // Windows hands the focus back to the app from before as its own menu closes: the menu takes it again.
        if HWND(shared.previous_foreground.load(Ordering::SeqCst) as *mut c_void) == hwnd {
            if let Some(ours) = ours {
                force_foreground(ours);
            }
        }
        return;
    }
    shared.hide();
}

/// Closes a window of Windows's own, like the search, by sending Escape to it alone rather than to whatever has the focus.
fn close_window_with_escape(hwnd: HWND) {
    unsafe {
        let _ = PostMessageW(Some(hwnd), WM_KEYDOWN, WPARAM(VK_ESCAPE.0 as usize), LPARAM(1));
        let _ = PostMessageW(Some(hwnd), WM_KEYUP, WPARAM(VK_ESCAPE.0 as usize), LPARAM((1 | (3 << 30)) as isize));
    }
}

unsafe extern "system" fn system_wndproc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        let shared = SHARED.get();
        // Explorer started again (after a crash, or restarted by hand) with a new taskbar: the tray icon goes back in,
        // the Start and search buttons are looked for again at once, and the menu finds its place by the new taskbar.
        // The keyboard and mouse hooks belong to Windows, not to Explorer, and keep working.
        let taskbar_created = TASKBAR_CREATED.load(Ordering::SeqCst);
        if taskbar_created != 0 && message == taskbar_created {
            remove_tray(hwnd);
            let added = add_tray_or_retry(hwnd);
            if let Some(shared) = shared {
                log_if_testing(shared, &format!("taskbar made again: tray icon added={added}")); // i18n-ignore: test log
            }
            BUTTONS_STALE.store(true, Ordering::SeqCst);
            LOOK_CHANGED.store(true, Ordering::SeqCst);
            if let Some(ctx) = shared.and_then(|s| s.ctx.get()) {
                ctx.request_repaint();
            }
            return LRESULT(0);
        }
        match message {
            // Locked, unlocked, or another account switched to: keys let go meanwhile never reached the hook.
            // Light or dark mode, the accent color, the taskbar or the monitors changed: the menu looks again and finds its
            // place again, even while it's open.
            WM_SETTINGCHANGE | WM_THEMECHANGED | WM_DWMCOLORIZATIONCOLORCHANGED | WM_DISPLAYCHANGE => {
                LOOK_CHANGED.store(true, Ordering::SeqCst);
                if message == WM_SETTINGCHANGE || message == WM_DISPLAYCHANGE {
                    BUTTONS_STALE.store(true, Ordering::SeqCst);
                }
                if let Some(ctx) = shared.and_then(|s| s.ctx.get()) {
                    ctx.request_repaint();
                }
                return DefWindowProcW(hwnd, message, wparam, lparam);
            }
            WM_WTSSESSION_CHANGE => {
                DESKTOP_SWITCHED.store(true, Ordering::SeqCst);
                // Windows may have taken the hooks off while the session was away.
                if wparam.0 == SESSION_UNLOCK {
                    rehook();
                }
                return LRESULT(0);
            }
            // Windows is signing out or shutting down: the index keeps what changed this time.
            WM_ENDSESSION if wparam.0 != 0 => {
                crate::index::save_before_exit();
                return LRESULT(0);
            }
            WM_POWERBROADCAST => {
                // Back from sleep: the same.
                if wparam.0 == RESUMED_AUTOMATIC || wparam.0 == RESUMED_BY_PERSON {
                    rehook();
                }
                return LRESULT(1);
            }
            WM_TIMER if wparam.0 == TRAY_TIMER => {
                if add_tray(hwnd) || TRAY_TRIES.fetch_add(1, Ordering::SeqCst) >= TRAY_MAX_TRIES {
                    let _ = KillTimer(Some(hwnd), TRAY_TIMER);
                }
                return LRESULT(0);
            }
            // Sent by a second launch of the program.
            WM_APP_OPEN_MENU => {
                send_job(Job::Toggle);
                LRESULT(0)
            }
            WM_APP_QUIT => shutdown(),
            WM_APP_TRAY => {
                match lparam.0 as u32 & 0xFFFF {
                    WM_LBUTTONUP => send_job(Job::Toggle),
                    WM_RBUTTONUP | WM_CONTEXTMENU => {
                        if let Some(s) = shared { show_tray_menu(hwnd, s); }
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                remove_tray(hwnd);
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}

const TRAY_ID: u32 = 7;
const MENU_OPEN: usize = 1;
const MENU_CUSTOMIZE: usize = 2;
const MENU_TAKE_OVER: usize = 3;
const MENU_NATIVE: usize = 4;
const MENU_QUIT: usize = 5;

/// A menu item in the language shown now. The tray menu is built each time it opens, so it follows the language.
fn append_item(menu: HMENU, flags: MENU_ITEM_FLAGS, id: usize, text: &str) {
    let text = platform::wide(text);
    let _ = unsafe { AppendMenuW(menu, flags, id, PCWSTR(text.as_ptr())) };
}

unsafe fn show_tray_menu(hwnd: HWND, shared: &Arc<Shared>) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let taking = shared.take_start.load(Ordering::Relaxed);
        append_item(menu, MF_STRING, MENU_OPEN, tr("Open Startline"));
        if !shared.tray_no_settings.load(Ordering::Relaxed) {
            append_item(menu, MF_STRING, MENU_CUSTOMIZE, tr("Settings..."));
        }
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let check = if taking { MF_CHECKED } else { MF_UNCHECKED };
        let fixed = if shared.tray_fixed_start.load(Ordering::Relaxed) { MF_GRAYED } else { MF_ENABLED };
        append_item(menu, MF_STRING | check | fixed, MENU_TAKE_OVER, tr("Start key opens Startline"));
        if !shared.tray_no_native.load(Ordering::Relaxed) {
            append_item(menu, MF_STRING, MENU_NATIVE, tr("Open the Windows Start menu"));
        }
        if !shared.tray_no_quit.load(Ordering::Relaxed) {
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            append_item(menu, MF_STRING, MENU_QUIT, tr("Quit Startline"));
        }
        let mut point = POINT::default();
        let _ = GetCursorPos(&mut point);
        let _ = SetForegroundWindow(hwnd);
        let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_BOTTOMALIGN, point.x, point.y, None, hwnd, None);
        let _ = DestroyMenu(menu);
        match picked.0 as usize {
            MENU_OPEN => send_job(Job::Open),
            MENU_CUSTOMIZE => {
                send_job(Job::Open);
                shared.push(Command::Customize);
            }
            MENU_TAKE_OVER => {
                shared.take_start.store(!taking, Ordering::Relaxed);
                shared.take_search.store(!taking, Ordering::Relaxed);
                if let Some(ctx) = shared.ctx.get() {
                    ctx.request_repaint();
                }
            }
            MENU_NATIVE => send_job(Job::OpenNative),
            MENU_QUIT => {
                let _ = PostMessageW(Some(hwnd), WM_APP_QUIT, WPARAM(0), LPARAM(0));
            }
            _ => {}
        }
    }
}

fn remove_tray(hwnd: HWND) {
    let data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ID,
        ..Default::default()
    };
    let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
}

/// Puts the tray icon in; false when Explorer didn't take it.
fn add_tray(hwnd: HWND) -> bool {
    let mut data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ID,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_APP_TRAY,
        hIcon: tray_icon(),
        ..Default::default()
    };
    let tip = platform::wide("Startline"); // i18n-ignore: the app's name
    data.szTip[..tip.len()].copy_from_slice(&tip);
    unsafe { Shell_NotifyIconW(NIM_ADD, &data) }.as_bool()
}

const TRAY_TIMER: usize = 1;
const TRAY_MAX_TRIES: u32 = 10;
static TRAY_TRIES: AtomicU32 = AtomicU32::new(0);

/// Puts the tray icon in, and when Explorer isn't ready for it yet, tries again every second for a while.
fn add_tray_or_retry(hwnd: HWND) -> bool {
    let added = add_tray(hwnd);
    if !added {
        TRAY_TRIES.store(0, Ordering::SeqCst);
        unsafe { SetTimer(Some(hwnd), TRAY_TIMER, 1000, None) };
    }
    added
}

/// Windows' session and power messages this file listens for.
const SESSION_UNLOCK: usize = 0x8;
const RESUMED_BY_PERSON: usize = 0x7;
const RESUMED_AUTOMATIC: usize = 0x12;

/// The tray icon, made once: Explorer copies it each time it is added.
fn tray_icon() -> HICON {
    static ICON: OnceLock<isize> = OnceLock::new();
    HICON(*ICON.get_or_init(|| make_tray_icon().0 as isize) as *mut c_void)
}

fn make_tray_icon() -> HICON {
    const SIZE: usize = 32;
    let rgba = crate::app_icon_pixels(SIZE);
    // Windows wants blue-green-red order here.
    let bgra: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
    let mask = vec![0u8; SIZE * SIZE / 8];
    unsafe {
        let color = CreateBitmap(SIZE as i32, SIZE as i32, 1, 32, Some(bgra.as_ptr() as *const c_void));
        let mono = CreateBitmap(SIZE as i32, SIZE as i32, 1, 1, Some(mask.as_ptr() as *const c_void));
        let info = ICONINFO { fIcon: TRUE, xHotspot: 0, yHotspot: 0, hbmMask: mono, hbmColor: color };
        let icon = CreateIconIndirect(&info).unwrap_or_default();
        // The icon has copies of both pictures.
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mono.into());
        icon
    }
}

/// Keeps the Start button positions current, and the hooks on. On a centered taskbar the button moves as windows open,
/// so it looks while the pointer is on the taskbar, which it is before any click there, and when told the buttons may
/// have moved. With neither Start nor search taken over it only checks the hooks, every few seconds.
fn watch_start_buttons(shared: Arc<Shared>) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let automation = unsafe { CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok();
    let mut called_at_rehook = None;
    loop {
        check_hooks(&mut called_at_rehook);
        let (take_start, take_search) = (shared.take_start.load(Ordering::Relaxed), shared.take_search.load(Ordering::Relaxed));
        let Some(automation) = automation.as_ref().filter(|_| take_start || take_search) else {
            // Looked for as soon as either is taken over again.
            BUTTONS_STALE.store(true, Ordering::SeqCst);
            std::thread::sleep(Duration::from_secs(2));
            continue;
        };
        std::thread::sleep(Duration::from_millis(300));
        let bars = taskbars();
        let mut cursor = POINT::default();
        let _ = unsafe { GetCursorPos(&mut cursor) };
        let hovering = bars.iter().any(|bar| {
            let mut rect = RECT::default();
            let _ = unsafe { GetWindowRect(*bar, &mut rect) };
            cursor.x >= rect.left && cursor.x < rect.right && cursor.y >= rect.top && cursor.y < rect.bottom
        });
        if BUTTONS_STALE.swap(false, Ordering::SeqCst) || hovering {
            let starts = if take_start { find_start_buttons(automation, &bars) } else { Vec::new() };
            *shared.start_buttons.lock().unwrap() = starts;
            let searches = if take_search { find_search_buttons(automation, &bars) } else { Vec::new() };
            *shared.search_buttons.lock().unwrap() = searches;
        }
    }
}

/// The automation ids of the taskbar's search: the button, and the box and pill it can be shown as instead.
const SEARCH_IDS: [&str; 4] = ["SearchButton", "SearchBoxButton", "SearchBox", "TaskbarSearchBox"];

/// The taskbar search button or box on each taskbar that shows one.
pub fn find_search_buttons(automation: &IUIAutomation, bars: &[HWND]) -> Vec<RECT> {
    unsafe {
        let conditions: Vec<Option<IUIAutomationCondition>> = SEARCH_IDS
            .iter()
            .filter_map(|id| automation.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(BSTR::from(*id))).ok().map(Some))
            .collect();
        let Ok(any) = automation.CreateOrConditionFromNativeArray(&conditions) else {
            return Vec::new();
        };
        bars.iter()
            .filter_map(|bar| {
                let element = automation.ElementFromHandle(*bar).ok()?;
                let button = element.FindFirst(TreeScope_Descendants, &any).ok()?;
                let rect = button.CurrentBoundingRectangle().ok()?;
                (rect.right > rect.left && rect.bottom > rect.top).then_some(rect)
            })
            .collect()
    }
}

/// Whether the window on screen at this point is a taskbar, rather than something covering it.
fn taskbar_under(point: POINT) -> bool {
    unsafe {
        let window = WindowFromPoint(point);
        if window.is_invalid() {
            return false;
        }
        let top = GetAncestor(window, GA_ROOT);
        let mut name = [0u16; 64];
        let len = GetClassNameW(if top.is_invalid() { window } else { top }, &mut name).max(0) as usize;
        matches!(String::from_utf16_lossy(&name[..len]).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
    }
}

fn taskbars() -> Vec<HWND> {
    let mut out = Vec::new();
    unsafe {
        if let Ok(main) = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) {
            out.push(main);
        }
        let mut after = None;
        while let Ok(bar) = FindWindowExW(None, after, w!("Shell_SecondaryTrayWnd"), PCWSTR::null()) {
            out.push(bar);
            after = Some(bar);
        }
    }
    out
}

pub fn find_start_buttons(automation: &IUIAutomation, bars: &[HWND]) -> Vec<RECT> {
    unsafe {
        let Ok(condition) = automation.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(BSTR::from("StartButton"))) else {
            return Vec::new();
        };
        bars.iter()
            .filter_map(|bar| {
                let element = automation.ElementFromHandle(*bar).ok()?;
                let button = element.FindFirst(TreeScope_Descendants, &condition).ok()?;
                let rect = button.CurrentBoundingRectangle().ok()?;
                (rect.right > rect.left && rect.bottom > rect.top).then_some(rect)
            })
            .collect()
    }
}

/// Starts the system thread. Without `hooks` there is only the tray icon.
pub fn start(shared: Arc<Shared>, hooks: bool) {
    let _ = SHARED.set(shared.clone());
    let (jobs, incoming) = mpsc::channel();
    let _ = JOBS.set(jobs);
    let worker = shared.clone();
    let _ = std::thread::Builder::new().name("window".into()).spawn(move || window_thread(worker, incoming));
    if hooks {
        let _ = std::thread::Builder::new().name("hooks".into()).spawn(hook_thread);
        let watcher = shared.clone();
        let _ = std::thread::Builder::new().name("start-button".into()).spawn(move || watch_start_buttons(watcher));
    }
    std::thread::Builder::new()
        .name("system".into())
        .spawn(move || unsafe {
            platform::com_init();
            let instance = GetModuleHandleW(None).map(|m| HINSTANCE(m.0)).unwrap_or_default();
            let class = WNDCLASSW {
                lpfnWndProc: Some(system_wndproc),
                hInstance: instance,
                lpszClassName: SYSTEM_CLASS,
                ..Default::default()
            };
            RegisterClassW(&class);
            let Ok(window) = CreateWindowExW(
                Default::default(),
                SYSTEM_CLASS,
                w!("Startline system"),
                WS_OVERLAPPED,
                0, 0, 0, 0,
                None, None, Some(instance), None,
            ) else {
                return;
            };
            SYSTEM_WINDOW.store(window.0 as isize, Ordering::SeqCst);
            // Told when Explorer has made its taskbar again, also while Startline runs with administrator rights, whose
            // windows don't hear from Explorer's otherwise.
            let taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated"));
            if taskbar_created != 0 {
                TASKBAR_CREATED.store(taskbar_created, Ordering::SeqCst);
                let _ = ChangeWindowMessageFilterEx(window, taskbar_created, MSGFLT_ALLOW, None);
            }
            // A second launch opens this copy's menu, also when this copy runs with administrator rights and it doesn't.
            let _ = ChangeWindowMessageFilterEx(window, WM_APP_OPEN_MENU, MSGFLT_ALLOW, None);
            let _ = add_tray_or_retry(window);
            let _ = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(foreground_changed),
                0,
                0,
                // Our own windows count too: clicking the settings window closes the menu.
                WINEVENT_OUTOFCONTEXT,
            );
            if hooks {
                let _ = SetWinEventHook(EVENT_SYSTEM_DESKTOPSWITCH, EVENT_SYSTEM_DESKTOPSWITCH, None, Some(desktop_switched), 0, 0, WINEVENT_OUTOFCONTEXT);
                let _ = windows::Win32::System::RemoteDesktop::WTSRegisterSessionNotification(window, windows::Win32::System::RemoteDesktop::NOTIFY_FOR_THIS_SESSION);
            }
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        })
        .expect("system thread");
}

const SYSTEM_CLASS: PCWSTR = w!("StartlineSystemWindow");

/// Asks the copy that runs to open its menu. It may still be starting, so its window is looked for up to `within`.
/// False if it didn't turn up in that time.
pub fn signal_running_instance(within: Duration) -> bool {
    let started = Instant::now();
    loop {
        if let Ok(window) = unsafe { FindWindowW(SYSTEM_CLASS, PCWSTR::null()) } {
            unsafe {
                let mut pid = 0;
                GetWindowThreadProcessId(window, Some(&mut pid));
                let _ = AllowSetForegroundWindow(pid);
                let _ = PostMessageW(Some(window), WM_APP_OPEN_MENU, WPARAM(0), LPARAM(0));
            }
            return true;
        }
        if started.elapsed() >= within {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Ends the program. Windows drops the keyboard connection along with the process.
pub fn shutdown() -> ! {
    let hwnd = SYSTEM_WINDOW.load(Ordering::SeqCst);
    if hwnd != 0 {
        remove_tray(HWND(hwnd as *mut c_void));
    }
    // What changed since the index was last saved isn't read all over again next time.
    crate::index::save_before_exit();
    std::process::exit(0)
}

/// Reports what the Start button search finds, for checking on a real machine.
pub fn probe_start_button() -> String {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let Ok(automation) = (unsafe { CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }) else {
        return "start button: automation unavailable\n".into(); // i18n-ignore: probe report for tests
    };
    let bars = taskbars();
    let started = Instant::now();
    let rects = find_start_buttons(&automation, &bars);
    let mut out = format!("taskbars={} start buttons found={} in {:?}\n", bars.len(), rects.len(), started.elapsed()); // i18n-ignore: probe report for tests
    for rect in rects {
        out.push_str(&format!("  start button at left={} top={} right={} bottom={}\n", rect.left, rect.top, rect.right, rect.bottom)); // i18n-ignore: probe report for tests
    }
    let searches = find_search_buttons(&automation, &bars);
    out.push_str(&format!("search buttons found={}\n", searches.len())); // i18n-ignore: probe report for tests
    for rect in searches {
        out.push_str(&format!("  search button at left={} top={} right={} bottom={}\n", rect.left, rect.top, rect.right, rect.bottom)); // i18n-ignore: probe report for tests
    }
    out
}

// ---- Frosted glass ----

/// Asks Windows for its rounded window, or for a plain one with no border of its own.
fn set_window_corners(hwnd: HWND, native: Option<NativeCorner>) {
    const COLOR_NONE: u32 = 0xFFFF_FFFE;
    const COLOR_DEFAULT: u32 = 0xFFFF_FFFF;
    let corner = match native {
        Some(NativeCorner::Round) => DWMWCP_ROUND,
        Some(NativeCorner::Small) => DWMWCP_ROUNDSMALL,
        None => DWMWCP_DONOTROUND,
    };
    let border = if native.is_some() { COLOR_DEFAULT } else { COLOR_NONE };
    unsafe {
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as *const c_void, std::mem::size_of_val(&corner) as u32);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &border as *const _ as *const c_void, std::mem::size_of_val(&border) as u32);
    }
}

/// Cuts the window, glass included, to the outline the app paints.
fn cut_to_shape(hwnd: HWND, shape: Shape, width: i32, height: i32, scale: f32) {
    unsafe {
        if shape.native.is_some() || shape.corner <= 0.0 {
            SetWindowRgn(hwnd, None, true);
            return;
        }
        let diameter = (shape.corner * scale * 2.0).round() as i32;
        // Reaching past the bottom edge leaves the lower corners square.
        let bottom = if shape.round_bottom { height + 1 } else { height + diameter };
        // The top row of a frameless window is a pale strip of frame, above where the app
        // paints. Starting one row down leaves it out and lines the corners up with the paint.
        let region = CreateRoundRectRgn(0, 1, width + 1, bottom, diameter, diameter);
        SetWindowRgn(hwnd, Some(region), true);
    }
}

/// Where the window is, and the monitor it's on, in pixels: for Mica, which lines the desktop picture up behind it.
/// The work area of the monitor the pointer is on, in points at its scale: left, top, width, height.
pub fn work_area_points() -> Option<[f32; 4]> {
    unsafe {
        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);
        let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return None;
        }
        let (mut dpi_x, mut dpi_y) = (96u32, 96u32);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
        let scale = dpi_x as f32 / 96.0;
        let r = info.rcWork;
        Some([r.left as f32 / scale, r.top as f32 / scale, (r.right - r.left) as f32 / scale, (r.bottom - r.top) as f32 / scale])
    }
}

pub fn window_and_monitor(raw: isize) -> Option<(RECT, RECT)> {
    let hwnd = HWND(raw as *mut c_void);
    unsafe {
        let mut window = RECT::default();
        GetWindowRect(hwnd, &mut window).ok()?;
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(monitor, &mut info).as_bool().then_some((window, info.rcMonitor))
    }
}

fn set_blur(hwnd: HWND, on: bool, tint: [u8; 3], alpha: f32) {
    #[repr(C)]
    struct AccentPolicy {
        state: u32,
        flags: u32,
        gradient: u32,
        animation: u32,
    }
    #[repr(C)]
    struct CompositionData {
        attribute: u32,
        data: *mut c_void,
        size: usize,
    }
    const WCA_ACCENT_POLICY: u32 = 19;
    const ACCENT_DISABLED: u32 = 0;
    const ACCENT_ACRYLIC: u32 = 4;
    unsafe {
        let Ok(user32) = GetModuleHandleW(w!("user32.dll")) else { return };
        let Some(raw) = GetProcAddress(user32, s!("SetWindowCompositionAttribute")) else { return };
        let call: unsafe extern "system" fn(HWND, *mut CompositionData) -> BOOL = std::mem::transmute(raw);
        let gradient = ((alpha.clamp(0.0, 1.0) * 255.0) as u32) << 24
            | (tint[2] as u32) << 16
            | (tint[1] as u32) << 8
            | tint[0] as u32;
        let mut policy = AccentPolicy { state: if on { ACCENT_ACRYLIC } else { ACCENT_DISABLED }, flags: 2, gradient, animation: 0 };
        let mut data = CompositionData {
            attribute: WCA_ACCENT_POLICY,
            data: &mut policy as *mut _ as *mut c_void,
            size: std::mem::size_of::<AccentPolicy>(),
        };
        let _ = call(hwnd, &mut data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIN: u16 = VK_LWIN.0;
    const E: u16 = 0x45;
    const LEFT_ARROW: u16 = VK_LEFT.0;
    const SHIFT: u16 = VK_LSHIFT.0;
    const VK_L: u16 = 0x4C;

    #[test]
    fn the_taskbar_search_button_opens_the_search_and_never_reaches_windows() {
        let rect = |left, right| RECT { left, top: 1040, right, bottom: 1088 };
        // Two monitors: a Start button and a search box on each taskbar.
        let start = [rect(0, 48), rect(1920, 1968)];
        let search = [rect(52, 280), rect(1972, 2020)];
        let at = |x| POINT { x, y: 1060 };
        assert_eq!(taskbar_target(&start, &search, at(10), true, true), Some(Opened::Menu));
        assert_eq!(taskbar_target(&start, &search, at(100), true, true), Some(Opened::Search));
        assert_eq!(taskbar_target(&start, &search, at(1990), true, true), Some(Opened::Search), "on the second taskbar too");
        assert_eq!(taskbar_target(&start, &search, at(300), true, true), None, "beside it the click goes to Windows");
        assert_eq!(taskbar_target(&start, &search, at(279), true, true), Some(Opened::Search));
        assert_eq!(taskbar_target(&start, &search, at(280), true, true), None, "the right edge is outside");
        assert_eq!(taskbar_target(&start, &search, at(100), true, false), None, "search not taken over");
        assert_eq!(taskbar_target(&start, &search, at(100), false, true), Some(Opened::Search), "search alone is enough");
        assert_eq!(taskbar_target(&start, &search, at(10), false, true), None);
        assert_eq!(taskbar_target(&start, &search, POINT { x: 100, y: 1000 }, true, true), None, "above the taskbar");
    }

    fn tap(m: &mut WinKeyMachine, vk: u16, down: bool) -> KeyDecision {
        m.on_key(vk, down, false, false, true, true, 0)
    }

    fn with_shift(m: &mut WinKeyMachine, vk: u16, down: bool) -> KeyDecision {
        m.on_key(vk, down, true, false, true, true, 0)
    }

    const PASS: KeyDecision = KeyDecision { swallow: false, masked_release: false, open: None, open_native: false };

    #[test]
    fn a_lone_start_press_opens_the_menu_and_windows_sees_a_masked_release() {
        let mut m = WinKeyMachine::default();
        for _ in 0..3 {
            assert_eq!(tap(&mut m, WIN, true), PASS, "the press reaches Windows and every other keyboard watcher");
            let up = tap(&mut m, WIN, false);
            assert!(up.swallow && up.masked_release, "the release goes on behind the mask key");
            assert_eq!(up.open, Some(Opened::Menu));
            assert!(!up.open_native);
        }
    }

    #[test]
    fn holding_the_key_is_still_one_press() {
        let mut m = WinKeyMachine::default();
        for time in [0, 300, 330, 360] {
            assert_eq!(m.on_key(WIN, true, false, false, true, true, time), PASS);
        }
        assert_eq!(m.on_key(WIN, false, false, false, true, true, 400).open, Some(Opened::Menu));
    }

    #[test]
    fn shortcuts_pass_untouched_from_press_to_release() {
        for key in [E, LEFT_ARROW, VK_L, 0x56] {
            let mut m = WinKeyMachine::default();
            assert_eq!(tap(&mut m, WIN, true), PASS);
            assert_eq!(tap(&mut m, key, true), PASS, "{key:#x} goes to Windows and the other watchers as it was");
            assert_eq!(tap(&mut m, key, false), PASS);
            assert_eq!(tap(&mut m, key, true), PASS, "a second press too");
            assert_eq!(tap(&mut m, key, false), PASS);
            assert_eq!(tap(&mut m, WIN, false), PASS, "and Start's release: no menu, nothing sent");
        }
    }

    #[test]
    fn start_plus_s_opens_our_search_with_nothing_left_over() {
        let mut m = WinKeyMachine::default();
        tap(&mut m, WIN, true);
        let s = tap(&mut m, VK_S, true);
        assert!(s.swallow);
        assert_eq!(s.open, Some(Opened::Search));
        assert!(tap(&mut m, VK_S, false).swallow);
        let up = tap(&mut m, WIN, false);
        assert!(up.swallow && up.masked_release, "Windows must not open its menu on the release either");
        assert_eq!(up.open, None);
    }

    #[test]
    fn s_held_or_tapped_again_never_reaches_windows_search() {
        let mut m = WinKeyMachine::default();
        m.on_key(WIN, true, false, false, true, true, 0);
        assert_eq!(m.on_key(VK_S, true, false, false, true, true, 10).open, Some(Opened::Search));
        // Held down for longer than a lone Start press may go unseen: every repeat is kept back, none opens again.
        for time in (40..5000).step_by(33) {
            let repeat = m.on_key(VK_S, true, false, false, true, true, time);
            assert!(repeat.swallow, "repeat at {time}");
            assert_eq!(repeat.open, None);
        }
        assert!(m.on_key(VK_S, false, false, false, true, true, 5000).swallow);
        let again = m.on_key(VK_S, true, false, false, true, true, 5100);
        assert!(again.swallow && again.open.is_none(), "tapped again while Start is still down");
        assert!(m.on_key(VK_S, false, false, false, true, true, 5150).swallow);
        let up = m.on_key(WIN, false, false, false, true, true, 5200);
        assert!(up.swallow && up.masked_release && up.open.is_none());
        assert_eq!(m.on_key(VK_S, true, false, false, true, true, 5300), PASS, "after Start's release an s is an s");
    }

    #[test]
    fn another_programs_shortcut_keys_keep_the_menu_shut_and_pass() {
        // A program ahead in the chain keeps the real E (Start + E for itself) and sends keys of its own.
        let mut m = WinKeyMachine::default();
        m.on_key(WIN, true, false, false, true, true, 0);
        m.on_injected_key(E, true, 10);
        m.on_injected_key(E, false, 20);
        assert_eq!(m.on_key(WIN, false, false, false, true, true, 30), PASS, "a shortcut, not a lone Start press");
        // A remapper sends Start's release itself: the real one that follows is not a lone press either.
        m.on_key(WIN, true, false, false, true, true, 100);
        m.on_injected_key(WIN, false, 110);
        assert_eq!(m.on_key(WIN, false, false, false, true, true, 120), PASS);
        // Sent modifiers alone are no shortcut, and the next lone press opens the menu again.
        m.on_key(WIN, true, false, false, true, true, 200);
        m.on_injected_key(VK_LCONTROL.0, true, 210);
        assert_eq!(m.on_key(WIN, false, false, false, true, true, 220).open, Some(Opened::Menu));
        // Keys sent with Start not down change nothing.
        m.on_injected_key(E, true, 300);
        m.on_key(WIN, true, false, false, true, true, 310);
        assert_eq!(m.on_key(WIN, false, false, false, true, true, 320).open, Some(Opened::Menu));
    }

    #[test]
    fn lost_hooks_are_put_on_again_once_per_loss() {
        assert!(!hooks_lost(1000, 900, None), "the hook was called for this input");
        assert!(!hooks_lost(1000, 1005, None), "called after the input's time");
        assert!(!hooks_lost(2900, 1000, None), "within the grace");
        assert!(hooks_lost(3100, 1000, None));
        assert!(!hooks_lost(9000, 1000, Some(1000)), "hooked again already, and not called since");
        assert!(hooks_lost(9000, 4000, Some(1000)), "called since, then lost again");
        assert!(hooks_lost(500, u32::MAX - 2000, None), "across GetTickCount wrapping");
    }

    #[test]
    fn start_plus_s_is_windows_own_when_search_is_not_taken_over() {
        let mut m = WinKeyMachine::default();
        m.on_key(WIN, true, false, false, true, false, 0);
        assert_eq!(m.on_key(VK_S, true, false, false, true, false, 0), PASS);
        assert_eq!(m.on_key(WIN, false, false, false, true, false, 0), PASS);
    }

    #[test]
    fn screenshot_shortcut_is_left_alone() {
        let mut m = WinKeyMachine::default();
        tap(&mut m, WIN, true);
        assert_eq!(with_shift(&mut m, SHIFT, true), PASS, "Shift itself isn't a shortcut yet");
        assert_eq!(with_shift(&mut m, VK_S, true), PASS, "Start + Shift + S must still take a screenshot");
        assert_eq!(with_shift(&mut m, WIN, false), PASS);
    }

    #[test]
    fn shift_then_start_gives_the_real_menu_on_release() {
        let mut m = WinKeyMachine::default();
        assert_eq!(with_shift(&mut m, WIN, true), PASS);
        let up = with_shift(&mut m, WIN, false);
        assert!(up.swallow && up.masked_release && up.open_native);
        assert_eq!(up.open, None);
    }

    #[test]
    fn letting_go_of_shift_first_still_counts() {
        let mut m = WinKeyMachine::default();
        with_shift(&mut m, WIN, true);
        assert!(tap(&mut m, WIN, false).open_native);
    }

    #[test]
    fn ctrl_or_alt_with_start_is_windows_business() {
        let mut m = WinKeyMachine::default();
        assert_eq!(m.on_key(WIN, true, false, true, true, true, 0), PASS);
        assert_eq!(m.on_key(LEFT_ARROW, true, false, true, true, true, 0), PASS);
        assert_eq!(m.on_key(WIN, false, false, true, true, true, 0), PASS);
    }

    #[test]
    fn switched_off_means_nothing_changes_for_the_start_key() {
        let mut m = WinKeyMachine::default();
        assert_eq!(m.on_key(WIN, true, false, false, false, true, 0), PASS);
        assert_eq!(m.on_key(WIN, false, false, false, false, true, 0), PASS, "Windows gets the release and opens its menu");
    }

    #[test]
    fn a_missed_release_does_not_turn_typing_into_shortcuts() {
        let mut m = WinKeyMachine::default();
        m.on_key(WIN, true, false, false, true, true, 1000);
        // Let go on the lock screen, so the release never arrives. Then, much later:
        assert_eq!(m.on_key(VK_S, true, false, false, true, true, 90_000), PASS, "an s typed is an s");
        m.on_key(WIN, true, false, false, true, true, 91_000);
        assert_eq!(m.on_key(WIN, false, false, false, true, true, 91_050).open, Some(Opened::Menu));
    }

    #[test]
    fn plain_keys_after_a_release_on_the_lock_screen_are_plain() {
        let mut m = WinKeyMachine::default();
        m.on_key(WIN, true, false, false, true, true, 1000);
        // Let go on the lock screen, a UAC prompt or Ctrl+Alt+Del: the release never arrives, but the switch is seen.
        m.forget_held_keys();
        for (vk, time) in [(E, 1200), (VK_L, 1300), (VK_S, 1400)] {
            assert_eq!(m.on_key(vk, true, false, false, true, true, time), PASS, "typing {vk:#x} must not be a shortcut");
            assert_eq!(m.on_key(vk, false, false, false, true, true, time + 50), PASS);
        }
    }

    #[test]
    fn a_mouse_used_with_start_is_a_shortcut() {
        let mut m = WinKeyMachine::default();
        m.on_mouse();
        tap(&mut m, WIN, true);
        m.on_mouse();
        assert_eq!(tap(&mut m, WIN, false), PASS);
        tap(&mut m, WIN, true);
        assert_eq!(tap(&mut m, WIN, false).open, Some(Opened::Menu), "the next press alone opens the menu again");
    }
}

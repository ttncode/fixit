//! Background mode: tray icon and menu, global hotkeys, and the config file watch.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::SystemTime;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{ClientToScreen, IsRectEmpty};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::UI::Input::KeyboardAndMouse::{HOT_KEY_MODIFIERS, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_WARNING, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    ShellExecuteW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW, GetCursorPos,
    GetForegroundWindow, GetGUIThreadInfo, GetMessageW, GetWindowThreadProcessId, GUITHREADINFO, HICON, HMENU, HWND_MESSAGE, IDI_APPLICATION, IDYES, LoadIconW, MB_ICONINFORMATION, MB_ICONQUESTION, MB_ICONWARNING, MB_OK, MB_TOPMOST, MB_YESNO,
    MESSAGEBOX_STYLE, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, MSG, MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SW_SHOWNORMAL, SetForegroundWindow, SetTimer, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    TrackPopupMenu, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_HOTKEY, WM_LBUTTONUP, WM_RBUTTONUP,
    WM_TIMER, WNDCLASSW,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::update::{self, Release};
use crate::autostart;
use crate::config::{self, Config};
use crate::rewrite::{self, Outcome};

const WM_TRAY: u32 = WM_APP + 1;
/// lparam is a `Box<String>` from `Box::into_raw`, posted by a rewrite thread.
const WM_BALLOON: u32 = WM_APP + 2;
const ID_OPEN: usize = 1;
const ID_AUTOSTART: usize = 2;
const ID_QUIT: usize = 3;
const ID_UPDATE: usize = 4;
const ID_WHATS_NEW: usize = 5;
const ID_REPORT_BUG: usize = 6;
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Ctrl+F F seen by the keyboard hook.
pub const WM_APP_POPUP: u32 = WM_APP + 3;
/// lparam is a `Box<Selection>`, posted by the capture thread.
const WM_APP_SELECTION: u32 = WM_APP + 4;
const WATCH_TIMER: usize = 1;
const WATCH_MS: u32 = 2000;
const UPDATE_TIMER: usize = 3;
const UPDATE_MS: u32 = 24 * 60 * 60 * 1000;

/// Set while a rewrite or the popup runs: hotkeys and the popup trigger are ignored meanwhile.
pub static BUSY: AtomicBool = AtomicBool::new(false);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static CHECKING: AtomicBool = AtomicBool::new(false);
/// A newer release the daily check found; the menu then offers it.
static FOUND: Mutex<Option<Release>> = Mutex::new(None);

struct State {
    path: PathBuf,
    /// The last config that parsed; kept when the file later breaks.
    config: Option<Config>,
    /// Modified time of the file at the last read, good or bad (inner `None`: file missing).
    seen: Option<Option<SystemTime>>,
    /// Normalised hotkey for each registered id (the index).
    registered: Vec<String>,
}

/// The text to show in the popup, the window it came from, and where it is on screen (physical px).
pub struct Selection {
    pub text: String,
    pub target: isize,
    pub anchor: RECT,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

pub fn message_box(text: &str) {
    unsafe {
        MessageBoxW(None, &HSTRING::from(text), w!("fixit"), MB_OK | MB_ICONWARNING | MB_TOPMOST);
    }
}

/// A window that only exists to own the clipboard in one-shot mode.
pub fn message_window() -> Option<HWND> {
    unsafe {
        let module = GetModuleHandleW(None).ok()?;
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("fixit"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            HMENU::default(),
            module,
            None,
        )
        .ok()
    }
}

/// Runs the tray until Quit.
pub fn run(path: PathBuf) {
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return };
        let class = w!("fixit-tray");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: module.into(),
            lpszClassName: class,
            ..Default::default()
        });
        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!("fixit"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            HWND::default(),
            HMENU::default(),
            module,
            None,
        ) else {
            message_box("fixit could not create its tray window.");
            return;
        };
        let _ = Shell_NotifyIconW(NIM_ADD, &icon_data(hwnd));
        TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::Release);

        announce_update(path.with_file_name("last-version"));
        STATE.with_borrow_mut(|s| *s = Some(State { path, config: None, seen: None, registered: Vec::new() }));
        reload(hwnd);
        SetTimer(hwnd, WATCH_TIMER, WATCH_MS, None);
        check_in_background();
        SetTimer(hwnd, UPDATE_TIMER, UPDATE_MS, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn modified(path: &PathBuf) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Re-reads the config when its modified time changed since the last read. A bad file keeps
/// the last good config, and its error is shown once per change.
fn reload(hwnd: HWND) {
    let mut notes = Vec::new();
    let mut popup_enabled = None;
    STATE.with_borrow_mut(|state| {
        let Some(state) = state.as_mut() else { return };
        let now = modified(&state.path);
        if state.seen == Some(now) {
            return;
        }
        state.seen = Some(now);
        let parsed = std::fs::read_to_string(&state.path)
            .map_err(|e| format!("Could not read {}: {e}", state.path.display()))
            .and_then(|text| config::parse(&text));
        match parsed {
            Ok(config) => {
                for id in 0..state.registered.len() {
                    let _ = unsafe { UnregisterHotKey(hwnd, id as i32) };
                }
                state.registered = config.hotkeys.iter().map(|(key, _, _)| key.clone()).collect();
                for (id, (key, hotkey, _)) in config.hotkeys.iter().enumerate() {
                    let mods = HOT_KEY_MODIFIERS(hotkey.mods) | MOD_NOREPEAT;
                    if unsafe { RegisterHotKey(hwnd, id as i32, mods, hotkey.vk) }.is_err() {
                        notes.push(format!("{key} is used by another app"));
                    }
                }
                popup_enabled = Some(config.popup.enabled);
                state.config = Some(config);
            }
            Err(e) => notes.push(e),
        }
    });
    if let Some(on) = popup_enabled {
        if let Err(e) = crate::hook::set_enabled(hwnd, on) {
            notes.push(e);
        }
    }
    if !notes.is_empty() {
        balloon(hwnd, &notes.join("\n"));
    }
}

fn on_hotkey(hwnd: HWND, id: usize) {
    if BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    let key = STATE.with_borrow(|s| s.as_ref().and_then(|s| s.registered.get(id).cloned()));
    reload(hwnd);
    let exe = rewrite::foreground_exe().unwrap_or_default();
    let prompt = key.and_then(|key| {
        STATE.with_borrow(|s| s.as_ref()?.config.as_ref()?.resolve(&key, &exe).map(str::to_owned))
    });
    let Some(prompt) = prompt else {
        BUSY.store(false, Ordering::Release);
        return;
    };
    // HWND is not Send; the GUI window outlives every rewrite thread.
    let raw = hwnd.0 as usize;
    std::thread::spawn(move || {
        let hwnd = HWND(raw as *mut _);
        if let Outcome::Failed(message) = rewrite::run(&prompt, hwnd) {
            post_balloon(hwnd, message);
        }
        BUSY.store(false, Ordering::Release);
    });
}

/// Shows `message` as a tray balloon; callable from any thread.
pub fn post_balloon(hwnd: HWND, message: String) {
    let boxed = Box::into_raw(Box::new(message));
    if unsafe { PostMessageW(hwnd, WM_BALLOON, WPARAM(0), LPARAM(boxed as isize)) }.is_err() {
        drop(unsafe { Box::from_raw(boxed) });
    }
}

/// Ctrl+F F: copy the selection on a worker thread, then open the popup on this one.
fn on_popup_trigger(hwnd: HWND) {
    if BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    let target = unsafe { GetForegroundWindow() };
    let anchor = caret_or_cursor(target);
    let (raw, target_raw) = (hwnd.0 as usize, target.0 as isize);
    std::thread::spawn(move || {
        let hwnd = HWND(raw as *mut _);
        // The user is likely still holding Ctrl from the double tap.
        if !rewrite::wait_modifiers_released() {
            post_balloon(hwnd, "release the hotkey to continue".into());
            BUSY.store(false, Ordering::Release);
            return;
        }
        // The hook checked the app on the first F; focus may have moved since, maybe to a terminal
        // where Ctrl+C would stop a running command.
        let target_now = unsafe { GetForegroundWindow() }.0 as isize == target_raw;
        if !target_now || crate::guard::blocked(&rewrite::foreground_exe().unwrap_or_default()) {
            BUSY.store(false, Ordering::Release);
            return;
        }
        match rewrite::capture_selection(hwnd) {
            Ok(Some(text)) => {
                let boxed = Box::into_raw(Box::new(Selection { text, target: target_raw, anchor }));
                if unsafe { PostMessageW(hwnd, WM_APP_SELECTION, WPARAM(0), LPARAM(boxed as isize)) }.is_err() {
                    drop(unsafe { Box::from_raw(boxed) });
                    BUSY.store(false, Ordering::Release);
                }
            }
            Ok(None) => BUSY.store(false, Ordering::Release),
            Err(e) => {
                post_balloon(hwnd, e);
                BUSY.store(false, Ordering::Release);
            }
        }
    });
}

fn on_selection(hwnd: HWND, selection: Box<Selection>) {
    let setup = STATE.with_borrow(|s| {
        let config = s.as_ref()?.config.as_ref()?;
        Some((config.popup.tabs.clone(), config.styles.iter().map(|(k, v)| (k.clone(), v.clone())).collect()))
    });
    let Some((tabs, prompts)) = setup else {
        BUSY.store(false, Ordering::Release);
        return;
    };
    if let Err(e) = crate::popup::open(hwnd, selection, tabs, prompts) {
        balloon(hwnd, &e);
        BUSY.store(false, Ordering::Release);
    }
}

/// The text caret of the window in front, in screen pixels; apps that draw their own caret
/// (Chrome, Electron) report none, and the mouse position stands in.
fn caret_or_cursor(target: HWND) -> RECT {
    unsafe {
        let thread = GetWindowThreadProcessId(target, None);
        let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        if GetGUIThreadInfo(thread, &mut info).is_ok() && !info.hwndCaret.is_invalid() && !IsRectEmpty(&info.rcCaret).as_bool() {
            let mut top_left = POINT { x: info.rcCaret.left, y: info.rcCaret.top };
            let mut bottom_right = POINT { x: info.rcCaret.right, y: info.rcCaret.bottom };
            let _ = ClientToScreen(info.hwndCaret, &mut top_left);
            let _ = ClientToScreen(info.hwndCaret, &mut bottom_right);
            return RECT { left: top_left.x, top: top_left.y, right: bottom_right.x, bottom: bottom_right.y };
        }
        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);
        RECT { left: cursor.x, top: cursor.y, right: cursor.x + 1, bottom: cursor.y + 1 }
    }
}

fn icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        hIcon: app_icon(),
        ..Default::default()
    };
    copy_wide(&mut data.szTip, &format!("fixit {VERSION}"));
    data
}

/// The icon embedded by build.rs (resource 1); GNU builds have none and get the stock icon.
fn app_icon() -> HICON {
    unsafe {
        GetModuleHandleW(None)
            .ok()
            .and_then(|module| LoadIconW(HINSTANCE::from(module), PCWSTR(1 as _)).ok())
            .unwrap_or_else(|| LoadIconW(None, IDI_APPLICATION).unwrap_or_default())
    }
}

/// Truncates to fit and always leaves a terminating NUL.
fn copy_wide(dst: &mut [u16], text: &str) {
    let max = dst.len() - 1;
    for (d, s) in dst.iter_mut().zip(text.encode_utf16().take(max).chain([0])) {
        *d = s;
    }
}

fn balloon(hwnd: HWND, text: &str) {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_INFO,
        dwInfoFlags: NIIF_WARNING,
        ..Default::default()
    };
    copy_wide(&mut data.szInfo, text);
    copy_wide(&mut data.szInfoTitle, "fixit");
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
    }
}

fn menu(hwnd: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let Ok(help) = CreatePopupMenu() else {
            let _ = DestroyMenu(menu);
            return;
        };
        let autostart_flags = if autostart::enabled() { MF_STRING | MF_CHECKED } else { MF_STRING };
        let found = FOUND.lock().ok().and_then(|f| f.as_ref().map(|r| r.version.clone()));
        let (update_flags, update_text) = match found {
            _ if CHECKING.load(Ordering::Acquire) => (MF_STRING | MF_GRAYED, "Checking for updates…".to_string()),
            Some(version) => (MF_STRING, format!("Install fixit {version}…")),
            None => (MF_STRING, "Check for updates".to_string()),
        };
        let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, &HSTRING::from(format!("fixit {VERSION}")));
        let _ = AppendMenuW(menu, MF_STRING, ID_OPEN, w!("Open config"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, update_flags, ID_UPDATE, &HSTRING::from(update_text));
        let _ = AppendMenuW(menu, autostart_flags, ID_AUTOSTART, w!("Start with Windows"));
        let _ = AppendMenuW(help, MF_STRING, ID_WHATS_NEW, &HSTRING::from(format!("What's new in {VERSION}")));
        let _ = AppendMenuW(help, MF_STRING, ID_REPORT_BUG, w!("Report a bug"));
        let _ = AppendMenuW(menu, MF_POPUP, help.0 as usize, w!("Help"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, ID_QUIT, w!("Quit fixit"));
        let mut point = Default::default();
        let _ = GetCursorPos(&mut point);
        // Without this the menu does not close when clicking elsewhere (documented TrackPopupMenu quirk).
        let _ = SetForegroundWindow(hwnd);
        let choice = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, point.x, point.y, 0, hwnd, None);
        let _ = DestroyMenu(menu);
        match choice.0 as usize {
            ID_OPEN => {
                if let Some(path) = STATE.with_borrow(|s| s.as_ref().map(|s| s.path.clone())) {
                    let opened =
                        ShellExecuteW(hwnd, w!("open"), &HSTRING::from(path.as_os_str()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
                    // Values up to 32 are errors; a clean Windows has no app for .toml files.
                    if opened.0 as isize <= 32 {
                        let _ = std::process::Command::new("notepad.exe").arg(&path).spawn();
                    }
                }
            }
            ID_AUTOSTART => {
                if let Err(e) = autostart::set(!autostart::enabled()) {
                    balloon(hwnd, &format!("Could not change Start with Windows: {e}"));
                }
            }
            ID_UPDATE => check_now(),
            ID_WHATS_NEW => open_url(hwnd, &format!("https://github.com/ttncode/fixit/releases/tag/v{VERSION}")),
            ID_REPORT_BUG => open_url(hwnd, &bug_report_url()),
            ID_QUIT => {
                let _ = Shell_NotifyIconW(NIM_DELETE, &icon_data(hwnd));
                PostQuitMessage(0);
            }
            _ => {}
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg != 0 && msg == TASKBAR_CREATED.load(Ordering::Acquire) {
        let _ = unsafe { Shell_NotifyIconW(NIM_ADD, &icon_data(hwnd)) };
        return LRESULT(0);
    }
    match msg {
        WM_HOTKEY => on_hotkey(hwnd, wparam.0),
        WM_TIMER if wparam.0 == WATCH_TIMER => reload(hwnd),
        WM_TIMER if wparam.0 == UPDATE_TIMER => check_in_background(),
        WM_APP_POPUP => on_popup_trigger(hwnd),
        WM_APP_SELECTION => on_selection(hwnd, unsafe { Box::from_raw(lparam.0 as *mut Selection) }),
        WM_BALLOON => {
            let message = unsafe { Box::from_raw(lparam.0 as *mut String) };
            balloon(hwnd, &message);
        }
        WM_TRAY => {
            let event = (lparam.0 & 0xFFFF) as u32;
            if event == WM_RBUTTONUP || event == WM_LBUTTONUP {
                menu(hwnd);
            }
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
    LRESULT(0)
}

/// The daily check: never shows a dialog; a newer release only changes the menu item.
/// Says once, after a MINOR or MAJOR update, what changed. A first install and a PATCH say nothing.
fn announce_update(last_version: PathBuf) {
    let previous = std::fs::read_to_string(&last_version).ok();
    if previous.as_deref().map(str::trim) == Some(VERSION) {
        return;
    }
    let _ = std::fs::write(&last_version, VERSION);
    if !previous.is_some_and(|p| update::is_feature_update(p.trim(), VERSION)) {
        return;
    }
    // Off the tray thread: a message box would hold up the message loop.
    std::thread::spawn(|| {
        let text = format!("fixit was updated to {VERSION}.\n\nSee what's new?");
        let yes = unsafe { MessageBoxW(None, &HSTRING::from(text), w!("fixit"), MB_YESNO | MB_ICONINFORMATION | MB_TOPMOST) } == IDYES;
        if yes {
            open_url(HWND::default(), &format!("https://github.com/ttncode/fixit/releases/tag/v{VERSION}"));
        }
    });
}

fn check_in_background() {
    if CHECKING.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        if let Ok(found) = update::newer_release() {
            set_found(found);
        }
        CHECKING.store(false, Ordering::Release);
    });
}

/// The menu item: offers a release already found, else checks now and says what it found.
fn check_now() {
    let found = FOUND.lock().ok().and_then(|f| f.clone());
    if found.is_none() && CHECKING.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(move || {
        let found = match found {
            Some(release) => Ok(Some(release)),
            None => {
                let result = update::newer_release();
                CHECKING.store(false, Ordering::Release);
                result
            }
        };
        match found {
            Ok(Some(release)) => {
                set_found(Some(release.clone()));
                offer(&release);
            }
            Ok(None) => {
                set_found(None);
                dialog(&format!("fixit {VERSION} is the latest version."), MB_ICONINFORMATION);
            }
            Err(e) => dialog(&format!("Couldn't check for updates: {e}"), MB_ICONWARNING),
        }
    });
}

fn set_found(release: Option<Release>) {
    if let Ok(mut found) = FOUND.lock() {
        *found = release;
    }
}

fn offer(release: &Release) {
    let text = format!(
        "fixit {new} is available (you have {VERSION}).\n\nDownload and install it now? fixit restarts by itself.\n\nWhat's new: https://github.com/ttncode/fixit/releases/tag/v{new}",
        new = release.version
    );
    let yes = unsafe { MessageBoxW(None, &HSTRING::from(text), w!("fixit"), MB_YESNO | MB_ICONQUESTION | MB_TOPMOST) } == IDYES;
    if yes {
        if let Err(e) = update::install(release) {
            dialog(&format!("Couldn't install the update: {e}"), MB_ICONWARNING);
        }
    }
}

fn dialog(text: &str, icon: MESSAGEBOX_STYLE) {
    unsafe {
        MessageBoxW(None, &HSTRING::from(text), w!("fixit"), MB_OK | icon | MB_TOPMOST);
    }
}

fn open_url(hwnd: HWND, url: &str) {
    unsafe {
        ShellExecuteW(hwnd, w!("open"), &HSTRING::from(url), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

/// The bug form with this version and Windows filled in; the field ids match the query keys.
fn bug_report_url() -> String {
    let os = windows_name().replace(' ', "%20");
    format!("https://github.com/ttncode/fixit/issues/new?template=bug_report.yml&version={VERSION}&os={os}")
}

/// "Windows 11 23H2 (build 22631)", from the registry values Settings → About shows.
fn windows_name() -> String {
    let read = |name: PCWSTR| {
        let mut buffer = [0u16; 64];
        let mut size = (buffer.len() * 2) as u32;
        let key = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
        let ok = unsafe {
            RegGetValueW(HKEY_LOCAL_MACHINE, key, name, RRF_RT_REG_SZ, None, Some(buffer.as_mut_ptr().cast()), Some(&mut size))
        }
        .is_ok();
        let len = buffer.iter().position(|&c| c == 0).unwrap_or(0);
        ok.then(|| String::from_utf16_lossy(&buffer[..len]))
    };
    let build = read(w!("CurrentBuild")).unwrap_or_default();
    // Windows 11 still reports itself as 10 in ProductName; the build number tells them apart.
    let major = if build.parse::<u32>().is_ok_and(|b| b >= 22000) { "11" } else { "10" };
    match read(w!("DisplayVersion")) {
        Some(release) => format!("Windows {major} {release} (build {build})"),
        None => format!("Windows {major} (build {build})"),
    }
}

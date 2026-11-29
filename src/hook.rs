//! The keyboard hook that turns Ctrl+F F into the popup. It runs on a thread of its own that does
//! nothing else, so drawing the popup on the tray thread never delays a keystroke: Windows silently
//! removes a low-level hook that answers too slowly.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::mpsc;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput, VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, KBDLLHOOKSTRUCT, KillTimer, LLKHF_EXTENDED, LLKHF_INJECTED, LLKHF_UP, MSG,
    PM_NOREMOVE, PeekMessageW, PostMessageW, PostThreadMessageW, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx,
    WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER,
};

use crate::doubletap::{Action, DoubleTap, Event, VK_F};
use crate::tray::{BUSY, WM_APP_POPUP};
use crate::{guard, rewrite};

/// The hook thread's id, 0 when the hook is off.
static THREAD: AtomicU32 = AtomicU32::new(0);
static TRAY: AtomicIsize = AtomicIsize::new(0);
/// Marks fixit's own replayed keys in `dwExtraInfo`.
const TAG: usize = 0x4649_5854;
const WINDOW_MS: u32 = 300;
const VK_CONTROL: i32 = 0x11;
const OTHER_MODIFIERS: [i32; 4] = [0x12, 0x10, 0x5B, 0x5C];

thread_local! {
    static MACHINE: RefCell<DoubleTap> = RefCell::new(DoubleTap::new());
    static TIMER: Cell<usize> = const { Cell::new(0) };
}

/// Starts or stops the hook thread to match `on`. Call on the tray thread.
pub fn set_enabled(tray: HWND, on: bool) -> Result<(), String> {
    TRAY.store(tray.0 as isize, Ordering::Release);
    let running = THREAD.load(Ordering::Acquire);
    if on && running == 0 {
        let (started, result) = mpsc::channel();
        std::thread::spawn(move || run(started));
        let id = result.recv().map_err(|e| e.to_string())??;
        THREAD.store(id, Ordering::Release);
    } else if !on && running != 0 {
        THREAD.store(0, Ordering::Release);
        let _ = unsafe { PostThreadMessageW(running, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
    Ok(())
}

/// The hook thread: install, pump until `WM_QUIT`, then give back a Ctrl+F still held back.
fn run(started: mpsc::Sender<Result<u32, String>>) {
    let mut msg = MSG::default();
    // Creates this thread's message queue before anyone can post to it.
    let _ = unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE) };
    let hook = unsafe { GetModuleHandleW(None) }
        .and_then(|module| unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), module, 0) })
        .map_err(|e| format!("Could not start the Ctrl+F F popup: {e}"));
    let hook = match hook {
        Ok(hook) => hook,
        Err(e) => {
            let _ = started.send(Err(e));
            return;
        }
    };
    let _ = started.send(Ok(unsafe { GetCurrentThreadId() }));

    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
        if msg.message == WM_TIMER && msg.hwnd.is_invalid() && msg.wParam.0 == TIMER.get() {
            on_timeout();
        }
    }

    on_timeout();
    let _ = unsafe { UnhookWindowsHookEx(hook) };
}

fn start_timer() {
    TIMER.set(unsafe { SetTimer(None, 0, WINDOW_MS, None) });
}

fn stop_timer() {
    let id = TIMER.replace(0);
    if id != 0 {
        let _ = unsafe { KillTimer(None, id) };
    }
}

/// The 300 ms window after a first Ctrl+F ran out (or the hook is stopping): give the app its Ctrl+F.
fn on_timeout() {
    stop_timer();
    if let Action::Replay { .. } = MACHINE.with_borrow_mut(|m| m.on(Event::Timeout, false)) {
        replay(None);
    }
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let key = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if let Some(result) = handle(wparam, key) {
            return result;
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// `None` passes the key on. Must stay fast: Windows drops a hook that is slow to answer.
fn handle(wparam: WPARAM, key: &KBDLLHOOKSTRUCT) -> Option<LRESULT> {
    // fixit's replay and other tools' keys (Chord's included) are never held back.
    if key.flags.0 & LLKHF_INJECTED.0 != 0 {
        return None;
    }
    let event = match wparam.0 as u32 {
        WM_KEYDOWN | WM_SYSKEYDOWN => Event::Down(key.vkCode),
        WM_KEYUP | WM_SYSKEYUP => Event::Up(key.vkCode),
        _ => return None,
    };
    let ctrl_only = held(VK_CONTROL) && !OTHER_MODIFIERS.iter().any(|&vk| held(vk));
    let tray = HWND(TRAY.load(Ordering::Acquire) as *mut _);

    MACHINE.with_borrow_mut(|machine| {
        if event == Event::Down(VK_F) && ctrl_only && machine.is_idle() && popup_unavailable() {
            return None;
        }
        match machine.on(event, ctrl_only) {
            Action::Pass => None,
            Action::Swallow => Some(LRESULT(1)),
            Action::Arm => {
                start_timer();
                Some(LRESULT(1))
            }
            Action::Trigger => {
                stop_timer();
                let _ = unsafe { PostMessageW(tray, WM_APP_POPUP, WPARAM(0), LPARAM(0)) };
                Some(LRESULT(1))
            }
            Action::Replay { reinject } => {
                stop_timer();
                replay(reinject.then_some(key));
                Some(LRESULT(1))
            }
        }
    })
}

/// Checked only on a Ctrl+F that would arm, so ordinary typing never pays for `OpenProcess`.
/// An app fixit cannot open (elevated, say) is left alone too: input injected into it is dropped,
/// so a held-back Ctrl+F could never be given back.
fn popup_unavailable() -> bool {
    BUSY.load(Ordering::Acquire) || rewrite::foreground_exe().is_none_or(|exe| guard::blocked(&exe))
}

fn held(vk: i32) -> bool {
    (unsafe { GetAsyncKeyState(vk) }) < 0
}

/// Sends the held-back F press, then `current` (the swallowed key that ended the wait) so the
/// app sees keys in their real order. After a timeout with Ctrl already up, wraps F in Ctrl.
fn replay(current: Option<&KBDLLHOOKSTRUCT>) {
    let key = |vk: u16, scan: Option<u16>, up: bool, extended: bool| {
        let mut flags = KEYBD_EVENT_FLAGS(0);
        if up {
            flags |= KEYEVENTF_KEYUP;
        }
        if extended {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        let scan = scan.unwrap_or_else(|| unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16);
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: TAG } },
        }
    };
    let wrap_ctrl = current.is_none() && !held(VK_CONTROL);
    let mut inputs = Vec::with_capacity(5);
    if wrap_ctrl {
        inputs.push(key(VK_CONTROL as u16, None, false, false));
    }
    inputs.push(key(VK_F as u16, None, false, false));
    inputs.push(key(VK_F as u16, None, true, false));
    if wrap_ctrl {
        inputs.push(key(VK_CONTROL as u16, None, true, false));
    }
    if let Some(current) = current {
        let up = current.flags.0 & LLKHF_UP.0 != 0;
        let extended = current.flags.0 & LLKHF_EXTENDED.0 != 0;
        inputs.push(key(current.vkCode as u16, Some(current.scanCode as u16), up, extended));
    }
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}

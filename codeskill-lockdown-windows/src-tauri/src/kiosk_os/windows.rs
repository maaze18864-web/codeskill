use std::sync::Mutex;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, PostThreadMessageW, SetWindowsHookExW,
    TranslateMessage, UnhookWindowsHookEx, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYDOWN,
    WM_QUIT, WM_SYSKEYDOWN,
};
use windows::Win32::Foundation::{HINSTANCE, HWND};
use windows::Win32::System::StationsAndDesktops::{
    CreateDesktopW, SwitchDesktop, CloseDesktop, HDESK, OpenInputDesktop,
    DESKTOP_CONTROL_FLAGS, DESKTOP_CREATEWINDOW, DESKTOP_SWITCHDESKTOP, DESKTOP_WRITEOBJECTS,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use super::{KIOSK_ACTIVE, log_diagnostic_entry};

const VK_LWIN: u32 = 0x5B;
const VK_RWIN: u32 = 0x5C;
const VK_APPS: u32 = 0x5D;
const VK_SNAPSHOT: u32 = 0x2C;
const VK_TAB: u32 = 0x09;
const VK_ESCAPE: u32 = 0x1B;
const VK_SPACE: u32 = 0x20;
const VK_LEFT: u32 = 0x25;
const VK_RIGHT: u32 = 0x27;
const VK_F1: u32 = 0x70;
const VK_F10: u32 = 0x79;
const VK_F12: u32 = 0x7B;
const LLKHF_ALTDOWN: u32 = 0x20;

static HOOK_THREAD_ID: AtomicU32 = AtomicU32::new(0);
static ISOLATED_DESKTOP: Mutex<Option<isize>> = Mutex::new(None);
static PREV_DESKTOP: Mutex<Option<isize>> = Mutex::new(None);
static EXPLORER_WATCHER_STOP: AtomicBool = AtomicBool::new(false);
static CLIPBOARD_GUARD_STOP: AtomicBool = AtomicBool::new(false);
static CLIPBOARD_GUARD_RUNNING: AtomicBool = AtomicBool::new(false);
static EXPECTED_CLIPBOARD_SEQ: AtomicU32 = AtomicU32::new(0);
static LOCAL_COPY_DEADLINE_MS: AtomicU64 = AtomicU64::new(0);

fn now_epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

unsafe extern "system" fn low_level_keyboard_proc(
    n_code: i32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    if !KIOSK_ACTIVE.load(Ordering::SeqCst) {
        return CallNextHookEx(None, n_code, w_param, l_param);
    }

    if n_code >= 0 {
        let msg = w_param.0 as u32;
        if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
            let kbd = *(l_param.0 as *const KBDLLHOOKSTRUCT);
            let vk = kbd.vkCode;
            let is_alt = (kbd.flags.0 & LLKHF_ALTDOWN) != 0;
            use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
            let is_ctrl = (GetAsyncKeyState(0x11) as u16 & 0x8000) != 0;
            let is_shift = (GetAsyncKeyState(0x10) as u16 & 0x8000) != 0;
            let is_win = (GetAsyncKeyState(0x5B) as u16 & 0x8000) != 0 || (GetAsyncKeyState(0x5C) as u16 & 0x8000) != 0;

            // 1. Block Escape, Windows keys, Apps/context-menu key, and PrintScreen
            if vk == VK_ESCAPE
                || vk == VK_LWIN
                || vk == VK_RWIN
                || vk == VK_APPS
                || vk == VK_SNAPSHOT
                || is_win
            {
                return LRESULT(1);
            }

            // 2. Block Function keys (F1..F12, including Alt+F4, Shift+F10, F11, F12)
            if (VK_F1..=VK_F12).contains(&vk) {
                return LRESULT(1);
            }

            // 3. Block Alt combinations (Alt+Tab, Alt+Esc, Alt+Space, Alt+Left/Right)
            if is_alt
                && (vk == VK_TAB
                    || vk == VK_ESCAPE
                    || vk == VK_SPACE
                    || vk == VK_LEFT
                    || vk == VK_RIGHT)
            {
                return LRESULT(1);
            }

            // 4. Block Shift+F10 (already covered above) and Ctrl browser/system shortcuts.
            // Ctrl+C / Ctrl+V / Ctrl+X (without Shift) are passed to WebView2 so
            // SafeExamBrowser.tsx can allow them inside the code editor and block them outside.
            if is_ctrl {
                if vk == VK_ESCAPE || vk == VK_TAB {
                    return LRESULT(1);
                }
                if is_shift && matches!(vk, 0x43 | 0x49 | 0x4A | 0x4B | 0x4E | 0x54) {
                    // Ctrl+Shift+C/I/J/K/N/T (DevTools, private window, reopen tab)
                    return LRESULT(1);
                }
                if matches!(vk, 0x47 | 0x48 | 0x4A | 0x4C | 0x4E | 0x4F | 0x50 | 0x52 | 0x53 | 0x54 | 0x55 | 0x57) {
                    // Ctrl+G/H/J/L/N/O/P/R/S/T/U/W
                    return LRESULT(1);
                }
            }
        }
    }
    CallNextHookEx(None, n_code, w_param, l_param)
}

pub fn install_keyboard_hook() -> Result<(), String> {
    remove_keyboard_hook();
    let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
    std::thread::spawn(move || unsafe {
        let tid = GetCurrentThreadId();
        let hook = match SetWindowsHookExW(
            WH_KEYBOARD_LL,
            Some(low_level_keyboard_proc),
            HINSTANCE::default(),
            0,
        ) {
            Ok(h) => h,
            Err(e) => {
                let _ = tx.send(Err(format!("Failed to set WH_KEYBOARD_LL hook: {e}")));
                return;
            }
        };

        HOOK_THREAD_ID.store(tid, Ordering::SeqCst);
        let _ = tx.send(Ok(()));

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = UnhookWindowsHookEx(hook);
        HOOK_THREAD_ID.store(0, Ordering::SeqCst);
    });

    rx.recv()
        .map_err(|_| "Keyboard hook thread exited unexpectedly".to_string())??;
    prevent_display_sleep();
    set_registry_policies(true);
    Ok(())
}

pub fn remove_keyboard_hook() {
    allow_display_sleep();
    stop_clipboard_guard();
    set_registry_policies(false);
    let tid = HOOK_THREAD_ID.swap(0, Ordering::SeqCst);
    if tid != 0 {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

pub fn prevent_display_sleep() {
    use windows::Win32::System::Power::{
        SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
    };
    unsafe {
        let _ = SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED);
    }
}

pub fn allow_display_sleep() {
    use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS};
    unsafe {
        let _ = SetThreadExecutionState(ES_CONTINUOUS);
    }
}

pub fn clear_clipboard() {
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardSequenceNumber, OpenClipboard,
    };
    unsafe {
        if OpenClipboard(HWND::default()).is_ok() {
            let _ = EmptyClipboard();
            let _ = CloseClipboard();
        }
        EXPECTED_CLIPBOARD_SEQ.store(GetClipboardSequenceNumber(), Ordering::SeqCst);
    }
}

pub fn authorize_local_clipboard_copy() {
    use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
    LOCAL_COPY_DEADLINE_MS.store(now_epoch_ms().saturating_add(1500), Ordering::SeqCst);
    unsafe {
        EXPECTED_CLIPBOARD_SEQ.store(GetClipboardSequenceNumber(), Ordering::SeqCst);
    }
}

pub fn start_clipboard_guard(app: tauri::AppHandle) {
    use tauri::Emitter;
    use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;

    clear_clipboard();
    CLIPBOARD_GUARD_STOP.store(false, Ordering::SeqCst);
    if CLIPBOARD_GUARD_RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }

    std::thread::spawn(move || {
        let mut last_violation_ms: u64 = 0;
        while !CLIPBOARD_GUARD_STOP.load(Ordering::SeqCst) {
            let seq = unsafe { GetClipboardSequenceNumber() };
            let expected = EXPECTED_CLIPBOARD_SEQ.load(Ordering::SeqCst);
            if seq != expected {
                let now = now_epoch_ms();
                if now <= LOCAL_COPY_DEADLINE_MS.load(Ordering::SeqCst) {
                    EXPECTED_CLIPBOARD_SEQ.store(seq, Ordering::SeqCst);
                } else {
                    clear_clipboard();
                    if now.saturating_sub(last_violation_ms) > 2000 {
                        last_violation_ms = now;
                        log_diagnostic_entry("WARN", "SECURITY", "External clipboard activity blocked and cleared");
                        let _ = app.emit(
                            "lockdown:violation",
                            serde_json::json!({
                                "type": "clipboard_tamper",
                                "message": "External clipboard changes are blocked during the exam."
                            }),
                        );
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        CLIPBOARD_GUARD_RUNNING.store(false, Ordering::SeqCst);
    });
}

pub fn stop_clipboard_guard() {
    CLIPBOARD_GUARD_STOP.store(true, Ordering::SeqCst);
}

pub fn set_registry_policies(enable: bool) {
    use windows::Win32::System::Registry::{
        RegCreateKeyExW, RegSetValueExW, RegCloseKey, HKEY, HKEY_CURRENT_USER,
        REG_DWORD, REG_OPTION_NON_VOLATILE, KEY_WRITE,
    };
    unsafe {
        let mut key = HKEY::default();
        let subkey = windows::core::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\System");
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey,
            0,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut key,
            None,
        ).is_ok() {
            let val: u32 = if enable { 1 } else { 0 };
            let val_bytes = val.to_ne_bytes();
            let _ = RegSetValueExW(key, windows::core::w!("DisableTaskMgr"), 0, REG_DWORD, Some(&val_bytes));
            let _ = RegSetValueExW(key, windows::core::w!("DisableLockWorkstation"), 0, REG_DWORD, Some(&val_bytes));
            let _ = RegSetValueExW(key, windows::core::w!("HideFastUserSwitching"), 0, REG_DWORD, Some(&val_bytes));
            let _ = RegCloseKey(key);
        }
    }
}

pub fn enable_isolated_desktop() -> Result<(), String> {
    unsafe {
        let prev_desk = OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_SWITCHDESKTOP);
        if let Ok(d) = prev_desk {
            if let Ok(mut lock) = PREV_DESKTOP.lock() {
                *lock = Some(d.0 as isize);
            }
        }

        let desktop_name = windows::core::w!("CodeSkillLockdownDesktop");
        let new_desk = CreateDesktopW(
            desktop_name,
            None,
            None,
            DESKTOP_CONTROL_FLAGS(0),
            DESKTOP_CREATEWINDOW.0 | DESKTOP_SWITCHDESKTOP.0 | DESKTOP_WRITEOBJECTS.0,
            None,
        ).map_err(|e| format!("CreateDesktopW failed: {}", e))?;

        let _ = SwitchDesktop(new_desk);
        if let Ok(mut lock) = ISOLATED_DESKTOP.lock() {
            *lock = Some(new_desk.0 as isize);
        }
        Ok(())
    }
}

pub fn disable_isolated_desktop() {
    unsafe {
        if let Ok(mut lock) = PREV_DESKTOP.lock() {
            if let Some(prev_val) = lock.take() {
                let prev = HDESK(prev_val as *mut core::ffi::c_void);
                let _ = SwitchDesktop(prev);
                let _ = CloseDesktop(prev);
            }
        }
        if let Ok(mut lock) = ISOLATED_DESKTOP.lock() {
            if let Some(desk_val) = lock.take() {
                let desk = HDESK(desk_val as *mut core::ffi::c_void);
                let _ = CloseDesktop(desk);
            }
        }
    }
}

pub fn enable_shell_locked_mode() -> Result<(), String> {
    let _ = std::process::Command::new("taskkill")
        .args(["/F", "/IM", "explorer.exe"])
        .output();

    EXPLORER_WATCHER_STOP.store(false, Ordering::SeqCst);
    std::thread::spawn(|| {
        while !EXPLORER_WATCHER_STOP.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(500));
            let mut sys = sysinfo::System::new();
            sys.refresh_processes(sysinfo::ProcessesToUpdate::All);
            for (_pid, proc) in sys.processes() {
                if proc.name().to_string_lossy().to_lowercase() == "explorer.exe" {
                    let _ = std::process::Command::new("taskkill")
                        .args(["/F", "/IM", "explorer.exe"])
                        .output();
                }
            }
        }
    });
    Ok(())
}

pub fn disable_shell_locked_mode() {
    EXPLORER_WATCHER_STOP.store(true, Ordering::SeqCst);
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start explorer.exe"])
        .spawn();
}

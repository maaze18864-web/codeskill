use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, PeekMessageW, PostThreadMessageW,
    SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, KBDLLHOOKSTRUCT, MSG, PM_NOREMOVE,
    WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use super::{is_exam_window_locked, is_kiosk_active, log_diagnostic_entry};

const VK_TAB: u32 = 0x09;
const VK_SHIFT: u32 = 0x10;
const VK_CONTROL: u32 = 0x11;
const VK_MENU: u32 = 0x12;
const VK_ESCAPE: u32 = 0x1B;
const VK_PRIOR: u32 = 0x21;
const VK_NEXT: u32 = 0x22;
const VK_SPACE: u32 = 0x20;
const VK_LEFT: u32 = 0x25;
const VK_RIGHT: u32 = 0x27;
const VK_SNAPSHOT: u32 = 0x2C;
const VK_LWIN: u32 = 0x5B;
const VK_RWIN: u32 = 0x5C;
const VK_APPS: u32 = 0x5D;
const VK_F4: u32 = 0x73;
const VK_F10: u32 = 0x79;
const VK_F11: u32 = 0x7A;
const VK_F12: u32 = 0x7B;
const VK_LSHIFT: u32 = 0xA0;
const VK_RSHIFT: u32 = 0xA1;
const VK_LCONTROL: u32 = 0xA2;
const VK_RCONTROL: u32 = 0xA3;
const VK_LMENU: u32 = 0xA4;
const VK_RMENU: u32 = 0xA5;
const LLKHF_ALTDOWN: u32 = 0x20;
// Lock-free modifier state for WH_KEYBOARD_LL (zero I/O, zero mutexes, zero GetAsyncKeyState).
static CTRL_DOWN: AtomicBool = AtomicBool::new(false);
static ALT_DOWN: AtomicBool = AtomicBool::new(false);
static SHIFT_DOWN: AtomicBool = AtomicBool::new(false);
static WIN_DOWN: AtomicBool = AtomicBool::new(false);

static KEYBOARD_HOOK: Mutex<Option<(u32, std::thread::JoinHandle<()>)>> = Mutex::new(None);
type ClipboardGuard = (std::sync::mpsc::Sender<()>, std::thread::JoinHandle<()>);
static CLIPBOARD_GUARD: Mutex<Option<ClipboardGuard>> = Mutex::new(None);
static EXPECTED_CLIPBOARD_SEQ: AtomicU32 = AtomicU32::new(0);
static LOCAL_COPY_DEADLINE_MS: AtomicU64 = AtomicU64::new(0);

// The subclass is registered and removed on the exam window's UI thread.
type WindowSubclass = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM, usize, usize) -> LRESULT;
const EXAM_WINDOW_SUBCLASS: usize = 1;
static WINDOW_GUARD_INSTALLED: AtomicBool = AtomicBool::new(false);
static LAST_FOCUS_RESTORE: Mutex<Option<std::time::Instant>> = Mutex::new(None);

#[link(name = "comctl32")]
extern "system" {
    fn SetWindowSubclass(
        hwnd: HWND,
        proc: WindowSubclass,
        id: usize,
        data: usize,
    ) -> windows::Win32::Foundation::BOOL;
    fn RemoveWindowSubclass(
        hwnd: HWND,
        proc: WindowSubclass,
        id: usize,
    ) -> windows::Win32::Foundation::BOOL;
    fn DefSubclassProc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT;
}

fn blocks_window_command(message: u32, wparam: WPARAM) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        SC_CLOSE, SC_KEYMENU, SC_MAXIMIZE, SC_MINIMIZE, SC_MOUSEMENU, SC_MOVE, SC_RESTORE, SC_SIZE,
        WM_SYSCOMMAND,
    };
    message == WM_SYSCOMMAND
        && matches!(
            (wparam.0 & 0xfff0) as u32,
            SC_CLOSE
                | SC_KEYMENU
                | SC_MAXIMIZE
                | SC_MINIMIZE
                | SC_MOUSEMENU
                | SC_MOVE
                | SC_RESTORE
                | SC_SIZE
        )
}

unsafe extern "system" fn exam_window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _data: usize,
) -> LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::WM_NCDESTROY;
    if message == WM_NCDESTROY {
        let _ = RemoveWindowSubclass(hwnd, exam_window_proc, id);
        WINDOW_GUARD_INSTALLED.store(false, Ordering::Release);
    } else if is_exam_window_locked() && blocks_window_command(message, wparam) {
        // Leave the preparation window dismissible before the attempt begins.
        use windows::Win32::UI::WindowsAndMessaging::SC_CLOSE;
        if is_kiosk_active() || (wparam.0 & 0xfff0) as u32 != SC_CLOSE {
            return LRESULT(0);
        }
    }
    DefSubclassProc(hwnd, message, wparam, lparam)
}

pub(crate) fn install_window_guard(hwnd: isize) {
    let installed = unsafe {
        SetWindowSubclass(HWND(hwnd as _), exam_window_proc, EXAM_WINDOW_SUBCLASS, 0).as_bool()
    };
    WINDOW_GUARD_INSTALLED.store(installed, Ordering::Release);
}

pub(crate) fn window_guard_installed() -> bool {
    WINDOW_GUARD_INSTALLED.load(Ordering::Acquire)
}

pub(crate) fn allow_focus_restore() -> bool {
    let Ok(mut previous) = LAST_FOCUS_RESTORE.lock() else {
        return false;
    };
    let now = std::time::Instant::now();
    if previous.is_some_and(|time| now.duration_since(time) < std::time::Duration::from_millis(750))
    {
        return false;
    }
    *previous = Some(now);
    true
}

fn now_epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub(crate) fn reset_modifier_state() {
    CTRL_DOWN.store(false, Ordering::SeqCst);
    ALT_DOWN.store(false, Ordering::SeqCst);
    SHIFT_DOWN.store(false, Ordering::SeqCst);
    WIN_DOWN.store(false, Ordering::SeqCst);
}

#[inline]
pub(crate) fn should_block_key_event(
    vk: u32,
    is_ctrl: bool,
    is_alt: bool,
    is_shift: bool,
    is_win: bool,
) -> bool {
    if matches!(
        vk,
        VK_LWIN | VK_RWIN | VK_APPS | VK_SNAPSHOT | VK_F11 | VK_F12
    ) || is_win
    {
        return true;
    }
    if (is_alt
        && matches!(
            vk,
            VK_TAB | VK_ESCAPE | VK_SPACE | VK_F4 | VK_LEFT | VK_RIGHT
        ))
        || (is_shift && vk == VK_F10)
    {
        return true;
    }
    // Bare Escape stays available to dismiss editor widgets. Native fullscreen
    // is controlled by the window guard and cannot be toggled by Escape.
    if is_ctrl && !is_alt {
        return matches!(vk, VK_ESCAPE | VK_TAB | VK_PRIOR | VK_NEXT | VK_F4 | 0x31..=0x39 | 0x61..=0x69 | 0x4C | 0x4E | 0x4F | 0x50 | 0x52 | 0x54 | 0x55 | 0x57)
            || (is_shift && matches!(vk, 0x43 | 0x49 | 0x4A));
    }

    false
}

unsafe extern "system" fn low_level_keyboard_proc(
    n_code: i32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    if !is_exam_window_locked() {
        return CallNextHookEx(None, n_code, w_param, l_param);
    }

    if n_code >= 0 {
        let msg = w_param.0 as u32;
        let is_keydown = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let is_keyup = msg == WM_KEYUP || msg == WM_SYSKEYUP;

        if is_keydown || is_keyup {
            let kbd = *(l_param.0 as *const KBDLLHOOKSTRUCT);
            let vk = kbd.vkCode;

            match vk {
                VK_CONTROL | VK_LCONTROL | VK_RCONTROL => {
                    CTRL_DOWN.store(is_keydown, Ordering::Relaxed);
                }
                VK_MENU | VK_LMENU | VK_RMENU => {
                    ALT_DOWN.store(is_keydown, Ordering::Relaxed);
                }
                VK_SHIFT | VK_LSHIFT | VK_RSHIFT => {
                    SHIFT_DOWN.store(is_keydown, Ordering::Relaxed);
                }
                VK_LWIN | VK_RWIN => {
                    WIN_DOWN.store(is_keydown, Ordering::Relaxed);
                }
                _ => {}
            }

            let is_ctrl = CTRL_DOWN.load(Ordering::Relaxed);
            let is_alt = ALT_DOWN.load(Ordering::Relaxed) || (kbd.flags.0 & LLKHF_ALTDOWN) != 0;
            let is_shift = SHIFT_DOWN.load(Ordering::Relaxed);
            let is_win = WIN_DOWN.load(Ordering::Relaxed);

            if should_block_exam_shortcut(vk, is_ctrl, is_alt, is_shift, is_win, is_kiosk_active())
            {
                // Block both KEYDOWN and KEYUP to prevent Start menu / OS shell triggers on release.
                return LRESULT(1);
            }
        }
    }
    CallNextHookEx(None, n_code, w_param, l_param)
}

fn should_block_exam_shortcut(
    vk: u32,
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
    active: bool,
) -> bool {
    if !active && alt && vk == VK_F4 && !win {
        return false;
    }
    should_block_key_event(vk, ctrl, alt, shift, win)
}

pub(crate) fn block_webview_accelerator(vk: u32) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState;

    if !is_exam_window_locked() {
        return false;
    }

    // WebView2 delivers this callback on the window thread, where queued
    // modifier state can be queried independently of the desktop hook.
    let down = |key: u32| unsafe { GetKeyState(key as i32) < 0 };
    should_block_exam_shortcut(
        vk,
        down(VK_CONTROL),
        down(VK_MENU),
        down(VK_SHIFT),
        down(VK_LWIN) || down(VK_RWIN),
        is_kiosk_active(),
    )
}

pub fn install_keyboard_hook() -> Result<(), String> {
    let mut worker = KEYBOARD_HOOK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if worker
        .as_ref()
        .is_some_and(|(_, thread)| !thread.is_finished())
    {
        return Ok(());
    }
    if let Some((_, thread)) = worker.take() {
        let _ = thread.join();
    }
    reset_modifier_state();
    let (tx, rx) = std::sync::mpsc::channel();
    let thread = std::thread::spawn(move || unsafe {
        let mut msg = MSG::default();
        let _ = PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_NOREMOVE);
        let hook = match SetWindowsHookExW(
            WH_KEYBOARD_LL,
            Some(low_level_keyboard_proc),
            HINSTANCE::default(),
            0,
        ) {
            Ok(hook) => hook,
            Err(error) => {
                let _ = tx.send(Err(format!(
                    "Could not install the assessment keyboard hook: {error}"
                )));
                return;
            }
        };
        if tx.send(Ok(GetCurrentThreadId())).is_ok() {
            prevent_display_sleep();
            while GetMessageW(&mut msg, HWND::default(), 0, 0).0 > 0 {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            allow_display_sleep();
        }
        let _ = UnhookWindowsHookEx(hook);
    });
    match rx.recv() {
        Ok(Ok(id)) => {
            *worker = Some((id, thread));
            Ok(())
        }
        Ok(Err(error)) => {
            let _ = thread.join();
            Err(error)
        }
        Err(_) => {
            let _ = thread.join();
            Err("Keyboard hook thread exited unexpectedly".to_string())
        }
    }
}

pub fn remove_keyboard_hook() {
    stop_clipboard_guard();
    let mut worker = KEYBOARD_HOOK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if let Some((id, thread)) = worker.take() {
        let posted = unsafe { PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if posted.is_ok() || thread.is_finished() {
            let _ = thread.join();
        } else {
            *worker = Some((id, thread));
        }
    }
    reset_modifier_state();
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
    let mut guard = CLIPBOARD_GUARD
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if guard.is_some() {
        return;
    }
    let (stop, stopped) = std::sync::mpsc::channel();
    let thread = std::thread::spawn(move || {
        let mut last_violation_ms: u64 = 0;
        while matches!(
            stopped.recv_timeout(std::time::Duration::from_millis(300)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        ) {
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
                        log_diagnostic_entry(
                            "WARN",
                            "SECURITY",
                            "External clipboard activity blocked and cleared",
                        );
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
        }
    });
    *guard = Some((stop, thread));
}

pub fn stop_clipboard_guard() {
    let mut guard = CLIPBOARD_GUARD
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if let Some((stop, thread)) = guard.take() {
        let _ = stop.send(());
        let _ = thread.join();
    }
}

// ---------------------------------------------------------------------------
// HKCU Policy Snapshot, Enforcement & Crash Recovery
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RegistryBackupEntry {
    pub subkey: String,
    pub value_name: String,
    pub original_value: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RegistryBackup {
    pub dirty: bool,
    pub timestamp_ms: u64,
    pub entries: Vec<RegistryBackupEntry>,
}

struct HkcuPolicySpec {
    subkey: &'static str,
    value_name: &'static str,
    lockdown_value: u32,
    clean_default: u32,
}

const HKCU_POLICY_SPECS: &[HkcuPolicySpec] = &[
    HkcuPolicySpec {
        subkey: "Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\System",
        value_name: "DisableTaskMgr",
        lockdown_value: 1,
        clean_default: 0,
    },
    HkcuPolicySpec {
        subkey: "Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\System",
        value_name: "DisableLockWorkstation",
        lockdown_value: 1,
        clean_default: 0,
    },
    HkcuPolicySpec {
        subkey: "Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\System",
        value_name: "DisableChangePassword",
        lockdown_value: 1,
        clean_default: 0,
    },
    HkcuPolicySpec {
        subkey: "Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\System",
        value_name: "HideFastUserSwitching",
        lockdown_value: 1,
        clean_default: 0,
    },
    HkcuPolicySpec {
        subkey: "Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\Explorer",
        value_name: "NoLogoff",
        lockdown_value: 1,
        clean_default: 0,
    },
    HkcuPolicySpec {
        subkey: "Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\Explorer",
        value_name: "NoClose",
        lockdown_value: 1,
        clean_default: 0,
    },
    HkcuPolicySpec {
        subkey: "Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\Explorer",
        value_name: "NoWinKeys",
        lockdown_value: 1,
        clean_default: 0,
    },
    HkcuPolicySpec {
        subkey: "Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR",
        value_name: "AppCaptureEnabled",
        lockdown_value: 0,
        clean_default: 1,
    },
];

pub fn registry_backup_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("CodeSkillLockDown").join("registry_backup.json")
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn read_hkcu_dword(subkey: &str, value_name: &str) -> Option<u32> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
        REG_VALUE_TYPE,
    };

    let subkey_w = to_wide_null(subkey);
    let value_w = to_wide_null(value_name);
    let mut key = HKEY::default();
    if RegOpenKeyExW(
        HKEY_CURRENT_USER,
        PCWSTR(subkey_w.as_ptr()),
        0,
        KEY_READ,
        &mut key,
    )
    .is_err()
    {
        return None;
    }

    let mut data: u32 = 0;
    let mut data_len: u32 = std::mem::size_of::<u32>() as u32;
    let mut reg_type = REG_VALUE_TYPE::default();
    let res = RegQueryValueExW(
        key,
        PCWSTR(value_w.as_ptr()),
        None,
        Some(&mut reg_type),
        Some((&mut data as *mut u32).cast::<u8>()),
        Some(&mut data_len),
    );
    let _ = RegCloseKey(key);

    if res.is_ok() && reg_type == REG_DWORD && data_len == 4 {
        Some(data)
    } else {
        None
    }
}

unsafe fn write_hkcu_dword(subkey: &str, value_name: &str, val: u32) {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE,
        REG_DWORD, REG_OPTION_NON_VOLATILE,
    };

    let subkey_w = to_wide_null(subkey);
    let value_w = to_wide_null(value_name);
    let mut key = HKEY::default();
    if RegCreateKeyExW(
        HKEY_CURRENT_USER,
        PCWSTR(subkey_w.as_ptr()),
        0,
        None,
        REG_OPTION_NON_VOLATILE,
        KEY_WRITE,
        None,
        &mut key,
        None,
    )
    .is_ok()
    {
        let bytes = val.to_ne_bytes();
        let _ = RegSetValueExW(key, PCWSTR(value_w.as_ptr()), 0, REG_DWORD, Some(&bytes));
        let _ = RegCloseKey(key);
    }
}

unsafe fn delete_hkcu_value(subkey: &str, value_name: &str) {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE,
    };

    let subkey_w = to_wide_null(subkey);
    let value_w = to_wide_null(value_name);
    let mut key = HKEY::default();
    if RegOpenKeyExW(
        HKEY_CURRENT_USER,
        PCWSTR(subkey_w.as_ptr()),
        0,
        KEY_WRITE,
        &mut key,
    )
    .is_ok()
    {
        let _ = RegDeleteValueW(key, PCWSTR(value_w.as_ptr()));
        let _ = RegCloseKey(key);
    }
}

fn save_registry_backup_atomic(path: &PathBuf, backup: &RegistryBackup) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(backup) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }
}

pub fn set_registry_policies(enable: bool) {
    let backup_path = registry_backup_path();

    if enable {
        // Only snapshot if we don't already have an active dirty backup (prevents overwriting
        // pre-exam state with locked-down values after an unclean crash).
        let already_dirty = std::fs::read_to_string(&backup_path)
            .ok()
            .and_then(|s| serde_json::from_str::<RegistryBackup>(&s).ok())
            .is_some_and(|b| b.dirty);

        if !already_dirty {
            let entries = unsafe {
                HKCU_POLICY_SPECS
                    .iter()
                    .map(|spec| RegistryBackupEntry {
                        subkey: spec.subkey.to_string(),
                        value_name: spec.value_name.to_string(),
                        original_value: read_hkcu_dword(spec.subkey, spec.value_name),
                    })
                    .collect()
            };
            let backup = RegistryBackup {
                dirty: true,
                timestamp_ms: now_epoch_ms(),
                entries,
            };
            save_registry_backup_atomic(&backup_path, &backup);
        }

        unsafe {
            for spec in HKCU_POLICY_SPECS {
                write_hkcu_dword(spec.subkey, spec.value_name, spec.lockdown_value);
            }
        }
    } else {
        if let Ok(raw) = std::fs::read_to_string(&backup_path) {
            if let Ok(backup) = serde_json::from_str::<RegistryBackup>(&raw) {
                unsafe {
                    for entry in &backup.entries {
                        match entry.original_value {
                            Some(val) => write_hkcu_dword(&entry.subkey, &entry.value_name, val),
                            None => delete_hkcu_value(&entry.subkey, &entry.value_name),
                        }
                    }
                }
                let _ = std::fs::remove_file(&backup_path);
                return;
            }
        }

        // Fallback to clean defaults if backup is absent or unreadable.
        unsafe {
            for spec in HKCU_POLICY_SPECS {
                write_hkcu_dword(spec.subkey, spec.value_name, spec.clean_default);
            }
        }
        let _ = std::fs::remove_file(&backup_path);
    }
}

pub fn recover_dirty_registry_policies() {
    let backup_path = registry_backup_path();
    if let Ok(raw) = std::fs::read_to_string(&backup_path) {
        if let Ok(backup) = serde_json::from_str::<RegistryBackup>(&raw) {
            if backup.dirty {
                log_diagnostic_entry(
                    "WARN",
                    "CRASH_RECOVERY",
                    "Found dirty HKCU registry_backup.json from previous abrupt exit; restoring original policies.",
                );
                set_registry_policies(false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_should_block_key_event_blocks_system_and_browser_shortcuts() {
        let shortcuts = [
            (VK_TAB, false, true, false, false),
            (VK_TAB, false, true, true, false),
            (VK_LWIN, false, false, false, false),
            (VK_RWIN, false, false, false, false),
            (VK_ESCAPE, true, false, false, false),
            (VK_TAB, false, false, false, true),
            (0x44, false, false, false, true),
            (0x4D, false, false, false, true),
            (0x4D, false, false, true, true),
            (0x45, false, false, false, true),
            (0x52, false, false, false, true),
            (0x4C, false, false, false, true),
            (0x49, false, false, false, true),
            (0x41, false, false, false, true),
            (0x53, false, false, false, true),
            (0x58, false, false, false, true),
            (0x44, true, false, false, true),
            (VK_LEFT, true, false, false, true),
            (VK_RIGHT, true, false, false, true),
            (VK_TAB, true, false, false, false),
            (VK_TAB, true, false, true, false),
            (0x54, true, false, false, false),
            (0x4E, true, false, false, false),
            (0x57, true, false, false, false),
            (VK_F4, false, true, false, false),
            (VK_SPACE, false, true, false, false),
            (VK_F11, false, false, false, false),
            (VK_F12, false, false, false, false),
            (0x49, true, false, true, false),
        ];
        for (key, ctrl, alt, shift, win) in shortcuts {
            assert!(
                should_block_key_event(key, ctrl, alt, shift, win),
                "{key:#x}, ctrl={ctrl}, alt={alt}, shift={shift}, win={win}"
            );
        }
    }

    #[test]
    fn test_should_block_key_event_allows_editor_copy_paste_and_typing() {
        assert!(!should_block_key_event(0x43, true, false, false, false)); // Ctrl+C
        assert!(!should_block_key_event(0x56, true, false, false, false)); // Ctrl+V
        assert!(!should_block_key_event(0x58, true, false, false, false)); // Ctrl+X
        assert!(!should_block_key_event(
            VK_ESCAPE, false, false, false, false
        ));
        assert!(!should_block_key_event(0x41, false, false, false, false)); // 'A'
    }

    #[test]
    fn launch_blocks_tab_switching_before_and_during_the_attempt() {
        for active in [false, true] {
            for key in [VK_TAB, VK_PRIOR, VK_NEXT, VK_F4, 0x31, 0x39, 0x61, 0x69] {
                assert!(should_block_exam_shortcut(
                    key, true, false, false, false, active
                ));
            }
            assert!(should_block_exam_shortcut(
                VK_TAB, false, true, true, false, active
            ));
            assert_eq!(
                should_block_exam_shortcut(VK_F4, false, true, false, false, active),
                active
            );
            assert!(!should_block_exam_shortcut(
                VK_TAB, false, false, false, false, active
            ));
        }
    }

    #[test]
    fn blocks_native_window_state_changes_only_on_system_commands() {
        use windows::Win32::UI::WindowsAndMessaging::{
            SC_CLOSE, SC_MAXIMIZE, SC_MINIMIZE, SC_MOVE, SC_RESTORE, SC_SIZE, WM_KEYDOWN,
            WM_SYSCOMMAND,
        };
        for command in [
            SC_CLOSE,
            SC_MAXIMIZE,
            SC_MINIMIZE,
            SC_MOVE,
            SC_RESTORE,
            SC_SIZE,
        ] {
            assert!(blocks_window_command(
                WM_SYSCOMMAND,
                WPARAM(command as usize | 2)
            ));
            assert!(!blocks_window_command(WM_KEYDOWN, WPARAM(command as usize)));
        }
    }

    #[test]
    fn test_registry_backup_roundtrip_serialization() {
        let backup = RegistryBackup {
            dirty: true,
            timestamp_ms: 1700000000000,
            entries: vec![
                RegistryBackupEntry {
                    subkey: "Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\System".into(),
                    value_name: "DisableTaskMgr".into(),
                    original_value: None,
                },
                RegistryBackupEntry {
                    subkey: "Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR".into(),
                    value_name: "AppCaptureEnabled".into(),
                    original_value: Some(1),
                },
            ],
        };
        let json = serde_json::to_string(&backup).unwrap();
        let parsed: RegistryBackup = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, backup);
    }
}

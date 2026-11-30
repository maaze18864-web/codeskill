use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, CreateDesktopW, OpenInputDesktop, SetThreadDesktop, SwitchDesktop,
    DESKTOP_CONTROL_FLAGS, DESKTOP_CREATEWINDOW, DESKTOP_ENUMERATE, DESKTOP_READOBJECTS,
    DESKTOP_SWITCHDESKTOP, DESKTOP_WRITEOBJECTS, HDESK,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, PostThreadMessageW, SetWindowsHookExW,
    TranslateMessage, UnhookWindowsHookEx, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYDOWN,
    WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use super::{log_diagnostic_entry, KIOSK_ACTIVE};

const VK_TAB: u32 = 0x09;
const VK_SHIFT: u32 = 0x10;
const VK_CONTROL: u32 = 0x11;
const VK_MENU: u32 = 0x12;
const VK_ESCAPE: u32 = 0x1B;
const VK_SPACE: u32 = 0x20;
const VK_LEFT: u32 = 0x25;
const VK_RIGHT: u32 = 0x27;
const VK_SNAPSHOT: u32 = 0x2C;
const VK_LWIN: u32 = 0x5B;
const VK_RWIN: u32 = 0x5C;
const VK_APPS: u32 = 0x5D;
const VK_F1: u32 = 0x70;
const VK_F12: u32 = 0x7B;
const VK_LSHIFT: u32 = 0xA0;
const VK_RSHIFT: u32 = 0xA1;
const VK_LCONTROL: u32 = 0xA2;
const VK_RCONTROL: u32 = 0xA3;
const VK_LMENU: u32 = 0xA4;
const VK_RMENU: u32 = 0xA5;
const LLKHF_ALTDOWN: u32 = 0x20;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const SERVICE_PIPE_NAME: &str = r"\\.\pipe\CodeSkillLockDownService";
static SHELL_LOCKED_ACTIVE: AtomicBool = AtomicBool::new(false);

// Lock-free modifier state for WH_KEYBOARD_LL (zero I/O, zero mutexes, zero GetAsyncKeyState).
static CTRL_DOWN: AtomicBool = AtomicBool::new(false);
static ALT_DOWN: AtomicBool = AtomicBool::new(false);
static SHIFT_DOWN: AtomicBool = AtomicBool::new(false);
static WIN_DOWN: AtomicBool = AtomicBool::new(false);

static HOOK_THREAD_ID: AtomicU32 = AtomicU32::new(0);
static ISOLATED_DESKTOP: Mutex<Option<isize>> = Mutex::new(None);
static PREV_DESKTOP: Mutex<Option<isize>> = Mutex::new(None);
static EXPLORER_WATCHER_STOP: AtomicBool = AtomicBool::new(false);
static CLIPBOARD_GUARD_STOP: AtomicBool = AtomicBool::new(false);
static CLIPBOARD_GUARD_RUNNING: AtomicBool = AtomicBool::new(false);
static EXPECTED_CLIPBOARD_SEQ: AtomicU32 = AtomicU32::new(0);
static LOCAL_COPY_DEADLINE_MS: AtomicU64 = AtomicU64::new(0);
static SERVICE_ENGAGED: AtomicBool = AtomicBool::new(false);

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
    // 1. Block Escape, Windows keys, Apps/context-menu key, and PrintScreen
    if vk == VK_ESCAPE
        || vk == VK_LWIN
        || vk == VK_RWIN
        || vk == VK_APPS
        || vk == VK_SNAPSHOT
        || is_win
    {
        return true;
    }

    // 2. Block Function keys (F1..F12, including Alt+F4, Shift+F10, F11, F12)
    if (VK_F1..=VK_F12).contains(&vk) {
        return true;
    }

    // 3. Block Alt combinations (Alt+Tab, Alt+Esc, Alt+Space, Alt+Left/Right)
    if is_alt
        && (vk == VK_TAB
            || vk == VK_ESCAPE
            || vk == VK_SPACE
            || vk == VK_LEFT
            || vk == VK_RIGHT)
    {
        return true;
    }

    // 4. Block Ctrl browser/system shortcuts.
    // Ctrl+C / Ctrl+V / Ctrl+X (without Shift) are passed to WebView2 so
    // SafeExamBrowser.tsx can allow them inside the code editor and block them outside.
    if is_ctrl {
        if vk == VK_ESCAPE || vk == VK_TAB {
            return true;
        }
        if is_shift && matches!(vk, 0x43 | 0x49 | 0x4A | 0x4B | 0x4E | 0x54) {
            // Ctrl+Shift+C/I/J/K/N/T (DevTools, private window, reopen tab)
            return true;
        }
        if matches!(
            vk,
            0x47 | 0x48 | 0x4A | 0x4C | 0x4E | 0x4F | 0x50 | 0x52 | 0x53 | 0x54 | 0x55 | 0x57
        ) {
            // Ctrl+G/H/J/L/N/O/P/R/S/T/U/W
            return true;
        }
    }

    false
}

unsafe extern "system" fn low_level_keyboard_proc(
    n_code: i32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    if !KIOSK_ACTIVE.load(Ordering::Relaxed) {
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

            if should_block_key_event(vk, is_ctrl, is_alt, is_shift, is_win) {
                // Block both KEYDOWN and KEYUP to prevent Start menu / OS shell triggers on release.
                return LRESULT(1);
            }
        }
    }
    CallNextHookEx(None, n_code, w_param, l_param)
}

pub fn install_keyboard_hook() -> Result<(), String> {
    remove_keyboard_hook();
    reset_modifier_state();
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
    let _ = try_service_engage_lockdown();
    Ok(())
}

pub fn remove_keyboard_hook() {
    allow_display_sleep();
    stop_clipboard_guard();
    set_registry_policies(false);
    try_service_release_lockdown();
    reset_modifier_state();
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
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        CLIPBOARD_GUARD_RUNNING.store(false, Ordering::SeqCst);
    });
}

pub fn stop_clipboard_guard() {
    CLIPBOARD_GUARD_STOP.store(true, Ordering::SeqCst);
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
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
        REG_DWORD, REG_VALUE_TYPE,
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

// ---------------------------------------------------------------------------
// Isolated Desktop (CreateDesktopW + SetThreadDesktop)
// ---------------------------------------------------------------------------

pub fn is_isolated_desktop_active() -> bool {
    ISOLATED_DESKTOP
        .lock()
        .map(|g| g.is_some())
        .unwrap_or(false)
}

pub fn bind_thread_to_isolated_desktop() -> Result<(), String> {
    let desk_opt = ISOLATED_DESKTOP
        .lock()
        .map_err(|_| "Failed to lock ISOLATED_DESKTOP".to_string())?;
    if let Some(desk_val) = *desk_opt {
        let desk = HDESK(desk_val as *mut core::ffi::c_void);
        unsafe {
            SetThreadDesktop(desk)
                .map_err(|e| format!("SetThreadDesktop failed on isolated desktop: {e}"))?;
        }
    }
    Ok(())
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
        let access = DESKTOP_READOBJECTS.0
            | DESKTOP_CREATEWINDOW.0
            | DESKTOP_SWITCHDESKTOP.0
            | DESKTOP_WRITEOBJECTS.0
            | DESKTOP_ENUMERATE.0;
        let new_desk = CreateDesktopW(
            desktop_name,
            None,
            None,
            DESKTOP_CONTROL_FLAGS(0),
            access,
            None,
        )
        .map_err(|e| format!("CreateDesktopW failed: {e}"))?;

        if let Err(e) = SetThreadDesktop(new_desk) {
            let _ = CloseDesktop(new_desk);
            if let Ok(mut lock) = PREV_DESKTOP.lock() {
                if let Some(prev_val) = lock.take() {
                    let prev = HDESK(prev_val as *mut core::ffi::c_void);
                    let _ = CloseDesktop(prev);
                }
            }
            return Err(format!(
                "SetThreadDesktop failed (thread already owns windows on default desktop): {e}"
            ));
        }

        if let Err(e) = SwitchDesktop(new_desk) {
            if let Ok(mut lock) = PREV_DESKTOP.lock() {
                if let Some(prev_val) = lock.take() {
                    let prev = HDESK(prev_val as *mut core::ffi::c_void);
                    let _ = SetThreadDesktop(prev);
                    let _ = CloseDesktop(prev);
                }
            }
            let _ = CloseDesktop(new_desk);
            return Err(format!("SwitchDesktop failed: {e}"));
        }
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
                let _ = SetThreadDesktop(prev);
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
    use std::os::windows::process::CommandExt;

    SHELL_LOCKED_ACTIVE.store(true, Ordering::SeqCst);
    let _ = std::process::Command::new("taskkill")
        .args(["/F", "/IM", "explorer.exe"])
        .creation_flags(CREATE_NO_WINDOW)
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
                        .creation_flags(CREATE_NO_WINDOW)
                        .output();
                }
            }
        }
    });
    Ok(())
}

pub fn disable_shell_locked_mode() {
    use std::os::windows::process::CommandExt;

    EXPLORER_WATCHER_STOP.store(true, Ordering::SeqCst);
    if !SHELL_LOCKED_ACTIVE.swap(false, Ordering::SeqCst) {
        return;
    }

    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All);
    let explorer_running = sys
        .processes()
        .values()
        .any(|proc| proc.name().to_string_lossy().eq_ignore_ascii_case("explorer.exe"));
    if !explorer_running {
        let _ = std::process::Command::new("explorer.exe")
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
}

// ---------------------------------------------------------------------------
// Privileged Helper Service IPC Client (Graceful Fallback to HKCU + CreateDesktopW)
// ---------------------------------------------------------------------------

fn send_service_command(payload: &serde_json::Value) -> Result<(), String> {
    let mut pipe = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(SERVICE_PIPE_NAME)
        .map_err(|e| format!("Service pipe unavailable: {e}"))?;

    let mut line = serde_json::to_string(payload).map_err(|e| e.to_string())?;
    line.push('\n');
    pipe.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
    pipe.flush().map_err(|e| e.to_string())?;

    let mut buf = [0u8; 1024];
    let n = pipe.read(&mut buf).map_err(|e| e.to_string())?;
    let resp_str = std::str::from_utf8(&buf[..n]).unwrap_or("");
    let resp: serde_json::Value =
        serde_json::from_str(resp_str.trim()).map_err(|e| e.to_string())?;
    if resp.get("ok").and_then(|v| v.as_bool()) == Some(true) {
        Ok(())
    } else {
        Err(resp
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown service error")
            .to_string())
    }
}

pub fn try_service_engage_lockdown() -> bool {
    let pid = std::process::id();
    let payload = serde_json::json!({
        "cmd": "engage_lockdown",
        "client_pid": pid,
    });
    match send_service_command(&payload) {
        Ok(()) => {
            SERVICE_ENGAGED.store(true, Ordering::SeqCst);
            log_diagnostic_entry(
                "INFO",
                "KIOSK",
                "CodeSkillLockDownService engaged HKLM/wuauserv/watchdog policies.",
            );
            true
        }
        Err(_) => {
            SERVICE_ENGAGED.store(false, Ordering::SeqCst);
            false
        }
    }
}

pub fn try_service_release_lockdown() {
    if !SERVICE_ENGAGED.swap(false, Ordering::SeqCst) {
        return;
    }
    let pid = std::process::id();
    let payload = serde_json::json!({
        "cmd": "release_lockdown",
        "client_pid": pid,
    });
    let _ = send_service_command(&payload);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_should_block_key_event_blocks_system_and_browser_shortcuts() {
        assert!(should_block_key_event(VK_LWIN, false, false, false, false));
        assert!(should_block_key_event(VK_RWIN, false, false, false, false));
        assert!(should_block_key_event(VK_ESCAPE, false, false, false, false));
        assert!(should_block_key_event(VK_SNAPSHOT, false, false, false, false));
        assert!(should_block_key_event(VK_F1, false, false, false, false));
        assert!(should_block_key_event(VK_F12, false, false, false, false));
        assert!(should_block_key_event(VK_TAB, false, true, false, false));
        assert!(should_block_key_event(0x49, true, false, true, false)); // Ctrl+Shift+I
        assert!(should_block_key_event(0x57, true, false, false, false)); // Ctrl+W
    }

    #[test]
    fn test_should_block_key_event_allows_editor_copy_paste_and_typing() {
        assert!(!should_block_key_event(0x43, true, false, false, false)); // Ctrl+C
        assert!(!should_block_key_event(0x56, true, false, false, false)); // Ctrl+V
        assert!(!should_block_key_event(0x58, true, false, false, false)); // Ctrl+X
        assert!(!should_block_key_event(0x41, false, false, false, false)); // 'A'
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

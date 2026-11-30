use std::env;
use std::path::PathBuf;
use std::process::Child;
use std::sync::Mutex;
use std::os::raw::{c_int, c_uint};

use serde::{Deserialize, Serialize};

static INHIBIT_CHILD: Mutex<Option<Child>> = Mutex::new(None);

use super::*;
use std::process::Command;

pub fn clear_clipboard() {
    let _ = Command::new("xclip")
        .args(["-selection", "clipboard", "/dev/null"])
        .status();
    let _ = Command::new("xsel")
        .args(["--clipboard", "--clear"])
        .status();
}

struct X11DisplayHandle(*mut x11::xlib::Display);
unsafe impl Send for X11DisplayHandle {}

static X11_DISPLAY: Mutex<Option<X11DisplayHandle>> = Mutex::new(None);

/// Key/modifier pairs that were grabbed at the X root window during the active exam.
/// Stored so they can be ungrabbed deterministically when the exam ends.
static X11_GRABBED_KEYS: Mutex<Vec<(u32, u32)>> = Mutex::new(Vec::new());

/// One entry of the desktop-session keybinding lockdown snapshot.
///
/// The value is the *raw* `gsettings get` output (e.g. `['<Alt>Tab']`,
/// `@as []`, `'Super_L'`, `true`) so it can be written back verbatim via
/// `gsettings set`.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct GnomeKeybindingSnapshot {
    schema: String,
    key: String,
    value: String,
}

static GNOME_SNAPSHOT: Mutex<Option<Vec<GnomeKeybindingSnapshot>>> = Mutex::new(None);

/// Persisted shortcut snapshot location (survives abrupt termination of the
/// exam session so compositor shortcuts can be restored after a crash).
const GNOME_SNAPSHOT_FILE: &str = "gnome_shortcuts_snapshot.json";

pub fn detect_kiosk_mode() -> String {
    let session_type = std::env::var("XDG_SESSION_TYPE").unwrap_or_default().to_lowercase();
    let wayland_display = std::env::var("WAYLAND_DISPLAY").unwrap_or_default();
    if session_type == "wayland" || !wayland_display.is_empty() {
        "linux_wayland_cage".to_string()
    } else {
        "linux_x11_degraded".to_string()
    }
}

pub fn setup_cgroup_containment() {
    let pid = std::process::id();
    let cgroup_paths = [
        format!("/sys/fs/cgroup/user.slice/codeskill-lockdown.scope/cgroup.procs"),
        "/sys/fs/cgroup/codeskill-lockdown.scope/cgroup.procs".to_string(),
    ];
    for path in &cgroup_paths {
        if let Some(parent) = std::path::Path::new(path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if std::fs::write(path, pid.to_string()).is_ok() {
            break;
        }
    }
}

pub fn check_wayland_session() -> Result<(), String> {
    let session_type = std::env::var("XDG_SESSION_TYPE").unwrap_or_default().to_lowercase();
    let wayland_display = std::env::var("WAYLAND_DISPLAY").unwrap_or_default();
    if session_type == "x11" && wayland_display.is_empty() {
        log_diagnostic_entry(
            "WARN",
            "SECURITY",
            "Running under unhardened X11 session. Launching via codeskill-lockdown-cage.sh is strongly recommended.",
        );
    } else if session_type == "wayland" || !wayland_display.is_empty() {
        log_diagnostic_entry(
            "INFO",
            "SECURITY",
            "Running under Wayland session. On GNOME, global shortcuts (Alt+Tab, Super/Overview, workspace switching, ...) are disabled at the compositor level via live GSettings keybinding configuration for the duration of an active exam (codeskill-lockdown on GNOME Wayland).",
        );
    }
    Ok(())
}

pub fn grab_x11_keyboard() -> Result<(), String> {
    unsafe {
        let display = x11::xlib::XOpenDisplay(std::ptr::null());
        if display.is_null() {
            return Err("Failed to open X11 Display for keyboard grab.".to_string());
        }
        let root = x11::xlib::XDefaultRootWindow(display);
        let status = x11::xlib::XGrabKeyboard(
            display,
            root,
            1, // OwnerEvents = True
            x11::xlib::GrabModeAsync,
            x11::xlib::GrabModeAsync,
            x11::xlib::CurrentTime,
        );
        if status != x11::xlib::GrabSuccess {
            x11::xlib::XCloseDisplay(display);
            return Err(format!("XGrabKeyboard failed with status code {}", status));
        }
        x11::xlib::XFlush(display);
        if let Ok(mut lock) = X11_DISPLAY.lock() {
            *lock = Some(X11DisplayHandle(display));
        }
        Ok(())
    }
}

/// Grabs specific key combinations at the X11 root window to intercept
/// exam-disallowed shortcuts (Alt+Tab, Super/Win key, Ctrl+Tab, Ctrl+T, Ctrl+N,
/// Ctrl+W, Ctrl+Shift+W, Ctrl+R, Ctrl+Shift+R, Ctrl+L, F11, Escape).
/// These are grabbed in addition to the full XGrabKeyboard grab.
/// Only runs on X11; no-op on Wayland.
pub fn start_linux_kiosk_keyboard_lock() -> Result<(), String> {
    unsafe {
        let display = x11::xlib::XOpenDisplay(std::ptr::null());
        if display.is_null() {
            return Err("Failed to open X11 Display for key combo grab.".to_string());
        }
        let root = x11::xlib::XDefaultRootWindow(display);

        // Translate keysyms to keycodes
        let keysym_escape = x11::keysym::XK_Escape as u32; // 0xFF1B
        let keysym_tab = x11::keysym::XK_Tab as u32; // 0xFF09
        let keysym_f11 = x11::keysym::XK_F11 as u32; // 0xFFC8
        let keysym_f4 = x11::keysym::XK_F4 as u32; // 0xFF14
        let keysym_super_l = x11::keysym::XK_Super_L as u32; // 0xFFEB
        let keysym_t = x11::keysym::XK_t as u32; // 0x0074
        let keysym_n = x11::keysym::XK_n as u32; // 0x006E
        let keysym_w = x11::keysym::XK_w as u32; // 0x0077
        let keysym_r = x11::keysym::XK_r as u32; // 0x0072
        let keysym_l = x11::keysym::XK_l as u32; // 0x006C
        let keycode_escape = x11::xlib::XKeysymToKeycode(display, keysym_escape as u64) as u32;
        let keycode_tab = x11::xlib::XKeysymToKeycode(display, keysym_tab as u64) as u32;
        let keycode_f11 = x11::xlib::XKeysymToKeycode(display, keysym_f11 as u64) as u32;
        let keycode_f4 = x11::xlib::XKeysymToKeycode(display, keysym_f4 as u64) as u32;
        let keycode_super_l = x11::xlib::XKeysymToKeycode(display, keysym_super_l as u64) as u32;
        let keycode_t = x11::xlib::XKeysymToKeycode(display, keysym_t as u64) as u32;
        let keycode_n = x11::xlib::XKeysymToKeycode(display, keysym_n as u64) as u32;
        let keycode_w = x11::xlib::XKeysymToKeycode(display, keysym_w as u64) as u32;
        let keycode_r = x11::xlib::XKeysymToKeycode(display, keysym_r as u64) as u32;
        let keycode_l = x11::xlib::XKeysymToKeycode(display, keysym_l as u64) as u32;

        // Modifier masks (from xlib: ShiftMask=1, ControlMask=4, Mod1Mask(Alt)=8, Mod4Mask(Super/Win)=64)
        let shift_mask = x11::xlib::ShiftMask as u32; // 0x01
        let control_mask = x11::xlib::ControlMask as u32; // 0x04
        let mod1_mask = x11::xlib::Mod1Mask as u32; // 0x08 (Alt)
        let mod4_mask = x11::xlib::Mod4Mask as u32; // 0x40 (Super/Win)

        let combinations = [
            // Alt+Tab / Alt+Esc / Alt+F4
            (keycode_tab, mod1_mask),
            (keycode_f4, mod1_mask),
            // Super/Win key alone
            (keycode_super_l, mod4_mask),
            // Ctrl+Tab / Ctrl+Shift+Tab
            (keycode_tab, control_mask),
            (keycode_tab, control_mask | shift_mask),
            // Ctrl+T / Ctrl+N / Ctrl+W / Ctrl+Shift+W / Ctrl+L / Ctrl+R / Ctrl+Shift+R
            (keycode_t, control_mask),
            (keycode_n, control_mask),
            (keycode_w, control_mask),
            (keycode_w, control_mask | shift_mask),
            (keycode_l, control_mask),
            (keycode_r, control_mask),
            (keycode_r, control_mask | shift_mask),
            // F11 / Escape
            (keycode_f11, 0),
            (keycode_escape, 0),
        ];

        let mut grabbed = X11_GRABBED_KEYS.lock().unwrap_or_else(|e| e.into_inner());
        for (keycode, modifiers) in combinations {
            let status = x11::xlib::XGrabKey(
                display,
                keycode as c_int,
                modifiers as c_uint,
                root,
                1, // owner_events = True
                x11::xlib::GrabModeAsync,
                x11::xlib::GrabModeAsync,
            );
            if status == x11::xlib::GrabSuccess {
                grabbed.push((keycode, modifiers));
            }
            // If grab fails (e.g., already grabbed by WM), continue without failing
        }
        x11::xlib::XFlush(display);
        x11::xlib::XCloseDisplay(display);
        Ok(())
    }
}

pub fn ungrab_x11_keyboard() {
    if let Ok(mut lock) = X11_DISPLAY.lock() {
        if let Some(handle) = lock.take() {
            unsafe {
                let display = handle.0;
                if !display.is_null() {
                    let root = x11::xlib::XDefaultRootWindow(display);
                    let mut grabbed_keys =
                        X11_GRABBED_KEYS.lock().unwrap_or_else(|e| e.into_inner());
                    for (keycode, modifiers) in grabbed_keys.drain(..) {
                        x11::xlib::XUngrabKey(
                            display,
                            keycode as c_int,
                            modifiers as c_uint,
                            root,
                        );
                    }
                    drop(grabbed_keys);
                    x11::xlib::XUngrabKeyboard(display, x11::xlib::CurrentTime);
                    x11::xlib::XFlush(display);
                    x11::xlib::XCloseDisplay(display);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// GNOME Wayland compositor-level shortcut lockdown
//
// Wayland compositors own the keyboard (and therefore all global keyboard
// shortcuts such as Alt+Tab, Super/Overview, workspace switches, etc.). A
// client cannot grab the global keyboard inside Wayland, so the only viable,
// compositor-native enforcement point is the compositor's keybinding
// configuration, which GNOME reads live from GSettings.
//
// We therefore snapshot and disable the relevant keybindings for the duration
// of an active exam, then restore the exact original values afterwards.
// ---------------------------------------------------------------------------

/// Returns true when the app is running inside a Wayland session.
pub fn is_wayland_session() -> bool {
    let session_type = env::var("XDG_SESSION_TYPE").unwrap_or_default().to_lowercase();
    let wayland_display = env::var("WAYLAND_DISPLAY").unwrap_or_default();
    session_type == "wayland" || !wayland_display.is_empty()
}

/// Returns true when the running desktop session is GNOME based.
pub fn is_gnome_session() -> bool {
    let current_desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase();
    let session_type = env::var("XDG_SESSION_TYPE").unwrap_or_default().to_lowercase();
    current_desktop.contains("gnome") || current_desktop.contains("ubuntu") || session_type == "gnome"
}

/// Returns the full set of keybindings that must be suppressed while an
/// examination is in flight (app switching, workspace switching, overview, run
/// dialog, lock screen, fullscreen toggles, ...).
///
/// Values use GVariant string syntax accepted by `gsettings set`, so the same
/// disabled value can be written back verbatim.
fn gnome_lockdown_keys() -> Vec<(String, String, String)> {
    let mut keys: Vec<(String, String, String)> = vec![
        // App switching / window cycling
        ("org.gnome.desktop.wm.keybindings".to_string(), "switch-applications".to_string(), "[]".to_string()),
        ("org.gnome.desktop.wm.keybindings".to_string(), "switch-applications-backward".to_string(), "[]".to_string()),
        ("org.gnome.desktop.wm.keybindings".to_string(), "switch-windows".to_string(), "[]".to_string()),
        ("org.gnome.desktop.wm.keybindings".to_string(), "switch-windows-backward".to_string(), "[]".to_string()),
        ("org.gnome.desktop.wm.keybindings".to_string(), "switch-group".to_string(), "[]".to_string()),
        ("org.gnome.desktop.wm.keybindings".to_string(), "switch-group-backward".to_string(), "[]".to_string()),
        // Window management shortcuts
        ("org.gnome.desktop.wm.keybindings".to_string(), "panel-run-dialog".to_string(), "[]".to_string()),
        ("org.gnome.desktop.wm.keybindings".to_string(), "activate-window-menu".to_string(), "[]".to_string()),
        ("org.gnome.desktop.wm.keybindings".to_string(), "minimize".to_string(), "[]".to_string()),
        ("org.gnome.desktop.wm.keybindings".to_string(), "close".to_string(), "[]".to_string()),
        ("org.gnome.desktop.wm.keybindings".to_string(), "toggle-fullscreen".to_string(), "[]".to_string()),
        // Shell level shortcuts
        ("org.gnome.shell.keybindings".to_string(), "toggle-overview".to_string(), "[]".to_string()),
        ("org.gnome.shell.keybindings".to_string(), "toggle-application-view".to_string(), "[]".to_string()),
        ("org.gnome.shell.keybindings".to_string(), "toggle-message-tray".to_string(), "[]".to_string()),
        ("org.gnome.shell.keybindings".to_string(), "toggle-quick-settings".to_string(), "[]".to_string()),
        ("org.gnome.shell.keybindings".to_string(), "focus-active-notification".to_string(), "[]".to_string()),
        // Overlays are opened by the compositor (Super key -> overview)
        ("org.gnome.mutter".to_string(), "overlay-key".to_string(), "''".to_string()),
        // Session lock screen (Super+L)
        ("org.gnome.settings-daemon.plugins.media-keys".to_string(), "screensaver".to_string(), "[]".to_string()),
        // Input handling toggles that must stay off during exams
        ("org.gnome.desktop.interface".to_string(), "enable-hot-corners".to_string(), "false".to_string()),
    ];
    for i in 1..=12usize {
        keys.push((
            "org.gnome.desktop.wm.keybindings".to_string(),
            format!("switch-to-workspace-{}", i),
            "[]".to_string(),
        ));
        keys.push((
            "org.gnome.desktop.wm.keybindings".to_string(),
            format!("move-to-workspace-{}", i),
            "[]".to_string(),
        ));
    }
    for i in 1..=9usize {
        keys.push((
            "org.gnome.shell.keybindings".to_string(),
            format!("switch-to-application-{}", i),
            "[]".to_string(),
        ));
        keys.push((
            "org.gnome.shell.keybindings".to_string(),
            format!("open-new-window-application-{}", i),
            "[]".to_string(),
        ));
    }
    keys
}

fn gnome_get(schema: &str, key: &str) -> Option<String> {
    let output = Command::new("gsettings")
        .args(["get", schema, key])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim_end().to_string())
}

fn gnome_set(schema: &str, key: &str, value: &str) -> bool {
    Command::new("gsettings")
        .args(["set", schema, key, value])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn gnome_snapshot_path() -> PathBuf {
    let base = env::var("XDG_DATA_HOME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var("HOME").ok().map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    base.join("com.codeskill.lockdown").join(GNOME_SNAPSHOT_FILE)
}

fn persist_gnome_snapshot(
    saved: &[GnomeKeybindingSnapshot],
) -> Result<(), String> {
    let path = gnome_snapshot_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let json = serde_json::to_string_pretty(saved).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(())
}

fn read_gnome_snapshot() -> Option<Vec<GnomeKeybindingSnapshot>> {
    let text = std::fs::read_to_string(gnome_snapshot_path()).ok()?;
    serde_json::from_str(&text).ok()
}

/// Engages the compositor-level shortcut lockdown for the currently active
/// assessment. On Wayland (GNOME) this disables the global compositor keyboard
/// shortcuts; on X11 the legacy X11 keyboard grab strategy is used.
pub fn engage_linux_kiosk(app: &tauri::AppHandle) -> Result<(), String> {
    let _ = app;
    if is_wayland_session() && is_gnome_session() {
        start_linux_gnome_shortcut_lockdown()
    } else {
        let _ = grab_x11_keyboard();
        let _ = start_linux_kiosk_keyboard_lock();
        Ok(())
    }
}

/// Disables global compositor keyboard shortcuts (Alt+Tab, Super/Overview,
/// workspace switching, ...) for the active examination window.
pub fn start_linux_gnome_shortcut_lockdown() -> Result<(), String> {
    if !is_gnome_session() {
        // Not a GNOME compositor session - nothing to do here.
        return Ok(());
    }
    let mut saved: Vec<GnomeKeybindingSnapshot> = Vec::new();
    for (schema, key, disable_value) in gnome_lockdown_keys() {
        if let Some(original) = gnome_get(&schema, &key) {
            if gnome_set(&schema, &key, &disable_value) {
                saved.push(GnomeKeybindingSnapshot {
                    schema,
                    key,
                    value: original,
                });
            } else {
                log_diagnostic_entry(
                    "WARN",
                    "SECURITY",
                    &format!("Failed to disable GNOME keybinding {}:{}", schema, key),
                );
            }
        }
    }
    if !saved.is_empty() {
        if let Err(e) = persist_gnome_snapshot(&saved) {
            log_diagnostic_entry("WARN", "SECURITY", &format!("GNOME shortcut snapshot persist failed: {}", e));
        }
        if let Ok(mut lock) = GNOME_SNAPSHOT.lock() {
            *lock = Some(saved);
        }
    }
    log_diagnostic_entry(
        "INFO",
        "KIOSK",
        "GNOME Wayland compositor shortcuts disabled for active exam",
    );
    Ok(())
}

/// Restores the previously captured compositor keybindings after the exam ends
/// (normal exit, release path, crash recovery).
pub fn stop_linux_gnome_shortcut_lockdown() {
    let snap = GNOME_SNAPSHOT.lock().ok().and_then(|mut l| l.take());
    let entries = snap
        .unwrap_or_else(|| read_gnome_snapshot().unwrap_or_default());
    for entry in &entries {
        let _ = gnome_set(&entry.schema, &entry.key, &entry.value);
    }
    let _ = std::fs::remove_file(gnome_snapshot_path());
    log_diagnostic_entry(
        "INFO",
        "KIOSK",
        "GNOME Wayland compositor shortcuts restored after exam",
    );
}

pub fn start_systemd_inhibit() {
    let _ = Command::new("xdg-screensaver").arg("suspend").spawn();
    if let Ok(child) = Command::new("systemd-inhibit")
        .args([
            "--what=idle:sleep:handle-lid-switch",
            "--who=CodeSkill-LockDown",
            "--why=Active Exam In Progress",
            "sleep",
            "infinity",
        ])
        .spawn()
    {
        if let Ok(mut lock) = INHIBIT_CHILD.lock() {
            *lock = Some(child);
        }
    }
}

pub fn stop_systemd_inhibit() {
    let _ = Command::new("xdg-screensaver").arg("resume").spawn();
    if let Ok(mut lock) = INHIBIT_CHILD.lock() {
        if let Some(mut child) = lock.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

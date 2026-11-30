use super::PermissionChecklistItem;
use tauri::{AppHandle, Manager};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CMONITORS, SM_REMOTESESSION,
};
use windows::Win32::System::StationsAndDesktops::{
    OpenInputDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_ACCESS_FLAGS,
    DESKTOP_CREATEWINDOW, DESKTOP_SWITCHDESKTOP,
};

fn query_single_consent_key(root_key: HKEY, subkey: &str) -> Option<String> {
    unsafe {
        let wide: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
        let mut key = HKEY::default();
        if RegOpenKeyExW(
            root_key,
            windows::core::PCWSTR(wide.as_ptr()),
            0,
            KEY_READ,
            &mut key,
        )
        .is_ok()
        {
            let val_name = windows::core::w!("Value");
            let mut buf = [0u16; 64];
            let mut size = (buf.len() * 2) as u32;
            let res = RegQueryValueExW(
                key,
                val_name,
                None,
                None,
                Some(buf.as_mut_ptr() as *mut u8),
                Some(&mut size),
            );
            let _ = RegCloseKey(key);
            if res.is_ok() {
                let len = (size as usize / 2).min(buf.len());
                let s = String::from_utf16_lossy(&buf[..len])
                    .trim_end_matches('\0')
                    .to_lowercase();
                if s.starts_with("allow") {
                    return Some("granted".to_string());
                } else if s.starts_with("deny") {
                    return Some("denied".to_string());
                }
            }
        }
    }
    None
}

fn query_consent_store(device: &str) -> String {
    // Win32 desktop apps (Tauri / WebView2) are governed by both the global device toggle
    // and the "Let desktop apps access your ..." (NonPackaged) toggle in Windows Settings.
    let global_subkey = format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\{}",
        device
    );
    let non_packaged_subkey = format!("{}\\NonPackaged", global_subkey);

    for subkey in [&global_subkey, &non_packaged_subkey] {
        for root_key in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
            if query_single_consent_key(root_key, subkey).as_deref() == Some("denied") {
                return "denied".to_string();
            }
        }
    }
    "granted".to_string()
}

fn enable_hkcu_consent(device: &str) -> bool {
    let global_subkey = format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\{}",
        device
    );
    let non_packaged_subkey = format!("{}\\NonPackaged", global_subkey);

    // Respect machine-wide admin GPO if HKLM explicitly denies access.
    for subkey in [&global_subkey, &non_packaged_subkey] {
        if query_single_consent_key(HKEY_LOCAL_MACHINE, subkey).as_deref() == Some("denied") {
            return false;
        }
    }

    let allow_wide: Vec<u16> = "Allow".encode_utf16().chain(std::iter::once(0)).collect();
    let allow_bytes = unsafe {
        std::slice::from_raw_parts(allow_wide.as_ptr() as *const u8, allow_wide.len() * 2)
    };

    for subkey in [&global_subkey, &non_packaged_subkey] {
        let wide: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
        let mut key = HKEY::default();
        let created = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                windows::core::PCWSTR(wide.as_ptr()),
                0,
                None,
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                None,
                &mut key,
                None,
            )
        };
        if created.is_err() {
            return false;
        }
        let wrote = unsafe {
            RegSetValueExW(
                key,
                windows::core::w!("Value"),
                0,
                REG_SZ,
                Some(allow_bytes),
            )
        };
        unsafe {
            let _ = RegCloseKey(key);
        }
        if wrote.is_err() {
            return false;
        }
    }
    true
}

pub fn check_camera_status() -> String {
    query_consent_store("webcam")
}

pub fn request_camera_access() -> String {
    if !enable_hkcu_consent("webcam") || check_camera_status() != "granted" {
        let _ = std::process::Command::new("cmd")
            .args(["/c", "start", "ms-settings:privacy-webcam"])
            .spawn();
    }
    check_camera_status()
}

pub fn check_microphone_status() -> String {
    query_consent_store("microphone")
}

pub fn request_microphone_access() -> String {
    if !enable_hkcu_consent("microphone") || check_microphone_status() != "granted" {
        let _ = std::process::Command::new("cmd")
            .args(["/c", "start", "ms-settings:privacy-microphone"])
            .spawn();
    }
    check_microphone_status()
}

fn check_webview2_installed() -> bool {
    unsafe {
        let subkeys = [
            "Software\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-9E4A-44AA-8236-BD1A8F34E137}",
            "Software\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-9E4A-44AA-8236-BD1A8F34E137}",
        ];
        for root_key in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
            for subkey in subkeys {
                let wide: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
                let mut key = HKEY::default();
                if RegOpenKeyExW(
                    root_key,
                    windows::core::PCWSTR(wide.as_ptr()),
                    0,
                    KEY_READ,
                    &mut key,
                )
                .is_ok()
                {
                    let val_name = windows::core::w!("pv");
                    let mut buf = [0u16; 64];
                    let mut size = (buf.len() * 2) as u32;
                    let res = RegQueryValueExW(
                        key,
                        val_name,
                        None,
                        None,
                        Some(buf.as_mut_ptr() as *mut u8),
                        Some(&mut size),
                    );
                    let _ = RegCloseKey(key);
                    if res.is_ok() && size > 0 {
                        return true;
                    }
                }
            }
        }
    }
    true
}

pub fn check_kiosk_desktop_status() -> String {
    unsafe {
        if GetSystemMetrics(SM_REMOTESESSION) != 0 {
            return "needs_action".to_string();
        }
        if !check_webview2_installed() {
            return "needs_action".to_string();
        }
        if let Ok(hdesk) = OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_ACCESS_FLAGS(DESKTOP_CREATEWINDOW.0 | DESKTOP_SWITCHDESKTOP.0)) {
            let _ = windows::Win32::System::StationsAndDesktops::CloseDesktop(hdesk);
        } else {
            return "needs_action".to_string();
        }
    }
    "granted".to_string()
}

pub fn request_kiosk_desktop_access() -> String {
    if !check_webview2_installed() {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("cmd")
            .args(["/c", "start", "ms-settings:appsfeatures"])
            .creation_flags(0x0800_0000)
            .spawn();
    }
    check_kiosk_desktop_status()
}

pub fn check_display_integrity_status(app: &AppHandle) -> String {
    let allow_secondary = app
        .try_state::<crate::attestation::AttestationState>()
        .map(|s| s.allow_secondary_display.load(std::sync::atomic::Ordering::Relaxed))
        .unwrap_or(false);

    unsafe {
        let count = GetSystemMetrics(SM_CMONITORS);
        if count <= 1 || allow_secondary {
            "granted".to_string()
        } else {
            "needs_action".to_string()
        }
    }
}

pub fn request_display_integrity_access(app: &AppHandle) -> String {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    if check_display_integrity_status(app) != "granted" {
        // Attempt 1-click switch to primary display only (works on laptops with an external monitor).
        let _ = std::process::Command::new("DisplaySwitch.exe")
            .arg("/internal")
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        std::thread::sleep(std::time::Duration::from_millis(400));

        if check_display_integrity_status(app) != "granted" {
            let _ = std::process::Command::new("cmd")
                .args(["/c", "start", "ms-settings:display"])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }
    }
    check_display_integrity_status(app)
}


pub fn inspect_live_permissions(
    app: &AppHandle,
    require_camera: bool,
    require_microphone: bool,
) -> Vec<PermissionChecklistItem> {
    let mut items: Vec<PermissionChecklistItem> = vec![];

    // Camera — only if assessment needs it
    if require_camera {
        items.push(PermissionChecklistItem {
            id: "camera".to_string(),
            name: "Webcam Access".to_string(),
            description: "Click Allow to enable desktop camera access for video monitoring and identity verification (opens Windows Settings only if managed by policy).".to_string(),
            status: check_camera_status(),
            required: true,
            action_type: "request".to_string(),
            action_payload: None,
            settings_target: None,
        });
    }

    // Microphone — only if assessment needs it
    if require_microphone {
        items.push(PermissionChecklistItem {
            id: "microphone".to_string(),
            name: "Microphone Access".to_string(),
            description: "Click Allow to enable desktop microphone access for audio monitoring (opens Windows Settings only if managed by policy).".to_string(),
            status: check_microphone_status(),
            required: true,
            action_type: "request".to_string(),
            action_payload: None,
            settings_target: None,
        });
    }

    // WebView2 + Kiosk Desktop — always required
    items.push(PermissionChecklistItem {
        id: "kiosk_desktop".to_string(),
        name: "WebView2 Runtime & Kiosk Desktop".to_string(),
        description: "Verifies Microsoft Edge WebView2 and secure desktop switching readiness without remote session conflicts.".to_string(),
        status: check_kiosk_desktop_status(),
        required: true,
        action_type: "request".to_string(),
        action_payload: None,
        settings_target: None,
    });

    // Display integrity — always required (anti-cheat)
    items.push(PermissionChecklistItem {
        id: "display_integrity".to_string(),
        name: "Single Display & Capture Integrity".to_string(),
        description: "Click to switch to a single primary display (opens Display Settings only if manual adjustment is needed).".to_string(),
        status: check_display_integrity_status(app),
        required: true,
        action_type: "request".to_string(),
        action_payload: None,
        settings_target: None,
    });

    items
}

pub fn request_permission_by_id(
    _app: &AppHandle,
    permission_id: &str,
) -> PermissionChecklistItem {
    match permission_id {
        "camera" => {
            let status = request_camera_access();
            PermissionChecklistItem {
                id: "camera".to_string(),
                name: "Webcam Access".to_string(),
                description: "Click Allow to enable desktop camera access for video monitoring and identity verification (opens Windows Settings only if managed by policy).".to_string(),
                status,
                required: true,
                action_type: "request".to_string(),
                action_payload: None,
                settings_target: None,
            }
        }
        "microphone" => {
            let status = request_microphone_access();
            PermissionChecklistItem {
                id: "microphone".to_string(),
                name: "Microphone Access".to_string(),
                description: "Click Allow to enable desktop microphone access for audio monitoring (opens Windows Settings only if managed by policy).".to_string(),
                status,
                required: true,
                action_type: "request".to_string(),
                action_payload: None,
                settings_target: None,
            }
        }
        "kiosk_desktop" => {
            let status = request_kiosk_desktop_access();
            PermissionChecklistItem {
                id: "kiosk_desktop".to_string(),
                name: "WebView2 Runtime & Kiosk Desktop".to_string(),
                description: "Verifies Microsoft Edge WebView2 and secure desktop switching readiness without remote session conflicts.".to_string(),
                status,
                required: true,
                action_type: "request".to_string(),
                action_payload: None,
                settings_target: None,
            }
        }
        "display_integrity" => {
            let status = request_display_integrity_access(_app);
            PermissionChecklistItem {
                id: "display_integrity".to_string(),
                name: "Single Display & Capture Integrity".to_string(),
                description: "Click to switch to a single primary display (opens Display Settings only if manual adjustment is needed).".to_string(),
                status,
                required: true,
                action_type: "request".to_string(),
                action_payload: None,
                settings_target: None,
            }
        }
        _ => PermissionChecklistItem {
            id: permission_id.to_string(),
            name: permission_id.to_string(),
            description: "Unknown permission".to_string(),
            status: "needs_action".to_string(),
            required: false,
            action_type: "info".to_string(),
            action_payload: None,
            settings_target: None,
        },
    }
}

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolicyDefault {
    pub subkey: &'static str,
    pub value_name: &'static str,
    pub clean_default: u32,
}

pub const HKCU_CLEAN_DEFAULTS: &[PolicyDefault] = &[
    PolicyDefault {
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Policies\System",
        value_name: "DisableTaskMgr",
        clean_default: 0,
    },
    PolicyDefault {
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Policies\System",
        value_name: "DisableLockWorkstation",
        clean_default: 0,
    },
    PolicyDefault {
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Policies\System",
        value_name: "DisableChangePassword",
        clean_default: 0,
    },
    PolicyDefault {
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Policies\System",
        value_name: "HideFastUserSwitching",
        clean_default: 0,
    },
    PolicyDefault {
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer",
        value_name: "NoLogoff",
        clean_default: 0,
    },
    PolicyDefault {
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer",
        value_name: "NoClose",
        clean_default: 0,
    },
    PolicyDefault {
        subkey: r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer",
        value_name: "NoWinKeys",
        clean_default: 0,
    },
    PolicyDefault {
        subkey: r"Software\Microsoft\Windows\CurrentVersion\GameDVR",
        value_name: "AppCaptureEnabled",
        clean_default: 1,
    },
];

pub fn registry_backup_path_from(local_app_data: Option<&Path>, temp_dir: &Path) -> PathBuf {
    local_app_data
        .unwrap_or(temp_dir)
        .join("CodeSkillLockDown")
        .join("registry_backup.json")
}

pub fn stale_lock_file_candidates(
    local_app_data: Option<&Path>,
    app_data: Option<&Path>,
    temp_dir: &Path,
) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(local) = local_app_data {
        paths.push(local.join("CodeSkillLockDown").join("registry_backup.json"));
        paths.push(local.join("CodeSkillLockDown").join("registry_backup.json.tmp"));
        paths.push(local.join("CodeSkillLockDown").join("kiosk_dirty.lock"));
        paths.push(local.join("com.codeskill.lockdown").join("kiosk_dirty.lock"));
    }
    if let Some(roaming) = app_data {
        paths.push(roaming.join("com.codeskill.lockdown").join("kiosk_dirty.lock"));
    }
    paths.push(temp_dir.join("codeskill_kiosk_dirty.lock"));
    paths
}

pub fn clear_stale_lock_files(paths: &[PathBuf]) -> usize {
    let mut removed = 0usize;
    for path in paths {
        if path.exists() && std::fs::remove_file(path).is_ok() {
            removed += 1;
        }
    }
    removed
}

pub fn parse_registry_backup(raw: &str) -> Option<RegistryBackup> {
    serde_json::from_str::<RegistryBackup>(raw).ok()
}

#[cfg(target_os = "windows")]
mod win_reset {
    use super::*;
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE,
    };

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe fn write_dword(root: HKEY, subkey: &str, value_name: &str, val: u32) {
        let subkey_w = to_wide_null(subkey);
        let value_w = to_wide_null(value_name);
        let mut key = HKEY::default();
        if RegCreateKeyExW(
            root,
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

    unsafe fn delete_value(root: HKEY, subkey: &str, value_name: &str) {
        let subkey_w = to_wide_null(subkey);
        let value_w = to_wide_null(value_name);
        let mut key = HKEY::default();
        if RegOpenKeyExW(root, PCWSTR(subkey_w.as_ptr()), 0, KEY_WRITE, &mut key).is_ok() {
            let _ = RegDeleteValueW(key, PCWSTR(value_w.as_ptr()));
            let _ = RegCloseKey(key);
        }
    }

    pub fn restore_policies(backup_path: &Path) {
        let restored_from_backup = std::fs::read_to_string(backup_path)
            .ok()
            .and_then(|raw| parse_registry_backup(&raw))
            .map(|backup| {
                unsafe {
                    for entry in &backup.entries {
                        match entry.original_value {
                            Some(val) => {
                                write_dword(HKEY_CURRENT_USER, &entry.subkey, &entry.value_name, val);
                            }
                            None => {
                                delete_value(HKEY_CURRENT_USER, &entry.subkey, &entry.value_name);
                            }
                        }
                    }
                }
                true
            })
            .unwrap_or(false);

        if !restored_from_backup {
            unsafe {
                for spec in HKCU_CLEAN_DEFAULTS {
                    write_dword(
                        HKEY_CURRENT_USER,
                        spec.subkey,
                        spec.value_name,
                        spec.clean_default,
                    );
                }
            }
        }

        // Best-effort HKLM cleanup (succeeds when elevated; silently ignored if non-admin).
        unsafe {
            for spec in HKCU_CLEAN_DEFAULTS {
                if spec.value_name != "AppCaptureEnabled" {
                    write_dword(
                        HKEY_LOCAL_MACHINE,
                        spec.subkey,
                        spec.value_name,
                        spec.clean_default,
                    );
                }
            }
            write_dword(
                HKEY_LOCAL_MACHINE,
                r"SOFTWARE\Policies\Microsoft\Windows\GameDVR",
                "AllowGameDVR",
                1,
            );
        }

        println!(
            "[ResetUtility] Registry policies restored ({}).",
            if restored_from_backup {
                "from registry_backup.json"
            } else {
                "clean defaults"
            }
        );
    }

    pub fn ensure_explorer_running() {
        let mut sys = sysinfo::System::new();
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All);
        let running = sys
            .processes()
            .values()
            .any(|p| p.name().to_string_lossy().eq_ignore_ascii_case("explorer.exe"));
        if !running {
            let _ = std::process::Command::new("explorer.exe").spawn();
            println!("[ResetUtility] Restarted explorer.exe.");
        } else {
            println!("[ResetUtility] explorer.exe is already running.");
        }
    }

    pub fn ensure_wuauserv_running() {
        match std::process::Command::new("sc.exe")
            .args(["start", "wuauserv"])
            .output()
        {
            Ok(out) => {
                if out.status.success() {
                    println!("[ResetUtility] Started wuauserv.");
                } else {
                    println!(
                        "[ResetUtility] sc.exe start wuauserv exited with {} (may already be running or require elevation).",
                        out.status
                    );
                }
            }
            Err(e) => {
                println!("[ResetUtility] Could not invoke sc.exe for wuauserv: {e}");
            }
        }
    }
}

fn main() {
    let local_app_data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let app_data = std::env::var_os("APPDATA").map(PathBuf::from);
    let temp_dir = std::env::temp_dir();

    let backup_path = registry_backup_path_from(local_app_data.as_deref(), &temp_dir);

    #[cfg(target_os = "windows")]
    {
        win_reset::restore_policies(&backup_path);
        win_reset::ensure_explorer_running();
        win_reset::ensure_wuauserv_running();
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = &backup_path;
        println!("[ResetUtility] Non-Windows host: skipping Windows registry/service calls.");
    }

    let lock_candidates =
        stale_lock_file_candidates(local_app_data.as_deref(), app_data.as_deref(), &temp_dir);
    let cleared = clear_stale_lock_files(&lock_candidates);
    println!("[ResetUtility] Cleared {cleared} stale lock/backup file(s).");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hkcu_clean_defaults_cover_all_eight_policies() {
        assert_eq!(HKCU_CLEAN_DEFAULTS.len(), 8);
        let names: Vec<&str> = HKCU_CLEAN_DEFAULTS.iter().map(|p| p.value_name).collect();
        for expected in [
            "DisableTaskMgr",
            "DisableLockWorkstation",
            "DisableChangePassword",
            "NoLogoff",
            "NoClose",
            "HideFastUserSwitching",
            "NoWinKeys",
            "AppCaptureEnabled",
        ] {
            assert!(names.contains(&expected), "Missing policy {expected}");
        }
        let app_capture = HKCU_CLEAN_DEFAULTS
            .iter()
            .find(|p| p.value_name == "AppCaptureEnabled")
            .unwrap();
        assert_eq!(app_capture.clean_default, 1);
    }

    #[test]
    fn test_parse_registry_backup_valid_and_corrupt() {
        let raw = r#"{"dirty":true,"timestamp_ms":1234,"entries":[{"subkey":"Software\\Test","value_name":"DisableTaskMgr","original_value":null}]}"#;
        let parsed = parse_registry_backup(raw).expect("valid backup should parse");
        assert!(parsed.dirty);
        assert_eq!(parsed.entries.len(), 1);
        assert_eq!(parsed.entries[0].original_value, None);

        assert!(parse_registry_backup("{not-json").is_none());
    }

    #[test]
    fn test_clear_stale_lock_files_removes_existing_files() {
        let dir = std::env::temp_dir().join(format!(
            "codeskill_reset_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let local = dir.join("local");
        let app = dir.join("roaming");
        let temp = dir.join("tmp");
        std::fs::create_dir_all(local.join("CodeSkillLockDown")).unwrap();
        std::fs::create_dir_all(app.join("com.codeskill.lockdown")).unwrap();
        std::fs::create_dir_all(&temp).unwrap();

        let candidates = stale_lock_file_candidates(Some(&local), Some(&app), &temp);
        for p in &candidates {
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(p, "stale").unwrap();
        }

        let removed = clear_stale_lock_files(&candidates);
        assert_eq!(removed, candidates.len());
        for p in &candidates {
            assert!(!p.exists());
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}

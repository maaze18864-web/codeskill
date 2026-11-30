use std::path::Path;

use serde::{Deserialize, Serialize};

pub const SERVICE_NAME: &str = "CodeSkillLockDownService";
pub const PIPE_NAME: &str = r"\\.\pipe\CodeSkillLockDownService";
/// LocalSystem (SY) & Builtin Administrators (BA): Generic All; Interactive Users (IU): Generic Read/Write.
pub const PIPE_SDDL: &str = "D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;IU)";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum ServiceCommand {
    Ping,
    EngageLockdown {
        client_pid: u32,
        #[serde(default)]
        user_sid: Option<String>,
    },
    ReleaseLockdown {
        client_pid: u32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ServiceResponse {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl ServiceResponse {
    pub fn success() -> Self {
        Self {
            ok: true,
            service: Some(SERVICE_NAME.to_string()),
            version: Some(env!("CARGO_PKG_VERSION").to_string()),
            error: None,
        }
    }

    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            service: None,
            version: None,
            error: Some(msg.into()),
        }
    }
}

pub fn is_trusted_client_exe_path(service_exe: &Path, client_exe: &Path) -> bool {
    let client_str = client_exe.to_string_lossy();
    if client_str.starts_with(r"\\") || client_str.starts_with("//") {
        return false;
    }

    fn split_parent_and_name(p: &str) -> Option<(&str, &str)> {
        let idx = p.rfind(['\\', '/'])?;
        Some((&p[..idx], &p[idx + 1..]))
    }

    let Some((cli_dir, client_name)) = split_parent_and_name(&client_str) else {
        return false;
    };
    let lower_name = client_name.to_ascii_lowercase();
    let allowed_name = matches!(
        lower_name.as_str(),
        "codeskill-lockdown.exe" | "codeskill lockdown.exe"
    );
    if !allowed_name {
        return false;
    }

    let svc_str = service_exe.to_string_lossy();
    if let Some((svc_dir, _)) = split_parent_and_name(&svc_str) {
        if svc_dir.eq_ignore_ascii_case(cli_dir) {
            return true;
        }
    }

    let lower_path = client_str.to_ascii_lowercase();
    (lower_path.contains(r"\program files\") || lower_path.contains(r"\program files (x86)\"))
        && lower_path.contains("codeskill")
}

#[cfg(not(target_os = "windows"))]
fn main() {
    eprintln!(
        "{} is a Windows-only service binary. Use `--target x86_64-pc-windows-msvc` to build.",
        SERVICE_NAME
    );
}

#[cfg(target_os = "windows")]
mod win_service {
    use super::*;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, LocalFree, ERROR_FAILED_SERVICE_CONTROLLER_CONNECT, HANDLE,
        HLOCAL, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
    };
    use windows::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    };
    use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
    use windows::Win32::Storage::FileSystem::{
        FlushFileBuffers, ReadFile, WriteFile, PIPE_ACCESS_DUPLEX,
    };
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId,
        PIPE_READMODE_MESSAGE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_MESSAGE, PIPE_WAIT,
    };
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
        RegSetValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE, REG_DWORD,
        REG_OPTION_NON_VOLATILE, REG_VALUE_TYPE,
    };
    use windows::Win32::System::Services::{
        CloseServiceHandle, ControlService, OpenSCManagerW, OpenServiceW, QueryServiceStatusEx,
        RegisterServiceCtrlHandlerExW, SetServiceStatus, StartServiceCtrlDispatcherW,
        StartServiceW, SC_MANAGER_CONNECT, SC_STATUS_PROCESS_INFO, SERVICE_ACCEPT_SHUTDOWN,
        SERVICE_ACCEPT_STOP, SERVICE_CONTROL_INTERROGATE, SERVICE_CONTROL_SHUTDOWN,
        SERVICE_CONTROL_STOP, SERVICE_PAUSE_CONTINUE, SERVICE_QUERY_STATUS, SERVICE_RUNNING,
        SERVICE_START, SERVICE_START_PENDING, SERVICE_STATUS, SERVICE_STATUS_CURRENT_STATE,
        SERVICE_STATUS_HANDLE, SERVICE_STATUS_PROCESS, SERVICE_STOP, SERVICE_STOPPED,
        SERVICE_STOP_PENDING, SERVICE_TABLE_ENTRYW, SERVICE_WIN32_OWN_PROCESS,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, WaitForSingleObject, INFINITE,
        PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    };

    struct HklmPolicySpec {
        subkey: &'static str,
        value_name: &'static str,
        lockdown_value: u32,
    }

    const HKLM_POLICY_SPECS: &[HklmPolicySpec] = &[
        HklmPolicySpec {
            subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
            value_name: "DisableTaskMgr",
            lockdown_value: 1,
        },
        HklmPolicySpec {
            subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
            value_name: "DisableLockWorkstation",
            lockdown_value: 1,
        },
        HklmPolicySpec {
            subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
            value_name: "DisableChangePassword",
            lockdown_value: 1,
        },
        HklmPolicySpec {
            subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
            value_name: "HideFastUserSwitching",
            lockdown_value: 1,
        },
        HklmPolicySpec {
            subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Explorer",
            value_name: "NoLogoff",
            lockdown_value: 1,
        },
        HklmPolicySpec {
            subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Explorer",
            value_name: "NoClose",
            lockdown_value: 1,
        },
        HklmPolicySpec {
            subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Explorer",
            value_name: "NoWinKeys",
            lockdown_value: 1,
        },
        HklmPolicySpec {
            subkey: r"SOFTWARE\Policies\Microsoft\Windows\GameDVR",
            value_name: "AllowGameDVR",
            lockdown_value: 0,
        },
    ];

    struct RegistrySnapshotEntry {
        subkey: &'static str,
        value_name: &'static str,
        original_value: Option<u32>,
    }

    struct ActiveLockdownState {
        client_pid: u32,
        hklm_backup: Vec<RegistrySnapshotEntry>,
        wuauserv_was_running: bool,
    }

    static STOP_REQUESTED: AtomicBool = AtomicBool::new(false);
    static SERVICE_STATUS_HANDLE_VAL: Mutex<Option<isize>> = Mutex::new(None);
    static ACTIVE_LOCKDOWN: Mutex<Option<ActiveLockdownState>> = Mutex::new(None);

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe fn read_hklm_dword(subkey: &str, value_name: &str) -> Option<u32> {
        let subkey_w = to_wide_null(subkey);
        let value_w = to_wide_null(value_name);
        let mut key = HKEY::default();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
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
        let mut len: u32 = std::mem::size_of::<u32>() as u32;
        let mut ty = REG_VALUE_TYPE::default();
        let res = RegQueryValueExW(
            key,
            PCWSTR(value_w.as_ptr()),
            None,
            Some(&mut ty),
            Some((&mut data as *mut u32).cast::<u8>()),
            Some(&mut len),
        );
        let _ = RegCloseKey(key);
        if res.is_ok() && ty == REG_DWORD && len == 4 {
            Some(data)
        } else {
            None
        }
    }

    unsafe fn write_hklm_dword(subkey: &str, value_name: &str, val: u32) {
        let subkey_w = to_wide_null(subkey);
        let value_w = to_wide_null(value_name);
        let mut key = HKEY::default();
        if RegCreateKeyExW(
            HKEY_LOCAL_MACHINE,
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

    unsafe fn delete_hklm_value(subkey: &str, value_name: &str) {
        let subkey_w = to_wide_null(subkey);
        let value_w = to_wide_null(value_name);
        let mut key = HKEY::default();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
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

    unsafe fn pause_wuauserv() -> bool {
        let Ok(scm) = OpenSCManagerW(None, None, SC_MANAGER_CONNECT) else {
            return false;
        };
        let svc_name = to_wide_null("wuauserv");
        let Ok(svc) = OpenServiceW(
            scm,
            PCWSTR(svc_name.as_ptr()),
            SERVICE_QUERY_STATUS | SERVICE_STOP | SERVICE_PAUSE_CONTINUE | SERVICE_START,
        ) else {
            let _ = CloseServiceHandle(scm);
            return false;
        };

        let mut ssp = SERVICE_STATUS_PROCESS::default();
        let mut bytes_needed = 0u32;
        let buf = std::slice::from_raw_parts_mut(
            (&mut ssp as *mut SERVICE_STATUS_PROCESS).cast::<u8>(),
            std::mem::size_of::<SERVICE_STATUS_PROCESS>(),
        );
        let was_running = QueryServiceStatusEx(svc, SC_STATUS_PROCESS_INFO, Some(buf), &mut bytes_needed).is_ok()
            && ssp.dwCurrentState == SERVICE_RUNNING;

        if was_running {
            let mut status = SERVICE_STATUS::default();
            let _ = ControlService(svc, SERVICE_CONTROL_STOP, &mut status);
        }
        let _ = CloseServiceHandle(svc);
        let _ = CloseServiceHandle(scm);
        was_running
    }

    unsafe fn restore_wuauserv(was_running: bool) {
        if !was_running {
            return;
        }
        let Ok(scm) = OpenSCManagerW(None, None, SC_MANAGER_CONNECT) else {
            return;
        };
        let svc_name = to_wide_null("wuauserv");
        if let Ok(svc) = OpenServiceW(scm, PCWSTR(svc_name.as_ptr()), SERVICE_START) {
            let _ = StartServiceW(svc, None);
            let _ = CloseServiceHandle(svc);
        }
        let _ = CloseServiceHandle(scm);
    }

    fn spawn_client_watchdog(client_pid: u32) {
        std::thread::spawn(move || unsafe {
            let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, client_pid) else {
                return;
            };
            let wait = WaitForSingleObject(handle, INFINITE);
            let _ = CloseHandle(handle);
            if wait == WAIT_OBJECT_0 {
                let should_restore = ACTIVE_LOCKDOWN
                    .lock()
                    .map(|g| g.as_ref().is_some_and(|s| s.client_pid == client_pid))
                    .unwrap_or(false);
                if should_restore {
                    restore_all_policies();
                }
            }
        });
    }

    fn engage_all_policies(client_pid: u32) -> Result<(), String> {
        let mut guard = ACTIVE_LOCKDOWN
            .lock()
            .map_err(|_| "Lockdown state poisoned".to_string())?;
        if guard.is_some() {
            return Ok(());
        }

        unsafe {
            let hklm_backup: Vec<RegistrySnapshotEntry> = HKLM_POLICY_SPECS
                .iter()
                .map(|spec| RegistrySnapshotEntry {
                    subkey: spec.subkey,
                    value_name: spec.value_name,
                    original_value: read_hklm_dword(spec.subkey, spec.value_name),
                })
                .collect();

            for spec in HKLM_POLICY_SPECS {
                write_hklm_dword(spec.subkey, spec.value_name, spec.lockdown_value);
            }

            let wuauserv_was_running = pause_wuauserv();
            *guard = Some(ActiveLockdownState {
                client_pid,
                hklm_backup,
                wuauserv_was_running,
            });
        }

        spawn_client_watchdog(client_pid);
        Ok(())
    }

    pub fn restore_all_policies() {
        let state = ACTIVE_LOCKDOWN.lock().ok().and_then(|mut g| g.take());
        if let Some(state) = state {
            unsafe {
                for entry in state.hklm_backup {
                    match entry.original_value {
                        Some(val) => write_hklm_dword(entry.subkey, entry.value_name, val),
                        None => delete_hklm_value(entry.subkey, entry.value_name),
                    }
                }
                restore_wuauserv(state.wuauserv_was_running);
            }
        }
    }

    unsafe fn verify_pipe_client(pipe: HANDLE) -> Result<u32, String> {
        let mut pid = 0u32;
        GetNamedPipeClientProcessId(pipe, &mut pid)
            .map_err(|e| format!("GetNamedPipeClientProcessId failed: {e}"))?;

        let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
            .map_err(|e| format!("OpenProcess failed for PID {pid}: {e}"))?;

        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let qres = QueryFullProcessImageNameW(
            proc,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(proc);
        qres.map_err(|e| format!("QueryFullProcessImageNameW failed: {e}"))?;

        let client_str = String::from_utf16_lossy(&buf[..len as usize]);
        let service_exe = std::env::current_exe().map_err(|e| e.to_string())?;
        if !is_trusted_client_exe_path(&service_exe, Path::new(&client_str)) {
            return Err(format!("Untrusted client executable: {client_str}"));
        }
        Ok(pid)
    }

    unsafe fn create_restricted_pipe() -> Result<HANDLE, String> {
        let sddl_w = to_wide_null(PIPE_SDDL);
        let mut sd = PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            PCWSTR(sddl_w.as_ptr()),
            SDDL_REVISION_1,
            &mut sd,
            None,
        )
        .map_err(|e| format!("ConvertStringSecurityDescriptorToSecurityDescriptorW failed: {e}"))?;

        let sa = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd.0,
            bInheritHandle: false.into(),
        };

        let pipe_w = to_wide_null(PIPE_NAME);
        let handle = CreateNamedPipeW(
            PCWSTR(pipe_w.as_ptr()),
            PIPE_ACCESS_DUPLEX,
            PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            4,
            4096,
            4096,
            0,
            Some(&sa),
        );

        let _ = LocalFree(HLOCAL(sd.0));

        if handle == INVALID_HANDLE_VALUE {
            Err(format!("CreateNamedPipeW failed: {:?}", GetLastError()))
        } else {
            Ok(handle)
        }
    }

    fn handle_client_request(actual_pid: u32, raw: &str) -> ServiceResponse {
        let Ok(cmd) = serde_json::from_str::<ServiceCommand>(raw.trim()) else {
            return ServiceResponse::err("Invalid JSON command");
        };

        match cmd {
            ServiceCommand::Ping => ServiceResponse::success(),
            ServiceCommand::EngageLockdown { client_pid, .. } => {
                if client_pid != actual_pid {
                    return ServiceResponse::err("Client PID mismatch");
                }
                match engage_all_policies(actual_pid) {
                    Ok(()) => ServiceResponse::success(),
                    Err(e) => ServiceResponse::err(e),
                }
            }
            ServiceCommand::ReleaseLockdown { client_pid } => {
                if client_pid != actual_pid {
                    return ServiceResponse::err("Client PID mismatch");
                }
                restore_all_policies();
                ServiceResponse::success()
            }
        }
    }

    pub fn run_pipe_server_loop() {
        while !STOP_REQUESTED.load(Ordering::SeqCst) {
            unsafe {
                let Ok(pipe) = create_restricted_pipe() else {
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    continue;
                };

                if ConnectNamedPipe(pipe, None).is_ok() {
                    let response = match verify_pipe_client(pipe) {
                        Ok(actual_pid) => {
                            let mut buf = [0u8; 4096];
                            let mut read_bytes = 0u32;
                            if ReadFile(pipe, Some(&mut buf), Some(&mut read_bytes), None).is_ok() {
                                let raw = String::from_utf8_lossy(&buf[..read_bytes as usize]);
                                handle_client_request(actual_pid, &raw)
                            } else {
                                ServiceResponse::err("Failed to read request from pipe")
                            }
                        }
                        Err(err) => ServiceResponse::err(err),
                    };

                    if let Ok(mut json) = serde_json::to_string(&response) {
                        json.push('\n');
                        let mut written = 0u32;
                        let _ = WriteFile(pipe, Some(json.as_bytes()), Some(&mut written), None);
                        let _ = FlushFileBuffers(pipe);
                    }
                    let _ = DisconnectNamedPipe(pipe);
                }
                let _ = CloseHandle(pipe);
            }
        }
        restore_all_policies();
    }

    fn set_service_status_state(state: SERVICE_STATUS_CURRENT_STATE, controls: u32) {
        if let Ok(guard) = SERVICE_STATUS_HANDLE_VAL.lock() {
            if let Some(raw_handle) = *guard {
                let handle = SERVICE_STATUS_HANDLE(raw_handle as *mut c_void);
                let status = SERVICE_STATUS {
                    dwServiceType: SERVICE_WIN32_OWN_PROCESS,
                    dwCurrentState: state,
                    dwControlsAccepted: controls,
                    dwWin32ExitCode: 0,
                    dwServiceSpecificExitCode: 0,
                    dwCheckPoint: 0,
                    dwWaitHint: 0,
                };
                unsafe {
                    let _ = SetServiceStatus(handle, &status);
                }
            }
        }
    }

    unsafe extern "system" fn service_ctrl_handler(
        control: u32,
        _event_type: u32,
        _event_data: *mut c_void,
        _context: *mut c_void,
    ) -> u32 {
        match control {
            SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => {
                set_service_status_state(SERVICE_STOP_PENDING, 0);
                STOP_REQUESTED.store(true, Ordering::SeqCst);
                restore_all_policies();
                0
            }
            SERVICE_CONTROL_INTERROGATE => 0,
            _ => 0,
        }
    }

    unsafe extern "system" fn service_main(_argc: u32, _argv: *mut PWSTR) {
        let name_w = to_wide_null(SERVICE_NAME);
        let Ok(handle) =
            RegisterServiceCtrlHandlerExW(PCWSTR(name_w.as_ptr()), Some(service_ctrl_handler), None)
        else {
            return;
        };

        if let Ok(mut guard) = SERVICE_STATUS_HANDLE_VAL.lock() {
            *guard = Some(handle.0 as isize);
        }

        set_service_status_state(SERVICE_START_PENDING, 0);
        set_service_status_state(
            SERVICE_RUNNING,
            SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN,
        );

        run_pipe_server_loop();

        set_service_status_state(SERVICE_STOPPED, 0);
    }

    pub fn run() {
        if std::env::args().any(|a| a == "--console") {
            run_pipe_server_loop();
            return;
        }

        let mut name_w = to_wide_null(SERVICE_NAME);
        let table = [
            SERVICE_TABLE_ENTRYW {
                lpServiceName: PWSTR(name_w.as_mut_ptr()),
                lpServiceProc: Some(service_main),
            },
            SERVICE_TABLE_ENTRYW::default(),
        ];

        unsafe {
            if let Err(err) = StartServiceCtrlDispatcherW(table.as_ptr()) {
                if err.code() == ERROR_FAILED_SERVICE_CONTROLLER_CONNECT.to_hresult() {
                    run_pipe_server_loop();
                }
            }
        }
    }
}

#[cfg(target_os = "windows")]
fn main() {
    win_service::run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_trusted_client_exe_in_same_dir() {
        let svc = PathBuf::from(r"C:\Program Files\CodeSkill LockDown\CodeSkillLockDownService.exe");
        let cli = PathBuf::from(r"C:\Program Files\CodeSkill LockDown\CodeSkill LockDown.exe");
        assert!(is_trusted_client_exe_path(&svc, &cli));
    }

    #[test]
    fn test_rejects_untrusted_client_exe_or_unc() {
        let svc = PathBuf::from(r"C:\Program Files\CodeSkill LockDown\CodeSkillLockDownService.exe");
        let bad_name = PathBuf::from(r"C:\Program Files\CodeSkill LockDown\powershell.exe");
        let temp_dir = PathBuf::from(r"C:\Users\student\AppData\Local\Temp\codeskill-lockdown.exe");
        let unc = PathBuf::from(r"\\attacker\share\codeskill-lockdown.exe");

        assert!(!is_trusted_client_exe_path(&svc, &bad_name));
        assert!(!is_trusted_client_exe_path(&svc, &temp_dir));
        assert!(!is_trusted_client_exe_path(&svc, &unc));
    }

    #[test]
    fn test_service_command_serialization() {
        let cmd = ServiceCommand::EngageLockdown {
            client_pid: 4242,
            user_sid: None,
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let decoded: ServiceCommand = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, cmd);
    }

    #[test]
    fn test_sddl_contains_expected_principals() {
        assert!(PIPE_SDDL.contains("(A;;GA;;;SY)"));
        assert!(PIPE_SDDL.contains("(A;;GA;;;BA)"));
        assert!(PIPE_SDDL.contains("(A;;GRGW;;;IU)"));
    }
}

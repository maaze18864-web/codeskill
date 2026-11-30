use serde::Deserialize;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

#[derive(Clone, Copy)]
pub(crate) struct AssessmentPolicy {
    pub camera: bool,
    pub microphone: bool,
    pub proctored: bool,
    close_other_apps: bool,
    pub detect_tab_switch: bool,
    pub block_copy_paste: bool,
}

impl AssessmentPolicy {
    pub fn check_background_apps(self) -> bool {
        self.proctored || self.close_other_apps
    }
}

pub(crate) type PolicyResult = Result<AssessmentPolicy, &'static str>;

#[derive(Deserialize)]
struct Overview {
    success: bool,
    assessment: Assessment,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Assessment {
    id: String,
    code: Option<String>,
    proctoring: Option<Proctoring>,
    security_policy: Option<SecurityPolicy>,
    require_close_other_apps: bool,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Proctoring {
    mode: Option<ProctoringMode>,
    require_camera: Option<bool>,
    enable_webcam: Option<bool>,
    use_camera: Option<bool>,
    require_microphone: Option<bool>,
    enable_microphone: Option<bool>,
    use_microphone: Option<bool>,
    detect_tab_switch: Option<bool>,
    block_copy_paste: Option<bool>,
}

#[derive(Deserialize)]
enum ProctoringMode {
    #[serde(rename = "fully_proctored")]
    Full,
    #[serde(rename = "partial_proctored")]
    Partial,
    #[serde(rename = "non_proctored")]
    Disabled,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SecurityPolicy {
    proctoring_mode: Option<SecurityProctoringMode>,
    disable_clipboard: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "UPPERCASE")]
enum SecurityProctoringMode {
    None,
    Basic,
    Standard,
    Strict,
}

fn parse_overview(body: &[u8], assessment_id: &str) -> PolicyResult {
    let overview: Overview = serde_json::from_slice(body)
        .map_err(|_| "The server returned an invalid LockDown assessment policy.")?;
    if !overview.success
        || (overview.assessment.id != assessment_id
            && overview.assessment.code.as_deref() != Some(assessment_id))
    {
        return Err("The server did not verify the requested LockDown assessment.");
    }
    let proctoring = overview.assessment.proctoring.unwrap_or_default();
    let security = overview.assessment.security_policy.unwrap_or_default();
    let proctored = match proctoring.mode {
        Some(ProctoringMode::Disabled) => false,
        Some(ProctoringMode::Full | ProctoringMode::Partial) => true,
        None => !matches!(security.proctoring_mode, Some(SecurityProctoringMode::None)),
    };
    let proctored_media =
        proctored && !matches!(security.proctoring_mode, Some(SecurityProctoringMode::None));
    let camera_settings = [
        proctoring.require_camera,
        proctoring.enable_webcam,
        proctoring.use_camera,
    ];
    let microphone_settings = [
        proctoring.require_microphone,
        proctoring.enable_microphone,
        proctoring.use_microphone,
    ];
    Ok(AssessmentPolicy {
        camera: proctored_media && !camera_settings.contains(&Some(false)),
        microphone: proctored_media
            && !microphone_settings.contains(&Some(false))
            && (microphone_settings.contains(&Some(true))
                || matches!(
                    security.proctoring_mode,
                    Some(SecurityProctoringMode::Strict)
                )),
        proctored,
        close_other_apps: overview.assessment.require_close_other_apps,
        detect_tab_switch: proctoring.detect_tab_switch != Some(false),
        block_copy_paste: security.disable_clipboard == Some(true)
            || proctoring.block_copy_paste != Some(false),
    })
}

struct InternetHandle(*mut c_void);

impl InternetHandle {
    fn new(handle: *mut c_void) -> windows::core::Result<Self> {
        if handle.is_null() {
            Err(windows::core::Error::from_win32())
        } else {
            Ok(Self(handle))
        }
    }
}

impl Drop for InternetHandle {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

pub fn fetch(origin: &str, assessment_id: &str, token: &str) -> PolicyResult {
    let url = url::Url::parse(origin).map_err(|_| "Invalid CodeSkill portal address.")?;
    if url.scheme() != "https" || crate::config::launch_origin(origin).is_none() {
        return Err("Open the assessment from your secure CodeSkill portal.");
    }
    if token.is_empty() || !token.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err("Sign in to CodeSkill and launch the assessment again.");
    }
    let host = HSTRING::from(url.host_str().ok_or("Invalid CodeSkill portal address.")?);
    let path = HSTRING::from(format!("/api/assessments/{assessment_id}/overview"));
    let headers: Vec<u16> = format!(
        "Authorization: Bearer {token}\r\nAccept: application/json\r\nCache-Control: no-cache\r\n"
    )
    .encode_utf16()
    .collect();
    let (status, body) = unsafe {
        request(&host, url.port().unwrap_or(443), &path, &headers)
    }.map_err(|_| "Could not contact CodeSkill to verify assessment requirements. Check your connection and launch again.")?;

    match status {
        200 => parse_overview(&body, assessment_id),
        401 | 403 => Err("Sign in to CodeSkill and launch the assessment again. If it still fails, contact your assessment administrator."),
        _ => Err("CodeSkill could not verify assessment requirements. Reopen the assessment from the student portal."),
    }
}

unsafe fn request(
    host: &HSTRING,
    port: u16,
    path: &HSTRING,
    headers: &[u16],
) -> windows::core::Result<(u32, Vec<u8>)> {
    let started = std::time::Instant::now();
    let session = InternetHandle::new(WinHttpOpen(
        w!("CodeSkill LockDown/1.0.0"),
        WINHTTP_ACCESS_TYPE_NO_PROXY,
        PCWSTR::null(),
        PCWSTR::null(),
        0,
    ))?;
    WinHttpSetTimeouts(session.0, 3_000, 3_000, 3_000, 5_000)?;
    let connection = InternetHandle::new(WinHttpConnect(session.0, host, port, 0))?;
    let request = InternetHandle::new(WinHttpOpenRequest(
        connection.0,
        w!("GET"),
        path,
        PCWSTR::null(),
        PCWSTR::null(),
        null(),
        WINHTTP_FLAG_SECURE,
    ))?;
    WinHttpSetOption(
        Some(request.0),
        WINHTTP_OPTION_DISABLE_FEATURE,
        Some(&(WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_AUTHENTICATION).to_ne_bytes()),
    )?;
    WinHttpSendRequest(request.0, Some(headers), None, 0, 0, 0)?;
    WinHttpReceiveResponse(request.0, null_mut())?;
    let mut status = 0u32;
    let mut size = std::mem::size_of_val(&status) as u32;
    WinHttpQueryHeaders(
        request.0,
        WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
        PCWSTR::null(),
        Some((&mut status as *mut u32).cast()),
        &mut size,
        null_mut(),
    )?;
    let mut body = Vec::new();
    if status == 200 {
        let mut buffer = [0u8; 8192];
        loop {
            let mut read = 0u32;
            WinHttpReadData(
                request.0,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                &mut read,
            )?;
            if read == 0 {
                break;
            }
            if started.elapsed() > std::time::Duration::from_secs(12)
                || body.len() + read as usize > 1024 * 1024
            {
                return Err(windows::core::Error::from_hresult(
                    windows::Win32::Foundation::E_FAIL,
                ));
            }
            body.extend_from_slice(&buffer[..read as usize]);
        }
    }
    Ok((status, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_media_and_process_policy_from_matching_overview() {
        let response = br#"{"success":true,"assessment":{"id":"exam","proctoring":{"mode":"non_proctored"},"securityPolicy":{},"requireCloseOtherApps":false}}"#;
        let policy = parse_overview(response, "exam").unwrap();
        assert!(
            !policy.proctored && !policy.camera && !policy.microphone && !policy.close_other_apps
        );
        assert!(parse_overview(response, "other-exam").is_err());

        let response = br#"{"success":true,"assessment":{"id":"exam","proctoring":{"mode":"fully_proctored","useCamera":false},"securityPolicy":{"proctoringMode":"STRICT"},"requireCloseOtherApps":true}}"#;
        let policy = parse_overview(response, "exam").unwrap();
        assert!(policy.proctored && !policy.camera && policy.microphone && policy.close_other_apps);
    }
}

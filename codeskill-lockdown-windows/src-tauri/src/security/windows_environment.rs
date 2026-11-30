use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};

pub fn check_virtual_machine_detailed() -> (bool, Vec<String>) {
    // Firmware and hypervisor information is stable for the life of the process.
    static ENVIRONMENT: std::sync::OnceLock<(bool, Vec<String>)> = std::sync::OnceLock::new();
    ENVIRONMENT
        .get_or_init(|| {
            let bios = w!("HARDWARE\\DESCRIPTION\\System\\BIOS");
            let firmware = [
                registry_string(bios, w!("SystemManufacturer")),
                registry_string(bios, w!("SystemProductName")),
                registry_string(bios, w!("BIOSVendor")),
            ];
            let guest = registry_string(
                w!("SOFTWARE\\Microsoft\\Virtual Machine\\Guest\\Parameters"),
                w!("VirtualMachineName"),
            )
            .is_some_and(|name| !name.is_empty());
            let (vendor, nested) = hypervisor_identity();
            let indicators = guest_indicators(&firmware, vendor.as_deref(), nested, guest);
            (!indicators.is_empty(), indicators)
        })
        .clone()
}

fn registry_string(key: PCWSTR, name: PCWSTR) -> Option<String> {
    let mut value = [0u16; 256];
    let mut bytes = std::mem::size_of_val(&value) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key,
            name,
            RRF_RT_REG_SZ,
            None,
            Some(value.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let length = value.iter().position(|&ch| ch == 0).unwrap_or(value.len());
    Some(
        String::from_utf16_lossy(&value[..length])
            .trim()
            .to_string(),
    )
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
fn hypervisor_identity() -> (Option<String>, bool) {
    #[cfg(target_arch = "x86")]
    use core::arch::x86::__cpuid;
    #[cfg(target_arch = "x86_64")]
    use core::arch::x86_64::__cpuid;
    #[allow(unused_unsafe)]
    unsafe {
        if __cpuid(1).ecx & (1 << 31) == 0 {
            return (None, false);
        }
        let signature = __cpuid(0x40000000);
        let mut bytes = [0u8; 12];
        bytes[..4].copy_from_slice(&signature.ebx.to_le_bytes());
        bytes[4..8].copy_from_slice(&signature.ecx.to_le_bytes());
        bytes[8..].copy_from_slice(&signature.edx.to_le_bytes());
        let vendor = String::from_utf8_lossy(&bytes)
            .trim_matches('\0')
            .trim()
            .to_string();
        let nested = vendor == "Microsoft Hv"
            && signature.eax >= 0x40000004
            && __cpuid(0x40000001).eax == u32::from_le_bytes(*b"Hv#1")
            && __cpuid(0x40000004).eax & (1 << 12) != 0;
        (Some(vendor), nested)
    }
}

#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
fn hypervisor_identity() -> (Option<String>, bool) {
    (None, false)
}

fn guest_indicators(
    firmware: &[Option<String>; 3],
    vendor: Option<&str>,
    nested: bool,
    guest_registry: bool,
) -> Vec<String> {
    let mut indicators = Vec::new();
    for value in firmware.iter().flatten() {
        let lower = value.to_ascii_lowercase();
        if [
            "virtualbox",
            "vmware",
            "qemu",
            "kvm",
            "virtual machine",
            "hyper-v",
            "parallels",
            "bhyve",
            "bochs",
            "xen",
        ]
        .iter()
        .any(|marker| lower.contains(marker))
        {
            indicators.push(format!("Windows firmware reports '{value}'"));
        }
    }
    if guest_registry {
        indicators.push("Hyper-V guest integration reports a virtual machine name".to_string());
    }
    if nested {
        indicators.push("Microsoft hypervisor reports nested virtualization".to_string());
    }
    // VBS, WSL2 and Hyper-V can all expose Microsoft Hv on a physical host.
    if let Some(vendor) = vendor.filter(|vendor| !matches!(*vendor, "" | "Microsoft Hv")) {
        indicators.push(format!(
            "CPUID reports a non-Microsoft hypervisor ('{vendor}')"
        ));
    }
    indicators
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_hypervisor_is_distinguished_from_vm() {
        let physical = [Some("Lenovo".into()), Some("ThinkPad".into()), None];
        let virtual_machine = [
            Some("Microsoft Corporation".into()),
            Some("Virtual Machine".into()),
            None,
        ];
        let unknown = [None, None, None];
        assert!(guest_indicators(&physical, Some("Microsoft Hv"), false, false).is_empty());
        assert!(guest_indicators(&unknown, Some(""), false, false).is_empty());
        assert!(!guest_indicators(&virtual_machine, Some("Microsoft Hv"), false, false).is_empty());
        assert!(!guest_indicators(&unknown, Some("Microsoft Hv"), true, false).is_empty());
        assert!(!guest_indicators(&unknown, Some("Microsoft Hv"), false, true).is_empty());
        assert!(!guest_indicators(&unknown, Some("VMwareVMware"), false, false).is_empty());
    }
}

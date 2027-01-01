use crate::hid_util::HidDeviceEntry;
use crate::model::DeviceBattery;

#[derive(Default, Clone)]
pub struct HidReport;

impl HidReport {
    pub fn summary(&self) -> String {
        String::new()
    }
}

#[derive(Clone, Copy)]
pub struct ProbeKey(&'static str, usize);

#[derive(Clone, Copy)]
pub enum IoOutcome {
    Ok,
    Read,
    Write,
    Timeout,
    Short,
    Error,
}

pub fn capture<T>(f: impl FnOnce() -> T) -> (T, HidReport) {
    (f(), HidReport)
}

pub fn inventory(_entries: &[HidDeviceEntry]) {}

pub fn probe(_provider: &'static str, f: impl FnOnce() -> Vec<DeviceBattery>) -> Vec<DeviceBattery> {
    f()
}

pub fn opened(_path: &[u16], _success: bool) -> Option<ProbeKey> {
    None
}

pub fn io(_key: Option<ProbeKey>, _outcome: IoOutcome) {}

pub fn listener_result(_path: &[u16], _describe: impl FnOnce() -> String) {}

pub fn protocol_result(_path: &[u16], _describe: impl FnOnce() -> String) {}

pub fn interface_name(path: &str) -> String {
    let lower = path.to_ascii_lowercase();
    let device = lower.split('#').nth(1).unwrap_or(&lower);
    let mut parts: Vec<&str> = device
        .split('&')
        .filter(|component| {
            component
                .strip_prefix("mi_")
                .or_else(|| component.strip_prefix("col"))
                .is_some_and(|tail| {
                    tail.len() == 2 && tail.bytes().all(|byte| byte.is_ascii_hexdigit())
                })
        })
        .collect();
    if lower.starts_with(r"\\?\bth") || lower.contains("00001124") || lower.contains("00001812") {
        parts.push("bt");
    }
    if parts.is_empty() {
        "-".to_owned()
    } else {
        parts.join("&")
    }
}

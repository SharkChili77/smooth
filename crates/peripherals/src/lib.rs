#![allow(
    dead_code,
    unused_imports,
    unused_variables,
    clippy::all
)]

pub mod config;
pub mod diagnostics;
pub mod hid_util;
pub mod history;
pub mod model;
pub mod providers;
pub mod windows_sys;

use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

pub use model::{BatteryParts, ChargeStatus, ConnectionType, DeviceBattery, DeviceKind};

pub(crate) fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(crate) fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub struct Poller {
    inner: providers::DevicePoller,
}

impl Poller {
    pub fn new() -> Self {
        Self {
            inner: providers::DevicePoller::new(history::BatteryHistory::ephemeral()),
        }
    }

    /// Runs one full scan of HID / XInput / BLE peripheral batteries.
    pub fn poll(&mut self) -> Vec<DeviceBattery> {
        let paused = HashMap::new();
        let disabled = HashSet::new();
        self.inner.poll_all_with_flags(false, false, &paused, &disabled)
    }
}

impl Default for Poller {
    fn default() -> Self {
        Self::new()
    }
}

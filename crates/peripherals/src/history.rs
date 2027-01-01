use crate::model::{BatteryEta, ChargeStatus, DeviceKind};

#[derive(Clone, Default)]
pub struct DeviceStats;

#[derive(Default)]
pub struct BatteryHistory;

impl BatteryHistory {
    pub fn load() -> Self {
        Self
    }
    pub fn ephemeral() -> Self {
        Self
    }
    pub fn save_if_needed(&mut self, _now_unix: u64, _force: bool) {}
    pub fn record_and_compute(
        &mut self,
        _key: &str,
        _kind: DeviceKind,
        _name: &str,
        _now_unix: u64,
        _fresh_percent: Option<u8>,
        _status: ChargeStatus,
    ) -> (Option<BatteryEta>, Option<u32>, Vec<u8>) {
        (None, None, Vec::new())
    }
    pub fn migrate_device_key(&mut self, _old: &str, _new: &str) {}
    pub fn merge_device_history(&mut self, _old: &str, _new: &str) {}
    pub fn last_known_percent(&self, _key: &str, _now_unix: u64, _max_age: u64) -> Option<u8> {
        None
    }
    pub fn stats_for(&self, _key: &str, _kind: DeviceKind, _name: &str, _now_unix: u64) -> DeviceStats {
        DeviceStats
    }
}

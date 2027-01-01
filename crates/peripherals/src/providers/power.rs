use crate::hid_util::HidDeviceEntry;
use crate::model::DeviceBattery;

pub fn poll(_include_system: bool) -> Option<DeviceBattery> {
    None
}

pub fn poll_power(_hid: &[HidDeviceEntry], _enabled: bool) -> Vec<DeviceBattery> {
    Vec::new()
}

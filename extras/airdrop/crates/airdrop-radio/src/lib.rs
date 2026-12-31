// SPDX-License-Identifier: GPL-2.0-only
// Modified for Smooth AirDrop, 2027-01-01. See NOTICE.md for provenance.
//! RTL8852CE-focused on-demand driver and AWDL radio orchestrator.

pub mod card;
pub mod network;
pub mod recovery;
pub mod runtime;
pub mod session;

use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
pub struct HardwareStatus {
    pub elevated: bool,
    pub wired_ethernet_up: bool,
    pub current_wifi_profile: Option<String>,
    pub country: String,
    pub preferred_channel: i32,
    pub card_found: bool,
    pub card_family: Option<String>,
    pub card_instance_id: Option<String>,
    pub card_service: Option<String>,
    pub card_inf: Option<String>,
    pub card_bound_to_proxy: bool,
    pub concurrent_wifi_supported: bool,
    pub network_impact_note: String,
    pub runtime_ready: bool,
    pub runtime_error: Option<String>,
}

pub fn inspect_status(runtime_dir: Option<&Path>) -> HardwareStatus {
    let elevated = card::is_elevated();
    let wired_ethernet_up = network::wired_ethernet_up();
    let current_wifi_profile = network::current_wifi_profile();
    let country = network::system_country_code();
    let preferred_channel = network::preferred_awdl_channel(&country);
    let card = card::find_card(None);
    let runtime = runtime::RuntimeAssets::discover(runtime_dir);

    let network_impact_note = if wired_ethernet_up {
        "有线以太网在线：发送 AirDrop 时只临时借用 RTL8852CE，不会影响有线网速与稳定性".into()
    } else {
        "当前仅使用 Wi-Fi：RTL8852CE 的 devourer 射频后端不支持并发联网（仅按需接管），发送期间将短暂借用无线网卡并在发送结束瞬间自动归还重连".into()
    };

    HardwareStatus {
        elevated,
        wired_ethernet_up,
        current_wifi_profile,
        country,
        preferred_channel,
        card_found: card.is_some(),
        card_family: card.as_ref().map(|c| c.family_name.clone()),
        card_instance_id: card.as_ref().map(|c| c.instance_id.clone()),
        card_service: card.as_ref().map(|c| c.service.clone()),
        card_inf: card.as_ref().map(|c| c.inf_path.clone()),
        card_bound_to_proxy: card.as_ref().is_some_and(card::CardInfo::bound_to_proxy),
        concurrent_wifi_supported: false,
        network_impact_note,
        runtime_ready: runtime.is_ok(),
        runtime_error: runtime.err(),
    }
}

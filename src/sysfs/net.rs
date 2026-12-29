//! Neutral network-interface inventory snapshot and hook contract.
//!
//! Linux `net` class naming, majors and attributes live in
//! `abi-linux/src/linux_views/sysfs`.

use alloc::string::String;
use alloc::vec::Vec;

use kernel_core::sync::SpinLock;

/// Complete network-interface snapshot for synthetic device views.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetDeviceInfo {
    pub name: String,
    pub ifindex: u32,
    pub iflink: u32,
    pub arp_type: u32,
    pub addr_len: u8,
    pub addr_assign_type: u8,
    pub dev_id: u32,
    pub flags: u32,
    pub mtu: u32,
    pub address: String,
    pub operstate: String,
    pub carrier: u8,
    pub speed: Option<u32>,
}

impl NetDeviceInfo {
    /// Default ethernet-shaped snapshot used by callers and tests.
    pub fn new(name: &str, ifindex: u32, arp_type: u32, address: &str) -> Self {
        Self {
            name: String::from(name),
            ifindex,
            iflink: ifindex,
            arp_type,
            addr_len: 6,
            addr_assign_type: 0,
            dev_id: 0,
            flags: 0,
            mtu: if arp_type == 772 { 65536 } else { 1500 },
            address: String::from(address),
            operstate: String::from("unknown"),
            carrier: 0,
            speed: None,
        }
    }
}

/// Callback returning the live network-interface inventory.
pub type NetDevicesHook = fn() -> Vec<NetDeviceInfo>;

static NET_DEVICES_HOOK: SpinLock<Option<NetDevicesHook>> = SpinLock::new(None);

/// Install the kernel hook that returns the live network inventory.
pub fn set_net_devices_hook(hook: NetDevicesHook) {
    *NET_DEVICES_HOOK.lock() = Some(hook);
}

/// Remove the network hook.
pub fn clear_net_devices_hook() {
    *NET_DEVICES_HOOK.lock() = None;
}

/// Snapshot reported by the installed hook, or `None` when unset.
pub fn snapshot() -> Option<Vec<NetDeviceInfo>> {
    let hook = *NET_DEVICES_HOOK.lock();
    hook.map(|hook| hook())
}

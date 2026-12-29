//! Neutral input-device inventory snapshot and hook contract.
//!
//! Linux input class naming, majors and attribute catalogs live in
//! `abi-linux/src/linux_views/sysfs`. Kernels register a snapshot provider
//! through [`set_input_devices_hook`]; without one the Linux view falls back
//! to its lab inventory.

use alloc::string::String;
use alloc::vec::Vec;

use kernel_core::sync::SpinLock;

/// Number of 64-bit words in the key-capability bitmap (`KEY_CNT = 0x300`).
pub const INPUT_KEY_WORDS: usize = 12;
/// Number of absolute axes tracked by the input ioctl surface (`ABS_MAX + 1`).
pub const INPUT_ABS_COUNT: usize = 64;

/// Range and resolution metadata of one absolute axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputAbsInfo {
    pub minimum: i32,
    pub maximum: i32,
    pub fuzz: i32,
    pub flat: i32,
    pub resolution: i32,
}

/// Complete identity and capability snapshot of one input device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputDeviceInfo {
    pub name: String,
    pub phys: String,
    pub uniq: String,
    pub bustype: u16,
    pub vendor: u16,
    pub product: u16,
    pub version: u16,
    pub ev_bits: u64,
    pub key_bits: [u64; INPUT_KEY_WORDS],
    pub rel_bits: u64,
    pub abs_bits: u64,
    pub msc_bits: u64,
    pub sw_bits: u64,
    pub led_bits: u64,
    pub snd_bits: u64,
    pub ff_bits: u64,
    pub prop_bits: u64,
    pub abs_info: [InputAbsInfo; INPUT_ABS_COUNT],
}

impl Default for InputDeviceInfo {
    fn default() -> Self {
        Self {
            name: String::new(),
            phys: String::new(),
            uniq: String::new(),
            bustype: 0,
            vendor: 0,
            product: 0,
            version: 0,
            ev_bits: 0,
            key_bits: [0; INPUT_KEY_WORDS],
            rel_bits: 0,
            abs_bits: 0,
            msc_bits: 0,
            sw_bits: 0,
            led_bits: 0,
            snd_bits: 0,
            ff_bits: 0,
            prop_bits: 0,
            abs_info: [InputAbsInfo::default(); INPUT_ABS_COUNT],
        }
    }
}

impl InputDeviceInfo {
    /// Snapshot with the given product name and zeroed capabilities.
    pub fn new(name: &str) -> Self {
        Self {
            name: String::from(name),
            ..Self::default()
        }
    }
}

/// Callback returning the live input-device inventory.
pub type InputDevicesHook = fn() -> Vec<InputDeviceInfo>;

static INPUT_DEVICES_HOOK: SpinLock<Option<InputDevicesHook>> = SpinLock::new(None);

/// Install the kernel hook that returns the live input inventory.
pub fn set_input_devices_hook(hook: InputDevicesHook) {
    *INPUT_DEVICES_HOOK.lock() = Some(hook);
}

/// Remove the input hook.
pub fn clear_input_devices_hook() {
    *INPUT_DEVICES_HOOK.lock() = None;
}

/// Snapshot reported by the installed hook, or `None` when unset.
pub fn snapshot() -> Option<Vec<InputDeviceInfo>> {
    let hook = *INPUT_DEVICES_HOOK.lock();
    hook.map(|hook| hook())
}

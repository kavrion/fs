//! Neutral input-device inventory snapshot and hook contract.
//!
//! Kernel input providers publish product metadata, dynamically sized
//! capability bitmaps and absolute-axis metadata through this snapshot.
//! Personality-specific class naming, bitmap widths and attribute rendering
//! live in `abi-linux/src/linux_views/sysfs`.

use alloc::string::String;
use alloc::vec::Vec;

use kernel_core::sync::SpinLock;

/// Dynamically sized little-endian capability bitmap.
///
/// Each stored word holds 64 consecutive capability bits; bits beyond the
/// stored words are implicitly clear. The neutral snapshot does not impose a
/// maximum bitmap width or absolute-axis count.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputBitmap {
    words: Vec<u64>,
}

impl InputBitmap {
    /// Empty capability bitmap.
    pub const fn new() -> Self {
        Self { words: Vec::new() }
    }

    /// Build a bitmap from little-endian 64-bit words.
    pub fn from_words(words: Vec<u64>) -> Self {
        Self { words }
    }

    /// Build a bitmap from little-endian bytes, zero-padding the final word.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let mut words = Vec::with_capacity(bytes.len().div_ceil(8));
        for chunk in bytes.chunks(8) {
            let mut word = [0u8; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            words.push(u64::from_le_bytes(word));
        }
        Self { words }
    }

    /// Stored 64-bit words in little-endian order.
    pub fn as_words(&self) -> &[u64] {
        &self.words
    }

    /// Consume the bitmap and return its stored words.
    pub fn into_words(self) -> Vec<u64> {
        self.words
    }

    /// Number of stored 64-bit words.
    pub fn len(&self) -> usize {
        self.words.len()
    }

    /// Whether the bitmap stores no words.
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// Word at `index`, or zero when outside the stored width.
    pub fn word(&self, index: usize) -> u64 {
        self.words.get(index).copied().unwrap_or(0)
    }
}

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
    pub ev_bits: InputBitmap,
    pub key_bits: InputBitmap,
    pub rel_bits: InputBitmap,
    pub abs_bits: InputBitmap,
    pub msc_bits: InputBitmap,
    pub sw_bits: InputBitmap,
    pub led_bits: InputBitmap,
    pub snd_bits: InputBitmap,
    pub ff_bits: InputBitmap,
    pub prop_bits: InputBitmap,
    pub abs_info: Vec<InputAbsInfo>,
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
            ev_bits: InputBitmap::new(),
            key_bits: InputBitmap::new(),
            rel_bits: InputBitmap::new(),
            abs_bits: InputBitmap::new(),
            msc_bits: InputBitmap::new(),
            sw_bits: InputBitmap::new(),
            led_bits: InputBitmap::new(),
            snd_bits: InputBitmap::new(),
            ff_bits: InputBitmap::new(),
            prop_bits: InputBitmap::new(),
            abs_info: Vec::new(),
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

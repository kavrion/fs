//! Neutral network-interface inventory snapshot and hook contract.
//!
//! The snapshot carries semantic link metadata (device kind, link flags,
//! operational state and addressing) without personality wire numbers or
//! attribute strings. Personality-specific `net` class naming, encoding and
//! attribute text live in `abi-linux/src/linux_views/sysfs`.

use alloc::string::String;
use alloc::vec::Vec;

use kernel_core::sync::SpinLock;

/// Link-layer device kind in the neutral network model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetDeviceType {
    Loopback,
    Ethernet,
    Other(u16),
}

/// Semantic link flags in the neutral network model.
///
/// Bit positions are Kavrion-internal and unrelated to any userspace ABI flag
/// encoding. Personality views translate these semantic bits at their boundary.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NetLinkFlags(pub u64);

impl NetLinkFlags {
    const BIT_BASE: u64 = 32;
    pub const EMPTY: Self = Self(0);
    pub const UP: Self = Self(1 << Self::BIT_BASE);
    pub const BROADCAST: Self = Self(1 << (Self::BIT_BASE + 1));
    pub const DEBUG: Self = Self(1 << (Self::BIT_BASE + 2));
    pub const LOOPBACK: Self = Self(1 << (Self::BIT_BASE + 3));
    pub const POINTOPOINT: Self = Self(1 << (Self::BIT_BASE + 4));
    pub const NOTRAILERS: Self = Self(1 << (Self::BIT_BASE + 5));
    pub const RUNNING: Self = Self(1 << (Self::BIT_BASE + 6));
    pub const NOARP: Self = Self(1 << (Self::BIT_BASE + 7));
    pub const PROMISC: Self = Self(1 << (Self::BIT_BASE + 8));
    pub const MASTER: Self = Self(1 << (Self::BIT_BASE + 9));
    pub const SLAVE: Self = Self(1 << (Self::BIT_BASE + 10));
    pub const MULTICAST: Self = Self(1 << (Self::BIT_BASE + 11));
    pub const PORTSEL: Self = Self(1 << (Self::BIT_BASE + 12));
    pub const DYNAMIC: Self = Self(1 << (Self::BIT_BASE + 13));
    pub const LOWER_UP: Self = Self(1 << (Self::BIT_BASE + 14));
    pub const DORMANT: Self = Self(1 << (Self::BIT_BASE + 15));
    pub const ECHO: Self = Self(1 << (Self::BIT_BASE + 16));

    pub const fn from_bits(bits: u64) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u64 {
        self.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

impl core::ops::BitOr for NetLinkFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        self.union(rhs)
    }
}

impl core::ops::BitOrAssign for NetLinkFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        *self = self.union(rhs);
    }
}

/// Operational state of a network link in the neutral network model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NetOperState {
    #[default]
    Unknown,
    NotPresent,
    Down,
    LowerLayerDown,
    Testing,
    Dormant,
    Up,
}

/// Complete network-interface snapshot for synthetic device views.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetDeviceInfo {
    pub name: String,
    pub ifindex: u32,
    pub iflink: u32,
    pub device_type: NetDeviceType,
    pub addr_len: u8,
    pub addr_assign_type: u8,
    pub dev_id: u32,
    pub flags: NetLinkFlags,
    pub mtu: u32,
    pub address: String,
    pub operstate: NetOperState,
    pub carrier: u8,
    pub speed: Option<u32>,
}

impl NetDeviceInfo {
    /// Snapshot with explicit semantic link metadata and zeroed counters.
    pub fn new(name: &str, ifindex: u32, device_type: NetDeviceType, address: &str) -> Self {
        Self {
            name: String::from(name),
            ifindex,
            iflink: ifindex,
            device_type,
            addr_len: 0,
            addr_assign_type: 0,
            dev_id: 0,
            flags: NetLinkFlags::EMPTY,
            mtu: 0,
            address: String::from(address),
            operstate: NetOperState::Unknown,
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

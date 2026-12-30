//! Neutral synthetic sysfs mount container.
//!
//! The device-model tree (classes, attributes, symlinks, event nodes and
//! catalogs) is provided by the active ABI personality and installed through
//! [`set_root_hook`]. Without a provider this crate exposes an empty read-only
//! root directory; all provider hook contracts (input, net, DRM, VT, uevent)
//! remain neutral service interfaces.

use kernel_core::KernelResult;
use kernel_core::sync::SpinLock;

use crate::mount::MountFlags;
use crate::vfs::{FileSystem, InodeRef};

mod drm_connectors;
mod fallback;
mod input;
mod net;
pub mod uevent;
mod vt;

pub use self::drm_connectors::{
    DrmConnectionState, DrmConnectorInfo, DrmConnectorType, DrmConnectorsHook, DrmDpms,
    clear_drm_connectors_hook, set_drm_connectors_hook,
};
pub use self::input::{
    InputAbsInfo, InputBitmap, InputDeviceInfo, InputDevicesHook, clear_input_devices_hook,
    set_input_devices_hook,
};
pub use self::net::{
    NetDeviceInfo, NetDeviceType, NetDevicesHook, NetLinkFlags, NetOperState,
    clear_net_devices_hook, set_net_devices_hook,
};
pub use self::uevent::{
    Uevent, UeventAction, UeventHook, clear_uevent_hook, emit as emit_uevent, set_uevent_hook,
};
pub use self::vt::{VtActiveHook, clear_vt_active_hook, set_vt_active_hook};

/// Provider factory returning the root inode of an installed sysfs view.
pub type SysfsRootHook = fn() -> InodeRef;

static ROOT_HOOK: SpinLock<Option<SysfsRootHook>> = SpinLock::new(None);

/// Install the provider root factory.
pub fn set_root_hook(hook: SysfsRootHook) {
    *ROOT_HOOK.lock() = Some(hook);
}

/// Remove the provider root factory (tests and teardown).
pub fn clear_root_hook() {
    *ROOT_HOOK.lock() = None;
}

/// Snapshot reported by the installed input-device hook.
pub fn input_devices_snapshot() -> Option<alloc::vec::Vec<InputDeviceInfo>> {
    input::snapshot()
}

/// Snapshot reported by the installed network-device hook.
pub fn net_devices_snapshot() -> Option<alloc::vec::Vec<NetDeviceInfo>> {
    net::snapshot()
}

/// Snapshot reported by the installed DRM connector hook.
pub fn drm_connectors_snapshot() -> Option<alloc::vec::Vec<DrmConnectorInfo>> {
    drm_connectors::snapshot()
}

/// Active VT number reported by the installed hook.
pub fn vt_active() -> Option<u16> {
    vt::active_vt()
}

/// Neutral sysfs container; a compatibility profile installs the device model.
#[derive(Clone, Copy, Debug, Default)]
pub struct SysFs;

impl SysFs {
    pub const fn new() -> Self {
        Self
    }
}

impl FileSystem for SysFs {
    fn name(&self) -> &'static str {
        "sysfs"
    }

    fn mount(&self, _source: &str, _flags: MountFlags) -> KernelResult<InodeRef> {
        if let Some(hook) = *ROOT_HOOK.lock() {
            return Ok(hook());
        }
        Ok(fallback::root())
    }
}

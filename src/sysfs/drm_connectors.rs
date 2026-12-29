//! Neutral DRM connector inventory snapshot and hook contract.
//!
//! Connector class naming and attributes live in
//! `abi-linux/src/linux_views/sysfs`.

use alloc::string::String;
use alloc::vec::Vec;

use kernel_core::sync::SpinLock;

/// Connector attributes served by the Linux DRM class view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrmConnectorInfo {
    /// Connector directory name, for example `card0-Virtual-1`.
    pub name: String,
    /// `connected`, `disconnected` or `unknown`.
    pub status: String,
    /// Mode names in connector query order.
    pub modes: Vec<String>,
    /// Raw 128-byte EDID block (empty when unavailable).
    pub edid: Vec<u8>,
    /// Whether the connector is currently attached to an active CRTC.
    pub enabled: bool,
    /// DPMS state name.
    pub dpms: String,
}

/// Callback returning the live DRM connector inventory.
pub type DrmConnectorsHook = fn() -> Vec<DrmConnectorInfo>;

static DRM_CONNECTORS_HOOK: SpinLock<Option<DrmConnectorsHook>> = SpinLock::new(None);

/// Install the kernel hook that returns the live connector inventory.
pub fn set_drm_connectors_hook(hook: DrmConnectorsHook) {
    *DRM_CONNECTORS_HOOK.lock() = Some(hook);
}

/// Remove the connector hook.
pub fn clear_drm_connectors_hook() {
    *DRM_CONNECTORS_HOOK.lock() = None;
}

/// Snapshot reported by the installed hook, or `None` when unset.
pub fn snapshot() -> Option<Vec<DrmConnectorInfo>> {
    let hook = *DRM_CONNECTORS_HOOK.lock();
    hook.map(|hook| hook())
}

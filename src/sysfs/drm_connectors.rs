//! Neutral DRM connector inventory snapshot and hook contract.
//!
//! Connector class naming and attribute formatting live in
//! `abi-linux/src/linux_views/sysfs`.

use alloc::string::String;
use alloc::vec::Vec;

use kernel_core::sync::SpinLock;

/// Connector type in the neutral DRM model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DrmConnectorType {
    #[default]
    Unknown,
    Vga,
    DviI,
    DviD,
    DviA,
    Composite,
    SVideo,
    Lvds,
    Component,
    NinePinDin,
    DisplayPort,
    HdmiA,
    HdmiB,
    Tv,
    Edp,
    Virtual,
    Dsi,
    Dpi,
    Writeback,
    Spi,
    Usb,
}

/// Connector connection state in the neutral DRM model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DrmConnectionState {
    Connected,
    Disconnected,
    #[default]
    Unknown,
}

/// Display power management state in the neutral DRM model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DrmDpms {
    #[default]
    On,
    Standby,
    Suspend,
    Off,
}

/// Neutral connector inventory entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrmConnectorInfo {
    /// Connector type reported by the DRM backend.
    pub connector_type: DrmConnectorType,
    /// Per-type connector index.
    pub connector_type_id: u32,
    /// Live connection state.
    pub connection: DrmConnectionState,
    /// Mode names in connector query order.
    pub modes: Vec<String>,
    /// Raw 128-byte EDID block (empty when unavailable).
    pub edid: Vec<u8>,
    /// Whether the connector is currently attached to an active CRTC.
    pub enabled: bool,
    /// DPMS state.
    pub dpms: DrmDpms,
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

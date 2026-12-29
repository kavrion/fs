//! Neutral fixed-device catalog hook for the devtmpfs container.
//!
//! A compatibility provider installs its device catalog (names, modes,
//! major/minor numbers, static directories and optional descriptors) through
//! this hook. Without a provider the fallback catalog is empty and uses zero
//! block numbering; no device names or numbers are synthesized by the neutral
//! filesystem.

use kernel_core::sync::SpinLock;

/// Behavior of one fixed character device node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FixedKind {
    Null,
    Zero,
    Full,
    Random,
    Console,
    Ptmx,
}

/// One fixed character device definition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedNode {
    pub name: &'static str,
    pub kind: FixedKind,
    pub permissions: u32,
    pub major: u32,
    pub minor: u32,
}

/// One fixed static directory under `/dev`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedDir {
    pub name: &'static str,
    pub mode: u32,
}

/// Descriptor of the optional TPM character node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TpmNode {
    pub name: &'static str,
    pub major: u32,
    pub minor: u32,
}

/// Complete provider catalog for one devtmpfs view.
pub struct DevCatalog {
    pub nodes: &'static [FixedNode],
    pub dirs: &'static [FixedDir],
    pub extra_numbers: &'static [(&'static str, u32, u32)],
    pub tpm: Option<TpmNode>,
    pub block_major: u32,
    pub block_permissions: u32,
    pub char_permissions: u32,
    pub root_permissions: u32,
}

const FALLBACK_NODES: [FixedNode; 0] = [];
const FALLBACK_NUMBERS: [(&str, u32, u32); 0] = [];

static FALLBACK_CATALOG: DevCatalog = DevCatalog {
    nodes: &FALLBACK_NODES,
    dirs: &[],
    extra_numbers: &FALLBACK_NUMBERS,
    tpm: None,
    block_major: 0,
    block_permissions: 0o660,
    char_permissions: 0o600,
    root_permissions: 0o755,
};

static CATALOG_HOOK: SpinLock<Option<&'static DevCatalog>> = SpinLock::new(None);

/// Install the provider fixed-device catalog.
pub fn set_catalog(catalog: &'static DevCatalog) {
    *CATALOG_HOOK.lock() = Some(catalog);
}

/// Remove the provider catalog and return to the neutral fallback.
pub fn clear_catalog() {
    *CATALOG_HOOK.lock() = None;
}

/// Active fixed-device catalog.
pub fn catalog() -> &'static DevCatalog {
    (*CATALOG_HOOK.lock()).unwrap_or(&FALLBACK_CATALOG)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_fallback_catalog_is_empty_and_unnumbered() {
        clear_catalog();
        let catalog = catalog();
        assert!(catalog.nodes.is_empty());
        assert!(catalog.dirs.is_empty());
        assert!(catalog.extra_numbers.is_empty());
        assert!(catalog.tpm.is_none());
        assert_eq!(catalog.block_major, 0);
    }
}

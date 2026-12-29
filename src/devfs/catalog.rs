//! Neutral fixed-device catalog hook for the devtmpfs container.
//!
//! The Linux device catalog (names, modes, major/minor numbers, static
//! directories and the TPM node descriptor) is installed by
//! `abi-linux/src/linux_views/devfs`. The fallback catalog keeps only the
//! minimal console/null surface needed by early boot and neutral tests.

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

const FALLBACK_NODES: [FixedNode; 3] = [
    FixedNode {
        name: "console",
        kind: FixedKind::Console,
        permissions: 0o600,
        major: 5,
        minor: 1,
    },
    FixedNode {
        name: "null",
        kind: FixedKind::Null,
        permissions: 0o666,
        major: 1,
        minor: 3,
    },
    FixedNode {
        name: "tty",
        kind: FixedKind::Console,
        permissions: 0o600,
        major: 5,
        minor: 0,
    },
];

const FALLBACK_NUMBERS: [(&str, u32, u32); 5] = [
    ("ptmx", 5, 2),
    ("tty0", 4, 0),
    ("tty1", 4, 1),
    ("ttyS0", 4, 64),
    ("tty", 5, 0),
];

static FALLBACK_CATALOG: DevCatalog = DevCatalog {
    nodes: &FALLBACK_NODES,
    dirs: &[],
    extra_numbers: &FALLBACK_NUMBERS,
    tpm: None,
    block_major: 253,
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

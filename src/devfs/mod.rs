//! Neutral devtmpfs container: device tree mechanics and provider hooks.
//!
//! The Linux fixed-device catalog (node names, modes, major/minor numbers,
//! static directories and extension descriptors), device behaviors and
//! compatibility links live in `abi-linux/src/linux_views/devfs` and are
//! installed through [`catalog::set_catalog`] and [`set_static_links`]. This
//! crate owns the neutral mechanics: dynamic block/character/symlink
//! registries, mutable node metadata, console callbacks and the synthetic
//! tree that resolves both live registries and the active fixed catalog.
//!
//! Without a provider the fallback catalog exposes only a minimal
//! console/null/tty surface used by early boot and neutral tests. Random nodes
//! only provide non-repeating boot-time bytes. Fixed `Console` nodes delegate
//! to callbacks installed through [`set_console_io`]; without them reads and
//! writes answer `NoSuchDeviceOrAddress`.

use core::sync::atomic::{AtomicU32, Ordering};

use kavrion_abi::types::Mode;
use kernel_core::sync::SpinLock;
use kernel_core::{KernelError, KernelResult};

use crate::mount::MountFlags;
use crate::vfs::{FileSystem, InodeRef, S_IFMT};

mod block;
pub mod catalog;
mod links;
mod nodes;

pub use block::{
    block_device, block_device_names, block_device_numbers, block_device_size,
    register_block_device, reset_block_devices, unregister_block_device,
};
pub use catalog::{
    DevCatalog, FixedDir, FixedKind, FixedNode, TpmNode, catalog, clear_catalog, set_catalog,
};
pub use links::reset_symlinks;
pub use nodes::{
    char_device, char_device_names, char_device_numbers, fixed_device_numbers,
    register_char_device, reset_char_devices, unregister_char_device,
};

/// Inode number of the devtmpfs root.
const ROOT_INO: u64 = 1;
/// First inode number handed out to a device node.
const FIRST_NODE_INO: u64 = 2;
/// First inode number handed out to a block device.
///
/// Static nodes use `2..=10`, so starting at 256 leaves room for future fixed
/// entries while keeping the values stable for a registration.
const FIRST_BLOCK_INO: u64 = 256;
/// Maximum accepted block-device name length (`NAME_MAX`).
const MAX_BLOCK_NAME_LEN: usize = 255;

/// Static symlink exposed at the devtmpfs root by a compatibility profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StaticLink {
    pub name: &'static str,
    pub target: &'static str,
}

static STATIC_LINKS: SpinLock<&'static [StaticLink]> = SpinLock::new(&[]);

/// Install the compatibility-profile static links exposed under `/dev`.
pub fn set_static_links(links: &'static [StaticLink]) {
    *STATIC_LINKS.lock() = links;
}

/// Remove installed static links and return to the neutral device tree.
pub fn clear_static_links() {
    *STATIC_LINKS.lock() = &[];
}

pub(super) fn static_links() -> &'static [StaticLink] {
    *STATIC_LINKS.lock()
}

/// Console write callback: sends bytes to the kernel console.
pub type ConsoleWrite = fn(&[u8]);
/// Console read callback: blocks until at least one byte and returns the count.
pub type ConsoleRead = fn(&mut [u8]) -> usize;

#[derive(Clone, Copy)]
pub(super) struct ConsoleIo {
    pub(super) write: ConsoleWrite,
    pub(super) read: ConsoleRead,
}

pub(super) static CONSOLE_IO: SpinLock<Option<ConsoleIo>> = SpinLock::new(None);

/// Mutable metadata shared by devtmpfs nodes.
///
/// `set_mode` preserves the file-type bits of the node (`S_IFCHR`, `S_IFBLK`,
/// `S_IFDIR` or `S_IFLNK`) and replaces the permission bits; `set_owner` stores
/// the owner IDs. Atomics keep metadata reads lock-free so `stat` never takes a
/// global devtmpfs lock.
pub(super) struct DeviceMeta {
    mode: AtomicU32,
    uid: AtomicU32,
    gid: AtomicU32,
}

impl DeviceMeta {
    pub(super) fn new(mode: Mode) -> Self {
        Self {
            mode: AtomicU32::new(mode.get()),
            uid: AtomicU32::new(0),
            gid: AtomicU32::new(0),
        }
    }

    pub(super) fn mode(&self) -> Mode {
        Mode::new(self.mode.load(Ordering::Relaxed))
    }

    pub(super) fn uid(&self) -> u32 {
        self.uid.load(Ordering::Relaxed)
    }

    pub(super) fn gid(&self) -> u32 {
        self.gid.load(Ordering::Relaxed)
    }

    pub(super) fn set_mode(&self, mode: Mode) {
        let current = self.mode.load(Ordering::Relaxed);
        let updated = (current & S_IFMT) | (mode.get() & 0o7777);
        self.mode.store(updated, Ordering::Relaxed);
    }

    pub(super) fn set_owner(&self, uid: u32, gid: u32) {
        self.uid.store(uid, Ordering::Relaxed);
        self.gid.store(gid, Ordering::Relaxed);
    }
}

/// Install the console callbacks used by `console` and `tty`.
///
/// The kernel calls this once during VFS setup. A second call returns
/// [`KernelError::AlreadyExists`]; the caller may log the failure and keep
/// booting, since the nodes then answer `NoSuchDeviceOrAddress`.
pub fn set_console_io(write: ConsoleWrite, read: ConsoleRead) -> KernelResult<()> {
    let mut slot = CONSOLE_IO.lock();
    if slot.is_some() {
        return Err(KernelError::AlreadyExists);
    }
    *slot = Some(ConsoleIo { write, read });
    Ok(())
}

/// Remove the console callbacks (neutral teardown helper for tests).
pub fn clear_console_io() {
    *CONSOLE_IO.lock() = None;
}

/// Static devtmpfs driver.
#[derive(Clone, Copy, Debug, Default)]
pub struct DevFs;

impl DevFs {
    pub const fn new() -> Self {
        Self
    }
}

impl FileSystem for DevFs {
    fn name(&self) -> &'static str {
        "devtmpfs"
    }

    fn mount(&self, _source: &str, _flags: MountFlags) -> KernelResult<InodeRef> {
        Ok(nodes::build_tree())
    }
}

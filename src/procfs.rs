//! Neutral synthetic proc mount container.
//!
//! The Linux proc tree, `/proc/sys` table and process/file formatters live in
//! `abi-linux/src/linux_views/proc` and are installed through the root hook
//! below. Without a provider the shell exposes an empty synthetic directory.

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use kavrion_abi::types::{Ino, Mode};
use kernel_core::sync::SpinLock;
use kernel_core::{KernelError, KernelResult};

use crate::mount::MountFlags;
use crate::vfs::{DirEntry, FileSystem, FileType, Inode, InodeRef, S_IFDIR};

const ROOT_INO: u64 = 1;
const ROOT_MODE: u32 = S_IFDIR | 0o555;

/// Provider factory returning the root inode of an installed proc view.
pub type ProcRootHook = fn() -> InodeRef;

static ROOT_HOOK: SpinLock<Option<ProcRootHook>> = SpinLock::new(None);

/// Install the provider root factory.
pub fn set_root_hook(hook: ProcRootHook) {
    *ROOT_HOOK.lock() = Some(hook);
}

/// Remove the provider root factory (tests and teardown).
pub fn clear_root_hook() {
    *ROOT_HOOK.lock() = None;
}

/// Neutral proc container; the Linux profile installs the full tree.
#[derive(Clone, Copy, Debug, Default)]
pub struct ProcFs;

impl ProcFs {
    pub const fn new() -> Self {
        Self
    }
}

impl FileSystem for ProcFs {
    fn name(&self) -> &'static str {
        "proc"
    }

    fn mount(&self, _source: &str, _flags: MountFlags) -> KernelResult<InodeRef> {
        if let Some(hook) = *ROOT_HOOK.lock() {
            return Ok(hook());
        }
        Ok(Arc::new(EmptyDir))
    }
}

struct EmptyDir;

impl Inode for EmptyDir {
    fn ino(&self) -> Ino {
        Ino::new(ROOT_INO)
    }

    fn mode(&self) -> Mode {
        Mode::new(ROOT_MODE)
    }

    fn size(&self) -> u64 {
        0
    }

    fn file_type(&self) -> FileType {
        FileType::Dir
    }

    fn lookup(&self, name: &str) -> KernelResult<InodeRef> {
        if name.is_empty() {
            return Err(KernelError::InvalidArgument);
        }
        Err(KernelError::NotFound)
    }

    fn readdir(&self) -> KernelResult<Vec<DirEntry>> {
        Ok(alloc::vec![
            DirEntry::new(String::from("."), Ino::new(ROOT_INO), FileType::Dir),
            DirEntry::new(String::from(".."), Ino::new(ROOT_INO), FileType::Dir),
        ])
    }

    fn create(&self, _name: &str, _mode: Mode) -> KernelResult<InodeRef> {
        Err(KernelError::ReadOnlyFilesystem)
    }

    fn mkdir(&self, _name: &str, _mode: Mode) -> KernelResult<InodeRef> {
        Err(KernelError::ReadOnlyFilesystem)
    }

    fn unlink(&self, _name: &str) -> KernelResult<()> {
        Err(KernelError::ReadOnlyFilesystem)
    }

    fn rmdir(&self, _name: &str) -> KernelResult<()> {
        Err(KernelError::ReadOnlyFilesystem)
    }

    fn read(&self, _offset: u64, _buf: &mut [u8]) -> KernelResult<usize> {
        Err(KernelError::IsADirectory)
    }

    fn write(&self, _offset: u64, _data: &[u8]) -> KernelResult<usize> {
        Err(KernelError::ReadOnlyFilesystem)
    }

    fn set_mode(&self, _mode: Mode) -> KernelResult<()> {
        Err(KernelError::ReadOnlyFilesystem)
    }

    fn set_owner(&self, _uid: u32, _gid: u32) -> KernelResult<()> {
        Err(KernelError::ReadOnlyFilesystem)
    }

    fn truncate(&self, _size: u64) -> KernelResult<()> {
        Err(KernelError::ReadOnlyFilesystem)
    }
}

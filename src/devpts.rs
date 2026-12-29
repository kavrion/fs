//! Neutral `devpts` mount container.
//!
//! The Linux `/dev/pts` view (names, modes, Unix98 majors and `dev_t`
//! encoding) lives in `abi-linux/src/linux_views/devpts` and is installed
//! through the hooks below. Without a provider the driver exposes an empty
//! read-only directory so native-only profiles never carry Linux naming or
//! numbering conventions.

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use kavrion_abi::types::{Ino, Mode};
use kernel_core::sync::SpinLock;
use kernel_core::{KernelError, KernelResult};

use crate::mount::MountFlags;
use crate::vfs::{DirEntry, FileSystem, FileType, Inode, InodeRef, S_IFDIR};

/// Fallback root inode number.
const ROOT_INO: u64 = 1;
/// Fallback root directory mode.
const ROOT_MODE: u32 = S_IFDIR | 0o755;

/// Provider factory returning the root inode of an installed view.
pub type DevPtsRootHook = fn() -> InodeRef;
/// Provider callback forgetting metadata of a released slave node.
pub type SlaveResetHook = fn(u32);

static ROOT_HOOK: SpinLock<Option<DevPtsRootHook>> = SpinLock::new(None);
static RESET_HOOK: SpinLock<Option<SlaveResetHook>> = SpinLock::new(None);

/// Install the provider root factory.
pub fn set_root_hook(hook: DevPtsRootHook) {
    *ROOT_HOOK.lock() = Some(hook);
}

/// Remove the provider root factory (tests and teardown).
pub fn clear_root_hook() {
    *ROOT_HOOK.lock() = None;
}

/// Install the provider callback that forgets released slave metadata.
pub fn set_slave_reset_hook(hook: SlaveResetHook) {
    *RESET_HOOK.lock() = Some(hook);
}

/// Remove the released-slave metadata callback.
pub fn clear_slave_reset_hook() {
    *RESET_HOOK.lock() = None;
}

/// Forget the stored ownership/mode of `number` when its PTY pair is released.
///
/// Without an installed provider this is a no-op.
pub fn reset_slave_metadata(number: u32) {
    if let Some(hook) = *RESET_HOOK.lock() {
        hook(number);
    }
}

/// Neutral devpts container; the Linux profile installs the real view.
#[derive(Clone, Copy, Debug, Default)]
pub struct DevPtsFs;

impl DevPtsFs {
    pub const fn new() -> Self {
        Self
    }
}

impl FileSystem for DevPtsFs {
    fn name(&self) -> &'static str {
        "devpts"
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

//! Minimal neutral fallback tree for the sysfs mount container.
//!
//! The provider-owned device model is installed through [`super::set_root_hook`].
//! Without a provider this module exposes an empty read-only directory: no
//! device names, numbers, links or writable attributes are synthesized here.

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use kavrion_abi::types::{Ino, Mode};
use kernel_core::{KernelError, KernelResult};

use crate::vfs::{DirEntry, FileType, Inode, InodeRef, S_IFDIR};

const ROOT_INO: u64 = 1;
const ROOT_MODE: u32 = S_IFDIR | 0o555;

pub(super) fn root() -> InodeRef {
    Arc::new(EmptyDir)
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
        Ok(vec![
            DirEntry::new(String::from("."), Ino::new(ROOT_INO), FileType::Dir),
            DirEntry::new(String::from(".."), Ino::new(ROOT_INO), FileType::Dir),
        ])
    }

    fn read(&self, _offset: u64, _buf: &mut [u8]) -> KernelResult<usize> {
        Err(KernelError::IsADirectory)
    }

    fn write(&self, _offset: u64, _data: &[u8]) -> KernelResult<usize> {
        Err(KernelError::ReadOnlyFilesystem)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_fallback_root_is_an_empty_read_only_directory() {
        let root = root();
        assert_eq!(root.ino(), Ino::new(ROOT_INO));
        assert_eq!(root.mode(), Mode::new(ROOT_MODE));
        assert_eq!(root.file_type(), FileType::Dir);
        assert_eq!(root.size(), 0);
        let names: Vec<String> = root
            .readdir()
            .unwrap()
            .into_iter()
            .map(|entry| entry.name)
            .collect();
        assert_eq!(names, vec![String::from("."), String::from("..")]);
        for missing in ["class", "dev", "devices", "uevent", ""] {
            assert!(root.lookup(missing).is_err());
        }
        assert_eq!(root.lookup("class").err(), Some(KernelError::NotFound));
        assert_eq!(
            root.write(0, b"change").err(),
            Some(KernelError::ReadOnlyFilesystem)
        );
        assert_eq!(
            root.mkdir("x", Mode::new(0o755)).err(),
            Some(KernelError::ReadOnlyFilesystem)
        );
    }
}

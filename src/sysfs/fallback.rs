//! Minimal neutral fallback tree for the sysfs mount container.
//!
//! The full Linux device model lives in `abi-linux/src/linux_views/sysfs`.
//! This small tree keeps the serial console discovery path available to host
//! tests and early boot before the Linux view is installed.

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use kavrion_abi::types::{Ino, Mode};
use kernel_core::{KernelError, KernelResult};

use crate::vfs::{DirEntry, FileType, Inode, InodeRef, S_IFDIR, S_IFLNK, S_IFREG};

use super::uevent::{self, Uevent};

const DIR_MODE: u32 = S_IFDIR | 0o555;
const ATTR_MODE: u32 = S_IFREG | 0o444;
const UEVENT_MODE: u32 = S_IFREG | 0o644;
const LINK_MODE: u32 = S_IFLNK | 0o777;

const TTY_S0_PATH: &str = "/devices/virtual/tty/ttyS0";
const TTY_S0_DEV: &[u8] = b"4:64\n";
const TTY_S0_LINK: &str = "../../devices/virtual/tty/ttyS0";
const DRM_CHAR_LINK: &str = "../../devices/virtual/drm/card0";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Root,
    Class,
    ClassTty,
    TtyLink,
    Devices,
    DevicesVirtual,
    DevicesVirtualTty,
    TtyS0,
    DevAttr,
    UeventAttr,
    Dev,
    DevChar,
    DevCharLink,
    DevicesVirtualDrm,
    DrmCard0,
}

impl Kind {
    fn ino(self) -> u64 {
        match self {
            Self::Root => 1,
            Self::Class => 2,
            Self::ClassTty => 3,
            Self::TtyLink => 4,
            Self::Devices => 5,
            Self::DevicesVirtual => 6,
            Self::DevicesVirtualTty => 7,
            Self::TtyS0 => 8,
            Self::DevAttr => 9,
            Self::UeventAttr => 10,
            Self::Dev => 11,
            Self::DevChar => 12,
            Self::DevCharLink => 13,
            Self::DevicesVirtualDrm => 14,
            Self::DrmCard0 => 15,
        }
    }

    fn mode(self) -> Mode {
        match self {
            Self::DevAttr => Mode::new(ATTR_MODE),
            Self::UeventAttr => Mode::new(UEVENT_MODE),
            Self::TtyLink | Self::DevCharLink => Mode::new(LINK_MODE),
            _ => Mode::new(DIR_MODE),
        }
    }

    fn file_type(self) -> FileType {
        match self {
            Self::DevAttr | Self::UeventAttr => FileType::File,
            Self::TtyLink | Self::DevCharLink => FileType::Symlink,
            _ => FileType::Dir,
        }
    }

    fn is_dir(self) -> bool {
        self.file_type() == FileType::Dir
    }

    fn lookup(self, name: &str) -> Option<Self> {
        match (self, name) {
            (Self::Root, "class") => Some(Self::Class),
            (Self::Root, "dev") => Some(Self::Dev),
            (Self::Root, "devices") => Some(Self::Devices),
            (Self::Class, "tty") => Some(Self::ClassTty),
            (Self::ClassTty, "ttyS0") => Some(Self::TtyLink),
            (Self::Devices, "virtual") => Some(Self::DevicesVirtual),
            (Self::DevicesVirtual, "tty") => Some(Self::DevicesVirtualTty),
            (Self::DevicesVirtual, "drm") => Some(Self::DevicesVirtualDrm),
            (Self::DevicesVirtualTty, "ttyS0") => Some(Self::TtyS0),
            (Self::TtyS0, "dev") => Some(Self::DevAttr),
            (Self::TtyS0, "uevent") => Some(Self::UeventAttr),
            (Self::Dev, "char") => Some(Self::DevChar),
            (Self::DevChar, "226:0") => Some(Self::DevCharLink),
            (Self::DevicesVirtualDrm, "card0") => Some(Self::DrmCard0),
            _ => None,
        }
    }

    fn entries(self) -> Vec<DirEntry> {
        let mut out = Vec::new();
        out.push(DirEntry::new(
            String::from("."),
            Ino::new(self.ino()),
            FileType::Dir,
        ));
        out.push(DirEntry::new(
            String::from(".."),
            Ino::new(Self::Root.ino()),
            FileType::Dir,
        ));
        let children: &[(&str, Self)] = match self {
            Self::Root => &[
                ("class", Self::Class),
                ("dev", Self::Dev),
                ("devices", Self::Devices),
            ],
            Self::Class => &[("tty", Self::ClassTty)],
            Self::ClassTty => &[("ttyS0", Self::TtyLink)],
            Self::Devices => &[("virtual", Self::DevicesVirtual)],
            Self::DevicesVirtual => &[
                ("drm", Self::DevicesVirtualDrm),
                ("tty", Self::DevicesVirtualTty),
            ],
            Self::DevicesVirtualTty => &[("ttyS0", Self::TtyS0)],
            Self::TtyS0 => &[("dev", Self::DevAttr), ("uevent", Self::UeventAttr)],
            Self::Dev => &[("char", Self::DevChar)],
            Self::DevChar => &[("226:0", Self::DevCharLink)],
            Self::DevicesVirtualDrm => &[("card0", Self::DrmCard0)],
            _ => &[],
        };
        for (name, kind) in children {
            out.push(DirEntry::new(
                String::from(*name),
                Ino::new(kind.ino()),
                kind.file_type(),
            ));
        }
        out
    }
}

struct FallbackNode {
    kind: Kind,
}

pub(super) fn root() -> InodeRef {
    Arc::new(FallbackNode { kind: Kind::Root })
}

impl Inode for FallbackNode {
    fn ino(&self) -> Ino {
        Ino::new(self.kind.ino())
    }

    fn mode(&self) -> Mode {
        self.kind.mode()
    }

    fn size(&self) -> u64 {
        match self.kind {
            Kind::TtyLink => TTY_S0_LINK.len() as u64,
            Kind::DevCharLink => DRM_CHAR_LINK.len() as u64,
            Kind::DevAttr => TTY_S0_DEV.len() as u64,
            _ => 0,
        }
    }

    fn file_type(&self) -> FileType {
        self.kind.file_type()
    }

    fn lookup(&self, name: &str) -> KernelResult<InodeRef> {
        if name.is_empty() {
            return Err(KernelError::InvalidArgument);
        }
        if !self.kind.is_dir() {
            return Err(KernelError::NotADirectory);
        }
        self.kind
            .lookup(name)
            .map(|kind| Arc::new(FallbackNode { kind }) as InodeRef)
            .ok_or(KernelError::NotFound)
    }

    fn readdir(&self) -> KernelResult<Vec<DirEntry>> {
        if !self.kind.is_dir() {
            return Err(KernelError::NotADirectory);
        }
        Ok(self.kind.entries())
    }

    fn read(&self, offset: u64, buf: &mut [u8]) -> KernelResult<usize> {
        let data: &[u8] = match self.kind {
            Kind::TtyLink => TTY_S0_LINK.as_bytes(),
            Kind::DevCharLink => DRM_CHAR_LINK.as_bytes(),
            Kind::DevAttr => TTY_S0_DEV,
            Kind::UeventAttr => b"",
            _ => return Err(KernelError::IsADirectory),
        };
        let start = usize::try_from(offset).unwrap_or(usize::MAX);
        if start >= data.len() || buf.is_empty() {
            return Ok(0);
        }
        let count = buf.len().min(data.len() - start);
        buf[..count].copy_from_slice(&data[start..start + count]);
        Ok(count)
    }

    fn write(&self, _offset: u64, data: &[u8]) -> KernelResult<usize> {
        if self.kind != Kind::UeventAttr {
            return Err(KernelError::ReadOnlyFilesystem);
        }
        let parsed = uevent::parse(data)?;
        uevent::emit(&Uevent {
            action: parsed.action,
            devpath: TTY_S0_PATH,
            subsystem: "tty",
            devname: "ttyS0",
            major: Some(4),
            minor: Some(64),
            ifindex: None,
            uuid: parsed.uuid,
        });
        Ok(data.len())
    }

    fn truncate(&self, size: u64) -> KernelResult<()> {
        if self.kind == Kind::UeventAttr && size == 0 {
            return Ok(());
        }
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
}

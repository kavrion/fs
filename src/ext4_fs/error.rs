//! Error conversion from `ext4-ro` into `KernelError`.

use kernel_core::KernelError;

use ext4_ro::{Error as Ext4Error, WriteError};

/// Map a kernel block-layer error into the `ext4-ro` error vocabulary.
pub(crate) fn map_device_error(error: KernelError) -> Ext4Error {
    match error {
        KernelError::NoMemory => Ext4Error::NoMemory,
        KernelError::InvalidArgument => Ext4Error::InvalidArgument,
        _ => Ext4Error::Io,
    }
}

pub(crate) fn map_error(error: Ext4Error) -> KernelError {
    match error {
        Ext4Error::Io => KernelError::Io,
        Ext4Error::InvalidArgument => KernelError::InvalidArgument,
        Ext4Error::BadMagic
        | Ext4Error::InvalidSuperblock
        | Ext4Error::Corrupted
        | Ext4Error::OutOfBounds
        | Ext4Error::NotClean
        | Ext4Error::NeedsRecovery
        | Ext4Error::DeletedInode
        | Ext4Error::InvalidInode => KernelError::Corrupted,
        Ext4Error::UnsupportedFeature | Ext4Error::UnsupportedBlockSize => {
            KernelError::NotSupported
        }
        Ext4Error::NotFound => KernelError::NotFound,
        Ext4Error::NotADirectory => KernelError::NotADirectory,
        Ext4Error::NotAFile => KernelError::IsADirectory,
        Ext4Error::NotASymlink | Ext4Error::InvalidPath | Ext4Error::InvalidName => {
            KernelError::InvalidArgument
        }
        Ext4Error::NameTooLong => KernelError::NameTooLong,
        Ext4Error::TooManySymlinks => KernelError::SymlinkLoop,
        Ext4Error::NoMemory => KernelError::NoMemory,
    }
}

/// Map a mutating-operation error to the closest neutral kernel error.
pub(crate) fn map_write_error(error: WriteError) -> KernelError {
    match error {
        WriteError::Filesystem(inner) => map_error(inner),
        WriteError::NoSpace => KernelError::NoSpaceLeft,
        WriteError::AlreadyExists => KernelError::AlreadyExists,
        WriteError::FileTooLarge => KernelError::FileTooLarge,
        WriteError::NotEmpty => KernelError::DirectoryNotEmpty,
        WriteError::IsADirectory => KernelError::IsADirectory,
        WriteError::TooManyLinks => KernelError::TooManyLinks,
        WriteError::InvalidRename => KernelError::InvalidArgument,
    }
}

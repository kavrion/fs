//! Copia hacia la capa superior (*copy-up*) del overlay.
//!
//! Materializa un inodo que solo existe en la capa inferior dentro del
//! directorio superior correspondiente, preservando datos, enlaces simbólicos
//! y metadatos. Cualquier fallo elimina la entrada recién creada para que un
//! reintento no observe metadatos a medio copiar.

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use kavrion_abi::types::Mode;
use kernel_core::{KernelError, KernelResult};

use crate::path;
use crate::vfs::{FileType, InodeRef};

use super::{OverlayInode, optional_lookup, whiteout_for};

/// Larger copy-up chunk than the legacy 512-byte lower-pass chunk.
const COPY_CHUNK_LOCAL: usize = 16 * 1024;
const _: () = assert!(COPY_CHUNK_LOCAL >= super::COPY_CHUNK);

/// Copia un archivo o enlace simbólico inferior al directorio superior,
/// preservando metadatos, y cachea el nuevo inodo.
pub(super) fn copy_up(node: &OverlayInode) -> KernelResult<InodeRef> {
    if node.readonly {
        return Err(KernelError::ReadOnlyFilesystem);
    }
    if let Some(upper) = node.upper() {
        return Ok(upper);
    }
    let Some(lower) = &node.lower else {
        return Err(KernelError::NotFound);
    };
    let kind = lower.file_type();
    if kind.is_dir() {
        return Err(KernelError::IsADirectory);
    }
    if !matches!(kind, FileType::File | FileType::Symlink) {
        return Err(KernelError::NotSupported);
    }
    let Some(parent) = &node.parent else {
        return Err(KernelError::InvalidArgument);
    };
    let parent_upper = parent.ensure_upper()?;
    if let Some(whiteout) = whiteout_for(&node.name)?
        && optional_lookup(&parent_upper, &whiteout)?.is_some()
    {
        return Err(KernelError::NotFound);
    }
    if let Some(existing) = optional_lookup(&parent_upper, &node.name)? {
        if existing.file_type().is_dir() {
            return Err(KernelError::IsADirectory);
        }
        *node.upper.lock() = Some(Arc::clone(&existing));
        return Ok(existing);
    }
    let permissions = Mode::new(lower.mode().get() & 0o7777);
    let upper = match kind {
        FileType::File => {
            let upper = parent_upper.create(&node.name, permissions)?;
            if let Err(error) = copy_data(lower, &upper) {
                let _ = parent_upper.unlink(&node.name);
                return Err(error);
            }
            upper
        }
        FileType::Symlink => parent_upper.symlink(&node.name, &read_link_target(lower)?)?,
        _ => return Err(KernelError::NotSupported),
    };
    if let Err(error) = copy_metadata(lower, &upper, permissions) {
        let _ = parent_upper.unlink(&node.name);
        return Err(error);
    }
    *node.upper.lock() = Some(Arc::clone(&upper));
    Ok(upper)
}

/// Copia propietario y marcas de tiempo de un inodo inferior recién
/// materializado.
pub(super) fn copy_owner_and_times(lower: &InodeRef, upper: &InodeRef) -> KernelResult<()> {
    upper
        .set_owner(lower.uid(), lower.gid())
        .and_then(|()| upper.set_times(Some(lower.atime()), Some(lower.mtime())))
}

/// Copia modo, propietario, marcas de tiempo y atributos extendidos.
fn copy_metadata(lower: &InodeRef, upper: &InodeRef, permissions: Mode) -> KernelResult<()> {
    upper
        .set_mode(permissions)
        .and_then(|()| copy_owner_and_times(lower, upper))
        .and_then(|()| copy_xattrs(lower, upper))
}

/// Copia cada atributo extendido inferior al inodo superior recién creado.
///
/// Cualquier fallo aborta el copy-up; el llamador elimina la entrada superior
/// parcialmente creada para que un reintento no observe metadatos a medio
/// copiar.
fn copy_xattrs(lower: &InodeRef, upper: &InodeRef) -> KernelResult<()> {
    let names = match lower.list_xattrs() {
        Ok(names) => names,
        // Filesystems without xattr support (SquashFS/ISO9660, a wrapped
        // lower root, ...) simply have no extended attributes to preserve.
        Err(KernelError::OperationNotSupported) | Err(KernelError::NotSupported) => return Ok(()),
        Err(error) => return Err(error),
    };
    for name in names {
        let value = match lower.get_xattr(&name) {
            Ok(value) => value,
            Err(KernelError::OperationNotSupported) | Err(KernelError::NotSupported) => continue,
            Err(error) => return Err(error),
        };
        upper.set_xattr(&name, &value, 0)?;
    }
    Ok(())
}

/// Lee el destino de un enlace simbólico inferior en una cadena propia.
fn read_link_target(lower: &InodeRef) -> KernelResult<String> {
    let size = usize::try_from(lower.size().min(path::MAX_PATH_LEN as u64))
        .map_err(|_| KernelError::NoMemory)?;
    let mut target = Vec::new();
    target
        .try_reserve_exact(size)
        .map_err(|_| KernelError::NoMemory)?;
    target.resize(size, 0);
    let read = lower.read(0, &mut target)?;
    target.truncate(read);
    String::from_utf8(target).map_err(|_| KernelError::InvalidArgument)
}

/// Copia los datos inferiores al inodo superior en bloques.
fn copy_data(lower: &InodeRef, upper: &InodeRef) -> KernelResult<()> {
    let mut offset = 0u64;
    let mut buffer = [0u8; COPY_CHUNK_LOCAL];
    loop {
        let read = lower.read(offset, &mut buffer)?;
        if read == 0 {
            return Ok(());
        }
        let mut written = 0;
        while written < read {
            let count = upper.write(offset + written as u64, &buffer[written..read])?;
            if count == 0 {
                return Err(KernelError::Io);
            }
            written += count;
        }
        offset += read as u64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mount::MountFlags;
    use crate::overlay::OverlayFs;
    use crate::tmpfs::Tmpfs;
    use crate::vfs::FileSystem;
    use alloc::string::String;
    use alloc::vec::Vec;
    use core::sync::atomic::{AtomicU64, Ordering};
    use kavrion_abi::types::{Ino, Mode, Timespec};
    use kernel_core::KernelResult;
    use std::time::Instant;

    struct CountingFile {
        data: Vec<u8>,
        reads: Arc<AtomicU64>,
        bytes: Arc<AtomicU64>,
    }

    impl CountingFile {
        fn new(size: usize, reads: Arc<AtomicU64>, bytes: Arc<AtomicU64>) -> Self {
            let mut data = alloc::vec![0u8; size];
            for (index, byte) in data.iter_mut().enumerate() {
                *byte = (index % 251) as u8;
            }
            Self { data, reads, bytes }
        }
    }

    impl crate::vfs::Inode for CountingFile {
        fn ino(&self) -> Ino {
            Ino::new(2)
        }

        fn mode(&self) -> Mode {
            Mode::new(crate::vfs::S_IFREG | 0o644)
        }

        fn size(&self) -> u64 {
            self.data.len() as u64
        }

        fn uid(&self) -> u32 {
            0
        }

        fn gid(&self) -> u32 {
            0
        }

        fn atime(&self) -> Timespec {
            Timespec::ZERO
        }

        fn mtime(&self) -> Timespec {
            Timespec::ZERO
        }

        fn read(&self, offset: u64, buf: &mut [u8]) -> KernelResult<usize> {
            self.reads.fetch_add(1, Ordering::Relaxed);
            let start = usize::try_from(offset).map_err(|_| KernelError::InvalidArgument)?;
            if start >= self.data.len() || buf.is_empty() {
                return Ok(0);
            }
            let count = core::cmp::min(buf.len(), self.data.len() - start);
            buf[..count].copy_from_slice(&self.data[start..start + count]);
            self.bytes.fetch_add(count as u64, Ordering::Relaxed);
            Ok(count)
        }

        fn list_xattrs(&self) -> KernelResult<Vec<String>> {
            Ok(Vec::new())
        }
    }

    #[test]
    #[ignore = "manual performance benchmark"]
    fn perf_copy_up_1mib_lower_reads() {
        let mut samples = [0u128; 3];
        let mut first_reads = 0;
        let mut first_bytes = 0;
        for sample in &mut samples {
            let lower_fs = Tmpfs::new();
            let upper_fs = Tmpfs::new();
            let work_fs = Tmpfs::new();
            let lower = lower_fs.root();
            let upper = upper_fs.root();
            let work = work_fs.root();
            let reads = Arc::new(AtomicU64::new(0));
            let bytes = Arc::new(AtomicU64::new(0));
            let file: InodeRef = Arc::new(CountingFile::new(
                1024 * 1024,
                Arc::clone(&reads),
                Arc::clone(&bytes),
            ));
            lower.put_child("big.bin", file).unwrap();
            let overlay = OverlayFs::new(lower, upper.clone(), work).unwrap();
            let root = FileSystem::mount(&overlay, "overlay", MountFlags::empty()).unwrap();
            let node = root.lookup("big.bin").unwrap();
            let start = Instant::now();
            assert_eq!(node.write(0, b"x").unwrap(), 1);
            *sample = start.elapsed().as_nanos();
            assert_eq!(upper.lookup("big.bin").unwrap().size(), 1024 * 1024);
            let reads = reads.load(Ordering::Relaxed);
            let bytes = bytes.load(Ordering::Relaxed);
            if first_reads == 0 {
                first_reads = reads;
                first_bytes = bytes;
            }
            assert_eq!(bytes, 1024 * 1024);
        }
        samples.sort_unstable();
        assert!(first_reads > 0);
        println!(
            "perf_copy_up_1mib reads={} bytes={} median_ns={} samples={:?}",
            first_reads, first_bytes, samples[1], samples
        );
    }
}

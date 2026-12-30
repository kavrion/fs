//! `Inode` implementation for SquashFS files, directories and symlinks.

use alloc::sync::Arc;
use alloc::vec::Vec;

use kavrion_abi::types::Timespec;
use kavrion_abi::types::{Ino, Mode};
use kernel_core::{KernelError, KernelResult};

use crate::vfs::{CacheId, DirEntry, FileType, Inode, InodeRef};

use super::{DirData, InodeKind, ParsedInode, SquashContext};

/// One SquashFS inode.
pub struct SquashFsInode {
    ctx: Arc<SquashContext>,
    meta: ParsedInode,
}

impl SquashFsInode {
    pub(crate) fn new(ctx: Arc<SquashContext>, meta: ParsedInode) -> Self {
        Self { ctx, meta }
    }

    fn dir(&self) -> KernelResult<&DirData> {
        match &self.meta.kind {
            InodeKind::Dir(dir) => Ok(dir),
            _ => Err(KernelError::NotADirectory),
        }
    }

    fn child(&self, parsed: ParsedInode) -> InodeRef {
        Arc::new(SquashFsInode::new(Arc::clone(&self.ctx), parsed)) as InodeRef
    }
}

impl Inode for SquashFsInode {
    fn ino(&self) -> Ino {
        Ino::new(u64::from(self.meta.inode_number))
    }

    fn mode(&self) -> Mode {
        Mode::new(self.meta.mode)
    }

    fn size(&self) -> u64 {
        match &self.meta.kind {
            InodeKind::File(file) => file.size,
            InodeKind::Symlink(target) => target.len() as u64,
            InodeKind::Dir(dir) => dir.payload_bytes,
            _ => 0,
        }
    }

    fn uid(&self) -> u32 {
        self.meta.uid
    }

    fn gid(&self) -> u32 {
        self.meta.gid
    }

    fn nlink(&self) -> u32 {
        self.meta.nlink
    }

    fn mtime(&self) -> Timespec {
        Timespec::new(self.meta.mtime, 0)
    }

    fn atime(&self) -> Timespec {
        Timespec::new(self.meta.mtime, 0)
    }

    fn ctime(&self) -> Timespec {
        Timespec::new(self.meta.mtime, 0)
    }

    fn rdev(&self) -> u64 {
        match &self.meta.kind {
            InodeKind::Device { rdev } => *rdev,
            _ => 0,
        }
    }

    fn file_type(&self) -> FileType {
        FileType::from_mode(self.mode())
    }

    fn cache_id(&self) -> Option<CacheId> {
        if matches!(self.meta.kind, InodeKind::File(_)) {
            Some((self.ctx.fs_id, u64::from(self.meta.inode_number)))
        } else {
            None
        }
    }

    fn cache_sharable(&self) -> bool {
        matches!(self.meta.kind, InodeKind::File(_))
    }

    fn filesystem_id(&self) -> Option<u64> {
        Some(self.ctx.fs_id)
    }

    fn lookup(&self, name: &str) -> KernelResult<InodeRef> {
        let dir = self.dir()?;
        if name == "." {
            return Ok(self.child(self.meta.clone()));
        }
        if name == ".." {
            return Err(KernelError::NotFound);
        }
        let cached = self
            .ctx
            .read_dir_cache(dir, self.meta.inode_number, dir.parent.max(1))?;
        let reference = cached.lookup_reference(name).ok_or(KernelError::NotFound)?;
        let parsed = self.ctx.parse_inode(reference)?;
        Ok(self.child(parsed))
    }

    fn readdir(&self) -> KernelResult<Vec<DirEntry>> {
        let dir = self.dir()?;
        let cached = self
            .ctx
            .read_dir_cache(dir, self.meta.inode_number, dir.parent.max(1))?;
        Ok(cached.entries.as_ref().clone())
    }

    fn readdir_cached(&self) -> KernelResult<Arc<Vec<DirEntry>>> {
        let dir = self.dir()?;
        let cached = self
            .ctx
            .read_dir_cache(dir, self.meta.inode_number, dir.parent.max(1))?;
        Ok(Arc::clone(&cached.entries))
    }

    fn read(&self, offset: u64, buf: &mut [u8]) -> KernelResult<usize> {
        match &self.meta.kind {
            InodeKind::Dir(_) => Err(KernelError::IsADirectory),
            InodeKind::Symlink(target) => {
                let bytes = target.as_bytes();
                if buf.is_empty() || offset >= bytes.len() as u64 {
                    return Ok(0);
                }
                let start = offset as usize;
                let count = core::cmp::min(buf.len(), bytes.len() - start);
                buf[..count].copy_from_slice(&bytes[start..start + count]);
                Ok(count)
            }
            InodeKind::File(file) => self.read_file(file, offset, buf),
            _ => Err(KernelError::NotSupported),
        }
    }
}

impl SquashFsInode {
    fn read_file(
        &self,
        file: &super::FileData,
        offset: u64,
        buf: &mut [u8],
    ) -> KernelResult<usize> {
        if buf.is_empty() || offset >= file.size {
            return Ok(0);
        }
        let block_size = u64::from(self.ctx.block_size);
        let data_region = (file.blocks.len() as u64)
            .checked_mul(block_size)
            .ok_or(KernelError::Corrupted)?;
        let mut done = 0usize;
        let mut position = offset;
        while done < buf.len() && position < file.size {
            let remaining_file = file.size - position;
            let remaining_buf = buf.len() - done;
            let take_total = usize::try_from(core::cmp::min(remaining_file, remaining_buf as u64))
                .map_err(|_| KernelError::InvalidArgument)?;
            if position < data_region {
                let block_index =
                    usize::try_from(position / block_size).map_err(|_| KernelError::Corrupted)?;
                let within = (position % block_size) as usize;
                let block_take = usize::try_from(block_size)
                    .map_err(|_| KernelError::Corrupted)?
                    .saturating_sub(within)
                    .min(take_total);
                let size_field = *file.blocks.get(block_index).ok_or(KernelError::Corrupted)?;
                let block_offset = file
                    .block_offsets
                    .get(block_index)
                    .copied()
                    .ok_or(KernelError::Corrupted)?;
                let absolute = file
                    .start_block
                    .checked_add(block_offset)
                    .ok_or(KernelError::Corrupted)?;
                let data = if size_field & 0x00ff_ffff == 0 {
                    let mut zeros = Vec::new();
                    zeros
                        .try_reserve_exact(block_take)
                        .map_err(|_| KernelError::NoMemory)?;
                    zeros.resize(block_take.min(block_size as usize), 0);
                    zeros
                } else {
                    self.ctx.read_data_block(absolute, size_field)?
                };
                let slice = data
                    .get(within..within + block_take)
                    .ok_or(KernelError::Corrupted)?;
                buf[done..done + block_take].copy_from_slice(slice);
                done += block_take;
                position += block_take as u64;
            } else {
                let fragment = file.fragment.ok_or(KernelError::Corrupted)?;
                let fragment_data = self.ctx.read_fragment(fragment)?;
                let within_fragment = u64::from(file.fragment_offset)
                    .checked_add(position - data_region)
                    .ok_or(KernelError::Corrupted)?;
                let start = usize::try_from(within_fragment).map_err(|_| KernelError::Corrupted)?;
                let available = fragment_data.len().saturating_sub(start);
                let take = take_total.min(available);
                if take == 0 {
                    return Err(KernelError::Corrupted);
                }
                buf[done..done + take].copy_from_slice(&fragment_data[start..start + take]);
                done += take;
                position += take as u64;
            }
        }
        Ok(done)
    }
}

#[cfg(test)]
mod perf_tests {
    use super::*;
    use crate::block::BlockDevice;
    use crate::block::test_support::VecBlockDevice;
    use crate::squashfs::SquashFs;
    use std::fs;
    use std::process::Command;
    use std::time::Instant;

    struct TempDir(std::path::PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "kfs-sfs-perf-{}-{name}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|value| value.as_nanos())
                    .unwrap_or(0)
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn build_large_dir_image(dir: &TempDir, files: usize) -> Vec<u8> {
        let tree = dir.0.join("tree");
        let bigdir = tree.join("bigdir");
        fs::create_dir_all(&bigdir).unwrap();
        fs::create_dir_all(tree.join("empty_a")).unwrap();
        fs::create_dir_all(tree.join("empty_b")).unwrap();
        for index in 0..files {
            fs::write(bigdir.join(format!("file_{index:04}.txt")), b"x").unwrap();
        }
        let image = dir.0.join("test.sfs");
        let output = Command::new("mksquashfs")
            .arg(&tree)
            .arg(&image)
            .args([
                "-noappend",
                "-comp",
                "gzip",
                "-b",
                "131072",
                "-no-progress",
                "-quiet",
                "-mkfs-time",
                "1000",
                "-inode-time",
                "1000",
                "-all-root",
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "mksquashfs failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let mut bytes = fs::read(&image).unwrap();
        while !bytes.len().is_multiple_of(512) {
            bytes.push(0);
        }
        bytes
    }

    #[test]
    #[ignore = "manual performance benchmark"]
    fn perf_squashfs_large_dir_lookup_and_getdents() {
        if Command::new("mksquashfs").arg("-version").output().is_err() {
            println!("perf_squashfs_large_dir_lookup_and_getdents skipped: mksquashfs missing");
            return;
        }
        let dir = TempDir::new("lookup");
        let bytes = build_large_dir_image(&dir, 2500);
        let device: Arc<dyn BlockDevice> = Arc::new(VecBlockDevice::from_bytes(512, bytes));
        let fs = SquashFs::new(device).unwrap();
        let bigdir = fs.root().lookup("bigdir").unwrap();
        let _ = bigdir.lookup("file_1999.txt").unwrap();
        let mut lookup_samples = [0u128; 3];
        let mut listing_samples = [0u128; 3];
        let mut checksum = 0usize;
        for sample in 0..3 {
            let start = Instant::now();
            for _ in 0..5000 {
                let entry = bigdir.lookup("file_1999.txt").unwrap();
                checksum = checksum.wrapping_add(entry.size() as usize);
            }
            lookup_samples[sample] = start.elapsed().as_nanos();

            let start = Instant::now();
            for _ in 0..500 {
                let listing = bigdir.readdir_cached().unwrap();
                checksum = checksum.wrapping_add(listing.len());
            }
            listing_samples[sample] = start.elapsed().as_nanos();
        }
        lookup_samples.sort_unstable();
        listing_samples.sort_unstable();
        assert_eq!(checksum, (5000 + 500 * 2502) * 3);
        println!(
            "perf_squashfs_large_dir lookup_5000 median_ns={} samples={:?} getdents_500 median_ns={} samples={:?}",
            lookup_samples[1], lookup_samples, listing_samples[1], listing_samples
        );
    }

    #[test]
    fn readdir_cached_reuses_snapshot_and_lookup_finds_entries() {
        if Command::new("mksquashfs").arg("-version").output().is_err() {
            return;
        }
        let dir = TempDir::new("cache");
        let bytes = build_large_dir_image(&dir, 32);
        let device: Arc<dyn BlockDevice> = Arc::new(VecBlockDevice::from_bytes(512, bytes));
        let fs = SquashFs::new(device).unwrap();
        let bigdir = fs.root().lookup("bigdir").unwrap();
        let first = bigdir.readdir_cached().unwrap();
        let second = bigdir.readdir_cached().unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(first.len(), 34);
        for name in ["file_0000.txt", "file_0015.txt", "file_0031.txt"] {
            assert_eq!(bigdir.lookup(name).unwrap().size(), 1);
        }
        assert_eq!(
            bigdir.lookup("file_9999.txt").err(),
            Some(KernelError::NotFound)
        );

        let empty_a = fs.root().lookup("empty_a").unwrap();
        let empty_b = fs.root().lookup("empty_b").unwrap();
        let listing_a = empty_a.readdir_cached().unwrap();
        let listing_b = empty_b.readdir_cached().unwrap();
        assert_eq!(listing_a.len(), 2);
        assert_eq!(listing_b.len(), 2);
        assert_ne!(listing_a[0].ino, listing_b[0].ino);
        assert_eq!(listing_a[1].ino, listing_b[1].ino);
        assert_ne!(listing_a[0].ino, listing_a[1].ino);
    }
}

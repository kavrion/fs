//! Typed tmpfs mount options and ABI option-translation hook.
//!
//! The neutral service stores typed values in [`TmpfsMountOptions`]. ABI
//! personalities install a parser hook through [`set_mount_option_parser`] to
//! translate their textual mount data into these fields; without a hook only
//! empty data is accepted.

use core::sync::atomic::{AtomicU64, Ordering};

use kavrion_abi::types::Mode;
use kernel_core::sync::SpinLock;
use kernel_core::{KernelError, KernelResult};

/// Neutral default permission bits of a freshly created tmpfs root directory.
///
/// Mount policies that need a different default (for example a sticky
/// world-writable shared-memory mount) must pass an explicit option.
pub const TMPFS_DEFAULT_ROOT_MODE: u32 = 0o755;
/// Maximum permission bits accepted by the root mode option.
const MAX_MODE: u32 = 0o7777;
/// Fallback physical-memory total used by percentage sizes before the kernel
/// publishes the real boot memory total (2 GiB).
const DEFAULT_TOTAL_MEMORY_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Boot memory total in bytes, published by the kernel after frame setup.
static TOTAL_MEMORY_BYTES: AtomicU64 = AtomicU64::new(0);

/// Publish the total usable physical memory for percentage tmpfs sizes.
pub fn set_total_memory_bytes(bytes: u64) {
    if bytes != 0 {
        TOTAL_MEMORY_BYTES.store(bytes, Ordering::Relaxed);
    }
}

/// Total memory used to resolve percentage tmpfs sizes.
pub fn total_memory_bytes() -> u64 {
    match TOTAL_MEMORY_BYTES.load(Ordering::Relaxed) {
        0 => DEFAULT_TOTAL_MEMORY_BYTES,
        bytes => bytes,
    }
}

/// Parsed tmpfs mount options. Missing fields keep the existing defaults.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TmpfsMountOptions {
    /// Root directory permission bits.
    pub mode: Option<Mode>,
    /// Total filesystem size limit in bytes.
    pub size: Option<u64>,
    /// Root directory owner user ID.
    pub uid: Option<u32>,
    /// Root directory owner group ID.
    pub gid: Option<u32>,
    /// Percentage of total memory for a percentage size limit.
    pub size_percent: Option<u8>,
    /// Maximum live inode count.
    pub nr_inodes: Option<u64>,
}

impl TmpfsMountOptions {
    /// Resolved byte limit from the absolute size or percentage of memory.
    pub fn resolved_size(&self) -> Option<u64> {
        if let Some(size) = self.size {
            return Some(size);
        }
        self.size_percent.map(|percent| {
            let total = total_memory_bytes();
            total.saturating_mul(u64::from(percent)) / 100
        })
    }

    /// Root permission bits with the neutral default applied.
    pub fn root_permissions(&self) -> u32 {
        self.mode
            .map_or(TMPFS_DEFAULT_ROOT_MODE, |mode| mode.get() & MAX_MODE)
    }
}

/// ABI-provided textual option translation hook for tmpfs mount data.
pub type TmpfsOptionParser = fn(&str) -> KernelResult<TmpfsMountOptions>;

static MOUNT_OPTION_PARSER: SpinLock<Option<TmpfsOptionParser>> = SpinLock::new(None);

/// Install the ABI parser translating textual tmpfs mount data.
pub fn set_mount_option_parser(parser: TmpfsOptionParser) {
    *MOUNT_OPTION_PARSER.lock() = Some(parser);
}

/// Remove the ABI parser and return to the neutral empty-data-only behavior.
pub fn clear_mount_option_parser() {
    *MOUNT_OPTION_PARSER.lock() = None;
}

/// Parse mount `data` through the installed ABI parser.
///
/// Empty data always resolves to the neutral defaults. Without an installed
/// parser, non-empty data is rejected instead of being silently accepted.
pub fn parse_mount_options(data: &str) -> KernelResult<TmpfsMountOptions> {
    if data.trim().is_empty() {
        return Ok(TmpfsMountOptions::default());
    }
    let parser = *MOUNT_OPTION_PARSER.lock();
    if let Some(parser) = parser {
        return parser(data);
    }
    default_parse_mount_options(data)
}

#[cfg(test)]
fn default_parse_mount_options(data: &str) -> KernelResult<TmpfsMountOptions> {
    super::tests::options::parse_mount_options_for_tests(data)
}

#[cfg(not(test))]
fn default_parse_mount_options(_data: &str) -> KernelResult<TmpfsMountOptions> {
    Err(KernelError::InvalidArgument)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_options_resolve_defaults_and_limits() {
        let defaults = TmpfsMountOptions::default();
        assert_eq!(defaults.mode, None);
        assert_eq!(defaults.size, None);
        assert_eq!(defaults.root_permissions(), 0o755);
        assert_eq!(defaults.resolved_size(), None);

        let explicit = TmpfsMountOptions {
            mode: Some(Mode::new(0o1777)),
            size: Some(4096),
            uid: Some(1000),
            gid: Some(2000),
            nr_inodes: Some(64),
            ..TmpfsMountOptions::default()
        };
        assert_eq!(explicit.root_permissions(), 0o1777);
        assert_eq!(explicit.resolved_size(), Some(4096));
        assert_eq!(explicit.uid, Some(1000));
        assert_eq!(explicit.gid, Some(2000));
        assert_eq!(explicit.nr_inodes, Some(64));

        let percent = TmpfsMountOptions {
            size_percent: Some(50),
            ..TmpfsMountOptions::default()
        };
        assert_eq!(
            percent.resolved_size(),
            Some(total_memory_bytes().saturating_mul(50) / 100)
        );
    }

    #[test]
    fn parser_hook_is_used_for_non_empty_data() {
        fn parser(data: &str) -> KernelResult<TmpfsMountOptions> {
            if data == "typed" {
                Ok(TmpfsMountOptions {
                    size: Some(8192),
                    ..TmpfsMountOptions::default()
                })
            } else {
                Err(KernelError::InvalidArgument)
            }
        }
        clear_mount_option_parser();
        set_mount_option_parser(parser);
        assert_eq!(parse_mount_options("typed").unwrap().size, Some(8192));
        assert_eq!(
            parse_mount_options("other").unwrap_err(),
            KernelError::InvalidArgument
        );
        assert_eq!(
            parse_mount_options("").unwrap(),
            TmpfsMountOptions::default()
        );
        clear_mount_option_parser();
    }
}

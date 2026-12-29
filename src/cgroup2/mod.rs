//! Neutral synthetic cgroup mount container.
//!
//! The Linux unified cgroup v2 attribute catalog, controllers, limits and
//! in-memory hierarchy live in `abi-linux/src/linux_views/cgroup2` and are
//! installed through the root hook below. Without a provider the mount
//! exposes a generic in-memory directory; callback contracts stay neutral in
//! [`hooks`].

use kernel_core::KernelResult;
use kernel_core::sync::SpinLock;

use crate::mount::MountFlags;
use crate::tmpfs::Tmpfs;
use crate::vfs::{FileSystem, InodeRef};

pub mod hooks;

pub use self::hooks::{
    CgroupEvent, CgroupEventHook, CgroupEventKind, CpuStatHook, CpuTimes, CurrentPid, PendingEvent,
    PidCgroupHook, PidExists, clear_cpu_stat_hook, clear_event_hook, clear_pid_cgroup_hook,
    clear_process_hooks, cpu_stat_from_hook, emit_events, notify_pid_cgroup, pid_exists,
    set_cpu_stat_hook, set_event_hook, set_pid_cgroup_hook, set_process_hooks,
};

/// Provider factory returning the root inode of an installed cgroup view.
pub type CgroupRootHook = fn() -> InodeRef;

static ROOT_HOOK: SpinLock<Option<CgroupRootHook>> = SpinLock::new(None);

/// Install the provider root factory.
pub fn set_root_hook(hook: CgroupRootHook) {
    *ROOT_HOOK.lock() = Some(hook);
}

/// Remove the provider root factory (tests and teardown).
pub fn clear_root_hook() {
    *ROOT_HOOK.lock() = None;
}

/// Neutral cgroup container; the Linux profile installs the full hierarchy.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cgroup2Fs;

impl Cgroup2Fs {
    pub const fn new() -> Self {
        Self
    }
}

impl FileSystem for Cgroup2Fs {
    fn name(&self) -> &'static str {
        "cgroup2"
    }

    fn mount(&self, _source: &str, _flags: MountFlags) -> KernelResult<InodeRef> {
        if let Some(hook) = *ROOT_HOOK.lock() {
            return Ok(hook());
        }
        Ok(Tmpfs::new().root())
    }
}

//! Neutral callback contract for synthetic cgroup hierarchies.
//!
//! The Linux cgroup v2 controller attributes, tree and attribute files live in
//! `abi-linux/src/linux_views/cgroup2`. Services and drivers retain ownership
//! of process/CPU/event callbacks through the function-pointer hooks below.

use alloc::string::String;

use kernel_core::sync::SpinLock;

/// Callback returning the current process ID.
pub type CurrentPid = fn() -> u64;
/// Callback validating that a PID exists.
pub type PidExists = fn(u64) -> bool;

/// Kind of transition reported to the cgroup event hook.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CgroupEventKind {
    /// Population state changed for a non-root cgroup.
    Populated,
    /// Freeze state changed for the cgroup.
    Frozen,
    /// The cgroup directory was removed.
    Removed,
}

/// One cgroup event handed to the kernel hook.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CgroupEvent<'a> {
    pub path: &'a str,
    pub ino: u64,
    pub kind: CgroupEventKind,
}

/// Callback invoked synchronously for cgroup event transitions.
pub type CgroupEventHook = fn(&CgroupEvent<'_>);

/// CPU time in nanoseconds supplied by the kernel or accumulated per node.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CpuTimes {
    pub usage_ns: u64,
    pub user_ns: u64,
    pub system_ns: u64,
}

/// Callback reporting that `pid` is now a member of the cgroup at `path`.
pub type PidCgroupHook = fn(pid: u64, path: &str);

/// Callback returning live CPU accounting for a cgroup.
pub type CpuStatHook = fn(path: &str, ino: u64) -> Option<CpuTimes>;

static CURRENT_PID_HOOK: SpinLock<Option<CurrentPid>> = SpinLock::new(None);
static PID_EXISTS_HOOK: SpinLock<Option<PidExists>> = SpinLock::new(None);
static EVENT_HOOK: SpinLock<Option<CgroupEventHook>> = SpinLock::new(None);
static CPU_STAT_HOOK: SpinLock<Option<CpuStatHook>> = SpinLock::new(None);
static PID_CGROUP_HOOK: SpinLock<Option<PidCgroupHook>> = SpinLock::new(None);

/// Install the process hooks used by `cgroup.procs` and `cgroup.threads`.
pub fn set_process_hooks(current_pid: CurrentPid, pid_exists: PidExists) {
    *CURRENT_PID_HOOK.lock() = Some(current_pid);
    *PID_EXISTS_HOOK.lock() = Some(pid_exists);
}

/// Remove the process hooks (used by host tests).
pub fn clear_process_hooks() {
    *CURRENT_PID_HOOK.lock() = None;
    *PID_EXISTS_HOOK.lock() = None;
}

/// Install the cgroup event hook.
pub fn set_event_hook(hook: CgroupEventHook) {
    *EVENT_HOOK.lock() = Some(hook);
}

/// Remove the cgroup event hook (used by host tests).
pub fn clear_event_hook() {
    *EVENT_HOOK.lock() = None;
}

/// Install the hook reporting process-to-cgroup migrations.
pub fn set_pid_cgroup_hook(hook: PidCgroupHook) {
    *PID_CGROUP_HOOK.lock() = Some(hook);
}

/// Remove the process-to-cgroup migration hook.
pub fn clear_pid_cgroup_hook() {
    *PID_CGROUP_HOOK.lock() = None;
}

/// Install the optional live CPU accounting provider.
pub fn set_cpu_stat_hook(hook: CpuStatHook) {
    *CPU_STAT_HOOK.lock() = Some(hook);
}

/// Remove the CPU accounting provider (used by host tests).
pub fn clear_cpu_stat_hook() {
    *CPU_STAT_HOOK.lock() = None;
}

/// Current PID reported by the installed hook, or zero.
pub fn current_pid() -> u64 {
    let hook = *CURRENT_PID_HOOK.lock();
    hook.map_or(0, |hook| hook())
}

/// Whether the installed hook accepts `pid` (true when unset).
pub fn pid_exists(pid: u64) -> bool {
    let hook = *PID_EXISTS_HOOK.lock();
    hook.is_none_or(|hook| hook(pid))
}

/// Notify the installed process-to-cgroup migration hook.
pub fn notify_pid_cgroup(pid: u64, path: &str) {
    let hook = *PID_CGROUP_HOOK.lock();
    if let Some(hook) = hook {
        hook(pid, path);
    }
}

/// Query the installed live CPU accounting hook.
pub fn cpu_stat_from_hook(path: &str, ino: u64) -> Option<CpuTimes> {
    let hook = *CPU_STAT_HOOK.lock();
    hook.and_then(|hook| hook(path, ino))
}

/// Event collected while a tree lock is held, emitted after releasing it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingEvent {
    pub path: String,
    pub ino: u64,
    pub kind: CgroupEventKind,
}

impl PendingEvent {
    pub fn new(path: String, ino: u64, kind: CgroupEventKind) -> Self {
        Self { path, ino, kind }
    }
}

/// Deliver collected events in order. The hook pointer is copied out of its
/// lock before calling, so the hook may replace or clear itself safely.
pub fn emit_events(events: &[PendingEvent]) {
    if events.is_empty() {
        return;
    }
    let hook = *EVENT_HOOK.lock();
    let Some(hook) = hook else {
        return;
    };
    for event in events {
        hook(&CgroupEvent {
            path: &event.path,
            ino: event.ino,
            kind: event.kind,
        });
    }
}

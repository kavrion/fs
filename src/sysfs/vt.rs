//! Active virtual-terminal name hook for synthetic device views.

use alloc::string::String;

use kernel_core::sync::SpinLock;

/// Callback returning the active VT name.
pub type VtActiveHook = fn() -> String;

static VT_ACTIVE_HOOK: SpinLock<Option<VtActiveHook>> = SpinLock::new(None);

/// Install the kernel hook reporting the active VT.
pub fn set_vt_active_hook(hook: VtActiveHook) {
    *VT_ACTIVE_HOOK.lock() = Some(hook);
}

/// Remove the active VT hook.
pub fn clear_vt_active_hook() {
    *VT_ACTIVE_HOOK.lock() = None;
}

/// Active VT name reported by the installed hook, or `None` when unset.
pub fn active_tty() -> Option<String> {
    let hook = *VT_ACTIVE_HOOK.lock();
    hook.map(|hook| hook())
}

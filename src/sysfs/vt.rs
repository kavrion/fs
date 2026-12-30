//! Active virtual-terminal number hook for synthetic device views.

use kernel_core::sync::SpinLock;

/// Callback returning the active VT number.
pub type VtActiveHook = fn() -> u16;

static VT_ACTIVE_HOOK: SpinLock<Option<VtActiveHook>> = SpinLock::new(None);

/// Install the kernel hook reporting the active VT.
pub fn set_vt_active_hook(hook: VtActiveHook) {
    *VT_ACTIVE_HOOK.lock() = Some(hook);
}

/// Remove the active VT hook.
pub fn clear_vt_active_hook() {
    *VT_ACTIVE_HOOK.lock() = None;
}

/// Active VT number reported by the installed hook, or `None` when unset.
pub fn active_vt() -> Option<u16> {
    let hook = *VT_ACTIVE_HOOK.lock();
    hook.map(|hook| hook())
}

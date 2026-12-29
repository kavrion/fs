//! Neutral synthetic sysfs event metadata and hook contract.
//!
//! The filesystem layer exposes only the event action/model and a hook that
//! re-emits a validated event. Parsing of userspace `uevent` writes and the
//! wire encoding of synthetic events belong to the active ABI personality.

use kernel_core::sync::SpinLock;

/// Semantic action carried by a synthetic device event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UeventAction {
    Add,
    Remove,
    Change,
    Move,
    Online,
    Offline,
    Bind,
    Unbind,
}

/// One validated event handed to the kernel hook.
///
/// `devpath` locates the device in the provider tree. `devname` is the value
/// used for the device name property. Network interfaces have no
/// `major`/`minor` but carry their `ifindex`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Uevent<'a> {
    pub action: UeventAction,
    pub devpath: &'a str,
    pub subsystem: &'a str,
    pub devname: &'a str,
    pub major: Option<u32>,
    pub minor: Option<u32>,
    pub ifindex: Option<u32>,
    pub uuid: Option<&'a str>,
}

/// Callback invoked synchronously after a valid write to a `uevent` attribute.
///
/// The hook is a plain function pointer so the kernel registers it once at
/// boot. It must not block or write back to sysfs; a producer should format
/// the payload and enqueue it without waiting.
pub type UeventHook = fn(&Uevent<'_>);

static UEVENT_HOOK: SpinLock<Option<UeventHook>> = SpinLock::new(None);

/// Install the kernel hook that re-emits synthetic events.
pub fn set_uevent_hook(hook: UeventHook) {
    *UEVENT_HOOK.lock() = Some(hook);
}

/// Remove the kernel hook (used by host tests).
pub fn clear_uevent_hook() {
    *UEVENT_HOOK.lock() = None;
}

/// Deliver one event to the installed hook, if any.
pub fn emit(event: &Uevent<'_>) {
    let hook = *UEVENT_HOOK.lock();
    if let Some(hook) = hook {
        hook(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kernel_core::sync::SpinLock;

    static EVENTS: SpinLock<usize> = SpinLock::new(0);

    fn count_event(_event: &Uevent<'_>) {
        *EVENTS.lock() += 1;
    }

    #[test]
    fn hook_receives_emitted_events_and_clears() {
        clear_uevent_hook();
        let event = Uevent {
            action: UeventAction::Change,
            devpath: "/devices/example",
            subsystem: "example",
            devname: "example0",
            major: Some(1),
            minor: Some(2),
            ifindex: None,
            uuid: Some("01234567-89ab-cdef-0123-456789abcdef"),
        };
        emit(&event);
        assert_eq!(*EVENTS.lock(), 0);
        set_uevent_hook(count_event);
        emit(&event);
        assert_eq!(*EVENTS.lock(), 1);
        clear_uevent_hook();
        emit(&event);
        assert_eq!(*EVENTS.lock(), 1);
    }
}

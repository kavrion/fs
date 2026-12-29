//! Writable `uevent` attributes and the synthetic event hook.
//!
//! Writing to `/sys/.../uevent` validates the action the same way Linux
//! `kobject_synth_uevent()` does: one of `add`, `remove`, `change`, `move`,
//! `online`, `offline`, `bind` or `unbind`, optionally followed by a UUID and
//! space-separated `KEY=VALUE` arguments. A single trailing newline or NUL is
//! ignored; embedded NULs and control characters are rejected.
//!
//! The driver cannot depend on `kernel-net`, so it exposes
//! [`set_uevent_hook`]. The kernel registers a function that formats and
//! broadcasts the event through `NETLINK_KOBJECT_UEVENT` (normally from
//! `kernel/src/net/uevent.rs`). Without a hook the write still succeeds and
//! emits nothing; coldplug keeps working through the existing inventory replay
//! when a socket binds the kernel group.

use core::str;

use kernel_core::sync::SpinLock;
use kernel_core::{KernelError, KernelResult};

/// Action encoded in a synthetic uevent write.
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

impl UeventAction {
    /// Every action accepted by the `uevent` store path.
    pub const ALL: [Self; 8] = [
        Self::Add,
        Self::Remove,
        Self::Change,
        Self::Move,
        Self::Online,
        Self::Offline,
        Self::Bind,
        Self::Unbind,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Remove => "remove",
            Self::Change => "change",
            Self::Move => "move",
            Self::Online => "online",
            Self::Offline => "offline",
            Self::Bind => "bind",
            Self::Unbind => "unbind",
        }
    }

    /// Parse an exact lowercase action name.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|action| action.as_str() == text)
    }
}

/// One validated uevent re-emission request handed to the kernel hook.
///
/// `devpath` is relative to `/sys`, matching Linux `DEVPATH`, for example
/// `/devices/virtual/tty/ttyS0`. `devname` is the value used for `DEVNAME`
/// (`ttyS0`, `input/event0`, ...). Network interfaces have no `major`/`minor`
/// but carry their `IFINDEX`.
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
/// boot (for example `kernel_fs::sysfs::set_uevent_hook(on_uevent)`). It must
/// not block or write back to sysfs; a netlink producer should format the
/// payload and enqueue it with `broadcast_uevent` without waiting.
pub type UeventHook = fn(&Uevent<'_>);

static UEVENT_HOOK: SpinLock<Option<UeventHook>> = SpinLock::new(None);

/// Install the kernel hook that re-emits synthetic uevents.
///
/// The kernel registers this from its netlink/uevent setup. Until then writes
/// to `uevent` remain successful and only validate the input.
pub fn set_uevent_hook(hook: UeventHook) {
    *UEVENT_HOOK.lock() = Some(hook);
}

/// Remove the kernel hook (used by host tests).
pub fn clear_uevent_hook() {
    *UEVENT_HOOK.lock() = None;
}

pub fn emit(event: &Uevent<'_>) {
    let hook = *UEVENT_HOOK.lock();
    if let Some(hook) = hook {
        hook(event);
    }
}

/// Parsed contents of one `uevent` write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParsedWrite<'a> {
    pub action: UeventAction,
    pub uuid: Option<&'a str>,
}

fn invalid() -> KernelError {
    KernelError::InvalidArgument
}

/// Validate the bytes written to a `uevent` attribute.
pub fn parse(data: &[u8]) -> KernelResult<ParsedWrite<'_>> {
    let end = if matches!(data.last(), Some(b'\n' | b'\0')) {
        data.len().saturating_sub(1)
    } else {
        data.len()
    };
    let bytes = &data[..end];
    if bytes.is_empty() || bytes.contains(&0) {
        return Err(invalid());
    }
    let text = str::from_utf8(bytes).map_err(|_| invalid())?;
    if text.bytes().any(|byte| byte < 0x20 || byte == 0x7f) {
        return Err(invalid());
    }
    let (action_text, args) = match text.split_once(' ') {
        Some((action, args)) => (action, Some(args)),
        None => (text, None),
    };
    let action = UeventAction::parse(action_text).ok_or_else(invalid)?;
    let uuid = match args {
        Some(args) => Some(parse_args(args)?),
        None => None,
    };
    Ok(ParsedWrite { action, uuid })
}

/// Parse `<uuid>` followed by optional `KEY=VALUE` synthetic arguments.
fn parse_args(args: &str) -> KernelResult<&str> {
    let mut tokens = args.split(' ');
    let uuid = tokens
        .next()
        .filter(|token| is_uuid(token))
        .ok_or_else(invalid)?;
    for token in tokens {
        let Some((key, value)) = token.split_once('=') else {
            return Err(invalid());
        };
        if key.is_empty()
            || value.is_empty()
            || !key.bytes().all(is_argument_byte)
            || !value.bytes().all(is_argument_byte)
        {
            return Err(invalid());
        }
    }
    Ok(uuid)
}

fn is_uuid(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    bytes.iter().enumerate().all(|(index, byte)| {
        if matches!(index, 8 | 13 | 18 | 23) {
            *byte == b'-'
        } else {
            byte.is_ascii_hexdigit()
        }
    })
}

fn is_argument_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b':')
}

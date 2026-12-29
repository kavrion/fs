//! Neutral mount attribute translation and updates.
//!
//! `kavrion-abi` exposes the neutral attribute bit values; this module maps
//! them to the internal [`MountFlags`] and applies `set`/`clear` attribute
//! updates. Clearing uses the same neutral attribute bit values in a second
//! mask. `IDMAP` is rejected until user namespaces exist.

use kavrion_abi::mount;
use kernel_core::{KernelError, KernelResult};

use super::MountFlags;

const SUPPORTED_ATTRS: u32 = mount::RDONLY
    | mount::NOSUID
    | mount::NODEV
    | mount::NOEXEC
    | mount::ATIME_MASK
    | mount::NODIRATIME
    | mount::NOSYMFOLLOW;

fn validate_set_atime(attrs: u32) -> KernelResult<()> {
    let atime = attrs & mount::ATIME_MASK;
    if atime == 0 || atime == mount::NOATIME || atime == mount::STRICTATIME {
        Ok(())
    } else {
        Err(KernelError::InvalidArgument)
    }
}

fn validate_clear_atime(attrs: u32) -> KernelResult<()> {
    let atime = attrs & mount::ATIME_MASK;
    let leaf = mount::NOATIME | mount::STRICTATIME;
    if atime == 0
        || atime == leaf
        || atime == mount::NOATIME
        || atime == mount::STRICTATIME
        || atime == mount::ATIME_MASK
    {
        Ok(())
    } else {
        Err(KernelError::InvalidArgument)
    }
}

/// Validate a single neutral mount attribute mask.
///
/// Unknown bits and `IDMAP` fail with `InvalidArgument`; mutually exclusive
/// atime values likewise fail with `InvalidArgument`.
pub fn validate_mount_attrs(attrs: u32) -> KernelResult<()> {
    if attrs & !SUPPORTED_ATTRS != 0 {
        return Err(KernelError::InvalidArgument);
    }
    validate_set_atime(attrs)
}

/// Translate a neutral mount attribute mask into internal mount flags.
///
/// The absence of `NOATIME`/`STRICTATIME` selects `RELATIME`.
pub fn flags_from_mount_attrs(attrs: u32) -> KernelResult<MountFlags> {
    validate_mount_attrs(attrs)?;
    let mut flags = MountFlags::empty();
    if attrs & mount::RDONLY != 0 {
        flags |= MountFlags::RDONLY;
    }
    if attrs & mount::NOSUID != 0 {
        flags |= MountFlags::NOSUID;
    }
    if attrs & mount::NODEV != 0 {
        flags |= MountFlags::NODEV;
    }
    if attrs & mount::NOEXEC != 0 {
        flags |= MountFlags::NOEXEC;
    }
    if attrs & mount::NODIRATIME != 0 {
        flags |= MountFlags::NODIRATIME;
    }
    if attrs & mount::NOATIME != 0 {
        flags |= MountFlags::NOATIME;
    } else if attrs & mount::STRICTATIME == 0 {
        flags |= MountFlags::RELATIME;
    }
    if attrs & mount::NOSYMFOLLOW != 0 {
        flags |= MountFlags::NOSYMFOLLOW;
    }
    Ok(flags)
}

/// Requested attribute delta for a mount attribute update.
///
/// `set` and `clear` carry the same neutral mount attribute bit values; the
/// two masks must be disjoint. Setting `NOATIME` or `STRICTATIME` selects that
/// atime mode; clearing any atime bit resets the mount to `RELATIME` unless
/// `set` also chooses a mode. `NOATIME` and `STRICTATIME` cannot be combined
/// in `set`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MountAttrUpdate {
    pub set: u32,
    pub clear: u32,
}

impl MountAttrUpdate {
    pub const fn new(set: u32, clear: u32) -> Self {
        Self { set, clear }
    }

    /// Validate the update masks.
    pub fn validate(self) -> KernelResult<()> {
        if self.set & self.clear != 0 {
            return Err(KernelError::InvalidArgument);
        }
        if (self.set | self.clear) & !SUPPORTED_ATTRS != 0 {
            return Err(KernelError::InvalidArgument);
        }
        validate_set_atime(self.set)?;
        validate_clear_atime(self.clear)
    }

    /// Apply this update to `current`, preserving unrelated flags such as
    /// `SYNCHRONOUS` and `MANDLOCK`.
    pub fn apply(self, current: MountFlags) -> KernelResult<MountFlags> {
        apply_mount_attr_update(current, self.set, self.clear)
    }
}

/// Apply a mount attribute update to `current`.
pub fn apply_mount_attr_update(
    current: MountFlags,
    set: u32,
    clear: u32,
) -> KernelResult<MountFlags> {
    let update = MountAttrUpdate::new(set, clear);
    update.validate()?;

    let mut clear_flags = MountFlags::empty();
    for (attr, flag) in [
        (mount::RDONLY, MountFlags::RDONLY),
        (mount::NOSUID, MountFlags::NOSUID),
        (mount::NODEV, MountFlags::NODEV),
        (mount::NOEXEC, MountFlags::NOEXEC),
        (mount::NODIRATIME, MountFlags::NODIRATIME),
        (mount::NOSYMFOLLOW, MountFlags::NOSYMFOLLOW),
    ] {
        if clear & attr != 0 {
            clear_flags |= flag;
        }
    }
    let mut next = current.without(clear_flags);

    if clear & mount::ATIME_MASK != 0 {
        next = next
            .without(MountFlags::NOATIME | MountFlags::RELATIME)
            .union(MountFlags::RELATIME);
    }
    if set & mount::NOATIME != 0 {
        next = next
            .without(MountFlags::RELATIME | MountFlags::NOATIME)
            .union(MountFlags::NOATIME);
    } else if set & mount::STRICTATIME != 0 {
        next = next.without(MountFlags::RELATIME | MountFlags::NOATIME);
    }

    let mut set_flags = MountFlags::empty();
    for (attr, flag) in [
        (mount::RDONLY, MountFlags::RDONLY),
        (mount::NOSUID, MountFlags::NOSUID),
        (mount::NODEV, MountFlags::NODEV),
        (mount::NOEXEC, MountFlags::NOEXEC),
        (mount::NODIRATIME, MountFlags::NODIRATIME),
        (mount::NOSYMFOLLOW, MountFlags::NOSYMFOLLOW),
    ] {
        if set & attr != 0 {
            set_flags |= flag;
        }
    }
    Ok(next.union(set_flags))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attrs_translate_to_mount_flags() {
        let attrs = mount::RDONLY
            | mount::NOSUID
            | mount::NODEV
            | mount::NOEXEC
            | mount::NOATIME
            | mount::NODIRATIME;
        let flags = flags_from_mount_attrs(attrs).unwrap();
        assert_eq!(
            flags,
            MountFlags::RDONLY
                | MountFlags::NOSUID
                | MountFlags::NODEV
                | MountFlags::NOEXEC
                | MountFlags::NOATIME
                | MountFlags::NODIRATIME
        );
        assert_eq!(flags_from_mount_attrs(0).unwrap(), MountFlags::RELATIME);
        assert_eq!(
            flags_from_mount_attrs(mount::STRICTATIME).unwrap(),
            MountFlags::empty()
        );
        assert_eq!(
            flags_from_mount_attrs(mount::NOSYMFOLLOW).unwrap(),
            MountFlags::RELATIME | MountFlags::NOSYMFOLLOW
        );
    }

    #[test]
    fn invalid_attributes_are_rejected() {
        for attrs in [
            mount::IDMAP,
            0x100,
            mount::NOATIME | mount::STRICTATIME,
            0x40,
        ] {
            assert_eq!(
                flags_from_mount_attrs(attrs).err(),
                Some(KernelError::InvalidArgument),
                "{attrs:#x}"
            );
        }
    }

    #[test]
    fn update_sets_and_clears_attributes() {
        let current = MountFlags::NOEXEC | MountFlags::MANDLOCK | MountFlags::RELATIME;
        let update = MountAttrUpdate::new(mount::RDONLY | mount::NODEV, mount::NOEXEC);
        let next = update.apply(current).unwrap();
        assert!(next.contains(MountFlags::RDONLY));
        assert!(next.contains(MountFlags::NODEV));
        assert!(!next.contains(MountFlags::NOEXEC));
        assert!(next.contains(MountFlags::MANDLOCK));
        assert!(next.contains(MountFlags::RELATIME));
        assert_eq!(update.validate(), Ok(()));
        assert_eq!(
            MountAttrUpdate::new(mount::RDONLY, mount::RDONLY)
                .apply(current)
                .err(),
            Some(KernelError::InvalidArgument)
        );
        assert_eq!(
            MountAttrUpdate::new(0x8000, 0).apply(current).err(),
            Some(KernelError::InvalidArgument)
        );
    }

    #[test]
    fn supported_attrs_preserve_neutral_mask() {
        assert_eq!(mount::ATIME_MASK, 0x70);
        assert_eq!(
            SUPPORTED_ATTRS,
            mount::RDONLY
                | mount::NOSUID
                | mount::NODEV
                | mount::NOEXEC
                | mount::ATIME_MASK
                | mount::NODIRATIME
                | mount::NOSYMFOLLOW
        );
        assert_eq!(mount::SUPPORTED, SUPPORTED_ATTRS);
        assert_eq!(SUPPORTED_ATTRS & mount::IDMAP, 0);
    }

    #[test]
    fn atime_modes_set_and_clear() {
        let relatime = MountFlags::RELATIME;
        let noatime = MountAttrUpdate::new(mount::NOATIME, 0)
            .apply(relatime)
            .unwrap();
        assert!(noatime.contains(MountFlags::NOATIME));
        assert!(!noatime.contains(MountFlags::RELATIME));

        let strict = MountAttrUpdate::new(mount::STRICTATIME, 0)
            .apply(noatime)
            .unwrap();
        assert!(!strict.contains(MountFlags::NOATIME));
        assert!(!strict.contains(MountFlags::RELATIME));

        let back_relatime = MountAttrUpdate::new(0, mount::ATIME_MASK)
            .apply(strict)
            .unwrap();
        assert!(back_relatime.contains(MountFlags::RELATIME));
        assert!(!back_relatime.contains(MountFlags::NOATIME));

        assert_eq!(
            MountAttrUpdate::new(mount::NOATIME | mount::STRICTATIME, 0)
                .validate()
                .err(),
            Some(KernelError::InvalidArgument)
        );

        let symfollow = MountAttrUpdate::new(mount::NOSYMFOLLOW, 0)
            .apply(relatime)
            .unwrap();
        assert!(symfollow.contains(MountFlags::NOSYMFOLLOW));
        let sym_nofollow = MountAttrUpdate::new(0, mount::NOSYMFOLLOW)
            .apply(symfollow)
            .unwrap();
        assert!(!sym_nofollow.contains(MountFlags::NOSYMFOLLOW));
        assert!(sym_nofollow.contains(MountFlags::RELATIME));
    }
}

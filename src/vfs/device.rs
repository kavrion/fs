//! Device identifier helpers shared by the neutral VFS.
//!
//! Device nodes expose a packed `u64` identifier through [`super::Inode::rdev`]
//! and service metadata. These helpers pack and split a `(major, minor)` pair
//! so filesystems and services share one representation while ABI layers own
//! the conversion to their userspace `st_rdev`/major/minor layouts.

/// Pack a device `(major, minor)` pair into the VFS device identifier.
pub const fn device_number(major: u32, minor: u32) -> u64 {
    let low_minor = (minor & 0xff) as u64;
    let major_bits = ((major & 0xfff) as u64) << 8;
    let high_minor = ((minor & !0xff) as u64) << 12;
    major_bits | low_minor | high_minor
}

/// Split a packed VFS device identifier into `(major, minor)`.
pub const fn device_parts(device: u64) -> (u32, u32) {
    let major = ((device >> 8) & 0xfff) as u32;
    let minor = ((device & 0xff) | ((device >> 12) & !0xffu64)) as u32;
    (major, minor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_numbers_round_trip_common_pairs() {
        for (major, minor) in [
            (0, 0),
            (1, 3),
            (1, 5),
            (5, 1),
            (10, 224),
            (136, 0),
            (136, 12),
            (226, 0),
            (259, 7),
            (4095, 0x12345),
        ] {
            let device = device_number(major, minor);
            assert_eq!(device_parts(device), (major, minor), "{major}:{minor}");
        }
    }

    #[test]
    fn device_parts_extracts_high_minor_and_major_fields() {
        let device = device_number(0xabc, 0x12345);
        assert_eq!(device & 0xff, 0x45);
        assert_eq!((device >> 8) & 0xfff, 0xabc);
        assert_eq!((device >> 12) & !0xffu64, 0x12300);
        assert_eq!(device_parts(device), (0xabc, 0x12345));
    }
}

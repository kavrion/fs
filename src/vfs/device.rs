//! Device identifier helpers shared by the neutral VFS.
//!
//! Device nodes expose a packed `u64` identifier through [`super::Inode::rdev`]
//! and service metadata. The neutral representation keeps the major in the
//! upper 32 bits and the minor in the lower 32 bits; ABI layers translate it
//! to their userspace `st_rdev`/major/minor layouts.

/// Pack a device `(major, minor)` pair into the neutral VFS identifier.
pub const fn device_number(major: u32, minor: u32) -> u64 {
    ((major as u64) << 32) | (minor as u64)
}

/// Split a neutral VFS device identifier into `(major, minor)`.
pub const fn device_parts(device: u64) -> (u32, u32) {
    ((device >> 32) as u32, device as u32)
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
    fn device_parts_extracts_neutral_major_and_minor_fields() {
        let device = device_number(0xabc, 0x12345);
        assert_eq!(device >> 32, 0xabc);
        assert_eq!(device & 0xffff_ffff, 0x12345);
        assert_eq!(device_parts(device), (0xabc, 0x12345));
    }
}

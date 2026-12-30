use super::*;

use kavrion_abi::types::Mode;

const TEST_MAX_MODE: u32 = 0o7777;

/// Test-only textual option translation matching the legacy tmpfs syntax.
///
/// Production builds install the translation hook from `abi-linux`; the
/// kernel-fs unit tests keep exercising the mount-data forwarding path without
/// embedding option names in neutral production code.
pub(crate) fn parse_mount_options_for_tests(data: &str) -> KernelResult<TmpfsMountOptions> {
    let mut options = TmpfsMountOptions::default();
    for raw in data.split(',') {
        let token = raw.trim();
        if token.is_empty() {
            continue;
        }
        let Some((key, value)) = token.split_once('=') else {
            if matches!(token, "mode" | "size" | "uid" | "gid" | "nr_inodes") {
                return Err(KernelError::InvalidArgument);
            }
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        match key {
            "mode" => options.mode = Some(test_parse_octal_mode(value)?),
            "size" => {
                if let Some(percent) = value.strip_suffix('%') {
                    options.size = None;
                    options.size_percent = Some(test_parse_percent(percent)?);
                } else {
                    options.size_percent = None;
                    options.size = Some(test_parse_size(value)?);
                }
            }
            "uid" => options.uid = Some(test_parse_decimal_u32(value)?),
            "gid" => options.gid = Some(test_parse_decimal_u32(value)?),
            "nr_inodes" => options.nr_inodes = Some(test_parse_positive_count(value)?),
            _ => {}
        }
    }
    Ok(options)
}

fn test_parse_octal_mode(value: &str) -> KernelResult<Mode> {
    if value.is_empty() {
        return Err(KernelError::InvalidArgument);
    }
    let mut mode: u32 = 0;
    for byte in value.bytes() {
        if !(b'0'..=b'7').contains(&byte) {
            return Err(KernelError::InvalidArgument);
        }
        mode = mode
            .checked_mul(8)
            .and_then(|current| current.checked_add(u32::from(byte - b'0')))
            .ok_or(KernelError::InvalidArgument)?;
        if mode > TEST_MAX_MODE {
            return Err(KernelError::InvalidArgument);
        }
    }
    Ok(Mode::new(mode))
}

fn test_parse_size(value: &str) -> KernelResult<u64> {
    if value.is_empty() {
        return Err(KernelError::InvalidArgument);
    }
    let bytes = value.as_bytes();
    let (digits, multiplier) = match bytes[bytes.len() - 1] {
        b'K' | b'k' => (&value[..value.len() - 1], 1024u64),
        b'M' | b'm' => (&value[..value.len() - 1], 1024u64 * 1024),
        b'G' | b'g' => (&value[..value.len() - 1], 1024u64 * 1024 * 1024),
        _ => (value, 1u64),
    };
    let amount = test_parse_decimal_u64(digits)?;
    amount
        .checked_mul(multiplier)
        .ok_or(KernelError::InvalidArgument)
}

fn test_parse_decimal_u64(value: &str) -> KernelResult<u64> {
    if value.is_empty() {
        return Err(KernelError::InvalidArgument);
    }
    let mut amount: u64 = 0;
    for byte in value.bytes() {
        if !byte.is_ascii_digit() {
            return Err(KernelError::InvalidArgument);
        }
        amount = amount
            .checked_mul(10)
            .and_then(|current| current.checked_add(u64::from(byte - b'0')))
            .ok_or(KernelError::InvalidArgument)?;
    }
    Ok(amount)
}

fn test_parse_decimal_u32(value: &str) -> KernelResult<u32> {
    u32::try_from(test_parse_decimal_u64(value)?).map_err(|_| KernelError::InvalidArgument)
}

fn test_parse_percent(value: &str) -> KernelResult<u8> {
    let amount = test_parse_decimal_u64(value)?;
    if !(1..=100).contains(&amount) {
        return Err(KernelError::InvalidArgument);
    }
    u8::try_from(amount).map_err(|_| KernelError::InvalidArgument)
}

fn test_parse_positive_count(value: &str) -> KernelResult<u64> {
    let amount = test_parse_size(value)?;
    if amount == 0 {
        return Err(KernelError::InvalidArgument);
    }
    Ok(amount)
}

#[test]
fn tmpfs_with_mount_data_applies_mode_and_size() {
    let fs = Tmpfs::with_mount_data("mode=1777,size=4K").unwrap();
    let root = fs.root();
    assert_eq!(root.mode().get(), S_IFDIR | 0o1777);
    assert_eq!(fs.size_limit(), Some(4096));
    let file = root.create("f", Mode::new(0o644)).unwrap();
    assert_eq!(file.write(0, &[1u8; 4096]).unwrap(), 4096);
    assert_eq!(fs.used_bytes(), 4096);
    assert_eq!(file.write(4096, b"x").err(), Some(KernelError::NoSpaceLeft));
    assert_eq!(file.size(), 4096);
}

#[test]
fn tmpfs_with_typed_options_applies_mode_size_and_owner() {
    let fs = Tmpfs::with_options(TmpfsMountOptions {
        mode: Some(Mode::new(0o1777)),
        size: Some(4096),
        uid: Some(1000),
        gid: Some(2000),
        nr_inodes: Some(10),
        ..TmpfsMountOptions::default()
    });
    let root = fs.root();
    assert_eq!(root.mode().get(), S_IFDIR | 0o1777);
    assert_eq!(root.uid(), 1000);
    assert_eq!(root.gid(), 2000);
    assert_eq!(fs.size_limit(), Some(4096));
    assert_eq!(fs.inode_limit(), Some(10));

    fs.apply_options(TmpfsMountOptions {
        uid: Some(0),
        ..TmpfsMountOptions::default()
    })
    .unwrap();
    assert_eq!(root.uid(), 0);
    assert_eq!(root.gid(), 2000);

    fs.apply_mount_options(TmpfsMountOptions {
        gid: Some(42),
        nr_inodes: Some(3),
        ..TmpfsMountOptions::default()
    })
    .unwrap();
    assert_eq!(root.gid(), 42);
    assert_eq!(fs.inode_limit(), Some(3));
}

#[test]
fn tmpfs_mount_data_defaults_use_neutral_root_mode() {
    let fs = Tmpfs::new();
    let root = fs.root();
    assert_eq!(root.mode().get(), S_IFDIR | 0o755);
    assert_eq!(fs.size_limit(), None);
    assert_eq!(fs.used_bytes(), 0);

    let file = root.create("f", Mode::new(0o644)).unwrap();
    assert_eq!(file.write(0, b"hello").unwrap(), 5);
    assert_eq!(fs.used_bytes(), 5);
    assert_eq!(fs.size_limit(), None);

    let with_empty = Tmpfs::with_mount_data("").unwrap();
    assert_eq!(with_empty.root().mode().get(), S_IFDIR | 0o755);
    assert_eq!(with_empty.size_limit(), None);
    let typed_default = Tmpfs::with_options(TmpfsMountOptions::default());
    assert_eq!(typed_default.root().mode().get(), S_IFDIR | 0o755);
}

#[test]
fn mount_with_data_rejects_invalid_options_without_mutating_root() {
    let fs = Tmpfs::new();
    let root = fs.root();
    for data in ["mode=888", "size=abc", "mode=", "size="] {
        assert_eq!(
            fs.apply_mount_data(data).err(),
            Some(KernelError::InvalidArgument),
            "{data}"
        );
    }
    assert_eq!(root.mode().get(), S_IFDIR | 0o755);
    assert_eq!(fs.size_limit(), None);
    assert_eq!(fs.used_bytes(), 0);
}

#[test]
fn tmpfs_mount_options_parse_assigns_unknown_options_and_suffixes() {
    let fs = Tmpfs::with_mount_data("nr_inodes=10,mode=0700,size=1M").unwrap();
    assert_eq!(fs.root().mode().get(), S_IFDIR | 0o0700);
    assert_eq!(fs.size_limit(), Some(1024 * 1024));
    assert_eq!(fs.inode_limit(), Some(10));

    let parsed = parse_mount_options("uid=1000,gid=1000,nr_inodes=10,ro,size=512").unwrap();
    assert_eq!(parsed.mode, None);
    assert_eq!(parsed.size, Some(512));
    assert_eq!(parsed.uid, Some(1000));
    assert_eq!(parsed.gid, Some(1000));
    assert_eq!(parsed.nr_inodes, Some(10));
    let percent = parse_mount_options("size=50%").unwrap();
    assert_eq!(percent.size_percent, Some(50));
    assert_eq!(
        percent.resolved_size(),
        Some(total_memory_bytes().saturating_mul(50) / 100)
    );
    assert_eq!(
        parse_mount_options("nr_inodes=64k").unwrap().nr_inodes,
        Some(64 * 1024)
    );
}

#[test]
fn tmpfs_uid_gid_apply_to_root_and_reconfigure_preserves_other_ids() {
    let fs = Tmpfs::with_mount_data("mode=0770,uid=1000,gid=2000").unwrap();
    let root = fs.root();
    assert_eq!(root.uid(), 1000);
    assert_eq!(root.gid(), 2000);
    assert_eq!(root.mode().get(), S_IFDIR | 0o0770);

    fs.apply_mount_data("uid=0").unwrap();
    assert_eq!(root.uid(), 0);
    assert_eq!(root.gid(), 2000);
    fs.apply_mount_data("gid=42,nr_inodes=3").unwrap();
    assert_eq!(root.uid(), 0);
    assert_eq!(root.gid(), 42);
    assert_eq!(fs.inode_limit(), Some(3));

    for data in ["uid=4294967296", "gid=-1", "nr_inodes=0", "nr_inodes=abc"] {
        assert_eq!(
            fs.apply_mount_data(data).err(),
            Some(KernelError::InvalidArgument),
            "{data}"
        );
    }
}

#[test]
fn tmpfs_nr_inodes_caps_create_mkdir_mknod_and_symlink() {
    let fs = Tmpfs::with_mount_data("nr_inodes=3").unwrap();
    let root = fs.root();
    assert_eq!(fs.live_inodes(), 1);

    let file = root.create("a", Mode::new(0o644)).unwrap();
    root.mkdir("dir", Mode::new(0o755)).unwrap();
    assert_eq!(fs.live_inodes(), 3);
    assert_eq!(
        root.create("b", Mode::new(0o644)).err(),
        Some(KernelError::NoSpaceLeft)
    );
    assert_eq!(
        root.mkdir("dir2", Mode::new(0o755)).err(),
        Some(KernelError::NoSpaceLeft)
    );
    assert_eq!(
        root.mknod("pipe", Mode::new(S_IFIFO | 0o600), 0).err(),
        Some(KernelError::NoSpaceLeft)
    );
    assert_eq!(
        root.mknod("sock", Mode::new(S_IFSOCK | 0o755), 0).err(),
        Some(KernelError::NoSpaceLeft)
    );
    assert_eq!(
        root.symlink("ln", "/a").err(),
        Some(KernelError::NoSpaceLeft)
    );
    assert_eq!(fs.live_inodes(), 3);

    // Unlinking releases the live inode and allows a new node.
    root.unlink("a").unwrap();
    drop(file);
    assert_eq!(fs.live_inodes(), 2);
    root.mknod("sock", Mode::new(S_IFSOCK | 0o755), 0).unwrap();
    assert_eq!(fs.live_inodes(), 3);
    assert_eq!(fs.statfs().unwrap().files_free, 0);
}

#[test]
fn tmpfs_default_root_mode_is_neutral_and_mode_option_is_explicit() {
    let fs = Tmpfs::new();
    let root = fs.root();
    assert_eq!(root.mode().get(), S_IFDIR | 0o755);
    let file = root.create("file", Mode::new(0o600)).unwrap();
    assert!(file.shared_writable());

    let sticky = Tmpfs::with_mount_data("mode=1777").unwrap();
    assert_eq!(sticky.root().mode().get(), S_IFDIR | 0o1777);
}

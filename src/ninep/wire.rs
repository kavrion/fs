//! 9P2000.L on-wire protocol codec constants and `Rlerror` wire codes.
//!
//! Everything in this module is defined by the 9P2000.L wire protocol: message
//! type numbers, fixed header sizes, protocol flag bits, qid type bits and the
//! `Rlerror` numeric error table. The `Rlerror` codes use Linux errno wire
//! numbers because the 9P2000.L protocol defines them that way; they are
//! protocol-defined values, not a userspace syscall ABI. The rest of
//! `kernel-fs` consumes only neutral [`KernelError`](kernel_core::KernelError)
//! values and semantic open/unlink/setattr flags.

/// Maximum message size accepted by this client.
pub const MAX_MSIZE: u32 = 8192;
/// Smallest negotiated msize; enough for headers and one dirent.
pub(super) const MIN_MSIZE: u32 = 512;
/// 9P message header: `size:u32, type:u8, tag:u16`.
pub(super) const IOHDRSZ: usize = 7;
/// Tag used by this synchronous, one-request-at-a-time client.
pub(super) const REQUEST_TAG: u16 = 0;
/// `NOFID`: sent as the attach `afid`.
pub(super) const NOFID: u32 = u32::MAX;
/// Persistent root fid.
pub(super) const ROOT_FID: u32 = 0;
/// Names per `Twalk`; the 9P2000.L limit.
pub(super) const MAX_WALK: usize = 16;
/// 9P2000.L `Tlopen`/`Tlcreate` open flag: read-only.
pub(super) const OPEN_FLAG_RDONLY: u32 = 0;
/// 9P2000.L `Tlopen`/`Tlcreate` open flag: write-only.
pub(super) const OPEN_FLAG_WRONLY: u32 = 0o1;
/// 9P2000.L `Tlcreate` open flag: create if absent.
pub(super) const OPEN_FLAG_CREAT: u32 = 0o100;
/// 9P2000.L `Tunlinkat` flag: remove a directory.
pub(super) const UNLINK_AT_REMOVEDIR: u32 = 0x200;
/// `Tsetattr` valid bit for the mode.
pub(super) const SETATTR_MODE: u32 = 1;
/// `Tsetattr` valid bit for the owner user ID.
pub(super) const SETATTR_UID: u32 = 2;
/// `Tsetattr` valid bit for the owner group ID.
pub(super) const SETATTR_GID: u32 = 4;
/// `Tsetattr` valid bit for the file size.
pub(super) const SETATTR_SIZE: u32 = 8;
/// `Tsetattr` valid bit for the access time.
pub(super) const SETATTR_ATIME: u32 = 16;
/// `Tsetattr` valid bit for the modification time.
pub(super) const SETATTR_MTIME: u32 = 32;
/// `Tsetattr` flag: the supplied access time is explicit, not "now".
pub(super) const SETATTR_ATIME_SET: u32 = 0x80;
/// `Tsetattr` flag: the supplied modification time is explicit, not "now".
pub(super) const SETATTR_MTIME_SET: u32 = 0x100;
/// `Tgetattr` request mask: mode, nlink, uid, gid, rdev, times, ino and size.
pub(super) const GETATTR_BASIC: u64 = 0x7ff;
/// Fixed `Twrite` header: 9P header plus fid, offset and count.
pub(super) const WRITE_HDRSZ: u32 = IOHDRSZ as u32 + 4 + 8 + 4;

/// 9P2000.L protocol version string.
pub(super) const PROTOCOL_VERSION: &str = "9P2000.L";
pub(super) const TVERSION: u8 = 100;
pub(super) const RVERSION: u8 = 101;
pub(super) const TATTACH: u8 = 104;
pub(super) const RATTACH: u8 = 105;
pub(super) const RLERROR: u8 = 7;
pub(super) const TSTATFS: u8 = 8;
pub(super) const RSTATFS: u8 = 9;
pub(super) const TLCREATE: u8 = 14;
pub(super) const RLCREATE: u8 = 15;
pub(super) const TSYMLINK: u8 = 16;
pub(super) const RSYMLINK: u8 = 17;
pub(super) const TMKNOD: u8 = 18;
pub(super) const RMKNOD: u8 = 19;
pub(super) const TREADLINK: u8 = 22;
pub(super) const RREADLINK: u8 = 23;
pub(super) const TGETATTR: u8 = 24;
pub(super) const RGETATTR: u8 = 25;
pub(super) const TSETATTR: u8 = 26;
pub(super) const RSETATTR: u8 = 27;
pub(super) const TREADDIR: u8 = 40;
pub(super) const RREADDIR: u8 = 41;
pub(super) const TFSYNC: u8 = 50;
pub(super) const RFSYNC: u8 = 51;
pub(super) const TLINK: u8 = 70;
pub(super) const RLINK: u8 = 71;
pub(super) const TMKDIR: u8 = 72;
pub(super) const RMKDIR: u8 = 73;
pub(super) const TRENAMEAT: u8 = 74;
pub(super) const RRENAMEAT: u8 = 75;
pub(super) const TUNLINKAT: u8 = 76;
pub(super) const RUNLINKAT: u8 = 77;
pub(super) const TWALK: u8 = 110;
pub(super) const RWALK: u8 = 111;
pub(super) const TLOPEN: u8 = 112;
pub(super) const RLOPEN: u8 = 113;
pub(super) const TREAD: u8 = 116;
pub(super) const RREAD: u8 = 117;
pub(super) const TWRITE: u8 = 118;
pub(super) const RWRITE: u8 = 119;
pub(super) const TCLUNK: u8 = 120;
pub(super) const RCLUNK: u8 = 121;

/// Qid type bit for directories.
pub(super) const QT_DIR: u8 = 0x80;
/// Qid type bit for symbolic links.
pub(super) const QT_SYMLINK: u8 = 0x02;

/// 9P2000.L `Rreaddir` dirent type: FIFO.
pub(super) const DIRENT_FIFO: u8 = 1;
/// 9P2000.L `Rreaddir` dirent type: character device.
pub(super) const DIRENT_CHAR_DEVICE: u8 = 2;
/// 9P2000.L `Rreaddir` dirent type: directory.
pub(super) const DIRENT_DIRECTORY: u8 = 4;
/// 9P2000.L `Rreaddir` dirent type: block device.
pub(super) const DIRENT_BLOCK_DEVICE: u8 = 6;
/// 9P2000.L `Rreaddir` dirent type: regular file.
pub(super) const DIRENT_REGULAR: u8 = 8;
/// 9P2000.L `Rreaddir` dirent type: symbolic link.
pub(super) const DIRENT_SYMLINK: u8 = 10;
/// 9P2000.L `Rreaddir` dirent type: socket.
pub(super) const DIRENT_SOCKET: u8 = 12;

/// 9P2000.L `Rlerror` wire codes translated at the protocol boundary.
///
/// The wire protocol carries numeric error codes (conventionally matching
/// Unix errno values); the core uses neutral [`KernelError`] variants and
/// never exposes these values outside the 9P wire codec.
pub(super) mod wire_error {
    pub(crate) const NOT_PERMITTED: u32 = 1;
    pub(crate) const NOT_FOUND: u32 = 2;
    pub(crate) const NO_SUCH_PROCESS: u32 = 3;
    pub(crate) const INTERRUPTED: u32 = 4;
    pub(crate) const IO: u32 = 5;
    pub(crate) const NO_SUCH_DEVICE_OR_ADDRESS: u32 = 6;
    pub(crate) const ARGUMENT_LIST_TOO_LONG: u32 = 7;
    pub(crate) const EXEC_FORMAT_ERROR: u32 = 8;
    pub(crate) const BAD_HANDLE: u32 = 9;
    pub(crate) const NO_CHILDREN: u32 = 10;
    pub(crate) const WOULD_BLOCK: u32 = 11;
    pub(crate) const NO_MEMORY: u32 = 12;
    pub(crate) const PERMISSION_DENIED: u32 = 13;
    pub(crate) const FAULT: u32 = 14;
    pub(crate) const BUSY: u32 = 16;
    pub(crate) const ALREADY_EXISTS: u32 = 17;
    pub(crate) const CROSS_DEVICE_LINK: u32 = 18;
    pub(crate) const DEVICE_NOT_FOUND: u32 = 19;
    pub(crate) const NOT_A_DIRECTORY: u32 = 20;
    pub(crate) const IS_A_DIRECTORY: u32 = 21;
    pub(crate) const INVALID_ARGUMENT: u32 = 22;
    pub(crate) const TOO_MANY_OPEN_FILES: u32 = 24;
    pub(crate) const NOT_A_TERMINAL: u32 = 25;
    pub(crate) const FILE_TOO_LARGE: u32 = 27;
    pub(crate) const NO_SPACE_LEFT: u32 = 28;
    pub(crate) const NOT_SEEKABLE: u32 = 29;
    pub(crate) const READ_ONLY_FILESYSTEM: u32 = 30;
    pub(crate) const TOO_MANY_LINKS: u32 = 31;
    pub(crate) const BROKEN_PIPE: u32 = 32;
    pub(crate) const RANGE_ERROR: u32 = 34;
    pub(crate) const RESOURCE_DEADLOCK: u32 = 35;
    pub(crate) const NAME_TOO_LONG: u32 = 36;
    pub(crate) const NOT_SUPPORTED: u32 = 38;
    pub(crate) const DIRECTORY_NOT_EMPTY: u32 = 39;
    pub(crate) const SYMLINK_LOOP: u32 = 40;
    pub(crate) const NO_MESSAGE: u32 = 42;
    pub(crate) const NO_DATA: u32 = 61;
    pub(crate) const PROTOCOL_ERROR: u32 = 71;
    pub(crate) const OVERFLOW: u32 = 75;
    pub(crate) const NOT_A_SOCKET: u32 = 88;
    pub(crate) const DESTINATION_ADDRESS_REQUIRED: u32 = 89;
    pub(crate) const MESSAGE_TOO_LONG: u32 = 90;
    pub(crate) const WRONG_PROTOCOL_TYPE: u32 = 91;
    pub(crate) const NO_PROTOCOL_OPTION: u32 = 92;
    pub(crate) const PROTOCOL_NOT_SUPPORTED: u32 = 93;
    pub(crate) const SOCKET_TYPE_NOT_SUPPORTED: u32 = 94;
    pub(crate) const OPERATION_NOT_SUPPORTED: u32 = 95;
    pub(crate) const ADDRESS_FAMILY_NOT_SUPPORTED: u32 = 97;
    pub(crate) const ADDRESS_IN_USE: u32 = 98;
    pub(crate) const ADDRESS_NOT_AVAILABLE: u32 = 99;
    pub(crate) const NETWORK_DOWN: u32 = 100;
    pub(crate) const NETWORK_UNREACHABLE: u32 = 101;
    pub(crate) const CONNECTION_RESET: u32 = 104;
    pub(crate) const NO_BUFFER_SPACE: u32 = 105;
    pub(crate) const ALREADY_CONNECTED: u32 = 106;
    pub(crate) const NOT_CONNECTED: u32 = 107;
    pub(crate) const TIMEOUT: u32 = 110;
    pub(crate) const CONNECTION_REFUSED: u32 = 111;
    pub(crate) const HOST_UNREACHABLE: u32 = 113;
}

/// Translate a 9P2000.L `Rlerror` wire code into a neutral error.
pub(super) fn map_wire_error(code: u32) -> KernelError {
    match code {
        wire_error::NOT_PERMITTED => KernelError::NotPermitted,
        wire_error::NOT_FOUND => KernelError::NotFound,
        wire_error::NO_SUCH_PROCESS => KernelError::NoSuchProcess,
        wire_error::INTERRUPTED => KernelError::Interrupted,
        wire_error::IO => KernelError::Io,
        wire_error::NO_SUCH_DEVICE_OR_ADDRESS => KernelError::NoSuchDeviceOrAddress,
        wire_error::ARGUMENT_LIST_TOO_LONG => KernelError::ArgumentListTooLong,
        wire_error::EXEC_FORMAT_ERROR => KernelError::ExecFormatError,
        wire_error::BAD_HANDLE => KernelError::BadHandle,
        wire_error::NO_CHILDREN => KernelError::NoChildren,
        wire_error::WOULD_BLOCK => KernelError::WouldBlock,
        wire_error::NO_MEMORY => KernelError::NoMemory,
        wire_error::PERMISSION_DENIED => KernelError::PermissionDenied,
        wire_error::FAULT => KernelError::Fault,
        wire_error::BUSY => KernelError::Busy,
        wire_error::ALREADY_EXISTS => KernelError::AlreadyExists,
        wire_error::CROSS_DEVICE_LINK => KernelError::CrossDeviceLink,
        wire_error::DEVICE_NOT_FOUND => KernelError::DeviceNotFound,
        wire_error::NOT_A_DIRECTORY => KernelError::NotADirectory,
        wire_error::IS_A_DIRECTORY => KernelError::IsADirectory,
        wire_error::INVALID_ARGUMENT => KernelError::InvalidArgument,
        wire_error::TOO_MANY_OPEN_FILES => KernelError::TooManyOpenFiles,
        wire_error::NOT_A_TERMINAL => KernelError::NotATerminal,
        wire_error::FILE_TOO_LARGE => KernelError::FileTooLarge,
        wire_error::NO_SPACE_LEFT => KernelError::NoSpaceLeft,
        wire_error::NOT_SEEKABLE => KernelError::NotSeekable,
        wire_error::READ_ONLY_FILESYSTEM => KernelError::ReadOnlyFilesystem,
        wire_error::TOO_MANY_LINKS => KernelError::TooManyLinks,
        wire_error::BROKEN_PIPE => KernelError::BrokenPipe,
        wire_error::RANGE_ERROR => KernelError::RangeError,
        wire_error::RESOURCE_DEADLOCK => KernelError::ResourceDeadlock,
        wire_error::NAME_TOO_LONG => KernelError::NameTooLong,
        wire_error::NOT_SUPPORTED => KernelError::NotSupported,
        wire_error::DIRECTORY_NOT_EMPTY => KernelError::DirectoryNotEmpty,
        wire_error::SYMLINK_LOOP => KernelError::SymlinkLoop,
        wire_error::NO_MESSAGE => KernelError::NoMessage,
        wire_error::NO_DATA => KernelError::NoData,
        wire_error::PROTOCOL_ERROR => KernelError::ProtocolError,
        wire_error::OVERFLOW => KernelError::Overflow,
        wire_error::NOT_A_SOCKET => KernelError::NotASocket,
        wire_error::DESTINATION_ADDRESS_REQUIRED => KernelError::DestinationAddressRequired,
        wire_error::MESSAGE_TOO_LONG => KernelError::MessageTooLong,
        wire_error::WRONG_PROTOCOL_TYPE => KernelError::WrongProtocolType,
        wire_error::NO_PROTOCOL_OPTION => KernelError::NoProtocolOption,
        wire_error::PROTOCOL_NOT_SUPPORTED => KernelError::ProtocolNotSupported,
        wire_error::SOCKET_TYPE_NOT_SUPPORTED => KernelError::SocketTypeNotSupported,
        wire_error::OPERATION_NOT_SUPPORTED => KernelError::OperationNotSupported,
        wire_error::ADDRESS_FAMILY_NOT_SUPPORTED => KernelError::AddressFamilyNotSupported,
        wire_error::ADDRESS_IN_USE => KernelError::AddressInUse,
        wire_error::ADDRESS_NOT_AVAILABLE => KernelError::AddressNotAvailable,
        wire_error::NETWORK_DOWN => KernelError::NetworkDown,
        wire_error::NETWORK_UNREACHABLE => KernelError::NetworkUnreachable,
        wire_error::CONNECTION_RESET => KernelError::ConnectionReset,
        wire_error::NO_BUFFER_SPACE => KernelError::NoBufferSpace,
        wire_error::ALREADY_CONNECTED => KernelError::AlreadyConnected,
        wire_error::NOT_CONNECTED => KernelError::NotConnected,
        wire_error::TIMEOUT => KernelError::Timeout,
        wire_error::CONNECTION_REFUSED => KernelError::ConnectionRefused,
        wire_error::HOST_UNREACHABLE => KernelError::HostUnreachable,
        _ => KernelError::Io,
    }
}

use kernel_core::KernelError;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_wire_constants_stay_at_the_codec_boundary() {
        assert_eq!(PROTOCOL_VERSION, "9P2000.L");
        assert_eq!(TVERSION, 100);
        assert_eq!(TVERSION + 1, RVERSION);
        assert_eq!(TATTACH, 104);
        assert_eq!(TWRITE, 118);
        assert_eq!(OPEN_FLAG_RDONLY, 0);
        assert_eq!(OPEN_FLAG_WRONLY, 0o1);
        assert_eq!(OPEN_FLAG_CREAT, 0o100);
        assert_eq!(UNLINK_AT_REMOVEDIR, 0x200);
        assert_eq!(GETATTR_BASIC, 0x7ff);
        assert_eq!(QT_DIR, 0x80);
    }

    #[test]
    fn wire_error_table_maps_protocol_codes_to_neutral_errors() {
        assert_eq!(wire_error::NOT_FOUND, 2);
        assert_eq!(map_wire_error(wire_error::NOT_FOUND), KernelError::NotFound);
        assert_eq!(
            map_wire_error(wire_error::BAD_HANDLE),
            KernelError::BadHandle
        );
        assert_eq!(map_wire_error(0xffff), KernelError::Io);
    }
}

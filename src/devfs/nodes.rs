//! Character nodes, static directories and directory lookup of devtmpfs.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use kavrion_abi::types::{Ino, Mode};
use kernel_core::sync::SpinLock;
use kernel_core::{KernelError, KernelResult};

use crate::char::{self, CharDevice, CharDeviceEntry};
use crate::path;
use crate::vfs::{DirEntry, FileType, Inode, InodeRef, S_IFCHR, S_IFDIR};

use super::catalog::{self, FixedKind};
use super::{CONSOLE_IO, DevFs, DeviceMeta, FIRST_NODE_INO, ROOT_INO, block, links};

/// Metadata of dynamic character nodes keyed by their path relative to `/dev`.
static CHAR_META: SpinLock<BTreeMap<String, Arc<DeviceMeta>>> = SpinLock::new(BTreeMap::new());
/// Metadata of dynamic character directories keyed by their prefix under `/dev`.
static CHAR_DIR_META: SpinLock<BTreeMap<String, Arc<DeviceMeta>>> = SpinLock::new(BTreeMap::new());

/// Metadata of the dynamic character node registered as `name`.
fn char_metadata(name: &str) -> Arc<DeviceMeta> {
    let mut map = CHAR_META.lock();
    if let Some(meta) = map.get(name) {
        return Arc::clone(meta);
    }
    let meta = Arc::new(DeviceMeta::new(Mode::new(
        S_IFCHR | catalog::catalog().char_permissions,
    )));
    map.insert(String::from(name), Arc::clone(&meta));
    meta
}

/// Metadata of the dynamic character directory `prefix`.
fn char_dir_metadata(prefix: &str) -> Arc<DeviceMeta> {
    let mut map = CHAR_DIR_META.lock();
    if let Some(meta) = map.get(prefix) {
        return Arc::clone(meta);
    }
    let meta = Arc::new(DeviceMeta::new(Mode::new(S_IFDIR | 0o755)));
    map.insert(String::from(prefix), Arc::clone(&meta));
    meta
}

/// Publica `device` como `/dev/<name>`.
///
/// A diferencia de los nodos de bloque, `name` puede anidarse
/// (`dri/card0`): los directorios intermedios se crean al registrar y se
/// retiran al desaparecer el último hijo. El nodo se resuelve desde el
/// registro vivo, así que los montajes de [`crate::DevFs`] anteriores a la
/// llamada también lo ven. Los nodos dinámicos son de caracteres con permisos
/// `0o600` (sólo root). Un nombre inválido devuelve
/// [`KernelError::InvalidArgument`]; un duplicado, una colisión con un nodo
/// fijo (`null`, `pts`, ...), con un nombre de bloque o con un symlink
/// devuelve [`KernelError::AlreadyExists`].
pub fn register_char_device(
    name: &str,
    major: u32,
    minor: u32,
    device: Arc<dyn CharDevice>,
) -> KernelResult<()> {
    if let Some(first) = name.split('/').next()
        && fixed_node_name(first)
    {
        return Err(KernelError::AlreadyExists);
    }
    if block::conflicts_with(name) || links::conflicts_with_registration(name) {
        return Err(KernelError::AlreadyExists);
    }
    char::register(name, major, minor, device)
}

/// Retira el nodo de caracteres registrado como `name`.
pub fn unregister_char_device(name: &str) -> KernelResult<()> {
    char::unregister(name)?;
    CHAR_META.lock().remove(name);
    let mut dirs = CHAR_DIR_META.lock();
    dirs.retain(|prefix, _| char::directory(prefix).is_some());
    drop(dirs);
    links::prune_dead_parents();
    Ok(())
}

impl DevFs {
    /// Publish the provider TPM character node when its catalog defines one.
    ///
    /// The node is created only when the kernel TPM driver calls this after a
    /// successful probe. Without an installed provider catalog this returns
    /// `NotSupported` and no TPM node is created.
    pub fn register_tpm_device(device: Arc<dyn CharDevice>) -> KernelResult<()> {
        let Some(tpm) = catalog::catalog().tpm else {
            return Err(KernelError::NotSupported);
        };
        register_char_device(tpm.name, tpm.major, tpm.minor, device)
    }

    /// Remove the provider TPM node; returns `NotFound` when it is absent or
    /// the active catalog has no TPM descriptor.
    pub fn unregister_tpm_device() -> KernelResult<()> {
        let Some(tpm) = catalog::catalog().tpm else {
            return Err(KernelError::NotSupported);
        };
        unregister_char_device(tpm.name)
    }
}

/// Busca un nodo de caracteres registrado por su ruta relativa a `/dev`.
///
/// Un nombre ausente devuelve [`KernelError::NotFound`].
pub fn char_device(name: &str) -> KernelResult<Arc<dyn CharDevice>> {
    char::device(name)
}

/// Nombres de todos los nodos de caracteres dinámicos, ordenados.
pub fn char_device_names() -> Vec<String> {
    char::names()
}

/// Vacía el registro de caracteres dinámicos.
///
/// Pensado para tests host; un [`crate::DevFs`] montado deja de exponer los
/// nodos de inmediato porque las búsquedas consultan el registro vivo. Los
/// symlinks bajo directorios dinámicos desaparecen con ellos.
pub fn reset_char_devices() {
    char::reset();
    CHAR_META.lock().clear();
    CHAR_DIR_META.lock().clear();
    links::prune_dead_parents();
}

/// True if `name` is already used by a fixed node or static directory.
pub(super) fn fixed_node_name(name: &str) -> bool {
    let catalog = catalog::catalog();
    catalog.nodes.iter().any(|node| node.name == name)
        || catalog.dirs.iter().any(|dir| dir.name == name)
}

/// `major:minor` pair of a fixed character node or registered extra name.
pub fn fixed_device_numbers(name: &str) -> Option<(u32, u32)> {
    let catalog = catalog::catalog();
    if let Some(node) = catalog.nodes.iter().find(|node| node.name == name) {
        return Some((node.major, node.minor));
    }
    catalog
        .extra_numbers
        .iter()
        .find(|(fixed, _, _)| *fixed == name)
        .map(|(_, major, minor)| (*major, *minor))
}

/// Fixed and dynamic character nodes with their `major:minor` numbers.
///
/// The list is sorted by name and is what `/proc/devices` reports.
pub fn char_device_numbers() -> Vec<(String, u32, u32)> {
    let mut entries = Vec::new();
    let catalog = catalog::catalog();
    for node in catalog.nodes {
        entries.push((String::from(node.name), node.major, node.minor));
    }
    for name in char::names() {
        if let Some(entry) = char::entry(&name) {
            entries.push((name, entry.major, entry.minor));
        }
    }
    entries.sort_by(|left, right| left.0.cmp(&right.0));
    entries
}

/// One character device inode.
struct DevInode {
    ino: Ino,
    meta: DeviceMeta,
    kind: FixedKind,
}

impl DevInode {
    fn new(ino: Ino, kind: FixedKind, permissions: u32) -> Self {
        Self {
            ino,
            meta: DeviceMeta::new(Mode::new(S_IFCHR | permissions)),
            kind,
        }
    }

    fn fill_random(&self, buffer: &mut [u8]) {
        kernel_core::rand::fill_bytes_insecure(buffer);
    }

    fn read_console(buffer: &mut [u8]) -> KernelResult<usize> {
        // Copy the callbacks out and drop the lock before invoking them: the
        // read callback may block waiting for UART input.
        let io = *CONSOLE_IO.lock();
        match io {
            Some(io) => Ok((io.read)(buffer)),
            None => Err(KernelError::NoSuchDeviceOrAddress),
        }
    }

    fn write_console(data: &[u8]) -> KernelResult<usize> {
        let io = *CONSOLE_IO.lock();
        match io {
            Some(io) => {
                (io.write)(data);
                Ok(data.len())
            }
            None => Err(KernelError::NoSuchDeviceOrAddress),
        }
    }
}

impl Inode for DevInode {
    fn ino(&self) -> Ino {
        self.ino
    }

    fn mode(&self) -> Mode {
        self.meta.mode()
    }

    fn uid(&self) -> u32 {
        self.meta.uid()
    }

    fn gid(&self) -> u32 {
        self.meta.gid()
    }

    fn set_mode(&self, mode: Mode) -> KernelResult<()> {
        self.meta.set_mode(mode);
        Ok(())
    }

    fn set_owner(&self, uid: u32, gid: u32) -> KernelResult<()> {
        self.meta.set_owner(uid, gid);
        Ok(())
    }

    fn size(&self) -> u64 {
        0
    }

    fn file_type(&self) -> FileType {
        FileType::CharDevice
    }

    fn read(&self, _offset: u64, buffer: &mut [u8]) -> KernelResult<usize> {
        match self.kind {
            FixedKind::Null => Ok(0),
            FixedKind::Zero | FixedKind::Full => {
                buffer.fill(0);
                Ok(buffer.len())
            }
            FixedKind::Random => {
                self.fill_random(buffer);
                Ok(buffer.len())
            }
            FixedKind::Console => Self::read_console(buffer),
            FixedKind::Ptmx => Err(KernelError::NoSuchDeviceOrAddress),
        }
    }

    fn write(&self, _offset: u64, data: &[u8]) -> KernelResult<usize> {
        match self.kind {
            FixedKind::Full => Err(KernelError::NoSpaceLeft),
            FixedKind::Console => Self::write_console(data),
            FixedKind::Null | FixedKind::Zero | FixedKind::Random => Ok(data.len()),
            FixedKind::Ptmx => Err(KernelError::NoSuchDeviceOrAddress),
        }
    }

    fn is_terminal(&self) -> bool {
        matches!(self.kind, FixedKind::Console)
    }
}

/// Nodo de caracteres publicado por el registro dinámico.
struct CharInode {
    entry: CharDeviceEntry,
    meta: Arc<DeviceMeta>,
}

impl CharInode {
    fn new(entry: CharDeviceEntry, meta: Arc<DeviceMeta>) -> Self {
        Self { entry, meta }
    }
}

impl Inode for CharInode {
    fn ino(&self) -> Ino {
        self.entry.ino
    }

    fn mode(&self) -> Mode {
        self.meta.mode()
    }

    fn uid(&self) -> u32 {
        self.meta.uid()
    }

    fn gid(&self) -> u32 {
        self.meta.gid()
    }

    fn set_mode(&self, mode: Mode) -> KernelResult<()> {
        self.meta.set_mode(mode);
        Ok(())
    }

    fn set_owner(&self, uid: u32, gid: u32) -> KernelResult<()> {
        self.meta.set_owner(uid, gid);
        Ok(())
    }

    fn size(&self) -> u64 {
        0
    }

    fn file_type(&self) -> FileType {
        FileType::CharDevice
    }

    fn read(&self, offset: u64, buffer: &mut [u8]) -> KernelResult<usize> {
        self.entry.device.read(offset, buffer)
    }

    fn write(&self, offset: u64, data: &[u8]) -> KernelResult<usize> {
        self.entry.device.write(offset, data)
    }

    fn char_device(&self) -> Option<Arc<dyn CharDevice>> {
        Some(Arc::clone(&self.entry.device))
    }
}

/// Directorio del árbol devtmpfs.
///
/// `children` contiene los nodos fijos; los nodos de bloque, de caracteres
/// dinámicos y los symlinks se resuelven desde sus registros vivos, así que un
/// registro posterior al montaje es visible de inmediato. `prefix` es la ruta
/// relativa del directorio dentro del registro de caracteres (`""` para la
/// raíz, `dri` para `/dev/dri`).
struct DevDirectory {
    ino: Ino,
    meta: Arc<DeviceMeta>,
    children: BTreeMap<String, InodeRef>,
    prefix: String,
}

impl DevDirectory {
    /// Full registry name of a child component.
    fn char_name(&self, name: &str) -> String {
        let mut full = String::from(self.prefix.as_str());
        if !full.is_empty() {
            full.push('/');
        }
        full.push_str(name);
        full
    }

    /// Parent inode reported by `..`.
    fn parent_ino(&self) -> Ino {
        if self.prefix.is_empty() {
            return self.ino;
        }
        match self.prefix.rfind('/') {
            Some(offset) => char::directory(&self.prefix[..offset]).unwrap_or(Ino::new(ROOT_INO)),
            None => Ino::new(ROOT_INO),
        }
    }

    /// True if a fixed, dynamic or block entry already uses `name`.
    fn entry_exists(&self, name: &str, full: &str) -> bool {
        self.children.contains_key(name)
            || char::entry(full).is_some()
            || char::directory(full).is_some()
            || (self.prefix.is_empty() && block::exists(name))
    }
}

impl Inode for DevDirectory {
    fn ino(&self) -> Ino {
        self.ino
    }

    fn mode(&self) -> Mode {
        self.meta.mode()
    }

    fn uid(&self) -> u32 {
        self.meta.uid()
    }

    fn gid(&self) -> u32 {
        self.meta.gid()
    }

    fn set_mode(&self, mode: Mode) -> KernelResult<()> {
        self.meta.set_mode(mode);
        Ok(())
    }

    fn set_owner(&self, uid: u32, gid: u32) -> KernelResult<()> {
        self.meta.set_owner(uid, gid);
        Ok(())
    }

    fn size(&self) -> u64 {
        0
    }

    fn lookup(&self, name: &str) -> KernelResult<InodeRef> {
        if name.is_empty() || name == "." || name == ".." {
            return Err(KernelError::InvalidArgument);
        }
        if let Some(node) = self.children.get(name) {
            return Ok(Arc::clone(node));
        }
        let full = self.char_name(name);
        if let Some(entry) = char::entry(&full) {
            let meta = char_metadata(&full);
            return Ok(Arc::new(CharInode::new(entry, meta)) as InodeRef);
        }
        if let Some(ino) = char::directory(&full) {
            let meta = char_dir_metadata(&full);
            return Ok(Arc::new(DevDirectory {
                ino,
                meta,
                children: BTreeMap::new(),
                prefix: full,
            }) as InodeRef);
        }
        if let Some(link) = links::lookup(&full) {
            return Ok(link);
        }
        if self.prefix.is_empty() {
            if let Some((index, link)) = super::static_links()
                .iter()
                .enumerate()
                .find(|(_, link)| link.name == name)
            {
                let ino = Ino::new(FIRST_NODE_INO + catalog_len() + index as u64);
                return Ok(links::static_link(ino, link.target));
            }
            return block::lookup(name).ok_or(KernelError::NotFound);
        }
        Err(KernelError::NotFound)
    }

    fn readdir(&self) -> KernelResult<Vec<DirEntry>> {
        let mut entries = Vec::with_capacity(self.children.len() + 2);
        entries.push(DirEntry::new(String::from("."), self.ino, FileType::Dir));
        entries.push(DirEntry::new(
            String::from(".."),
            self.parent_ino(),
            FileType::Dir,
        ));
        for (name, node) in &self.children {
            entries.push(DirEntry::new(name.clone(), node.ino(), node.file_type()));
        }
        for entry in char::dir_entries(self.prefix.as_str()) {
            let file_type = entry.file_type();
            entries.push(DirEntry::new(entry.name, entry.ino, file_type));
        }
        for (name, ino) in links::dir_entries(self.prefix.as_str()) {
            entries.push(DirEntry::new(name, ino, FileType::Symlink));
        }
        if self.prefix.is_empty() {
            for (index, link) in super::static_links().iter().enumerate() {
                let ino = Ino::new(FIRST_NODE_INO + catalog_len() + index as u64);
                entries.push(DirEntry::new(
                    String::from(link.name),
                    ino,
                    FileType::Symlink,
                ));
            }
            for (name, ino) in block::dir_entries() {
                entries.push(DirEntry::new(name, ino, FileType::BlockDevice));
            }
        }
        Ok(entries)
    }

    fn symlink(&self, name: &str, target: &str) -> KernelResult<InodeRef> {
        path::validate_name(name)?;
        links::validate_target(target)?;
        let full = self.char_name(name);
        if self.entry_exists(name, &full) {
            return Err(KernelError::AlreadyExists);
        }
        links::create(&full, target)
    }

    fn unlink(&self, name: &str) -> KernelResult<()> {
        path::validate_name(name)?;
        let full = self.char_name(name);
        if links::remove(&full) {
            return Ok(());
        }
        if self.entry_exists(name, &full) {
            return Err(KernelError::NotSupported);
        }
        Err(KernelError::NotFound)
    }

    fn rmdir(&self, name: &str) -> KernelResult<()> {
        path::validate_name(name)?;
        let full = self.char_name(name);
        if links::exists(&full) {
            return Err(KernelError::NotADirectory);
        }
        if let Some(node) = self.children.get(name) {
            return if node.file_type().is_dir() {
                Err(KernelError::NotSupported)
            } else {
                Err(KernelError::NotADirectory)
            };
        }
        if char::directory(&full).is_some() {
            return Err(KernelError::NotSupported);
        }
        if char::entry(&full).is_some() || (self.prefix.is_empty() && block::exists(name)) {
            return Err(KernelError::NotADirectory);
        }
        Err(KernelError::NotFound)
    }
}

/// Number of fixed tree entries before static links (nodes + static dirs).
fn catalog_len() -> u64 {
    let catalog = catalog::catalog();
    (catalog.nodes.len() + catalog.dirs.len()) as u64
}

/// Materialize the fixed node tree.
pub(super) fn build_tree() -> InodeRef {
    let catalog = catalog::catalog();
    let mut children = BTreeMap::new();
    for (index, node) in catalog.nodes.iter().enumerate() {
        let ino = Ino::new(FIRST_NODE_INO + index as u64);
        children.insert(
            String::from(node.name),
            Arc::new(DevInode::new(ino, node.kind, node.permissions)) as InodeRef,
        );
    }
    let dir_base = FIRST_NODE_INO + catalog.nodes.len() as u64;
    for (index, dir) in catalog.dirs.iter().enumerate() {
        let ino = Ino::new(dir_base + index as u64);
        children.insert(
            String::from(dir.name),
            Arc::new(DevDirectory {
                ino,
                meta: Arc::new(DeviceMeta::new(Mode::new(S_IFDIR | (dir.mode & 0o7777)))),
                children: BTreeMap::new(),
                prefix: String::from(dir.name),
            }) as InodeRef,
        );
    }
    Arc::new(DevDirectory {
        ino: Ino::new(ROOT_INO),
        meta: Arc::new(DeviceMeta::new(Mode::new(
            S_IFDIR | (catalog.root_permissions & 0o7777),
        ))),
        children,
        prefix: String::new(),
    })
}

# kernel-fs — tmpfs

Parte de la [documentación técnica](../../tecnica.md) y del
[índice de filesystems](../02-filesystems.md).

## 1. tmpfs

Cada nodo `TmpInode` guarda:

- `ino`, `parent` (`AtomicU64` para rename), `fs_id` y un `Arc<AtomicU64>` para
  asignar inodos hijos;
- `SpinLock<FileMeta>` con `mode`, `uid`, `gid`, `nlink`, `atime`, `mtime` y
  `ctime`;
- `SpinLock<NodeData>` con `File(TmpFile)` (longitud lógica más páginas de
  4 KiB en un `BTreeMap` asignadas solo al escribir), `Dir(BTreeMap<String, ...>)`,
  `Symlink(String)`, `Fifo` o `Device`;
- `SpinLock<BTreeMap<String, Arc<[u8]>>>` con los xattrs del inodo.

Los locks son por nodo, no globales. `readdir` devuelve `.` y `..` seguidos de
los hijos en orden determinista. Las lecturas de huecos sintetizan ceros y el
tamaño lógico máximo es `i64::MAX` (`EFBIG` por encima). `truncate`/`fallocate`
al crecer reservan solo la contabilidad lógica y no asignan heap hasta que se
escribe: `TmpFile` mantiene `len` separado de las páginas, `read_at` sintetiza
ceros en páginas ausentes y `write_at` asigna solo páginas nuevas de 4 KiB con
`try_reserve_exact`, sin exigir una asignación contigua del tamaño del fichero
(los temporales LTO de rustc escriben bloques de ~2 MiB en `/tmp`); un fallo de
asignación devuelve `NoMemory`. Así un `ftruncate(fd, 64 MiB)` de un memfd
(por ejemplo los anillos de PulseAudio) no consume 64 MiB de heap; las
páginas parciales se zeroan al truncar y el rango se poda en el `BTreeMap`. No hay
`unwrap` en código de kernel. Una FIFO no tiene buffer en el inodo: `read`/`write`/`truncate`
directos devuelven `ENXIO`/`EINVAL` porque la E/S la resuelve la capa de
descriptores del kernel.

### Opciones de montaje `mode=` y `size=`

`tmpfs/options.rs` parsea el `data` de `mount(2)`/`fsconfig` como lista
separada por comas (tokens vacíos ignorados):

- `mode=` acepta octal estricto (`0`–`7`, hasta `0o7777`; `0755`, `1777`);
  vacío, `mode` sin `=`, dígitos no octales, `0x…`, negativos o > `0o7777`
  devuelven `EINVAL`. Sin `mode=` la raíz usa `TMPFS_DEFAULT_ROOT_MODE =
  0o755` (default neutral); el perfil Linux inyecta `mode=1777` en `sys_mount`
  (`repos/abi-linux/src/dispatch/fs/mount.rs`) cuando el usuario no pasa
  `mode=`, y `root_permissions()` aplica el recorte `& 0o7777`.
- `size=` acepta dígitos decimales con sufijo binario opcional `K`/`M`/`G`
  (mayúscula o minúscula; `K=1024`, `M=1024²`, `G=1024³`) y sin sufijo bytes;
  vacío, negativos, sufijos desconocidos (`T`, `KB`), no dígitos o overflow
  devuelven `EINVAL`.
- También se reconocen `uid=`/`gid=` decimales (32 bits), `nr_inodes=` positivo
  con sufijos opcionales y `size=NN%` respecto a la memoria total publicada;
  las opciones desconocidas o flags sueltos (`ro`, ...) se ignoran;
  valores duplicados: gana el último. `TMPFS_UNLIMITED` (`u64::MAX`) representa
  sin límite.
- `Tmpfs::with_options`/`with_mount_data` construyen la instancia con opciones
  ya aplicadas; `apply_mount_options`/`apply_mount_data` aplican `mode` a la
  raíz y fijan el límite de tamaño, y `Tmpfs::mount_with_data` lo hace al
  montar desde el VFS.

La contabilidad (`TmpAccounting { used, limit }`) suma **solo los bytes vivos
de ficheros regulares** por su tamaño lógico (crecimientos por
`write`/`truncate`/`fallocate`, menos shrink y datos liberados al morir el
último `Arc` del inodo; hard links comparten el `Arc`), aunque el heap solo se
materialice al escribir. `write`/`truncate`/`fallocate` comprueban primero el tope
por fichero (`TMPFS_MAX_FILE_SIZE`, `EFBIG`) y después reservan el crecimiento;
si el límite `size=` se supera devuelve `ENOSPC` y no cambia los datos. Un
`size=0` rechaza cualquier crecimiento (`ENOSPC`) salvo escrituras de longitud
cero. `used_bytes()`/`size_limit()` exponen el estado; los metadatos y xattrs no
consumen este cupo.

`TmpInode` declara `cache_id = Some((fs_id, ino))` y `shared_writable = true`,
pero conserva `cache_sharable = false`. Los mapeos `MAP_SHARED` de ficheros
tmpfs (RO o RW) comparten las páginas pinneadas del page cache; el kernel
`kernel` hace el writeback al inodo en `munmap`, `exit`/`reset_slot` y `msync`,
recortando cada página al tamaño actual del fichero. `write`/`truncate` siguen
llamando `notify_modified`, que invalida el page cache saltando las páginas
pinneadas; por eso el writeback se ejecuta antes de soltar los pins y se
documentan los límites de coherencia con `write(2)`/`truncate(2)` concurrentes
en la documentación de `kernel` (`tecnica/03-memoria-y-page-cache.md`).

### Metadatos y enlaces

- **Metadatos**: `FileMeta::new` arranca con `uid = gid = 0`, `nlink = 1` y
  `atime`/`mtime`/`ctime` tomados del reloj de pared de `kernel-core`
  (`realtime_epoch` + `monotonic_nanos`, con segundos saturados a cero y
  nanosegundos en `0..1e9`). `metadata_for` los lee con los getters;
  `stat`/`statx` los reportan. `write` y `truncate` actualizan `mtime`/`ctime`;
  `create`/`mkdir`/`mknod`/`symlink` crean el hijo con la hora actual y
  refrescan `mtime`/`ctime` del padre; `unlink`/`rmdir`/`take_child`/`put_child`
  refrescan el padre. `add_link`/`drop_link` y `set_mode`/`set_owner` mueven
  `ctime`; `set_mode` conserva los bits de tipo y recorta a `0o7777`;
  `set_owner` fija uid/gid; `set_times` acepta `Option<Timespec>`, guarda los
  valores presentes y actualiza `ctime` con la hora actual si se pasó alguno.
- **Symlinks**: `symlink(name, target)` valida el nombre y que el target no esté
  vacío, no tenga NUL y quepa en `MAX_PATH_LEN`; crea un nodo `S_IFLNK | 0777`
  cuyo `size()` es la longitud del target. `read` devuelve el payload y
  `readlink` (en el kernel) lo copia sin NUL.
- **Hard links**: `hard_link(name, target)` rechaza directorios con `EPERM`,
  inserta el mismo `Arc` y llama a `add_link`; si el incremento falla, retira la
  entrada. `unlink` llama a `drop_link`, de modo que `nlink` refleja los nombres
  vivos. Los enlaces comparten `cache_id` y datos.
- **Rename**: `take_child` retira el nombre sin tocar `nlink`; `put_child`
  inserta un inodo existente y `set_parent` actualiza el padre cacheado. El
  kernel compone el rename con estas tres operaciones y restaura el nombre
  original si la inserción falla. No hay rename entre filesystems distintos ni
  validación completa de ciclos/tipos POSIX.
- **Directorios**: `mkdir`/`rmdir` no modifican `nlink` del padre; `rmdir` exige
  que el directorio esté vacío en la vista de `readdir`.

### Nodos con `mknod`

`TmpInode::mknod(name, mode, dev)` valida el nombre y crea el nodo en el
directorio bajo el mismo lock que `create`/`mkdir`:

| Tipo (`mode & S_IFMT`) | Resultado |
|---|---|
| `S_IFREG` | `FileType::File` con `NodeData::File(TmpFile::new())`; fichero vacío y escribible |
| `S_IFIFO` | `FileType::Fifo` con `NodeData::Fifo`; sin buffer propio |
| `S_IFCHR` | `FileType::CharDevice` con `NodeData::Device(dev)`; emula `null`/`zero`/`full`/`random`/`urandom` |
| `S_IFBLK` | `FileType::BlockDevice` con `NodeData::Device(dev)` |
| `S_IFSOCK` | `FileType::Socket` con `NodeData::Socket` |
| otro (0, directorio, symlink) | `EINVAL`; no se crean nodos a medias |

Los permisos de `mode` se conservan (incluidos los bits de tipo); `dev` se
guarda como `device_number` neutral para char/block y `rdev()` lo expone; la
conversión Linux `st_rdev`/`dev_t` vive en `repos/abi-linux/src/dispatch/fs/meta.rs`. Un nombre existente
devuelve `EEXIST`, un nodo no directorio `ENOTDIR` y un nombre inválido el error
de `path::validate_name`. La FIFO aparece en `readdir` como `FileType::Fifo`;
`stat`/`statx` reportan `S_IFIFO` y su modo real. La E/S directa sobre el inodo
FIFO devuelve `ENXIO` (lectura/escritura) o `EINVAL` (truncado): el kernel
intercepta la apertura en `fd/fifo.rs` y comparte un `Pipe` por inodo, como se
describe en la documentación de `kernel`. Overlay hereda `NotSupported` para
`mknod`; ext4 implementa `mknod` en montajes RW para REG/FIFO/char/block/socket
y persiste el campo de dispositivo ext4 en `i_block[0]` (`EROFS` en RO); tmpfs implementa todos esos
tipos en memoria.

### Xattrs

`TmpInode` guarda los atributos extendidos en un `BTreeMap` propio, fuera de
`NodeData`, para que `write`/`truncate`/`chmod` no los toquen y para que todos
los hard links (que comparten el mismo `Arc<TmpInode>`) vean los mismos
atributos. Solo se acepta el namespace `user.*`; `trusted.*`, `security.*`,
`system.*` y prefijos desconocidos devuelven `EOPNOTSUPP`. El nombre vacío,
`user.` sin sufijo o con NUL es `EINVAL`, más de 255 bytes `ERANGE`, el valor máximo es 64 KiB (la
lista de nombres también) y cada inodo tiene un presupuesto de 64 KiB para la
suma de valores (`TMPFS_XATTR_BUDGET`); pasarse devuelve `ENOSPC`. `set_xattr` solo acepta
`XATTR_CREATE` y `XATTR_REPLACE` (ambos o bits desconocidos `EINVAL`); crear un
atributo existente es `EEXIST` y reemplazar uno ausente `ENODATA`. `get_xattr`
y `remove_xattr` de un nombre inexistente devuelven `ENODATA` y `list_xattrs`
devuelve los nombres en orden del `BTreeMap`.

Errores principales: `ENOTDIR`, `EISDIR`, `ENOTEMPTY`, `EEXIST`, `ENOENT`,
`EPERM` (hard link a directorio), `EINVAL` (target de symlink inválido),
`EFBIG`, `ENOMEM`, `EOPNOTSUPP` (namespace no soportado), `ENODATA` (xattr
ausente), `ERANGE` (nombre largo), `E2BIG` (valor grande) y `ENOSPC`
(presupuesto de xattrs).

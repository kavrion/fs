# kernel-fs — ext4, vfat y btrfs

Parte de la [documentación técnica](../../tecnica.md) y del
[índice de filesystems](../02-filesystems.md).

## 5. ext4

### 5.1 Sonda on-disk (`ext4.rs`)

Estructuras `#[repr(C)]` que replican el prefijo on-disk:

- superbloque: 104 bytes, magic en el offset 56 (`0xEF53`);
- inodo: 160 bytes;
- extent header/extent/idx: 12 bytes, magic `0xF30A`.

`Ext4Superblock::parse` valida tamaño y magic; `Ext4Inode::parse` solo tamaño;
los extent headers validan magic, contadores y profundidad.
`Ext4Superblock::validate` comprueba contadores no nulos, tamaño de bloque
(`1024 << log_block_size`, log <= 6) y tamaño de inodo.
`mount_ro(source, superbloque)` parsea, valida y devuelve `NotSupported`.
`probe(image)` lee el superbloque en el offset 1024. El journal no se reproduce.

### 5.2 Montaje ext4 (`ext4_fs.rs`)

`kernel-fs` (repositorio `repos/fs`) depende de `libs/ext4-ro` por path. El
adaptador tiene estas piezas:

- `block::BlockDevice`: `block_size() -> u32`, `read_blocks(first, buf)` y, de
  forma opcional, `is_writable()`/`write_blocks()`/`flush()`. Los métodos de
  escritura tienen default `false`/`EROFS`/no-op, así que los drivers de solo
  lectura siguen compilando y fallan cerrados.
- `PartitionDevice` traduce el rango de la partición y reenvía lectura y
  escritura al dispositivo padre cuando este es escribible.
- `Ext4Device` envuelve `Arc<dyn BlockDevice>` e implementa `BlockDevice` y
  `WritableBlockDevice` de `ext4-ro`; cualquier error del bloque se traduce a
  `ext4_ro::Error::Io` (salvo `NoMemory`/`InvalidArgument`). Vive en
  `ext4_fs/device.rs` y posee la caché de bloques del montaje
  (`repos/fs/src/ext4_fs/block_cache/mod.rs`): tabla LRU acotada de 512 entradas de 4 KiB (2 MiB),
  indexada por `offset / 4096`. Las lecturas de 4 KiB (o rangos mayores, que
  se trocean en bloques de 4 KiB) se sirven de la caché; un fallo carga el
  bloque pedido y hasta 8 bloques físicamente contiguos (32 KiB) en una sola
  petición de read-ahead, con reintento de un solo bloque si el rango se sale
  del dispositivo. Las lecturas más pequeñas (por ejemplo, 512 bytes de la
  tabla de inodos) comparten la misma entrada de 4 KiB. Las escrituras pequeñas
  (< 64 KiB) se aplican a las entradas de la caché y se marcan como sucias; en
  el `barrier()` de fin de operación se escriben juntas las entradas contiguas
  en una petición y se limpian, de modo que una mutación de ext4 hace
  exactamente un volcado coherente de sus bloques de metadata y datos
  (repetir las escrituras a un mismo bloque dentro de la operación no suma
  peticiones). Las escrituras >= 64 KiB van directas al dispositivo y reflejan
  sus bytes en las entradas cacheadas con `update_range` sin invalidarlas. Al
  leer un bloque ausente se carga desde el dispositivo; si una entrada sucia
  debe expulsarse por capacidad se vuelca antes. Con tamaños de bloque de
  dispositivo que no dividen 4 KiB o si falla una reserva, el adaptador
  reenvía la lectura directamente al `BlockDevice`; las lecturas alineadas de
  >= 64 KiB se reenvían sin pasar por la caché de metadatos (el page cache ya
  las retiene) y ext4 agrupa runs contiguos con
  `read_fs_blocks`/`write_fs_blocks`.
- `Ext4Fs::new(device)`: llama `ext4_ro::Ext4::mount`, valida el inodo raíz
  (`ino` 2), guarda el parser y el dispositivo dentro de
  `Arc<SpinLock<Ext4<Ext4Device>>>`, recuerda si el dispositivo es escribible
  y crea un `MountContext` compartido (`ext4_fs/inode.rs`) con el estado, la
  tabla de inodos (`ext4_fs/inode_cache.rs`), la caché de directorios
  (`dir_cache::DirCache::new`), `fs_id` y `writable`. `ext4_fs/meta.rs` contiene
  solo helpers puros para persistir metadatos (merge de modo conservando el
  tipo, conversión de tiempos a segundos, codificación neutral `(major, minor)`
  al campo de dispositivo ext4 mediante `ext4_device_field` y errores de
  xattr); la conversión a `st_dev`/`st_rdev` Linux (`encode_linux_dev`) y la
  decodificación de `dev_t` en `mknod` viven en
  `repos/abi-linux/src/dispatch/fs/meta.rs`, y `ext4_fs/inode_cache.rs`
  convierte el campo ext4 a `vfs::device_number` neutral. La raíz recibe el `MountContext` y cada hijo lo clona en
  `Ext4Inode::from_inode`/`from_slot`; como las tablas están indexadas por `ino`,
  todos los `lookup`/`stat` del mismo inodo dentro del montaje ven el mismo
  `InodeSlot` y la misma caché de directorios.
- `ext4_fs/inode_cache.rs`: cada `Ext4Inode` guarda un `Arc<InodeSlot>` con el
  último `ext4_ro::Inode` parseado y su `size` en un `AtomicU64`. La tabla
  guarda `Weak<InodeSlot>`: los slots los poseen los handles vivos y las
  entradas de la caché de directorios; `release` retira la entrada débil cuando
  se suelta el último handle y `InodeSlot::ino()` devuelve el número on-disk.
  Un `lookup` nuevo actualiza el slot existente con el inodo on-disk; `write` y
  `truncate` reemplazan el slot con el inodo devuelto por `ext4-ro` (extents,
  tamaño y timestamps), de modo que todos los handles vivos del mismo inodo lo
  ven. Así `read` evita `filesystem.inode(ino)` y los metadatos
  (`mode`/`uid`/`gid`/`mtime`/`ctime`/`size`) salen del slot persistido.
- `ext4_fs/dir_cache.rs`: caché de entradas de directorio por montaje con
  presupuesto global de 16384 entradas y expulsión LRU por directorio. Cada
  entrada es `DirSlot::Ready(Arc<InodeSlot>)` o `DirSlot::Pending { ino }`;
  `lookup` devuelve `DirLookup::Hit(slot)`, `DirLookup::Pending(ino)` o
  `DirLookup::Absent` (o `None` si el directorio no está cacheado o es parcial).
  `readdir` guarda el listado completo con entradas `Pending` sin leer la tabla
  de inodos, y `lookup` materializa el `InodeSlot` solo al consultar ese
  nombre (`resolve`) o resuelve el componente con `ext4_ro::lookup(ino, name)`
  e inserta una entrada parcial (`insert_partial_entry`) que no responde
  ausencias. Un directorio mayor que el presupuesto no se cachea;
  `insert_entry`/`remove_entry` mantienen coherentes las altas y bajas, y
  `invalidate(dir_ino)` se usa en `rename` (padre origen y destino) y cuando
  una entrada excede el presupuesto. Guarda los mismos `Arc<InodeSlot>` que
  los handles, de modo que los cambios de metadatos siguen siendo coherentes.
- Efecto medido en VM: `os.stat /usr/bin/ls` pasa de 1.004 ms a 0.068 ms y
  `scandir+stat` de todo `/usr/bin` de 1365.6 ms a 186.7 ms (con la caché de
  directorios; ahora los listados grandes usan entradas perezosas y el bloque
  de tabla de inodos se reutiliza en `ext4-ro`).
- `ext4_fs/inode.rs` contiene `MountContext` y `Ext4Inode`; `ext4_fs/error.rs`
  concentra el mapeo de `ext4_ro::Error`, `WriteError` y errores de bloque a
  `KernelError`.

`Ext4Inode` guarda el `MountContext`, la ruta absoluta dentro del sistema de
ficheros (`/` es la raíz del montaje), `ino`, `FileType` y el `Arc<InodeSlot>`
con el inodo parseado y el tamaño atómico. `mode`, `uid`, `gid`, `atime` y
`mtime` salen del inodo on-disk del slot y se refrescan tras cada mutación
persistente. Las operaciones son:

| Operación | Implementación |
|---|---|
| `ino`/`mode`/`uid`/`gid`/`nlink`/`blocks`/`atime`/`mtime`/`ctime`/`size`/`file_type` | Valores del `InodeSlot` (segundos convertidos a `Timespec`); `size` sale del `AtomicU64` del slot; `nlink` y `blocks` del inodo on-disk; `rdev` decodifica `i_block[0]` en nodos char/block. |
| `lookup(name)` | Consulta `DirCache` (`Hit` devuelve el hijo, `Pending(ino)` lee solo ese inodo y guarda el slot, `Absent` da `NotFound`); si no está cacheado o la entrada es parcial, llama `ext4.lookup(ino, name)` (sin recorrer la ruta), inserta una entrada parcial y, en `NotFound`, rellena el listado completo con entradas `Pending`. |
| `readdir()` | `ext4.readdir_inode(ino)`, mapeo de `DirEntry`/`FileType` y siembra de `DirCache` con entradas `Pending` para acelerar los `lookup` posteriores. |
| `read(offset, buf)` | Toma una instantánea del `InodeSlot` (sin releer la tabla de inodos) y llama `ext4.read_at`; para symlinks, `ext4.readlink_ino(ino)`. |
| `write(offset, data)` | Escribe in-place con `ext4-ro::write_file_at`: lee-modifica solo los bloques límite, escribe los bloques completos por runs con `write_fs_blocks` (peticiones bulk), asigna únicamente huecos/cola nueva y reconstruye el mapa solo si cambian bloques o tamaño; actualiza el slot con el inodo resultante y notifica el page cache. |
| `create`/`mkdir`/`symlink`/`mknod` | `create_file_at`/`mkdir_at`/`symlink_at`/`mknod_at(self.ino, ...)` con `CreateOptions` (modo, uid/gid 0, timestamp real `epoch + uptime`); `assign_new_owner` completa uid/gid con `set_owner` persistente; actualizan una sola entrada de la `DirCache` padre. |
| `unlink`/`rmdir`/`rename` | `unlink_at`/`rmdir_at`/`rename_at` por inodo padre; `rename` valida `EXDEV` por `fs_id` e invalida la `DirCache` del padre origen y del destino; `unlink`/`rmdir` quitan la entrada del padre. |
| `symlink`/`hard_link` | `symlink_at` y `hardlink_at` con el inodo destino, refrescan el slot del inodo enlazado e insertan la entrada en la `DirCache` del padre. |
| `truncate(size)` | `set_len(ino, size, time)`, actualización del slot (tamaño/extents/tiempos) y notificación al page cache. |
| `set_mode(mode)` | Exige `require_writable()`; conserva `S_IFMT` y persiste `mode & 0o7777` y `ctime` con `set_inode_mode`. |
| `set_owner(uid, gid)` | Exige `require_writable()`; persiste `uid`/`gid`/`ctime` con `set_inode_owner`. |
| `set_times(atime, mtime)` | Exige `require_writable()`; persiste los `Some` con `set_inode_times`; `None` es `UTIME_OMIT`; `ctime` se actualiza con la hora actual. |
| `cache_id`/`cache_sharable`/`shared_writable` | `(fs_id, ino)`; compartible solo en montajes de solo lectura; `MAP_SHARED` escribible habilitado en montajes RW con writeback por `Inode::write`. |
| `sync`/`statfs` | `flush()` del dispositivo y contadores vivos del superbloque (bloques/inodos libres). |
| `mknod`/`take_child`/`put_child` | `mknod` crea FIFO/char/block/socket/regular y persiste el campo de dispositivo ext4 (codificado desde `(major, minor)` neutrales) en `i_block[0]`; `take_child`/`put_child` siguen en `NotSupported`. |
| `get_xattr`/`set_xattr`/`list_xattrs`/`remove_xattr` | xattrs persistentes en ibody o bloque externo, incluidos `trusted.*`, `security.capability` y ACLs `system.posix_acl_*`; errores xattr mapeados a `ENODATA`/`EOPNOTSUPP`/`ENOSPC`. |

Los metadatos se persisten en disco mediante `ext4-ro::Ext4::set_inode_*` y
`set_xattr`; el `InodeSlot` se actualiza con el inodo devuelto por cada
mutacion, de modo que todos los handles vivos del mismo inodo ven el cambio y
un remontaje lo conserva. `nlink` y `blocks` salen del inodo on-disk;
`security.capability` se guarda como xattr del inodo (el kernel mantiene la
tabla RAM como fallback para drivers que rechazan `security.*`).

Las rutas de mutación de metadata del kernel (`chmod`/`chown`/`set_times`, y
`utimensat`) pasan por `target_for_mutation`, que devuelve `EROFS` en montajes
`RDONLY` antes de llamar a `Inode::set_*`; las variantes por descriptor
(`fchmod`/`fchown`/`futimens`, incluido `fchmodat2` con `AT_EMPTY_PATH`) llaman
directamente al inodo, que vuelve a exigir `require_writable()` contra
`BlockDevice::is_writable`. El modo de `set_mode` conserva los bits de tipo y
mascara los permisos con `0o7777`; `set_owner` no altera el modo y `set_times`
acepta `None` como omisión (el kernel lo usa para `UTIME_OMIT`).

El lock del ext4 cubre dispositivo y parser y se toma durante el I/O; el VFS
no se toca desde los inodos. `Ext4Fs` implementa `FileSystem` con nombre
`ext4`; `mount` acepta lectura/escritura solo si el dispositivo es escribible
(si no, `EROFS`) y devuelve la raíz ya montada; `statfs` lee los contadores
libres actuales del superbloque (`blocks_free`, `blocks_available`,
`files_free`).

Los errores de `ext4-ro` se traducen a `KernelError`: `NotFound`,
`ENOTDIR`, `EISDIR`, `ENAMETOOLONG`, `ELOOP`, `NoMemory`, `NotSupported` para
features no soportadas y `Corrupted`/`Io` para el resto. Los errores de
escritura añaden `ENOSPC`, `EEXIST`, `EFBIG`, `ENOTEMPTY`, `EMLINK` y `EINVAL`
(rename inválido).

Limitaciones: sin journal replay (las imagenes con `INCOMPAT_RECOVER` o
estado sucio/error se rechazan con `EIO`) y sin consistencia transaccional
ante caidas; el orden datos->inodo/entrada y el barrier final por mutacion es
la garantia disponible. Los xattrs `EA_INODE` y los htree de profundidad > 0
se rechazan con `NotSupported`; los htree de profundidad 0 se convierten a
lineales de forma segura. Los nanosegundos de ext4 no se persisten (segundos).
Un solo dispositivo por montaje. La caché de
bloques es LRU de 512 entradas (2 MiB) por montaje con read-ahead de 32 KiB,
escritura diferida por barrera con coalescencia de bloques contiguos y bypass
directo en lecturas/escrituras grandes; la caché de inodos guarda
`Weak<InodeSlot>` y los slots los poseen los handles vivos y la caché de
directorios. La caché de directorios (`dir_cache.rs`) es por montaje, acotada
a 16384 entradas con LRU, usa entradas `Pending`/parciales y se invalida en
`rename`; no hay dentry cache global en el VFS, de modo que un `lookup`
cacheado no lee el directorio pero el path walk sigue resolviendo cada
componente. `ext4-ro` reutiliza el último bloque de tabla de inodos y omite
escrituras de inodo sin cambios; las mutaciones usan las APIs por inodo. Las lecturas de ficheros regulares por descriptor pasan además
por el page cache read-through de `kernel` (`fd_read`/`fd_pread` ->
`page_cache::read_page`), que es LRU de 6144 páginas (24 MiB, presupuesto
dinámico por RAM) con read-ahead de 512 KiB y se invalida con
`notify_modified` en `write`/`truncate`; `pread`/`read` de inodos sin
`cache_id` siguen el camino directo. Las escrituras offset usan
`ext4-ro::write_file_at` in-place (solo bloques tocados, runs contiguos en
peticiones bulk, mapa reconstruido solo al asignar bloques o cambiar tamaño).
Los cambios de `mode`/`owner`/`atime`/`mtime`/`nlink`/xattrs se persisten en
disco y sobreviven a remontajes; `write`/`truncate` actualizan `size`,
`i_blocks` y tiempos con la hora real (`realtime_epoch +
monotonic_nanos/1e9`). `fsync`/`fdatasync`/`syncfs`/`sync` llaman a
`Inode::sync()` y llegan al barrier del bloque; virtio-blk negocia
`VIRTIO_BLK_F_FLUSH` en las rutas legacy y moderna y envia
`VIRTIO_BLK_T_FLUSH`. El path walk del VFS no resuelve los symlinks on-disk al
recorrer componentes. El overlay es un driver independiente y no envuelve a
ext4.

### 5.3 vfat/FAT (`vfat/`)

`VFatFs` monta FAT12, FAT16 y FAT32 sobre cualquier `BlockDevice` de 512
bytes por sector (`repos/fs/src/vfat/{mod,dir,name,inode}.rs`):

- **Geometria**: lee el BPB (sectores por cluster, FATs, directorio raiz fijo
  o cluster raiz FAT32, FSInfo) y deduce el ancho FAT por numero de clusters
  (4096/65525). Valida tablas, firmas `0xAA55` y rangos.
- **Directorios**: parser de entradas de 32 bytes con LFN UTF-16LE, checksum
  de nombre corto, atributos `VOLUME_ID`/`DIRECTORY`/`READ_ONLY`, fechas DOS
  convertidas a Unix; nombres cortos 8.3 unicos con cola `~N` y LFN siempre
  que haga falta. Insercion en huecos/`0xE5`, crecimiento de directorios por
  clusters (salvo raiz fija FAT12/16), borrado y rename nativo (mismo y otro
  directorio, reemplazo de destino, actualizacion de `..` y rechazo de mover
  un directorio dentro de si mismo).
- **Datos**: cadenas de clusters en FAT12 (nibbles), FAT16 y FAT32 (28 bits
  preservando los 4 altos), actualizacion de todas las copias FAT, reserva con
  hint y liberacion, zero-fill de clusters nuevos y de huecos, `write`/`truncate`
  con `EFBIG` a 4 GiB-1 y actualizacion de la entrada de directorio.
- **Persistencia**: escrituras directas por sector, `flush()` actualiza el
  sector FSInfo de FAT32 (free count/next free) y llama al barrier del
  dispositivo; `statfs` recorre la FAT para contar clusters libres. `mount(2)`
  acepta `vfat`/`msdos`/`fat` con fuente `/dev/...` y valida `RDONLY` contra
  `BlockDevice::is_writable` (`EROFS`).
- **Inodos**: `ino` se deriva del offset absoluto de la entrada; `mode`
  refleja el atributo `READ_ONLY` (`0444`/`0644` o `0555`/`0755`); `uid`/`gid`
  son 0 salvo `set_owner`/`set_mode` en memoria del handle; no hay symlinks,
  hard links ni nodos char/block (FAT no los modela). `cache_id` es `None`
  (lectura/escritura directa por cluster), `filesystem_id` es `fs_id`.
- **Pruebas**: `vfat/tests.rs` ejecuta `mkfs.vfat -F 12/16/32`, crea/renombra/
  trunca/borra ficheros y directorios con LFN, verifica con `mcopy`/`mdir`,
  remonta la imagen y ejecuta `fsck.vfat -n`; tambien lee arboles creados con
  mtools. El montaje por `mount(2)` se prueba en
  `repos/abi-linux/src/dispatch/fs/tests.rs`.

Limitaciones: FAT12/16/32 con 512 bytes por sector; sin exFAT/NTFS; sin
timestamps de nanosegundos ni owner persistente; rename de directorios no
actualiza handles abiertos al nombre antiguo; sin `fallocate` real (el default
extiende via `truncate`).

## 6. btrfs

Superbloque de 200 bytes (prefijo de los 4096 on-disk), magic `_BHRfS_M` en el
offset 64. `probe(image)` lo lee en el offset `0x10000`. Auditoría: este
módulo implementa solo el formato on-disk de btrfs, sin ABI de userspace. El
btrfs real queda fuera del MVP (igual que LUKS): solo se valida el superbloque. `validate` exige
magic válido, `total_bytes > 0`, `num_devices > 0`, `sectorsize` potencia de
dos y al menos 4096, y `nodesize` potencia de dos, `>= sectorsize` y
`<= 65536`. Un superbloque válido termina en `NotSupported`; nunca se escribe.

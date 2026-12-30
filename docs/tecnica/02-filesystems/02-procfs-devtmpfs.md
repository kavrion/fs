# kernel-fs — procfs y devtmpfs

Parte de la [documentación técnica](../../tecnica.md) y del
[índice de filesystems](../02-filesystems.md).

## 2. procfs

`ProcFs` expone un árbol de solo lectura salvo los ficheros de control
validados, con contenido resuelto bajo demanda. La vista Linux
(`repos/abi-linux/src/linux_views/proc/`, instalada por
`abi_linux::linux_views::install()`) registra un `ProcBackend` object-safe
(`set_backend`) que
suministra uptime, meminfo, mounts, ids de proceso, `ProcProcess` (estado,
cmdline, maps, exe, fds y los cinco conjuntos de capabilities del status),
`self_pid`, `readlink` y, de forma opcional, los nombres UTS
(`hostname`/`domainname` y sus setters `set_hostname`/`set_domainname` para
`/proc/sys/kernel/*`) y el rango ping (`ping_group_range`/
`set_ping_group_range` para `/proc/sys/net/ipv4/ping_group_range`). Los inodos
dinámicos consultan el backend en `read`/`readdir`/`lookup`, mientras que
`/proc/self` es un directorio alias resuelto al pid actual. Sin backend,
`/proc/sys/kernel/{hostname,domainname}` y
`/proc/sys/net/ipv4/ping_group_range` conservan el fallback estático
(`kavrion`/`(none)` y `0 2147483647`). `/proc/version` usa
`kavrion_abi::identity::VERSION_LINE` (`Kavrion version 0.1.0-kavrion (Kavrion) #1
Kavrion 0.1.0`); `/proc/sys/kernel/{osrelease,version}` usan las constantes de
identidad (`OS_RELEASE="0.1.0-kavrion"`, `VERSION_SYSCTL="#1 Kavrion 0.1.0"`) y
`/proc/sys/kernel/ostype` se instala desde `repos/abi-linux/src/linux_views/proc/`
(`ProcIdentity`/`set_proc_identity`), con `Kavrion` en nativo y `Linux` en
compat;
el perfil compat lo fija a `abi_linux::identity::SYSNAME` (`Linux`).

Archivos soportados: `uptime`, `meminfo`, `version`, `cmdline`, `filesystems`,
`mounts`, `/proc/<pid>/{stat,status,cmdline,maps,exe,fd,fd/N,fdinfo,fdinfo/N,
ns/mnt,ns/uts,oom_score,oom_score_adj,loginuid,uid_map,limits}` y
`/proc/self/...`. `/proc/<pid>/status` emite tras `Threads:` las líneas
`CapInh:`, `CapPrm:`, `CapEff:`, `CapBnd:` y `CapAmb:` con 16 dígitos hex
minúsculas (el backend las rellena desde las credenciales del PID, con root
para el PID 1 sintético y ceros si no hay credenciales; nunca `u64::MAX`).
El directorio `/proc/<pid>/ns` se crea solo con backend y
solo lista `mnt` y `uts` si el PID existe; ambos nodos son symlinks
(`S_IFLNK | 0o777`) visibles en `lookup`/`readdir` que `kernel` resuelve como
enlaces mágicos `mnt:[id]`/`uts:[id]` en la resolución de paths y en `access`;
`procfs` no genera el payload (`read` devuelve `EINVAL`).
`fdinfo/N` es un fichero regular con `pos:`, `flags:`
(octal con prefijo 0), `mnt_id:`, `ino:` y, para pidfds, `Pid:\t<pid>`; el
backend rellena `ProcFdInfo` y procfs solo formatea. `loginuid` admite
escritura decimal/`-1` (más `truncate(0)`) y recuerda el último PID escritor;
`uid_map` sirve el texto exacto del namespace inicial
(`         0          0 4294967295\n`) y `limits` genera las 16 filas de
límites coherentes con `rlimit_for` (`RLIMIT_NOFILE = 512`, stack 8 MiB).
Un descriptor ausente en
`lookup` devuelve `NotFound` (`-ENOENT`); el backend devuelve `None` para un
fd cerrado y el nivel de descriptores conserva `-EBADF`. Si no hay backend, se
mantiene un árbol estático de fallback con el contenido anterior para no
romper el boot ni los tests.

`/proc/sys/net/ipv4/ping_group_range` es un fichero 0644 que lee y escribe
`"<low> <high>\n"` con ambos GIDs en `0..=0x7fffffff`; `low > high` es válido y
deniega todos los grupos sin `CAP_NET_RAW`. La escritura rechaza signos,
negativos, overflow, tokens no numéricos o un número de campos distinto de dos
con `EINVAL` y actualiza el rango efectivo mediante
`ProcBackend::set_ping_group_range` (el backend delega en
`repos/services/src/net/icmp_socket.rs`, reexportado por
`repos/services/src/net.rs`).

Limitaciones: `MemTotal` es una cota inferior del allocator, `PageTables` y
`Buffers` quedan a 0, `starttime` es 0, `fd/N` de fichero usa `file:[N]` y
`mounts` usa el nombre del driver como source. El backend
(`repos/abi-linux/src/linux_views/proc/backend.rs`) hereda
cmdline/exe del padre en `fork`/`clone` antes del `execve` y poda entradas de
PIDs muertos de su tabla de comandos (256 slots). `fdinfo` de pipes, sockets y pidfds reporta el `mnt_id` del montaje
raíz porque esos objetos no tienen ruta montada propia; los ficheros usan la
ruta guardada al abrir, que puede quedar obsoleta tras un rename o un cambio de
montaje. El `ino` y el `Pid:` sí son reales.

## 3. devtmpfs

La raíz fija incluye enlaces simbólicos estándar `/dev/fd -> /proc/self/fd`
y `/dev/stdin|stdout|stderr -> /proc/self/fd/{0,1,2}`; son nodos estáticos del
árbol (no consumen la tabla de enlaces dinámicos como `/dev/log`).

El contenedor neutral `DevFs` construye el árbol con el catálogo que instale
un proveedor mediante `DevCatalog`; sin proveedor, el fallback de
`devfs/catalog.rs` está vacío (sin nodos, directorios ni números) y
`block_major = 0`. La vista Linux (`repos/abi-linux/src/linux_views/devfs/`)
instala el catálogo de once nodos de carácter (`null`, `zero`, `full`,
`random`, `urandom`, `console`, `tty`, `tty0`, `ttyS0`, `tty1`, `ptmx`), los
directorios `pts/` (`0o755`) y `shm/` (`0o1777`), y los enlaces estándar
`/dev/fd|stdin|stdout|stderr`; el catálogo de test para host vive en
`repos/services/src/vfs/state/test_support.rs`. El árbol que describe esta
sección y la tabla siguiente es el de la vista Linux. Los dispositivos de
bloque, los nodos de carácter dinámicos y los symlinks no están en ese árbol
fijo: se resuelven desde registros globales independientes del montaje.

El contenedor neutral se reparte en `repos/fs/src/devfs/mod.rs` (fachada,
`DeviceMeta`, consola, `DevFs` y re-exports), `repos/fs/src/devfs/nodes.rs`
(árbol fijo, caracteres dinámicos, `lookup`/`readdir` y mutaciones de
directorio), `repos/fs/src/devfs/block.rs` (registro global de bloque) y
`repos/fs/src/devfs/links.rs` (tabla global de symlinks); `repos/fs/src/devfs/catalog.rs`
aporta el hook y el fallback vacío. Los tests de la vista Linux
viven en `repos/abi-linux/src/linux_views/devfs/tests.rs` y
`repos/abi-linux/src/linux_views/devfs/tests/symlink.rs`. El catálogo Linux
completo (once nodos fijos, modos, mayores/menores, `pts`/`shm` y enlaces
estándar) también vive en `repos/abi-linux/src/linux_views/devfs/`; el
contenedor neutral no sintetiza nombres ni números (`devfs/catalog.rs` vacío) y
el catálogo de test está en `repos/services/src/vfs/state/test_support.rs`.

| Nodo | Modo | `read` | `write` |
|---|---|---|---|
| `null` | `S_IFCHR \| 0o666` | 0 (`EOF`) | descarta, devuelve `len` |
| `zero` | `S_IFCHR \| 0o666` | rellena con ceros | descarta, devuelve `len` |
| `full` | `S_IFCHR \| 0o666` | rellena con ceros | `ENOSPC` |
| `random` | `S_IFCHR \| 0o666` | xorshift64* | descarta, devuelve `len` |
| `urandom` | `S_IFCHR \| 0o666` | xorshift64* | descarta, devuelve `len` |
| `console` | `S_IFCHR \| 0o600` | callback de consola | callback de consola |
| `tty` | `S_IFCHR \| 0o600` | callback de consola | callback de consola |
| `ttyS0` | `S_IFCHR \| 0o600` | callback de consola | callback de consola |
| `tty0` | `S_IFCHR \| 0o600` | callback de consola | callback de consola |
| `tty1` | `S_IFCHR \| 0o600` | callback de consola | callback de consola |
| `ptmx` | `S_IFCHR \| 0o666` | `ENXIO` (la apertura real la intercepta `kernel`) | `ENXIO` |

Cada nodo lleva su metadata en un `DeviceMeta` con `AtomicU32` para `mode`,
`uid` y `gid` (inicialmente `0:0`). `set_mode` conserva los bits de tipo
(`S_IFCHR`/`S_IFBLK`/`S_IFDIR`/`S_IFLNK`) y sustituye solo los permisos
`0o7777`; `set_owner` guarda uid/gid; `mode()`/`uid()`/`gid()` los leen sin
lock global. Los nodos fijos guardan su `DeviceMeta` en el propio `DevInode`;
los nodos de bloque la comparten a través de `BlockEntry`; los symlinks la
guardan en su `SymlinkInode`; los nodos y directorios dinámicos de caracteres
la conservan en los mapas `CHAR_META`/`CHAR_DIR_META`, que se limpian al
retirar el nodo y en `reset_char_devices`. Así `fchown`/`fchmod` sobre
`/dev/ttyS0` (y sobre cualquier nodo, symlink o directorio de devtmpfs)
funcionan y persisten entre `lookup`s; el resto de mutaciones sigue siendo de
solo lectura.

Cada `DevInode` guarda además `ino`, `DevKind` y un `AtomicU64` de estado
sembrado con `kernel_core::cpu::rdtsc() ^ ino`. El generador es xorshift64*:
**no es un CSPRNG** y solo sirve para datos de arranque que no deben repetirse
(`getrandom` sigue teniendo su propio camino). `size()` es siempre 0 y
`read`/`write` ignoran el offset.

`console`, `tty` y sus alias `tty0` (`major` 4, `minor` 0), `ttyS0` y `tty1`
delegan en dos function pointers globales instalados con
`set_console_io(write, read)`. La instalación es única: la segunda llamada
devuelve `AlreadyExists`. Sin callbacks ambas operaciones devuelven `ENXIO`.
El callback de lectura puede bloquear hasta el primer byte; el kernel lo
implementa sobre `serial_read` (COM1, polling y drenaje de lo disponible). Los
callbacks se copian fuera del `SpinLock` antes de invocarlos para no mantenerlo
durante una lectura bloqueante.

El directorio implementa `lookup`, `readdir` (`.`/`..` más los hijos en orden
determinista), `symlink`, `unlink` para symlinks y `rmdir` con validación de
tipo; `create`, `mkdir`, `truncate` y las operaciones de lectura/escritura
sobre directorios devuelven `NotSupported`. `unlink` de un nodo fijo, de bloque
o de carácter existente devuelve `NotSupported` (no se pueden retirar nodos del
árbol fijo ni de los registros globales por esta vía); `rmdir` devuelve
`ENOTDIR` para symlinks y nodos no directorio, `NotSupported` para directorios
existentes y `NotFound` si el nombre no existe.

Para login serie, `agetty` y `login` hacen `fchown(fd, 0, gid("tty")=5)` y
`fchmod(fd, 0600)` sobre `/dev/ttyS0`: ambos pasan por `DeviceMeta` y ya no
devuelven `NotSupported` (`ENOSYS`). Tests host de la vista
(`repos/abi-linux/src/linux_views/devfs/tests.rs`) cubren nodos
fijos, directorios, bloque, caracteres dinámicos y symlinks, incluyendo la
conservación de los bits de tipo, la persistencia entre búsquedas y la
coherencia de nombres.

### Symlinks dinámicos

`DevDirectory::symlink(name, target)` implementa la creación de enlaces
simbólicos en devtmpfs (por ejemplo `/dev/log` ->
`/run/systemd/journal/dev-log`, que crea
`systemd-journald-dev-log.socket`):

- Valida el nombre con `path::validate_name` (`InvalidArgument` para vacío,
  `.`, `..`, `/` o NUL; `ENAMETOOLONG` si supera `NAME_MAX`) y el target
  (`InvalidArgument` si está vacío, contiene NUL o supera `MAX_PATH_LEN`).
- Comprueba colisiones contra los hijos fijos (`null`, `pts`, `shm`, ...), los
  nodos y directorios de caracteres dinámicos, los dispositivos de bloque en la
  raíz y la propia tabla de symlinks (incluidos nombres padre/hijo); cualquier
  colisión o duplicado devuelve `AlreadyExists`.
- Inserta un `SymlinkInode` en la tabla global
  `SYMLINKS: SpinLock<BTreeMap<String, Arc<SymlinkInode>>>` indexada por la ruta
  relativa a `/dev`, con inodo propio desde `0x2000_0000`, modo
  `S_IFLNK | 0o777` y `DeviceMeta` atómico. `size()` es la longitud del target y
  `read(offset, buf)` devuelve el payload (respetando offset y longitud), que es
  el contrato que usan el `readlink` genérico del VFS y el path walk;
  `write`/`truncate` devuelven `EINVAL`.
- `lookup` devuelve el inodo del enlace; el path walk del VFS sigue los
  symlinks intermedios y finales, resuelve cadenas hasta `MAX_SYMLINKS`
  (`ELOOP`), ancla los targets absolutos en la raíz lógica y mantiene el enlace
  final sin resolver en `resolve_nofollow`/`walk_mount_nofollow`
  (`O_NOFOLLOW`/`lstat`/`readlink`). Un enlace colgante da `NotFound` al
  seguirlo y sigue siendo legible con `nofollow`.
- `readdir` lista los symlinks directos como `FileType::Symlink`.
- Los registros de bloque y de caracteres consultan la tabla de symlinks al
  registrar (`conflicts_with_registration`): no se puede registrar un nodo de
  bloque o de carácter con un nombre ya reservado por un symlink ni anidar un
  nodo bajo un symlink. Al retirar el último nodo de un directorio dinámico
  (`unregister_char_device`/`reset_char_devices`) se podan los symlinks que
  vivían dentro; los de la raíz, `pts` y `shm` se conservan.
- `unlink(name)` elimina un symlink y devuelve `Ok`; sobre un nombre ausente da
  `NotFound` y sobre un nodo existente no-symlink da `NotSupported`. Para
  reemplazar un enlace hay que hacer `unlink` y después `symlink` (crear sobre un
  nombre existente da `AlreadyExists`). `rmdir` de un symlink da `ENOTDIR`.
- `reset_symlinks()` vacía la tabla y reinicia el contador de inodos; está
  pensado para tests host. El registro es global, como el de bloque y el de
  caracteres, de modo que todos los montajes de `DevFs` ven los mismos
  symlinks.

Con este soporte `symlinkat(2)` sobre `/dev` deja de devolver `ENOSYS`,
`readlinkat(2)` lee el target y el path walk sigue `/dev/log` hacia su destino
en `/run`. Tests específicos en
`repos/abi-linux/src/linux_views/devfs/tests/symlink.rs` cubren creación y
metadatos, lectura parcial, follow/nofollow y cadenas en el VFS, duplicados y
colisiones en ambos sentidos, validación de nombres y targets, poda en
directorios dinámicos, `unlink`/`rmdir` y `reset_symlinks`.

### Registro de dispositivos de bloque

`devfs/block.rs` mantiene `BLOCK_DEVICES: SpinLock<BTreeMap<String, BlockEntry>>` y un
contador de inodos desde 256. El registro es global y no depende del montaje:
registrar antes o después de `DevFs::mount` produce el mismo nodo, y retirar la
entrada oculta el nodo de inmediato porque `lookup`/`readdir` consultan el mapa
vivo. La API pública es:

| Función | Contrato |
|---|---|
| `register_block_device(name, device, size_bytes, read_only)` | valida el nombre (`InvalidArgument`) y rechaza duplicados o nombres de nodo fijo (`AlreadyExists`); crea la entrada |
| `unregister_block_device(name)` | retira la entrada; nombre ausente `NotFound` |
| `block_device(name)` | clona el `Arc<dyn BlockDevice>` para que la E/S no corra bajo el candado del registro; ausente `NotFound` |
| `block_device_names()` | devuelve los nombres ordenados |
| `reset_block_devices()` | vacía el registro y reinicia el contador (tests/limpieza) |

`BlockInode` publica `S_IFBLK | 0o660`, `size()` igual a `size_bytes` y
`file_type = BlockDevice`. `read(offset, buffer)`:

- devuelve 0 para un buffer vacío;
- en caso contrario exige `offset` y `length` múltiplos de 512 y no vacíos
  (`InvalidArgument`);
- comprueba que `offset + length` no desborde ni supere `size_bytes` si es
  distinto de cero;
- reenvía a `crate::block::read_sectors`, que tolera dispositivos con bloque
  lógico mayor.

`write` valida alineacion a 512 bytes y el limite `size_bytes`, y reenvia a
`crate::block::write_sectors` cuando el registro es escribible (`read_only ==
false` y el dispositivo acepta escrituras); con `read_only` verdadero devuelve
`EROFS`. `sync()` llama a `BlockDevice::flush()` y `truncate` devuelve `EROFS`.
Asi `/dev/vdaN` permite a `e2fsck` leer y reparar la particion desde el
invierno del kernel. El nombre
debe ser no vacío, de un solo componente (`/` y NUL prohibidos), distinto de `.`
y `..`, de como mucho 255 bytes (`NAME_MAX`) y no puede coincidir con `pts` ni
con los nodos fijos (`null`, `zero`, `full`, `random`, `urandom`, `console`,
`tty`, `ttyS0`, `tty1`, `ptmx`), con un nodo o directorio de caracteres vivo ni
con un symlink o un directorio implicado por symlinks. No hay major/minor
reales (`rdev` no se modela), ni eventos hotplug/`uevent`, ni un modelo de
dispositivos: `repos/services/src/virtio_blk.rs` publica `vda` y `vdaN` en el
registro (con escritura cuando el dispositivo la permite).

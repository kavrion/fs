# kernel-fs — documentación técnica

**Versión:** 0.20 · **Fecha:** 2026-12-29 · **Estado:** VFS partido en
`vfs/{mod,node,file,permissions,walk,registry,tests}.rs` con permisos POSIX DAC
(`Credentials`/`AccessMode`/`InodeMeta`), variantes `*_as`, root/capabilities y
sticky; montajes partidos en `mount.rs` + `mount/{attrs,namespace,tree,tests}.rs`
con `MountNamespace` clonable (`registry`/initial/`unshare`), propagación
validada no-op, `MountAttrUpdate`/`flags_from_mount_attrs` y
`DetachedMountTree`/`OpenTree`; tmpfs partido en
`tmpfs/{mod,node,inode,options,tests}.rs` con `mode=`/`size=` (octal, K/M/G
binario, contabilidad de bytes vivos, `ENOSPC`, `EFBIG` antes del cargo);
CpioFs, ext4 RO/RW (con `MountContext`, metadatos/xattrs/`mknod` persistentes
vía `ext4-ro`, caché de inodos `Weak<InodeSlot>`, caché de bloques LRU con
escritura diferida por barrera y coalescencia, y caché de directorios perezosa
LRU de 16384 entradas con entradas `Ready`/`Pending` en
`ext4_fs/dir_cache.rs`), vfat FAT12/16/32 read-write con LFN UTF-16LE,
timestamps de tmpfs desde `realtime_epoch` + uptime, 9p RW, overlay RW,
ISO9660, SquashFS y btrfs en sonda; **285 tests de host**. Las vistas Linux
`/proc`, `/sys`, cgroup2, `/dev`, `/dev/pts` y `/dev/kmsg` se movieron a
`repos/abi-linux/src/linux_views/`; `kernel-fs` conserva contenedores VFS
neutrales, hooks (`set_root_hook`, hooks de raíz/reset de devpts, `StaticLink`,
`DevCatalog`, snapshots sysfs/input/net/DRM/VT, hooks cgroup2) y fallbacks
neutrales vacíos (`sysfs/fallback.rs`, `devfs/catalog.rs`; catálogo de test en
`repos/services/src/vfs/state/test_support.rs`), mientras que
`ProcIdentity`/`set_proc_identity`, `DevPtsConventions`, el catálogo Linux de
devtmpfs y el parser/validación de `uevent` (`abi-linux/src/linux_views/sysfs/uevent.rs`)
viven en `abi-linux`; `vfs::init` ya no monta ProcFs/SysFs/DevPtsFs/Cgroup2Fs
(solo tmpfs/DevFs neutral). `MountFlags` es neutral e incluye `NOSYMFOLLOW`; la
decodificación Linux (`MS_*`/`MNT_*`/`MOUNT_ATTR_*`/`fsconfig`/`at`) vive en
`repos/abi-linux/src/dispatch/fs/`. El identificador de dispositivo neutral es
`kernel_fs::vfs::{device_number,device_parts}` con empaquetado `(major << 32) |
minor`; la conversión a `st_dev`/`st_rdev` Linux (`encode_linux_dev`) y la
decodificación de `dev_t` en `mknod` viven en `abi-linux/src/dispatch/fs/meta.rs`.
`tmpfs` usa default raíz neutral `0o755` y el perfil Linux inyecta `mode=1777`
en `sys_mount` cuando falta.

El detalle está dividido por dominio. Este archivo solo indexa; no repite
contratos ni tablas de operaciones.

## Documentos

| Archivo | Contenido | Cuándo usarlo |
|---|---|---|
| [`tecnica/01-arquitectura-y-vfs.md`](tecnica/01-arquitectura-y-vfs.md) | Arquitectura, mapa de módulos, contrato de `Inode` (metadatos/enlaces/xattrs/`mknod`), permisos POSIX DAC (`Credentials`/`AccessMode`/`InodeMeta`, root/capabilities/sticky y variantes `*_as`), identidad de caché e invalidación, CpioFs, resolución de paths, montajes (`MountNamespace` clonable, propagación no-op, `MountAttrUpdate`, `DetachedMountTree`/`OpenTree`) y `Vfs` sobre el namespace. | Para consumir el VFS, añadir un filesystem o depurar un path, permiso o montaje. |
| [`tecnica/02-filesystems.md`](tecnica/02-filesystems.md) | Índice de filesystems; el detalle vive en `tecnica/02-filesystems/`: tmpfs (symlinks, hard links, FIFOs, metadatos, rename, xattrs y opciones `mode=`/`size=` con contabilidad), procfs (incluidos `/proc/<pid>/ns/{mnt,uts}`), devtmpfs (nodos de carácter con `tty0`, registro de bloque y symlinks dinámicos), devpts sobre la capa PTY, overlay, ext4 RO/RW con metadatos/xattrs/`mknod` persistentes, vfat FAT12/16/32 read-write con LFN UTF-16LE, btrfs, 9P2000.L read-write, cgroup2 (`memory.*`/`pids.*`/`cpu.*`, `cgroup.events`/hooks, `Cgroup2Mount`/`CgroupHandle`) y sysfs (`lo`/`eth0` en `net`). | Para entender o modificar el comportamiento de un driver concreto. |
| [`tecnica/03-errores-tests-limites.md`](tecnica/03-errores-tests-limites.md) | Contrato de errores, suite de host (285 tests en `kernel-fs`; los tests de vistas Linux están en `repos/abi-linux`) y limitaciones/próximos pasos. | Para validar un cambio, revisar deuda o planificar F3. |

## Regla de lectura

- `docs/README.md` es el portal: orienta, enlaza tareas y resume el estado.
- `tecnica.md` (este archivo) es el índice: elige el dominio y no duplica el
  diseño.
- `tecnica/NN-*.md` es el detalle: conserva contratos, tablas y límites;
  `tecnica/02-filesystems/` contiene las subpáginas por dominio de
  filesystems.
- `estructura.md` describe el árbol de `src/`, la responsabilidad por archivo y
  dónde añadir código.

## Convenciones

- Documentación en español; identificadores y comentarios de código en inglés.
- Sin `unsafe` y sin crates externos; `std` solo en tests.
- Los errores son variantes semánticas neutrales de `KernelError` (`KvError`);
  no se usan envoltorios de ABI Linux.
- Si cambia un contrato del VFS, actualiza el documento de dominio, los tests
  del módulo y `docs/README.md` en el mismo cambio.

## Nota de migración ABI

- `kernel-fs` depende de `kavrion-abi` (crate neutral `kavrion_abi`), sin ABI
  Linux; la traducción Linux/errno vive fuera de este crate.
- Tipos neutrales: `Timespec` y `PeerCredentials` en `kavrion_abi::types`
  (junto con `Mode`, `Ino`, `Off` y `seek`); flags en `kavrion_abi::flags`.
- Errores neutrales: `KernelError`/`KernelResult` son alias de
  `kavrion_abi::error::{KvError, KvResult}` y usan variantes semánticas.
- `mount/attrs.rs` usa los bits neutrales de `kavrion_abi::mount` (`RDONLY`,
  `NOSUID`, `NODEV`, `NOEXEC`, `ATIME_MASK`, `RELATIME`, `NOATIME`,
  `STRICTATIME`, `NODIRATIME`, `IDMAP`, `NOSYMFOLLOW`).
- `/proc/sys/kernel/ostype` y el resto de la identidad de la vista `/proc` se
  instalan desde `repos/abi-linux/src/linux_views/` (`ProcIdentity`/
  `set_proc_identity`); el fallback neutral de `kernel-fs` no fija semántica
  Linux.

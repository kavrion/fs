# kernel-fs — VFS y filesystems de kernel

Capa de ficheros del kernel: objetos del VFS, resolución de paths, tabla de
montajes y drivers de filesystem. Es la base sobre la que `kernel` monta `/`,
`/dev`, `/proc`, `/mnt` y `/overlay`, e integra ext4 RO/RW de `libs/ext4-ro`.

Estado (2026-12-29): VFS, paths, montajes, tmpfs, `CpioFs`, ext4 RO/RW
(metadatos, xattrs y `mknod` persistentes vía `ext4-ro`), vfat FAT12/16/32
read-write con LFN UTF-16LE, 9P2000.L read-write, overlay read/write, ISO9660
(Rock Ridge/Joliet), SquashFS (gzip/LZ4), btrfs en sonda y particiones
implementados. **Las vistas Linux `/proc`, `/sys`, cgroup2, `/dev`, `/dev/pts`
y `/dev/kmsg` se movieron a `repos/abi-linux/src/linux_views/`** y se instalan
por hooks (`abi_linux::linux_views::install()`): `kernel-fs` (repositorio
`repos/fs`) conserva contenedores VFS neutrales, hooks (`set_root_hook`, hooks
de raíz/reset de devpts, `StaticLink`, `DevCatalog`, snapshots
sysfs/input/net/DRM/VT, hooks cgroup2) y fallbacks neutrales vacíos
(`sysfs/fallback.rs` = raíz vacía; `devfs/catalog.rs` = catálogo vacío con
números a cero); el catálogo de dispositivos de test vive en
`repos/services/src/vfs/state/test_support.rs`, el catálogo Linux de devtmpfs en
`repos/abi-linux/src/linux_views/devfs/` y el parser/validación de `uevent` en
`repos/abi-linux/src/linux_views/sysfs/uevent.rs`; `ProcIdentity`/`set_proc_identity`,
`DevPtsConventions` y el resto de contratos Linux viven en `abi-linux`.
`vfs::init` ya no monta
ProcFs/SysFs/DevPtsFs/Cgroup2Fs (solo tmpfs/DevFs neutral); los tests de vistas
Linux (130+) se movieron a `abi-linux`. `MountFlags` es neutral e incluye
`NOSYMFOLLOW`; la decodificación `MS_*`/`MNT_*`/`MOUNT_ATTR_*`/`fsconfig`/`at`
vive en `repos/abi-linux/src/dispatch/fs/`, y el identificador de dispositivo
neutral en `kernel_fs::vfs::{device_number,device_parts}` con empaquetado
`(major << 32) | minor`; la conversión a `st_dev`/`st_rdev` Linux
(`encode_linux_dev`) y la decodificación de `dev_t` en `mknod` viven en
`repos/abi-linux/src/dispatch/fs/meta.rs`. `tmpfs/options.rs` usa default raíz
neutral `0o755` (`TMPFS_DEFAULT_ROOT_MODE`) y el perfil Linux inyecta
`mode=1777` en `sys_mount` cuando falta. `shared_writable` permite
mapeos `MAP_SHARED` escribibles en tmpfs con writeback al inodo;
`readdir_cached` comparte listados inmutables en ext4/tmpfs; ext4 soporta ACL
POSIX en xattrs, escritura diferida con volcado al soltar el último inodo y
rutas rápidas de creación en directorios grandes. **285 tests de host**. La ISO
live y el sistema instalado arrancan ambos con Kavrion.

| Página | Contenido |
|---|---|
| [docs/01-proposito.md](docs/01-proposito.md) | Propósito, capa y dependencias del crate. |
| [docs/02-interfaz-publica.md](docs/02-interfaz-publica.md) | API pública por módulo: VFS, paths, drivers, bloque y dispositivo. |
| [docs/03-estado.md](docs/03-estado.md) | Estado por bloques F3/F4 y límites conocidos. |
| [docs/04-build-y-testing.md](docs/04-build-y-testing.md) | Comandos de test y comprobación. |
| [docs/05-roadmap.md](docs/05-roadmap.md) | Próximos pasos de filesystems, VFS y devtmpfs. |
| [docs/06-licencia-y-referencias.md](docs/06-licencia-y-referencias.md) | Documentación relacionada, licencia y workspace. |
| [docs/README.md](docs/README.md) | Portal de documentación, mapa por tareas y estado. |

Licencia: doble GPL-3.0-or-later o comercial Kavrion - X - Xscriptor. Ver `LICENSE`, `LICENSE-GPL-3.0` y `COMMERCIAL.md`.

Workspace: parte del workspace del kernel Kavrion; los crates entre repos usan dependencias `path` hermanas (`../abi`, `../core`, `../../libs/ext4-ro`, etcétera).

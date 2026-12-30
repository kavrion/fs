# kernel-fs — filesystems

> **Actualización 2026-12-30:** este documento es el índice de los drivers de
> filesystem y de las vistas virtuales. Las vistas Linux `/proc`, `/sys`,
> cgroup2, `/dev`, `/dev/pts` y `/dev/kmsg` se movieron a
> `repos/abi-linux/src/linux_views/` (junto con sus tests): en `kernel-fs`
> quedan contenedores neutrales con hooks (`set_root_hook`, hooks de
> raíz/reset de devpts, `StaticLink`, `DevCatalog`, snapshots y hooks cgroup2) y
> fallbacks neutrales vacíos (`sysfs/fallback.rs`, `devfs/catalog.rs`; el
> catálogo de test vive en `repos/services/src/vfs/state/test_support.rs`);
> `ProcIdentity`/`set_proc_identity`, `DevPtsConventions`, el catálogo Linux de
> devtmpfs y el parser/validación de `uevent`
> (`abi-linux/src/linux_views/sysfs/uevent.rs`) viven en `abi-linux`. Las secciones de procfs, devtmpfs, devpts, cgroup2 y
> sysfs de las subpáginas describen el detalle técnico de esos drivers y, cuando
> corresponde, el comportamiento que ahora implementa `abi-linux`.
> `kernel-fs` (paquete `kernel-fs`, repositorio `repos/fs`) suma 289 tests de
> host. `vfs::init` ya no monta ProcFs/SysFs/DevPtsFs/Cgroup2Fs (solo
> tmpfs/DevFs neutral).

Volver al [índice técnico](../tecnica.md).

## Subpáginas

| Página | Contenido |
|---|---|
| [`02-filesystems/01-tmpfs.md`](02-filesystems/01-tmpfs.md) | §1 tmpfs: nodos, opciones `mode=`/`size=`, metadatos, enlaces, `mknod` y xattrs. |
| [`02-filesystems/02-procfs-devtmpfs.md`](02-filesystems/02-procfs-devtmpfs.md) | §2 procfs (vista Linux movida a `abi-linux`) y §3 devtmpfs (nodos, symlinks dinámicos y registro de bloque). |
| [`02-filesystems/03-overlay.md`](02-filesystems/03-overlay.md) | §4 overlay: modelo, operaciones, copy-up, whiteouts y límites. |
| [`02-filesystems/04-ext4-vfat-btrfs.md`](02-filesystems/04-ext4-vfat-btrfs.md) | §5 ext4 RO/RW (sonda, adaptador, cachés, metadatos/xattrs/`mknod`) y §5.3 vfat FAT12/16/32, y §6 btrfs. |
| [`02-filesystems/05-9p.md`](02-filesystems/05-9p.md) | §7 9P2000.L read-write: modelo, operaciones y límites. |
| [`02-filesystems/06-devpts-procfs-credenciales.md`](02-filesystems/06-devpts-procfs-credenciales.md) | §7.1 devpts y §7.2 procfs: credenciales, login y OOM. |
| [`02-filesystems/07-cgroup2.md`](02-filesystems/07-cgroup2.md) | §8 cgroup2: atributos core, `cpu.*`, `memory.*`, `pids.*`, eventos y hooks. |
| [`02-filesystems/08-sysfs.md`](02-filesystems/08-sysfs.md) | §9 sysfs: árbol e inodos, atributos, escritura de `uevent`, consumidores e integración. |
| [`02-filesystems/09-escritorio.md`](02-filesystems/09-escritorio.md) | §10 extensiones de escritorio en procfs/sysfs (2026-12-19). |

## Orden de lectura

1. [`01-tmpfs.md`](02-filesystems/01-tmpfs.md): filesystem en RAM y contrato de
   metadatos, enlaces y xattrs que usan los demás drivers.
2. [`02-procfs-devtmpfs.md`](02-filesystems/02-procfs-devtmpfs.md) y
   [`03-overlay.md`](02-filesystems/03-overlay.md): vistas sintéticas básicas
   y composición de capas.
3. [`04-ext4-vfat-btrfs.md`](02-filesystems/04-ext4-vfat-btrfs.md) y
   [`05-9p.md`](02-filesystems/05-9p.md): filesystems on-disk y cliente 9P.
4. [`06-devpts-procfs-credenciales.md`](02-filesystems/06-devpts-procfs-credenciales.md),
   [`07-cgroup2.md`](02-filesystems/07-cgroup2.md) y
   [`08-sysfs.md`](02-filesystems/08-sysfs.md): vistas de soporte para login,
   systemd y udev.
5. [`09-escritorio.md`](02-filesystems/09-escritorio.md): extensiones de
   escritorio añadidas sobre procfs/sysfs.

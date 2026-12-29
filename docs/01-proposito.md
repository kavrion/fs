# Propósito y capa

Detalle canónico: [`tecnica/01-arquitectura-y-vfs.md`](tecnica/01-arquitectura-y-vfs.md) y
[`estructura.md`](estructura.md).

`kernel-fs` implementa la capa de ficheros neutral del kernel: objetos del VFS,
resolución de paths, tabla de montajes y drivers de filesystem. Es la base real
y testeable sobre la que `kernel` monta `/`, `/dev`, `/mnt` y `/overlay` (y el
perfil compat monta además las vistas Linux), y la que integra ext4 RO/RW de
`libs/ext4-ro`. Incluye tmpfs, `CpioFs`, ext4 RO/RW (metadatos, xattrs y
`mknod` persistentes vía `ext4-ro`), vfat FAT12/16/32 read-write con LFN
UTF-16LE, 9P2000.L, overlay, ISO9660, SquashFS, particiones y btrfs en sonda.
Las vistas Linux `/proc`, `/sys`, cgroup2, `/dev`, `/dev/pts` y `/dev/kmsg`
viven en `repos/abi-linux/src/linux_views/` y se instalan en los contenedores
neutrales con hooks; `kernel-fs` conserva fallbacks neutrales vacíos
(`sysfs/fallback.rs`, `devfs/catalog.rs`), el catálogo de dispositivos de test
vive en `repos/services/src/vfs/state/test_support.rs` y el catálogo/parser
Linux de devtmpfs y `uevent` viven en `repos/abi-linux/src/linux_views/`.

## Capa

Segunda capa de servicios. Depende de `kavrion-abi` (crate neutral
`kavrion_abi`: tipos, flags y errores semánticos sin ABI Linux), `kernel-core`
(`KernelError`/`KernelResult`, alias de `KvError`/`KvResult`, `SpinLock`) y de
la librería local `libs/ext4-ro` por path. No contiene `unsafe`.

## Dependencias

```text
kernel-fs -> kavrion-abi, kernel-core, ext4-ro (path ../../libs/ext4-ro)
```

Sin crates externos. `no_std` + `alloc` cuando no se compila en tests.

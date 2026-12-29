# Licencia y referencias

## Documentación

- [`README.md`](README.md): portal, propósito, estado y por dónde
  empezar.
- [`tecnica.md`](tecnica.md): índice breve de los dominios técnicos.
- [`tecnica/01-arquitectura-y-vfs.md`](tecnica/01-arquitectura-y-vfs.md):
  arquitectura, caché, CpioFs, paths y montajes.
- [`tecnica/02-filesystems.md`](tecnica/02-filesystems.md): tmpfs,
  contenedores/hooks de vistas (procfs/sysfs/devfs/devpts/cgroup2), ext4
  (persistencia de metadatos, xattrs y `mknod`), vfat FAT12/16/32, btrfs, 9p RW,
  overlay, ISO9660 y SquashFS; las vistas Linux completas y sus tests viven en
  `repos/abi-linux/src/linux_views/`.
- [`tecnica/03-errores-tests-limites.md`](tecnica/03-errores-tests-limites.md):
  errores, tests, limitaciones y próximos pasos.
- [`estructura.md`](estructura.md): árbol de `src/`, responsabilidades,
  tests y límites.

## License

Doble licencia: GPL-3.0-or-later o comercial Kavrion - X - Xscriptor. Copyright (C) 2026 Kavrion - X - Xscriptor <x@xscriptor.com>. See `../LICENSE`, `../LICENSE-GPL-3.0` and `../COMMERCIAL.md`.

## Workspace

Este repositorio forma parte del workspace del kernel Kavrion. Los crates entre
repos usan dependencias de path hermanas (`../kernel-*`); clona el workspace
completo para compilar.

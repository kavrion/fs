# Cómo probar

Detalle canónico: [`tecnica/03-errores-tests-limites.md`](tecnica/03-errores-tests-limites.md) §tests.

La suite de host suma **289 tests** en `kernel-fs`; los tests de las vistas
Linux (`/proc`, `/sys`, cgroup2, `/dev`, `/dev/pts`, `/dev/kmsg`, 130+) se
movieron a `repos/abi-linux/src/linux_views/` junto con su implementación, y
`kernel-fs` conserva contenedores/hooks y fallbacks neutrales vacíos (`sysfs/fallback.rs`, `devfs/catalog.rs`; catálogo de test en `repos/services/src/vfs/state/test_support.rs`).

```bash
cargo test -p kernel-fs --offline
cargo check -p kernel-fs --offline
```

# Cómo probar

Detalle canónico: [`tecnica/03-errores-tests-limites.md`](tecnica/03-errores-tests-limites.md) §tests.

La suite de host suma **280 tests** en `kernel-fs`; los tests de las vistas
Linux (`/proc`, `/sys`, cgroup2, `/dev`, `/dev/pts`, `/dev/kmsg`, 130+) se
movieron a `repos/abi-linux/src/linux_views/` junto con su implementación, y
`kernel-fs` conserva contenedores/hooks y fallbacks mínimos neutrales.

```bash
cargo test -p kernel-fs --offline
cargo check -p kernel-fs --offline
```

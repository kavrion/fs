# kernel-fs — devpts y credenciales/login en procfs

Parte de la [documentación técnica](../../tecnica.md) y del
[índice de filesystems](../02-filesystems.md).

## 7.1 devpts (`devpts.rs`)

`DevPtsFs` es la vista mínima de `devpts` sobre la capa PTY nativa del kernel
(`repos/services/src/pty.rs` intercepta `/dev/ptmx` y `/dev/pts/N` antes del
VFS). El contenedor neutral vive en `repos/fs/src/devpts.rs`; la vista Linux
(numeración, encoding y tests) está en
`repos/abi-linux/src/linux_views/devpts/`. El
árbol público es `/dev/pts` (directorio `0o755`), `ptmx` estático
(`S_IFCHR`, `5:2`, `0o666`) y los esclavos `N` (`S_IFCHR`, `136:N`, `0o620`)
creados al vuelo por la capa PTY. `SlaveMeta` guarda `mode`, `uid` y `gid`
mutables por número de esclavo; `read`/`write` sobre los nodos sintéticos
devuelven `ENXIO` y `create`/`mkdir`/`unlink`/`rmdir`/`truncate` devuelven
`EROFS`, mientras que `set_mode`/`set_owner` de esclavos se aceptan y
`reset_slave_metadata` restaura la metadata al liberar el par PTY. No hay
`statfs`/`sync` reales ni nodos de bloque.

## 7.2 procfs: credenciales, login y OOM

`/proc/<pid>/oom_score` y `/proc/<pid>/oom_score_adj` existen para el backend
real y el fallback: se leen como `0\n` y `oom_score_adj` acepta escrituras
entre -1000 y 1000 (el valor no se persiste todavía). Para el login serie se
añadieron tres nodos sintéticos que no dependen del snapshot `ProcProcess`:

- `/proc/<pid>/loginuid`: lectura `4294967295` (sin newline) si no está fijado;
  escritura decimal de un `u32`, `-1`/`4294967295` para limpiar y
  `truncate(0)` permitido; guarda el último PID escritor y otro PID lee el
  valor sin fijar. Es el contrato que necesita `pam_loginuid` (lee, hace
  `lseek(0)`, `ftruncate(0)` y escribe el uid).
- `/proc/<pid>/uid_map`: texto exacto del namespace inicial usado por
  `pam_loginuid` para detectar si está en un user namespace.
- `/proc/<pid>/limits`: cabecera Linux y 16 filas con los valores de
  `rlimit_for` (`Max open files 512`, `Max stack size 8388608`, CPU/core/etc a
  0, address/data/processes `unlimited`), leído por `pam_limits`.

`/proc/<pid>/status` incluye los cinco conjuntos de capabilities que necesita
`systemd` 262 (`pidref_get_capability()`): `CapInh`, `CapPrm`, `CapEff`,
`CapBnd` y `CapAmb`, en hex de 16 dígitos y sin `u64::MAX`. El fichero
`/proc/sys/net/ipv4/ping_group_range` (0644) forma parte de `proc_sys` y su
escritura actualiza el rango efectivo de sockets ping `SOCK_DGRAM`.

El montaje de `proc` ya no fuerza `RDONLY`; el resto de nodos rechazan la
escritura con `EROFS`.

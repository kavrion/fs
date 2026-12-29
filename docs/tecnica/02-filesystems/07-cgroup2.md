# kernel-fs — cgroup2

Parte de la [documentación técnica](../../tecnica.md) y del
[índice de filesystems](../02-filesystems.md).

## 8. cgroup2

La vista Linux (catálogo de atributos, estado, inodos, `Cgroup2Mount` y
`CgroupHandle`) vive en `repos/abi-linux/src/linux_views/cgroup2/`;
`repos/fs/src/cgroup2/` conserva el contenedor `Cgroup2Fs` y los hooks
neutrales de `hooks.rs`. Las secciones siguientes describen el comportamiento
de la vista Linux trasladada.

El driver `Cgroup2Fs` publica una jerarquía unificada de cgroup v2 en memoria.
`Cgroup2Mount` permite conservar un árbol con `root()`/`handle(path)` y
`CgroupHandle` expone `path()`, `ino()`, `lookup()`, `cpu_times()`,
`add_cpu_usage(ns)` y `add_cpu_time(usage_ns, user_ns, system_ns)`; los handles
sobreviven a `rmdir` y devuelven `NotFound` al tocar un nodo eliminado.

**Eventos.** `set_event_hook(hook)` instala `CgroupEventHook = fn(&CgroupEvent)`;
`CgroupEvent { path, ino, kind }` usa `CgroupEventKind::{Populated, Frozen,
Removed}` y el `path` relativo a la raíz (`/`, `/a/b`), con el mismo `ino`
sintético que el directorio. Los eventos se recogen bajo el lock del árbol y se
emiten después de soltarlo (el hook puede leer atributos o reentrar); `rmdir`
sigue el orden: desengancha del padre, emite `Removed` mientras el estado del
nodo aún existe, libera el nodo y después emite los `Populated` del padre.
`populated` es recursivo en nodos no raíz y la raíz conserva el valor histórico
2; una escritura duplicada no emite evento. `cgroup.threads` puebla el cgroup
sin contar en `pids.current` (que solo cuenta `cgroup.procs`), y `pids.events`
es estable (`max 0\n`).

**CPU.** `cpu.stat` informa `usage_usec`, `user_usec` y `system_usec` desde los
contadores del nodo (`CpuTimes`, saturantes) o, si `set_cpu_stat_hook` devuelve
`Some(CpuTimes)`, desde el hook sin lock; `cpu.max` usa `max <period>` con
periodo por defecto 100000 µs y acepta periodo 1000..=1 000 000; `cpu.weight`
acepta 1..=10 000 y por defecto es 100. Los límites se guardan pero no se
aplican (no hay scheduler ni contabilidad real).
Cada `mount` crea un árbol vacío con raíz en el inodo 1; `mkdir` y `rmdir`
crean y retiran nodos, y cada directorio expone los atributos estándar. Los
directorios nuevos heredan el modo de `mkdir` (`0755` por defecto), los
atributos `0644`; `set_owner`/`set_mode` guardan uid/gid/permisos por nodo y
por atributo (los atributos siguen al dueño del directorio hasta un `chown`
explícito), lo que permite la delegación de systemd (`cg_set_access`) y que el
gestor de usuario cree `init.scope` y escriba `cgroup.procs`. Los inodos de
atributo son sintéticos (`ATTR_INO_BASE + índice * 32 + atributo`). No hay
controladores reales: los límites se almacenan y se leen, pero no se aplican.

La implementación se divide en `repos/abi-linux/src/linux_views/cgroup2/`
(`mod.rs`, `attr.rs` con nombres, payloads y validación, `state.rs` con árbol y
estado por nodo e `inode.rs` con VFS y montaje) y, en este crate,
`repos/fs/src/cgroup2/{mod,hooks}.rs` (declaraciones y callbacks neutrales de
PID/CPU/eventos). Los tests de la vista Linux están en
`repos/abi-linux/src/linux_views/cgroup2/tests/`; `kernel-fs` conserva el
contenedor y los hooks.

### Atributos core

Se mantienen `cgroup.controllers`, `cgroup.subtree_control`, `cgroup.procs`,
`cgroup.threads`, `cgroup.events`, `cgroup.type`, `cgroup.max.depth`,
`cgroup.max.descendants`, `cgroup.stat`, `cgroup.kill`, `cgroup.freeze` y
`cgroup.pressure` con el comportamiento previo: `subtree_control` acepta
tokens `+controlador`/`-controlador`, `procs`/`threads` validan PIDs contra los
hooks, `freeze` acepta `0`/`1`, `kill` acepta `1` y los atributos de solo
lectura devuelven `EROFS`.

### Atributos cpu.*

| Archivo | Lectura | Escritura |
|---|---|---|
| `cpu.max` | `max 100000` por defecto | `max <period>` o `<quota> <period>`; periodo 1000..=1 000 000 µs; formato inválido `EINVAL` |
| `cpu.weight` | `100` por defecto | 1..=10 000; otro `EINVAL` |
| `cpu.stat` | `usage_usec`, `user_usec`, `system_usec` del nodo o del hook | `EROFS` |

Los valores son contadores de laboratorio (nanosegundos monótonos saturantes
convertidos a microsegundos); no hay scheduler ni cuota aplicada.

### Atributos memory.*


Todos los nodos exponen los mismos archivos; los valores siguen un modelo de
laboratorio sin contabilidad:

| Archivo | Lectura por defecto | Escritura |
|---|---|---|
| `memory.current` | `0` | `EROFS` |
| `memory.max` | `max` | `max` o dígitos decimales; se guarda por nodo |
| `memory.high` | `max` | `max` o dígitos decimales |
| `memory.low` | `0` | `max` o dígitos decimales |
| `memory.min` | `0` | `max` o dígitos decimales |
| `memory.peak` | `0` | Cualquier escritura no vacía resetea el pico; vacía `EINVAL` |
| `memory.swap.current` | `0` | `EROFS` |
| `memory.swap.max` | `max` | `max` o dígitos decimales |
| `memory.stat` | Claves estándar a `0` | `EROFS` |
| `memory.events` | `low/high/max/oom/oom_kill/oom_group_kill/sock_throttled` a `0` | `EROFS` |
| `memory.oom.group` | `0` | `0` o `1`; otro valor `EINVAL` |

`memory.stat` publica las claves habituales (`anon`, `file`, `kernel`, `sock`,
`shmem`, `pgscan`, `nr_free_cma`, ...) con valor `0`. `memory.events` usa
contadores a `0`. `memory.peak` no puede crecer porque `memory.current` es
siempre `0`; la escritura solo valida el reset, como en el kernel real, donde
cualquier cadena no vacía reinicia el pico para el descriptor que escribe.

Los límites se guardan como `u64`; el token `max` se representa con
`u64::MAX` y al leer se vuelve a imprimir como `max`. `memory.low` y
`memory.min` son protecciones (default `0`); `memory.max`/`high` y
`memory.swap.max` son límites (default `max`). No hay jerarquía de límites, OOM
ni reclaim: escribir un límite inferior al uso actual no dispara nada.

### Atributos pids.*

| Archivo | Lectura | Escritura |
|---|---|---|
| `pids.current` | PIDs registrados en el nodo (deduplicados) | `EROFS` |
| `pids.max` | `max` por defecto | `max` o dígitos decimales |
| `pids.events` | `max 0` | `EROFS` |
| `pids.peak` | Máximo histórico de PIDs registrados | `EROFS` |

El modelo de PIDs registra migraciones por nodo y filtra procesos muertos al leer:

- Una escritura en `cgroup.procs` valida cada PID (distinto de cero y aceptado
  por el hook `PidExists`) y lo migra al nodo destino: lo inserta ordenado y sin
  duplicados y lo retira de cualquier otro nodo. La escritura es atómica: si un
  PID falla, no se registra ninguno. `cgroup.threads` hace lo mismo con los TIDs
  en la lista de hilos.
- `cgroup.procs`/`cgroup.threads` de lectura listan las entradas del nodo
  filtrando las que el hook `PidExists` da por muertas (el kernel excluye
  zombis/muertos), de modo que systemd deja de ver "procesos restantes" falsos.
- `cgroup.events:populated` cuenta PIDs/hilos vivos del nodo y sus
  descendientes; cuando el proceso sale o queda zombi `populated` vuelve a `0` y
  systemd puede completar el stop de la unidad. `frozen` refleja `cgroup.freeze`.
- `pids.current` filtra PIDs vivos del propio nodo; `pids.peak` conserva el
  máximo histórico; `pids.events` publica `max 0\n`.
- `pids.max` se almacena pero no se aplica (`pids.current > pids.max` es
  posible vía migraciones).
- El hook `PidCgroupHook(pid, path)` avisa de cada migración para que `kernel`
  actualice `/proc/<pid>/cgroup` (`0::<ruta>`); las entradas sin escritura
  explícita heredan la ruta del `ppid` en `proc_backend`.

`cgroup.events:populated` es coherente con ese estado: en nodos no raíz vale
`1` si el nodo o algún descendiente tiene PIDs o hilos vivos y `0` en caso
contrario. Los cambios de `populated` y `frozen` avisan al hook
`CgroupEventHook` fuera del lock del árbol; la raíz conserva el valor histórico
de laboratorio `2` y no emite eventos de población.

### Errores y hooks

- Límites: `EINVAL` si el texto no es `max` ni una secuencia no vacía de
  dígitos decimales, si desborda `u64` o si `memory.oom.group` no es `0`/`1`.
- PIDs: `EINVAL` para `0`, texto no numérico o PID rechazado por el hook.
- Escrituras en atributos de solo lectura: `EROFS`.
- `lookup` de un atributo inexistente: `NotFound`; `mkdir` de un nombre de
  atributo: `AlreadyExists`; `rmdir` de un atributo: `ENOTDIR`; `rmdir` de un
  directorio con hijos: `ENOTEMPTY`.
- `set_process_hooks(current_pid, pid_exists)` y `clear_process_hooks()`
  gestionan el estado global. Sin hooks, toda entrada registrada se considera
  viva y cualquier PID distinto de cero es válido; con hooks, escritura y
  lectura exigen que `pid_exists` acepte el PID. `set_pid_cgroup_hook`/
  `clear_pid_cgroup_hook` notifican migraciones a `/proc/<pid>/cgroup`.
- `set_event_hook`/`clear_event_hook` (eventos `Populated`/`Frozen`/`Removed`)
  y `set_cpu_stat_hook`/`clear_cpu_stat_hook` (override de `cpu.stat`) son
  opcionales; sin hook de eventos no se notifica a inotify y sin hook de CPU se
  usan los contadores del nodo. `kernel` registra el hook de eventos al montar
  `cgroup2` y encola `IN_MODIFY` sobre `cgroup.events` (los `Removed` los emite
  el VFS con `rmdir`).

Los tests de host de la vista (`repos/abi-linux/src/linux_views/cgroup2/tests/`,
26 en total) cubren el inventario completo de atributos, lecturas por defecto,
escrituras válidas e inválidas, aislamiento de límites por nodo,
`EINVAL`/`EROFS`, PIDs y hilos deduplicados sin hooks, `populated` recursivo y filtrado de vivos, migración de PIDs, ownership/delegación,
transiciones `populated`/`frozen` con hook sin locks, orden de `rmdir`
(`Removed` antes de soltar el estado, `Populated` del padre después), `pids.events`
estable, `cpu.stat`/`cpu.max`/`cpu.weight`, contadores `CgroupHandle` saturantes
y override por `CpuStatHook`.

# kernel-fs — overlay

Parte de la [documentación técnica](../../tecnica.md) y del
[índice de filesystems](../02-filesystems.md).

## 4. overlay

`OverlayFs::new(lower, upper, work)` recibe tres `InodeRef` ya resueltos y
valida que los tres sean directorios (`ENOTDIR`). `FileSystem::mount` devuelve
la raíz del overlay; con `MountFlags::RDONLY` no consulta ni escribe en upper y
toda mutación devuelve `EROFS`. El workdir se conserva en el driver pero no se
usa todavía: no hay copy-up transaccional ni recuperación tras corte.

### Modelo

Cada `OverlayInode` guarda:

- `upper: SpinLock<Option<InodeRef>>` y `lower: Option<InodeRef>`;
- el nombre y un `Option<Arc<OverlayDir>>` hacia el directorio padre;
- para directorios, un `OverlayDir` con su propio upper, el padre y el inodo
  sintético, de modo que el copy-up pueda crear la cadena de directorios upper
  que falte sin referencias cíclicas.

`ino` es sintético: el de upper si existe; si solo existe en lower,
`lower.ino() ^ LOWER_INO_FLAG` (bit 63) para no colisionar con los inodos de
upper. Los getters `mode`, `uid`, `gid`, `nlink`, `atime`, `mtime` y `ctime`
delegan en upper si existe y, si no, en lower, de modo que `stat`/`statx`
reflejan los metadatos efectivos. El copy-up copia `atime`/`mtime`; `ctime` lo
genera la operación en upper. La implementación no usa `unsafe`.

### Operaciones

| Operación | Semántica |
|---|---|
| `lookup` | Comprueba primero el whiteout `.wh.<name>` en upper; si existe, `ENOENT` aunque hubiera entrada upper. Después busca en upper y cae a lower. Las entradas upper `.wh.*` nunca son visibles. |
| `readdir` | Fusiona upper (sin `.wh.*`) y lower (sin las entradas ocultas por whiteout o por una entrada upper), añade `.`/`..` y ordena por nombre con `BTreeMap`. |
| `read` | Upper si existe; si no, lower. Directorio devuelve `EISDIR`. |
| `write`/`truncate` | Solo ficheros regulares. Si el fichero solo está en lower, crea la entrada en upper, copia los datos por bloques de 512 bytes y aplica la escritura/truncado. |
| `symlink` | Crea el enlace en upper (copy-up de la cadena de padres); si había un whiteout lo retira y, si la creación falla, lo restaura. El target se valida como en tmpfs. |
| `hard_link` | Materializa el target con `materialize_upper` (copy-up si solo existe en lower), exige el mismo backing (`cache_id`) y crea el enlace en el directorio upper. Rechaza directorios con `EPERM`; retira el whiteout del nombre nuevo y lo restaura si el enlace falla. Los alias lower que nunca se copiaron no quedan unificados. |
| `materialize_upper` | Devuelve el inodo upper si existe; si no, copia el lower (datos, symlink, modo, owner, tiempos y xattrs) y lo cachea. Es la pieza que usan `hard_link`, `put_child` y `set_parent`. |
| `take_child` | Retira un nombre del upper sin tocar `nlink` (rename). Si el fichero solo está en lower, lo copia primero; si también existe en lower, deja un whiteout del nombre anterior. Los directorios devuelven `EXDEV`; un fallo al crear el whiteout restaura el nombre. |
| `put_child` | Inserta un inodo existente bajo un nombre sin tocar `nlink`. Materializa el origen si es un overlay lower-only, exige el mismo `cache_id`, retira el whiteout del destino y lo restaura si la inserción falla. |
| `set_parent` | Actualiza el padre cacheado del inodo upper; un inodo solo-lower es no-op. |
| `create`/`mkdir` | Escriben en upper; si existe una entrada lower visible devuelven `EEXIST`; si había un whiteout lo retiran antes de crear. Crear dentro de un directorio solo-lower copia primero el directorio (y sus padres) a upper con el modo y permisos del lower. |
| `set_mode`/`set_owner`/`set_times` | Hacen copy-up del fichero, symlink o cadena de directorios y aplican el cambio en upper; `UTIME_OMIT` conserva el tiempo del lower. |
| `get_xattr`/`list_xattrs` | Leen el backing efectivo: upper si ya está materializado, lower en caso contrario. |
| `set_xattr`/`remove_xattr` | Fuerzan copy-up del inodo y aplican el cambio en upper. Los ficheros y symlinks copian todos sus xattrs lower en el copy-up; los directorios suben con `ensure_upper` (modo, owner y tiempos) sin copiar sus xattrs. |
| `unlink` | Si hay entrada upper, la borra; si además existe en lower, crea `.wh.<name>`. Si solo existe en lower, crea el whiteout. Directorios devuelven `EISDIR`. |
| `rmdir` | Exige un directorio vacío en la vista fusionada; elimina la entrada upper (incluidos sus whiteouts internos) y crea `.wh.<name>` si queda una copia lower. |

Errores principales: `EROFS` sin upper escribible, `ENOTDIR`, `EISDIR`,
`ENOTEMPTY`, `EEXIST`, `ENOENT`, `ENAMETOOLONG` (nombres que no caben en un
whiteout), `EPERM` (hard link a directorio), `EXDEV` (rename de directorio o
cruce de `cache_id`) y `EOPNOTSUPP` si el backing no implementa xattrs.

### Límites

- Sin ACLs, `security.capability`, opaque dirs, `redirect_dir`, `index`,
  `metacopy` ni workdir real. El copy-up de ficheros y symlinks preserva datos,
  modo, owner, `atime`/`mtime` y xattrs; `ensure_upper` copia modo, owner y
  tiempos de los directorios lower, pero no sus xattrs.
- El rename de directorios devuelve `EXDEV`: haría falta metadata
  redirect/opaque para no corromper las capas. El rename de ficheros sí está
  soportado y deja whiteout del nombre anterior cuando el origen existía en
  lower.
- Un hard link a un target solo-lower lo materializa primero en upper. Los
  alias lower que nunca se copiaron no se unifican: cada nombre mantiene su
  inodo lower hasta que se copia.
- `ensure_upper` crea la cadena de padres en upper con el modo, owner y
  `atime`/`mtime` del lower, pero no copia el contenido del directorio ni sus
  xattrs: los hijos siguen leyéndose de lower hasta que se copian.
- El prefijo `.wh.` está reservado en upper: `create`/`mkdir`/`symlink`/
  `hard_link`/`put_child`/`unlink`/`rmdir` lo rechazan con `EINVAL`. Una entrada
  lower llamada `.wh.*` queda oculta si upper tiene el whiteout correspondiente.
- Sin semántica completa de ficheros abiertos y desenlazados; el kernel corta
  las rutas nuevas sobre un montaje `RDONLY` con `EROFS`.
- Sin page cache: cada lectura de lower va al inodo subyacente.
- La implementación se reparte en `overlay.rs` (~767 líneas) y los módulos
  `overlay/copy.rs`, `overlay/links.rs` y `overlay/xattr.rs`; los tests viven en
  `overlay/tests.rs`.

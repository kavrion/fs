# kernel-fs — sysfs

Parte de la [documentación técnica](../../tecnica.md) y del
[índice de filesystems](../02-filesystems.md).

## 9. sysfs

La implementación Linux de esta vista (`SysFs`, catálogo, nodos, atributos,
symlinks y tests) vive en `repos/abi-linux/src/linux_views/sysfs/`;
`repos/fs/src/sysfs/` conserva el contenedor, los hooks neutrales, una raíz de
fallback vacía de solo lectura (`fallback.rs`) y `uevent.rs` con solo
`Uevent`/`UeventAction`/hook `emit`; el parser/validación de escrituras
`uevent` vive en `repos/abi-linux/src/linux_views/sysfs/uevent.rs`. Las
secciones siguientes describen el comportamiento de la vista Linux.

`SysFs` publica un modelo de dispositivos sintético para el laboratorio de
systemd/udev. El árbol se deriva de
`repos/abi-linux/src/linux_views/sysfs/catalog.rs`, del registro vivo de devtmpfs
para bloque y de los hooks `set_input_devices_hook`/`set_net_devices_hook` para
input y net (con fallback de laboratorio): un nombre registrado con
`register_block_device` cambia el `major:minor` y el tamaño que sysfs publica
sin remontar, y el registro de evdev/interfaces se refleja en cada
`lookup`/`readdir`. No hay modelo de buses ni hotplug físico; el único atributo
escribible es `uevent`, que valida la acción y llama al hook de re-emisión del
kernel.

### Árbol e inodos

```text
/sys
├── bus/virtio
├── class/{tty,block,net,input,tpm,drm}/<device> -> ../../devices/virtual/<class>/<device>
├── dev
│   ├── char/<major:minor>   -> ../../devices/virtual/<class>/<device>
│   └── block/<major:minor>  -> ../../devices/virtual/block/<device>
├── devices/virtual/{tty,block,net,input,tpm,drm}/<device>/{dev,uevent,subsystem,...}
│   └── drm/<device>/device/{subsystem,uevent,vendor,device,revision,subsystem_vendor,subsystem_device}
└── fs/cgroup
```

Los directorios canónicos son los de `/sys/devices/virtual/<class>/<device>` y
son los dueños de los inodos de atributos. `/sys/class/<class>/<device>` es un
symlink con payload relativo `../../devices/virtual/<class>/<device>`, igual que
en Linux. Esto hace que libudev pueda canonicalizar la enumeración de
`/sys/class` y el `DEVPATH` del replay netlink a la misma ruta
`/sys/devices/virtual/...`, y evita que `sd_device_get_parent()` acepte
`/sys/class/<class>` como si fuera un dispositivo padre. En el modelo virtual,
`/sys/devices/virtual/<class>` no tiene `uevent`, así que el walk de padres
termina en `ENOENT` como en Linux; un `tty` virtual no publica `device` ni
`driver` y la regla de udev que degrada `SYSTEMD_READY` solo se aplica si
`DRIVERS=="serial8250"`.

Cada clase reserva un rango de inodos por dispositivo: ocho posiciones para
tty/block/input/tpm/drm (directorio, `dev`, `uevent`, `subsystem`, `size`,
`ifindex`, `type` y `address`; `size` se publica en todos los block y queda
visible a través del symlink de clase) y dieciséis para `net`, que publica
catorce atributos (`uevent`, `subsystem`, `iflink`, `ifindex`, `type`,
`address`, `addr_len`, `addr_assign_type`, `dev_id`, `flags`, `mtu`,
`operstate`, `carrier` y `speed`). Input reserva además 64 inodos por nodo en
1024..1535 para `capabilities/` (ocho bitmaps) e `id/` (cuatro enteros), y los
nodos DRM añaden un directorio padre `device/` con inodos propios desde 1536
(paso 64 por dispositivo); `/sys/bus`/`/sys/bus/virtio` usan 22 y 23. Los symlinks de clase usan un rango
propio en 2048..2367 (`CLASS_LINK_INO_BASE = 2048`, paso 64 por clase) y los
enlaces `/sys/dev` su rango desde 4096 (`DEV_LINK_INO_BASE`, paso 128 por
clase). `/sys/dev`, `/sys/dev/char`, `/sys/dev/block` usan 15, 16 y 17. El test
de inodos recorre el árbol completo y verifica que ningún inodo se repite y que
cada symlink tiene un inodo distinto del directorio canónico al que apunta.

`/sys/dev` es el mapa inverso que libudev usa en
`sd_device_new_from_devnum()`: dado `stat("/dev/ttyS0")` (`4:64`), abre
`/sys/dev/char/4:64`, sigue el enlace y obtiene
`/sys/devices/virtual/tty/ttyS0`. El destino es relativo
(`../../devices/...`), como en Linux, para que el enlace siga siendo válido
cuando el VFS camina un montaje o un chroot cuyo root lógico no es `/`. Sin
`/sys/dev`, `udevadm info /dev/ttyS0` y cualquier consumidor que parta del
`st_rdev` fallan con `ENOENT` aunque existan `/dev/ttyS0` y la vista de clase.

Los enlaces `subsystem`, `/sys/dev/*` y `/sys/class/*` son inodos
`S_IFLNK | 0777` cuyo payload genera `Node::read`; el `readlink` genérico del
VFS los resuelve con `size()` y una lectura. Los atributos de solo lectura son
ficheros regulares `0444` y `uevent` es `0644`.

### Contrato de atributos

| Clase | Atributos | Contenido |
|---|---|---|
| tty | `dev`, `uevent`, `subsystem` | `4:64\n`; `MAJOR=4\nMINOR=64\nDEVNAME=ttyS0\n`; enlace a `/sys/class/tty` |
| block | `dev`, `uevent`, `subsystem`, `size` | `dev`/`uevent` con el par vivo; `size` en sectores de 512 bytes |
| net | `uevent`, `subsystem`, `ifindex`, `iflink`, `type`, `addr_len`, `addr_assign_type`, `dev_id`, `flags`, `mtu`, `address`, `operstate`, `carrier`, `speed` (opcional) | sin `dev`; `flags` en hex (`0x...`), `speed` solo si el enlace la reporta; `lo` (ifindex 1, tipo 772, MTU 65536, flags `0x49`, operstate `unknown`, sin `speed`) y `eth0` (ifindex 2, tipo 1, MTU 1500, flags `0x43`, operstate `up`, `speed=10000`); `uevent` con `INTERFACE=<nombre>\nIFINDEX=<n>\n` |
| input | `dev`, `uevent`, `subsystem`, `name`, `phys`, `uniq`, `properties`, `capabilities/{ev,key,rel,abs,msc,sw,led,snd}`, `id/{bustype,vendor,product,version}` | `event0..eventN` (major 13, minor `64+N`), bitmaps de 64 bits (key de 12 palabras, orden Linux de mayor a menor), ids en hex de 4 dígitos, `NAME="<name>"` en `uevent` |
| tpm | `dev`, `uevent`, `subsystem`, `tpm_version_major` | `10:224\n`; `MAJOR=10\nMINOR=224\nDEVNAME=tpm0\n`; `2\n`; enlace a `/sys/class/tpm` |
| drm | `dev`, `uevent`, `subsystem`, `device/` | `card0` (`226:0`) y `renderD128` (`226:128`); el padre `device/` expone `subsystem` -> `../../../../../bus/virtio` (basename `virtio`), `uevent` `PCI_SLOT_NAME=0000:00:01.0\n`, `vendor=0x1af4\n`, `device=0x1050\n`, `revision=0x01\n`, `subsystem_vendor=0x1af4\n` y `subsystem_device=0x0001\n` |

En el modelo actual la clase `tpm` publica `tpm0` con `dev=10:224`,
`uevent` canónico, `subsystem` y `tpm_version_major=2` de solo lectura, más el
symlink `/sys/dev/char/10:224` y `/sys/devices/virtual/tpm/tpm0`. El nodo
`/dev/tpm0` solo aparece cuando `kernel` llama a
`DevFs::register_tpm_device` tras un probe TPM2 correcto. La clase `net`
consulta `NetDevicesHook` en cada operación:
`repos/abi-linux/src/dispatch/net/netlink/uevent.rs` registra
`sysfs_net_devices()`, que traduce el snapshot de
`kernel_net::netlink::route_snapshot()` (MAC real, MTU, flags, `operstate`,
tipo ARPHRD y `speed` para interfaces no loopback) a `NetDeviceInfo`; sin hook
se usa el fallback `lo`/`eth0`. La clase `input` consulta el
`InputDevicesHook` que registra `repos/services/src/input.rs` al inicializar el
driver (hasta ocho nodos `event0..event7` con la información real de
`InputInfo`);
sin hook se publica el fallback de laboratorio `event0` (teclado) y `event1`
(puntero). El snapshot `NETLINK_KOBJECT_UEVENT` del kernel incluye las
interfaces y los evdev registrados con `INTERFACE`/`IFINDEX` y
`MAJOR`/`MINOR`/`DEVNAME`. La clase `tty` publica los cinco nodos del replay de
`repos/abi-linux/src/dispatch/net/netlink/uevent.rs`: `console` (5:1), `ptmx` (5:2), `tty` (5:0),
`tty1` (4:1) y `ttyS0` (4:64); `tty0` no se publica en sysfs (solo existe como
alias en devtmpfs). Para cada uno, el `DEVPATH` del replay
`/devices/virtual/tty/<name>` coincide con el directorio canónico
`/sys/devices/virtual/tty/<name>`, su symlink `/sys/class/tty/<name>` resuelve
al mismo inodo y `/sys/dev/char/MAJOR:MINOR` apunta también allí. `ttyS0`
publica `dev=4:64`, `uevent` con `MAJOR=4`, `MINOR=64` y `DEVNAME=ttyS0`, y
`subsystem` enlazando a `/sys/class/tty`; `device` y `driver` devuelven `ENOENT`
de forma deliberada, igual que en un tty virtual de Linux. `udevadm info -a
/sys/class/tty/ttyS0` resuelve el conjunto completo. La clase `drm` publica
`card0` y `renderD128`; cada uno añade un directorio sintético `device/` que
modela su función virtio-pci padre, con `subsystem` enlazado relativamente a
`/sys/bus/virtio`, `uevent` con `PCI_SLOT_NAME=0000:00:01.0` y los atributos
`vendor`, `device`, `revision`, `subsystem_vendor` y `subsystem_device` que lee
libdrm en `drmGetDevice2()`/`drmParsePciDeviceInfo()`. `<device>` cuelga de
`/sys/dev/char/226:{0,128}/device` y de `/sys/class/drm/<device>/device`,
resolviendo al mismo nodo que `/sys/devices/virtual/drm/<device>/device`.

### Escritura de `uevent` y hook de re-emisión

`uevent` es un atributo regular `0644`. En la vista Linux,
`SysNode::write` valida el buffer con el parser de
`repos/abi-linux/src/linux_views/sysfs/uevent.rs` como lo hace
`kobject_synth_uevent()`:

- acepta una acción exacta en minúsculas: `add`, `remove`, `change`, `move`,
  `online`, `offline`, `bind` o `unbind`;
- admite un único `\n` o `\0` final; rechaza NUL embebidos, caracteres de
  control, texto no UTF-8 y acciones desconocidas con `EINVAL`;
- si hay espacio tras la acción, exige un UUID `8-4-4-4-12` hexadecimal y, si
  continúa, argumentos `KEY=VALUE` con bytes alfanuméricos o `_ - . :`;
- una escritura válida devuelve `data.len()` sin modificar el contenido legible
  de `uevent`; `truncate` se acepta como no-op en `uevent` (kernfs ignora
  `O_TRUNC` en ficheros de control), mientras el resto de atributos devuelven
  `EROFS` en `write` y `truncate`.

Tras validar, la vista Linux construye un `Uevent` (el modelo neutral de
`kernel_fs::sysfs::uevent`) y llama al hook global `emit` si está registrado:

```rust
pub struct Uevent<'a> {
    pub action: UeventAction,
    pub devpath: &'a str,       // "/devices/virtual/tty/ttyS0"
    pub subsystem: &'a str,     // "tty"
    pub devname: &'a str,       // "ttyS0" o "input/event0"
    pub major: Option<u32>,
    pub minor: Option<u32>,
    pub ifindex: Option<u32>,   // Some(n) en net; el kernel emite IFINDEX
    pub uuid: Option<&'a str>,
}

pub type UeventHook = fn(&Uevent<'_>);
pub fn set_uevent_hook(hook: UeventHook);
pub fn clear_uevent_hook();
```

El hook es un puntero a función sin capturas, protegido por un `SpinLock`; se
copia fuera del lock antes de invocarlo. Sin hook, la escritura sigue
devolviendo éxito y no emite nada. En `repos/fs/src/sysfs/uevent.rs` solo
quedan `Uevent`/`UeventAction`/`UeventHook`/`set_uevent_hook`/`clear_uevent_hook`/`emit`.
La personalidad Linux registra el parser y el hook en
`repos/abi-linux/src/dispatch/net/netlink/uevent.rs::install_hooks()` con
`kernel_fs::sysfs::set_uevent_hook(on_sysfs_uevent)` (invocado desde
`netlink::install()`/`abi_linux::dispatch::install_kernel_hooks()` y de forma
perezosa al crear el primer socket `KOBJECT_UEVENT`); el callback formatea
`ACTION`/`DEVPATH`/`SUBSYSTEM`/`DEVNAME`/`MAJOR`/`MINOR`/`SYNTH_UUID`/`SEQNUM`
y llama a `kernel_net::netlink::broadcast_uevent` (grupo kernel 1) sin bloquear
ni reentrar en sysfs; en interfaces de red el payload sintético incluye
`INTERFACE` e `IFINDEX` (necesario para `net_driver`/`net_id` de udev). El
coldplug sigue apoyándose además en el replay del inventario al enlazar el
socket kernel.

### Consumidores: systemd 262, udev y `path_is_mount_point`

systemd crea unidades `.device` a partir de dos fuentes:

1. la enumeración de `/sys` y de la base de udev al arrancar;
2. los eventos `NETLINK_KOBJECT_UEVENT` (`ACTION=add`, `DEVPATH=...`).

El kernel reproduce el inventario actual cuando un socket se enlaza al grupo
kernel 1 (`repos/abi-linux/src/dispatch/net/netlink/uevent.rs`), con `DEVPATH` de la forma
`/devices/virtual/<class>/<name>`. Con los symlinks de clase, la enumeración de
`/sys/class/<class>/<name>` resuelve a la misma ruta canónica, de modo que
systemd no ve dos syspaths para el mismo dispositivo.

Al abrir un dispositivo por syspath, libsystemd exige:

- que `DEVPATH` esté bajo `/sys` y que, bajo `/sys/devices/`, exista `uevent`;
- que `fstatfs` del descriptor sea `SYSFS_MAGIC` (salvo
  `SYSTEMD_DEVICE_VERIFY_SYSFS=0`);
- que `uevent` contenga `MAJOR`, `MINOR` y `DEVNAME`;
- que `subsystem` sea un enlace cuyo último componente sea la clase.

Estas cuatro condiciones se cumplen con el árbol actual más `/sys/dev` y
`/sys/class`. La carga de `uevent` es de lectura; `udevadm trigger` y
`sd_device_trigger_with_uuid()` escriben en cambio `add <uuid>` o `change` y
ahora reciben éxito.

`udev_available()` en systemd 262 comprueba
`path_is_read_only_fs("/sys/") <= 0`. El kernel ya monta sysfs respetando los
flags del llamante (sin forzar `RDONLY`), de modo que `fstatfs("/sys")` no
publica `ST_RDONLY`, `.device` deja de ser `unsupported` y
`ConditionPathIsReadWrite=/sys` de `systemd-udevd-kernel.socket` se cumple.
`path_is_mount_point("/sys")` no depende de ningún nodo extra de sysfs: usa
`statx(..., STATX_ATTR_MOUNT_ROOT)` y el kernel ya anuncia y marca
`STATX_ATTR_MOUNT_ROOT` para el objetivo de cada montaje
(`apply_statx_mount` en `repos/abi-linux/src/dispatch/fs/meta.rs`). Esa parte
está fuera de `kernel-fs`; los tests host de sysfs verifican el árbol, la resolución de
symlinks y la escritura de `uevent` a través de un montaje VFS RW.

### Integración en kernel (fuera de kernel-fs)

Con `/sys` en read-write, los symlinks de clase y `uevent` escribible, la
integración con systemd/udev ya está en `repos/services`, `repos/abi-linux` y
`repos/net`:

- **Grupo netlink 2 y unicast:** `repos/net/src/netlink/` acepta grupos 1/2/3,
  envíos usuario-usuario unicast/multicast y membresía `SOL_NETLINK`; la uAPI y
  los handlers Linux están en `repos/abi-linux/src/dispatch/net/netlink/`, y
  udevd/manager y workers intercambian eventos por unicast y grupo 2.
- **Credenciales SCM:** `recvmsg` de netlink entrega `SCM_CREDENTIALS` con
  `SO_PASSCRED` y el kernel envía `0/0/0` para sus uevent.
- **Hook de re-emisión:** `repos/abi-linux/src/dispatch/net/netlink/uevent.rs`
  registra `on_sysfs_uevent` y difunde las escrituras sintéticas de
  `/sys/.../uevent` al grupo kernel 1; el replay al enlazar el socket cubre el
  coldplug.
- **Login y servicios:** la API nueva de montaje, `prctl(PR_CAP_AMBIENT, ...)`,
  `clone3` y el acceso a `/dev/ttyS0` están implementados; F6 alcanza
  `Multi-User System` y el login serie es verde en release KVM.

El antiguo desajuste del monitor de udev ya está resuelto en la vista Linux:
`format_mountinfo` (`repos/abi-linux/src/linux_views/proc/text.rs`) publica como primer campo
`MountPoint::id()`, el mismo valor que `statx(STATX_MNT_ID)`/`statx(
STATX_MNT_ID_UNIQUE)` y `fdinfo`; los padres apuntan al montaje visible que
cubre cada entrada y los montajes ocultos por el `chroot` o por
`mount_table`/`mount_table_try` no aparecen. `dev_is_devtmpfs()` compara el ID
de `statx("/dev")` con el primer campo de `/proc/self/mountinfo` y ahora
coincide también después de remontar `/mnt`. Los tests host de
`repos/abi-linux/src/linux_views/proc/tests.rs` comparan el primer campo de
`mountinfo` con el lookup de montaje que usa `statx`
(`covering_mount`/`mount_id_for_path`) para el mismo path en `/`, `/dev`,
`/sys` y `/sys/fs/cgroup`, incluido el caso de `chroot`.

`repos/tests/docs/matriz-y-variables.md` §Variables de los smokes mantiene la
lista de verificación en QEMU; la ejecución y sus resultados se documentan en
`repos/tests`.

### Verificación

Host:

```bash
cargo test -p kernel-fs --offline
cargo test -p abi-linux --offline
cargo clippy -p kernel-fs --all-targets --offline -- -D warnings
cargo fmt --check
```

Los tests de `sysfs` en `repos/abi-linux/src/linux_views/sysfs/` (22 en
`tests.rs`, 4 en `uevent_tests.rs`, 2 en `replay_tests.rs`, 2 en
`tpm_tests.rs`, 4 en `input_tests.rs`, 3 en `net_tests.rs` + 2 unitarios de los
modelos, 39 en total) cubren el árbol, los
atributos, los symlinks de clase y `/sys/dev/{char,block}`, el catálogo
dinámico de input (`event0..event2`, capacidades reales, `id/*`, uevent por
dispositivo, tope de ocho nodos, hook vacío que retira nodos/enlaces y
restauración del fallback), el catálogo dinámico de net (atributos estándar,
`speed` opcional, hook vacío y fallback), los cinco tty del replay, `tpm0`,
`card0`/`renderD128` con el padre virtio `device/`, la escritura de `uevent` con
acciones/UUID/argumentos válidos e inválidos, el hook y su ausencia, el evento
canónico al escribir por `/sys/class/tty/ttyS0/uevent`, `truncate`, `EROFS` en
nodos que no deben escribirse, la unicidad de inodos y la escritura VFS en
montaje RW.

QEMU, en orden (sólo el operador del smoke):

1. Comprobar que arrancan `systemd-udevd-kernel.socket` y
   `systemd-udevd.service` y que `systemctl status dev-ttyS0.device` no dice
   `unsupported`.
2. `udevadm info -a /sys/class/tty/ttyS0` y `udevadm info /dev/ttyS0`: el
   segundo ejercita `/sys/dev/char/4:64`, el symlink de clase y
   `SYSFS_MAGIC`; `udevadm trigger --type=all --action=add` no debe devolver
   `EROFS`.
3. Tras el soporte de grupo 2, `SCM_CREDENTIALS` y los envíos unicast,
   `udevadm monitor` debe mostrar el `add` de `ttyS0`;
   `systemctl show -p ActiveState dev-ttyS0.device` debe pasar a `active` y el
   job de `serial-getty@ttyS0.service` debe usar los bloqueos de login descritos
   arriba.
4. Buscar en el log `[UNSUPP]`/`Starting of /dev/ttyS0 unsupported` y
   `ConditionPathIsReadWrite=/sys failed`; no deben aparecer.

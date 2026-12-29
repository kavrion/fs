# kernel-fs — extensiones de escritorio

Parte de la [documentación técnica](../../tecnica.md) y del
[índice de filesystems](../02-filesystems.md).

## 10. Extensiones de escritorio en procfs/sysfs (2026-12-19)

La vista Linux y sus tests viven en
`repos/abi-linux/src/linux_views/{proc,sysfs}/` (incluidos `desktop_tests.rs`);
los contratos neutrales de hooks permanecen en `repos/fs/src/sysfs/`.

- **procfs:** `ProcBackend` añade con valores por defecto `check_process_access`,
  `proc_stat`, `cpuinfo`, `proc_net(name)`, `environ`, `auxv`, `smaps`, `io`,
  `sched`, `thread_ids`, `comm`/`set_comm`, `thread_count` y `read_memory`.
  El árbol suma `/proc/net`, `/proc/<pid>/{comm,statm,environ,auxv,smaps,io,
  sched,mem,task}`, `/proc/<pid>/task/<tid>/*` (tabla `COMM_NAMES` global para
  `comm` cuando el backend no la aporta) y `/proc/sys` pasa a tablas
  (`DIRS`/`FILES`) con knobs numéricos y `core_pattern`.
- **sysfs:** hooks nuevos `set_drm_connectors_hook`/`set_vt_active_hook` con
  tipos `DrmConnectorInfo` y `VtActiveHook` (thread-local en tests de la
  vista). `Class` crece con siete clases sin `dev` (sound, backlight,
  power_supply, thermal, hwmon, leds, rfkill), `Class::Input` admite 32
  nodos y `Class::Drm` añade conectores dinámicos con `status/modes/edid/
  enabled/dpms/uevent`. El árbol incorpora `firmware/efi`, `module`,
  `bus/pci/*`, `bus/usb/*` y `devices/system/cpu/*`; los rangos de inodos
  anidados se reubicaron (subárboles input en 16384, padres DRM en 24576)
  para dejar espacio a 32 entradas y conectores.

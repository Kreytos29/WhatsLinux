# WhatsLinux

WhatsApp Web en una ventana propia y ligera para Linux, hecha en Rust con
[wry](https://github.com/tauri-apps/wry) sobre WebKitGTK.

- Icono en la bandeja con aviso de mensajes sin leer; al cerrar la ventana sigue funcionando escondida.
- Notificaciones nativas del escritorio: al tocarlas se abre el chat.
- La sesión se guarda (el QR se escanea una sola vez). Los enlaces se abren en tu navegador y las
  descargas van a `~/Descargas`.
- Una sola instancia: abrirla otra vez muestra la ventana existente. `whatslinux --alternar` la muestra o esconde.

## Optimización

Medido con sesión iniciada (RAM real/PSS de todos los procesos):

| | RAM | CPU escondida |
|---|---|---|
| WhatsApp en un navegador (pestaña sola) | ~1–1,6 GB | variable |
| **WhatsLinux** | **~900 MB** | **~3 %** |

- **Modo ahorro** con la ventana escondida: agrupa los temporizadores de la página a un despertar por
  segundo (como hacen los navegadores con las pestañas de fondo) y pausa el audio que WhatsApp deja abierto.
- Presión de memoria de WebKit, compilador FTL de JavaScript apagado, sin WebRTC ni WebGL, sin caché de páginas.
- Reciclaje automático: si pasa mucho tiempo escondida y la memoria crece, recarga la página por dentro.
- Cuota de almacenamiento ampliada: el historial de WhatsApp puede pasar de 1 GB y con la cuota por
  defecto de WebKit da «error en la base de datos».

`vendor/wry` es wry 0.58.2 con dos cambios (busca `[WhatsLinux]`): presión de memoria y cuota de almacenamiento.

## Instalar

Requisitos (Arch): `rust webkit2gtk-4.1 gtk3 libayatana-appindicator gst-plugins-good gst-libav`

```bash
./instalar.sh               # compila e instala en ~/.local/bin con su lanzador
./instalar.sh --autoinicio  # además, arranca escondida al iniciar sesión
```

Variables opcionales: `WL_MEM_LIMIT_MB` (800), `WL_RECICLAR_MB` (1200), `WL_AHORRO=0` (desactiva el modo ahorro).

No tiene llamadas: están desactivadas para ahorrar recursos.

## Licencia

MIT. `vendor/wry` conserva su licencia original (MIT/Apache-2.0).

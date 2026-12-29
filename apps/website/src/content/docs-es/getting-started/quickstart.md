---
title: Instala Noura y crea tu primer espacio de trabajo
navLabel: Instalar y empezar
description: Descarga Noura para macOS, Windows o Linux, abre una carpeta como espacio de trabajo y escribe tu primera nota.
tab: getting-started
group: Empieza aquí
order: 3
contentType: Tutorial
---

Instala Noura, elige cualquier carpeta en tu ordenador y empieza a escribir en Markdown de inmediato. No necesitas cuenta ni conexión a internet para trabajar en local.

> [!NOTE] Noura está en una versión alfa temprana. Haz copias de seguridad periódicas de tus carpetas de trabajo importantes.

## Descargar e instalar

Descarga el instalador para tu sistema operativo. Cada enlace apunta a la versión más reciente y las compilaciones anteriores están en la [página de lanzamientos](https://github.com/lobbystack/noura/releases).

| Plataforma | Detalles | Instalador |
| --- | --- | --- |
| macOS | Apple silicon e Intel | [Noura-macOS.dmg](https://github.com/lobbystack/noura/releases/latest/download/Noura-macOS.dmg) |
| Windows | Windows 10 y 11 | [Noura-Windows.msi](https://github.com/lobbystack/noura/releases/latest/download/Noura-Windows.msi) |
| Linux | AppImage `x86_64` | [Noura-Linux.AppImage](https://github.com/lobbystack/noura/releases/latest/download/Noura-Linux.AppImage) |
| Linux | `.deb` para Debian/Ubuntu | [Noura-Linux.deb](https://github.com/lobbystack/noura/releases/latest/download/Noura-Linux.deb) |
| Linux | `.rpm` para Fedora/openSUSE | [Noura-Linux.rpm](https://github.com/lobbystack/noura/releases/latest/download/Noura-Linux.rpm) |

Ejecuta el instalador correspondiente a tu plataforma:

1. En macOS, abre `Noura-macOS.dmg` y arrastra Noura a **Applications**. Si pruebas una compilación sin firmar o ad hoc y macOS bloquea el primer arranque, abre **Ajustes del Sistema** > **Privacidad y seguridad** y pulsa **Abrir de todos modos**.
2. En Windows, ejecuta `Noura-Windows.msi`. Si Windows SmartScreen muestra un aviso, pulsa **Más información** y luego **Ejecutar de todas formas**.
3. En Linux, instala `Noura-Linux.deb` o `Noura-Linux.rpm`, o dale permisos de ejecución a `Noura-Linux.AppImage` y ábrelo.

### Instalar en Fedora

```sh
sudo dnf install https://github.com/lobbystack/noura/releases/latest/download/Noura-Linux.rpm
```

### Instalar en openSUSE

Añade la clave de Noura y luego instala:

```sh
sudo rpm --import https://noura.app/linux/rpm/repodata/repomd.xml.key
sudo zypper install ./Noura-Linux.rpm
```

La huella de la clave es `{{linux-key-fingerprint}}`. Para comprobarla antes de añadir la clave, ejecuta `curl -fsSL https://noura.app/linux/rpm/repodata/repomd.xml.key | gpg --show-keys`.

### Instalar en Arch Linux

Añade el repositorio de Noura y luego instala:

```sh
curl -fsSL https://noura.app/linux/arch/noura.asc | sudo pacman-key --add -
sudo pacman-key --lsign-key {{linux-key-fingerprint}}
printf '\n[noura]\nSigLevel = Required\nServer = https://noura.app/linux/arch\n' | sudo tee -a /etc/pacman.conf
sudo pacman -Syu noura
```

## Abrir o crear un espacio de trabajo

La primera vez que abres Noura puedes crear un espacio de trabajo o abrir una carpeta que ya tengas. Tus archivos se quedan donde están y Noura añade una carpeta `.noura/` para los metadatos del espacio de trabajo.

1. Elige **Nuevo espacio**, escribe un nombre y haz clic en **Continuar**. Noura crea una carpeta con ese nombre en Documentos, salvo que elijas otra ubicación en **Ubicación**. Si más adelante renombras la carpeta, cambia el nombre del espacio de trabajo.
2. O elige **Abrir una carpeta** para usar una carpeta existente con archivos Markdown. Una carpeta que ya tenga `.noura/workspace.yaml` se abre al momento.
3. Activa los plugins que quieras y haz clic en **Crear espacio de trabajo** u **Abrir carpeta**.
4. Más adelante, haz clic en el nombre del espacio de trabajo en la barra superior izquierda para cambiar entre los recientes (hasta 20), abrir o crear otro, o elegir **Quitar de recientes** en el menú de un elemento. Quitar un espacio de trabajo de recientes no toca su carpeta en el disco.

Cuando Noura abre un espacio de trabajo sin pestañas abiertas, la página de inicio de **Archivos** muestra **Recientes**, además de **Esperando tu respuesta** y **Requiere atención** cuando hay elementos pendientes.

## Comprobar los plugins activados

Los espacios de trabajo nuevos activan `calendar` y `tasks` de forma predeterminada. Los demás se descargan cuando los añades. No se envía nada a un proveedor de IA hasta que elijas uno.

Abre **Ajustes** (<kbd>⌘,</kbd> en macOS, <kbd>Ctrl+,</kbd> en Windows y Linux) y entra en **Complementos** para activar o desactivar plugins en la carpeta actual. Desactivar un plugin oculta sus vistas y deja sus archivos Markdown en disco. Consulta [Descripción general de plugins](/es/docs/plugins/overview/) para más detalles.

## Escribir tu primera nota

Crea una nota para comprobar que el guardado y la búsqueda funcionan en tu carpeta.

1. Pulsa <kbd>⌘N</kbd> en macOS o <kbd>Ctrl+N</kbd> en Windows y Linux. También puedes hacer clic derecho en el árbol de archivos y elegir **Nueva nota**.
2. Escribe un nombre en el campo de título sobre el editor, o empieza con un encabezado `#` que coincida con el nombre del archivo.
3. Escribe unas líneas en Markdown, como una casilla de verificación (`- [ ] Try search`) o un enlace (`[[Second note]]`).
4. Haz una breve pausa. Noura guarda tras `300 ms` de inactividad o cada 2 segundos mientras escribes. Pulsa <kbd>⌘S</kbd> o <kbd>Ctrl+S</kbd> para guardar al instante.
5. Abre la búsqueda con <kbd>⌘K</kbd> o <kbd>Ctrl+K</kbd> y escribe una palabra de tu nota para volver a ella.

## Compilar desde el código fuente (opcional)

Para ejecutar Noura desde un repositorio Git, instala primero `rustup`. En ordenadores Intel o AMD, instala también NASM 2.14 o superior en tu `PATH` para que el decodificador de imágenes AVIF pueda compilarse. En Windows, instala Git Bash para ejecutar los scripts del repositorio.

```sh
git clone https://github.com/lobbystack/noura.git
cd noura
rustup toolchain install
rustup target add wasm32-wasip2
scripts/build-shipped-plugins.sh
cargo run -p desktop
```

`scripts/build-shipped-plugins.sh` compila los plugins WebAssembly incluidos en `apps/desktop/packaging/plugins`, y `cargo run -p desktop` los carga desde ahí.

## Siguientes pasos

- [Cómo funcionan los espacios de trabajo](/es/docs/getting-started/how-workspaces-work/): qué vive en `.noura/`, dónde se guardan los índices locales y cómo se gestionan los conflictos.
- [Notas y Markdown](/es/docs/guide/notes-and-markdown/): enlaces, incrustaciones, bloques destacados, tablas y preferencias del editor.
- [Atajos de teclado](/es/docs/guide/keyboard-shortcuts/): atajos predeterminados en macOS, Windows y Linux.

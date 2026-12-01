<p align="center">
  <img src="src-tauri/icons/128x128.png" alt="Ícono de Quimera" width="96">
</p>

<h1 align="center">Quimera</h1>

<p align="center">
  Un cliente más de WhatsApp Web para Linux, hecho en Rust con Tauri 2.<br>
  Mitad web, mitad nativo. Para uso personal y sin telemetría.
</p>

---

## ¿Qué es?

Quimera abre [WhatsApp Web](https://web.whatsapp.com) en su propia ventana y le agrega lo que un navegador no trae: ícono en la bandeja, notificaciones del escritorio y que siga conectado aunque cierres la ventana.

No es un cliente "de verdad" del protocolo de WhatsApp: **es la misma página web de siempre**, envuelta en una app. Por eso no hay riesgo de que te bloqueen el número, a diferencia de las librerías que hablan el protocolo directo.

Es un proyecto personal, hecho para aprender Rust y para usarlo todos los días en Fedora con KDE Plasma.

## Lo que hace

- 💬 **WhatsApp Web en su ventana**, con la sesión guardada entre usos.
- 🔔 **Notificaciones del escritorio**, una por chat. Al hacer clic se abre ese chat.
- 🟢 **Ícono en la bandeja** con un punto cuando hay chats sin leer, y el contador en el título.
- ❌ **Cerrar no es salir**: la ventana se esconde en la bandeja y WhatsApp sigue conectado.
- 🔗 **Links en tu navegador**, no dentro de la app.
- 📥 **Descargas a `~/Descargas`**, con aviso cuando terminan.
- 🪟 **Recuerda el tamaño y la posición** de la ventana.
- 🚀 **Iniciar con el sistema** (opcional), escondida en la bandeja.
- 🧹 **Cerrar sesión y borrar datos** desde el menú de la bandeja.
- 🎨 **Tema rojo y negro** sobre el modo oscuro de WhatsApp.

## Privacidad

- **Quimera no tiene telemetría.** No hace ninguna conexión propia, no guarda estadísticas y no manda datos a ninguna parte. Lo único que carga es WhatsApp Web.
- **WhatsApp Web sí tiene la suya**, igual que cuando lo abres en cualquier navegador. Eso no depende de Quimera.
- Tus chats y tu sesión quedan solo en tu computador, en `~/.local/share/app.quimera.desktop/`.

## Seguridad

- La página de WhatsApp solo puede pedirle **dos cosas** a la parte nativa: mostrar una notificación y avisar cuántos chats sin leer hay. Nada más (ver [`capabilities/whatsapp.json`](src-tauri/capabilities/whatsapp.json)).
- Dentro de la app solo se carga `web.whatsapp.com` y sus piezas internas (`*.whatsapp.net`). Todo lo demás se bloquea.
- Los links solo se abren si son `http`, `https` o `mailto`. Nada de `file://` ni links que lancen otros programas.
- Las descargas solo pueden quedar directo en `~/Descargas`.
- Dependencias revisadas con [`cargo audit`](https://github.com/rustsec/rustsec/tree/main/cargo-audit).

## Instalación (Fedora)

### Desde el código

Necesitas [Rust](https://rustup.rs) y las librerías de sistema de Tauri:

```bash
sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget file \
  libappindicator-gtk3-devel librsvg2-devel
cargo install tauri-cli --version "^2" --locked
```

Para probarla sin instalar:

```bash
cd src-tauri
cargo tauri dev
```

Para generar el instalador `.rpm` e instalarlo:

```bash
cd src-tauri
cargo tauri build
sudo dnf install ./target/release/bundle/rpm/quimera-*.rpm
```

Después aparece como **Quimera** en el menú de aplicaciones.

### Iniciar con el sistema

En el menú de la bandeja, marca **Iniciar con el sistema**. Hazlo desde la versión instalada (no desde `cargo tauri dev`), para que el acceso apunte al programa correcto.

## Personalizar

### Una imagen decorativa

Si pones una imagen PNG en `~/.config/quimera/teto.png`, Quimera la muestra:

- **grande**, en la pantalla de bienvenida (cuando no hay un chat abierto),
- **chiquita**, en la barra de íconos de la izquierda (cuando hay un chat abierto).

No recibe clics, así que no tapa nada. La imagen **no viene incluida**: pon la que quieras (con fondo transparente queda mejor). Si el archivo no existe, simplemente no aparece nada.

### Los colores

Están en [`src-tauri/tema.css`](src-tauri/tema.css). Solo se cambian las variables de color de WhatsApp, así que si WhatsApp cambia algo, lo peor que pasa es que vuelva un poco de verde.

## Cómo está armada

```
src-tauri/
├── src/
│   ├── main.rs        ventana, bandeja, menú e inicio con el sistema
│   ├── avisos.rs      notificaciones y contador de no leídos
│   ├── navegacion.rs  qué se carga adentro, qué va al navegador, descargas
│   └── tema.rs        colores e imagen decorativa
├── inject.js          script dentro de WhatsApp: notificaciones y contador
├── tema.css           los colores
├── capabilities/      lo único que WhatsApp le puede pedir a la app
└── linux/             acceso del menú e instalación del .rpm
```

Para revisar el código:

```bash
cd src-tauri
cargo fmt --check
cargo clippy --all-targets
cargo test
```

## Limitaciones conocidas

- Usa **WebKitGTK**, no Chromium. WhatsApp está pensado para Chrome, así que alguna función puede andar peor que en el navegador (por ejemplo, las llamadas).
- WhatsApp la reconoce como **"Safari en macOS"** en *Dispositivos vinculados*. Es solo el nombre: funciona igual.
- En Linux no se puede hacer clic directo sobre el ícono de la bandeja; todo se hace desde su menú.
- Probada solo en **Fedora con KDE Plasma** (Wayland).

## Licencia

Copyright 2026 Matías Espinoza.

Quimera se distribuye bajo la [Licencia Apache 2.0](LICENSE): puedes usar, copiar, modificar y distribuir el código, también en otros proyectos, siempre que mantengas el aviso de copyright y la licencia, y indiques qué archivos cambiaste.

## Aviso

Quimera es un proyecto personal, sin relación con WhatsApp ni con Meta. WhatsApp es una marca de Meta Platforms, Inc.

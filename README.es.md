# Coffre

[English](README.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · **Español**

Un gestor de contraseñas para Linux y Windows, escrito en Rust con [GPUI](https://www.gpui.rs) (el motor de interfaz de Zed) y los componentes de [GPUI Kit](https://gpui-kit.com). «Coffre» significa «cofre» en francés, como en *coffre-fort*, la caja fuerte.

## Funciones

- **Cifrado robusto**: Argon2id (64 MiB, 3 pasadas) para derivar la clave, XChaCha20-Poly1305 para cifrar, cabecera autenticada
- **Varias cajas fuertes**: abre o crea cualquier archivo `.coffre`. La última abierta se vuelve a abrir al iniciar, y su ruta aparece en la barra de título
- **Entradas completas**: título, usuario, contraseña, URL, descripción, etiquetas, categoría y favorito, además de las fechas de creación, de modificación y del último cambio de contraseña
- **Búsqueda instantánea**, con filtros por favoritos y por categoría; creación, edición y eliminación de entradas (con confirmación)
- **Categorías personalizables**: créalas (botón «+» del menú o del formulario), cámbiales el nombre y el color (lápiz al pasar el ratón), elimínalas sin perder entradas
- **Generador de contraseñas**: longitud, mayúsculas, números, símbolos, caracteres ambiguos
- **Medidor de seguridad realista** ([zxcvbn](https://crates.io/crates/zxcvbn)): detecta palabras comunes, patrones de teclado, secuencias, fechas y sustituciones previsibles, así como palabras tomadas del título o del usuario. Muestra el tiempo estimado para descifrar la contraseña y la debilidad detectada
- **Portapapeles borrado automáticamente** 30 s después de copiar
- **Exportación e importación**: exportación cifrada a un archivo `.coffre`, con la contraseña maestra o con otra distinta; la importación fusiona las entradas (gana la versión más reciente)
- **Cambio de la contraseña maestra**
- **Bloqueo automático** tras 5 minutos de inactividad
- **Temas oscuro y claro**
- **Cuatro idiomas**: inglés, francés, alemán y español. Coffre sigue el idioma del sistema; puedes elegir otro en el menú o en la pantalla de desbloqueo
- **Apertura con doble clic** de un archivo `.coffre` (o `coffre ruta/al/archivo.coffre`)

## Atajos de teclado

| Atajo | Acción |
|---|---|
| `Ctrl+N` | Nueva entrada |
| `Ctrl+F` | Buscar |
| `Ctrl+S` | Guardar la entrada |
| `Ctrl+L` | Bloquear |
| `Esc` | Cancelar / cerrar |

## Instalación

Las versiones compiladas están en la página [Releases](https://github.com/cederig/coffre/releases) del repositorio.

### Debian, Ubuntu y derivadas

Descarga la última versión, [coffre_amd64.deb](https://github.com/cederig/coffre/releases/latest/download/coffre_amd64.deb), y luego:

```sh
sudo apt install ./coffre_amd64.deb
```

El paquete instala el programa `/usr/bin/coffre`, la entrada del menú, el icono y el tipo MIME, de modo que los archivos `.coffre` se abren con doble clic. Funciona en Ubuntu 22.04 y Debian 12, y en versiones posteriores. Para desinstalarlo: `sudo apt remove coffre`. Tus cajas fuertes no se eliminan.

### Snap

Desde la Snap Store:

```sh
sudo snap install coffre
```

O desde el archivo `coffre_<versión>_amd64.snap` de una release (no firmado por la Store, de ahí `--dangerous`):

```sh
sudo snap install --dangerous ./coffre_<versión>_amd64.snap
```

El snap está confinado: solo accede a tus archivos a través del selector de archivos (abrir, crear, importar y exportar). La ruta de la barra de título es entonces la que el sistema asigna al archivo (`/run/user/…/doc/…`). Los archivos `.coffre` no se abren con doble clic, porque un snap no puede declarar un tipo MIME.

### Windows

Descarga la última versión, [coffre-windows-x64.zip](https://github.com/cederig/coffre/releases/latest/download/coffre-windows-x64.zip), descomprímela y ejecuta `coffre.exe`. No hace falta instalar nada.

El ejecutable no está firmado: la primera vez, Windows SmartScreen puede mostrar «Windows protegió su PC». Haz clic en **Más información** y luego en **Ejecutar de todas formas**. Para abrir un archivo `.coffre` con doble clic, usa **Abrir con…** y elige `coffre.exe`.

### Desde el código fuente (Linux)

Necesitas Rust 1.92 o posterior (la versión mínima declarada en `Cargo.toml`): compruébalo con `rustc --version` y actualízalo con `rustup update stable`. También necesitas las bibliotecas de desarrollo que usa GPUI. En Debian/Ubuntu:

```sh
sudo apt install libfontconfig-dev libfreetype-dev libwayland-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libx11-xcb-dev libxcb1-dev
```

Luego:

```sh
./install.sh
```

El script compila en modo release y luego instala para el usuario actual:

- el programa en `~/.local/bin`;
- el icono en `~/.local/share/icons`;
- la entrada del menú `app.coffre.Coffre.desktop`. Este nombre de archivo debe coincidir con el identificador de la ventana para que GNOME muestre el icono correcto en el dock;
- el tipo MIME `application/x-coffre` (`app.coffre.Coffre.xml`), para que los archivos `.coffre` tengan el icono de la aplicación y se abran con Coffre.

Para desinstalar:

```sh
./uninstall.sh
```

El script elimina el programa, el icono, la entrada del menú y el tipo MIME. La caja fuerte y las preferencias se conservan; borra tú mismo `~/.local/share/coffre/` y `~/.config/coffre/` si ya no los necesitas.

Para construir el paquete `.deb` en local: `cargo install cargo-deb` y luego `cargo deb`. El paquete se crea en `target/debian/`. Depende de la versión de glibc de la máquina que lo compiló.

## Archivos

| | Caja fuerte por defecto | Preferencias |
|---|---|---|
| Linux (`.deb`, código fuente) | `~/.local/share/coffre/main.coffre` | `~/.config/coffre/settings.json` |
| Snap | `~/snap/coffre/common/data/main.coffre` | `~/snap/coffre/common/config/settings.json` |
| Windows | `%APPDATA%\Coffre\data\main.coffre` | `%APPDATA%\Coffre\config\settings.json` |

En el snap, la caja fuerte se guarda en `common`, una carpeta compartida por todas las revisiones: por eso un `snap revert` no recupera una versión anterior de la caja fuerte.

La caja fuerte tiene el mismo formato que las exportaciones. Se escribe de forma atómica; en Linux, sus permisos son `0600`. Las preferencias guardan el tema, el idioma, el tiempo de bloqueo, el tamaño de la ventana y la última caja fuerte abierta.

La contraseña maestra no se puede recuperar. Exporta una copia de seguridad con regularidad.

## Traducciones

Los textos están en `locales/`, un archivo por idioma. Para añadir un idioma, traduce `locales/en.json` a un archivo nuevo y decláralo en `src/i18n.rs` (`LANGUAGES`, y `FILES` en las pruebas). Las pruebas comprueban que no falte ningún texto.

## Licencia

Coffre se distribuye bajo la licencia MIT (ver [LICENSE](LICENSE)).

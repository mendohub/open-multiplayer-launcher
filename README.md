<div align="center">

<img src="./docs/images/logo.png" alt="Open Multiplayer" width="120">

# Open Multiplayer Launcher

**Un launcher portable, rápido y liviano, hecho en Rust, para jugar en servidores de SA-MP y open.mp**

**Español** · [English](./README.en.md)

[![Compilación](https://img.shields.io/github/actions/workflow/status/mendohub/open-multiplayer-launcher/build.yml?branch=master&style=flat-square&label=compilaci%C3%B3n)](https://github.com/mendohub/open-multiplayer-launcher/actions/workflows/build.yml)
![Windows 10 y 11](https://img.shields.io/badge/Windows-10%20%7C%2011-897AF1?style=flat-square)
![Rust](https://img.shields.io/badge/hecho%20con-Rust-897AF1?style=flat-square&logo=rust&logoColor=white)
![Portable](https://img.shields.io/badge/portable-13%20MB-897AF1?style=flat-square)
[![Licencia](https://img.shields.io/badge/licencia-MPL--2.0%20%2B%20marca-897AF1?style=flat-square)](./LICENSE)

[**Descargar**](https://github.com/mendohub/open-multiplayer-launcher/releases) · [Funciones](#funciones) · [Rendimiento](#rendimiento) · [Mods](#mods) · [Preguntas frecuentes](#preguntas-frecuentes) · [Compilar](#compilar)

<img src="./docs/images/es/servers.png" alt="Lista de servidores, con los jugadores, las reglas y el ping del servidor elegido" width="900">

</div>

> [!IMPORTANT]
> **Esta es una versión modificada, hecha por mendo4fun, y no una versión oficial de open.mp.** Parte del [launcher de open.mp](https://github.com/openmultiplayer/launcher) y conserva su nombre, sus logos y sus iconos porque su [licencia](./LICENSE) solo permite distribuir versiones modificadas de esa manera. No está afiliada al equipo original ni cuenta con su respaldo.

## Funciones

<table>
<tr>
<td width="33%" valign="top">
<img src="./docs/images/icons/players.svg" width="28" alt=""><br>
<b>Todos los servidores</b><br>
Búsqueda, orden y filtros, socios de open.mp, favoritos, recientes y servidores agregados por dirección.
</td>
<td width="33%" valign="top">
<img src="./docs/images/icons/ping.svg" width="28" alt=""><br>
<b>Ping en vivo</b><br>
Gráfico, promedio y variación del servidor elegido, con sus jugadores y sus reglas.
</td>
<td width="33%" valign="top">
<img src="./docs/images/icons/profiles.svg" width="28" alt=""><br>
<b>Perfiles</b><br>
Varias copias del juego, cada una con su versión de SA-MP y sus mods.
</td>
</tr>
<tr>
<td valign="top">
<img src="./docs/images/icons/mods.svg" width="28" alt=""><br>
<b>Catálogo de mods</b><br>
Instala, repara, actualiza y desinstala con un clic.
</td>
<td valign="top">
<img src="./docs/images/icons/features.svg" width="28" alt=""><br>
<b>Un solo archivo</b><br>
Un ejecutable portable, sin navegador integrado y sin nada que instalar.
</td>
<td valign="top">
<img src="./docs/images/icons/update.svg" width="28" alt=""><br>
<b>Tú decides</b><br>
Avisa si hay versiones nuevas, pero no actualiza nada sin preguntar. Sin telemetría.
</td>
</tr>
</table>

Además:

- **Mientras juegas** espera como un icono junto al reloj, sin usar la red, y vuelve cuando cierras el juego. Si el juego se queda colgado al cerrarse, lo termina.
- **Enlaces** `samp://` y `omp://`, si los activas en Ajustes > Avanzado.
- **Importa** los ajustes y favoritos del launcher original, y el usuario y la carpeta de SA-MP, la primera vez que lo abres.
- **Tres idiomas:** español, inglés y portugués.

## Rendimiento

**Todo el launcher es código nativo en Rust, también la interfaz.** El original ya usa Rust por dentro, pero su interfaz es una página web hecha con React, y para mostrarla abre un navegador, WebView2. Aquí la dibuja [Slint](https://slint.dev) en el mismo proceso, sin navegador ni JavaScript.

Así quedan más memoria y más procesador libres para el juego:

| | Launcher original 1.8.0 | Este launcher | Diferencia |
|---|:---:|:---:|:---:|
| **Memoria** con la lista abierta | 170 MB | **8,5 MB** | 20 veces menos |
| **Memoria** minimizado | 152 MB | **5,8 MB** | 26 veces menos |
| **Procesador** con la lista abierta | 1,4 % | **0,1 %** | 10 veces menos |
| **Procesador** minimizado | 0,5 % | **0 %** | |
| **Procesos** | 7 | **1** | |
| **Ejecutable** | 8,9 MB, y necesita WebView2 | 13 MB, sin nada más | |

<details>
<summary><b>¿Cómo se midió?</b></summary>
<br>

- **Cuándo y dónde:** el 29 de diciembre de 2026, en Windows 11 con un Ryzen 3 3200G. En otra PC los valores cambian.
- **Versiones:** el ejecutable oficial 1.8.0 de open.mp y la versión 0.1.0 de este launcher.
- **Condiciones:** los dos con la lista completa de servidores, sin ninguno elegido y con la ventana de 1000 × 700. Tras 15 segundos de espera se midieron durante 16 segundos, y 10 más minimizados.
- **Valores:** el promedio de tres pruebas de cada uno, alternadas. Suman todos sus procesos, incluidos los de WebView2.
- **Memoria:** el espacio de trabajo privado, lo que el Administrador de tareas muestra como «Memoria». La reservada fue de 441 MB en el original y de 12 MB en este.
- **Procesador:** sobre el total de los cuatro núcleos.

</details>

## Descargar

1. Descarga `omp-launcher.exe` desde [Releases](https://github.com/mendohub/open-multiplayer-launcher/releases).
2. Ponlo en la carpeta que quieras y ábrelo.
3. Elige la carpeta de tu GTA San Andreas y conéctate a un servidor.

Necesitas Windows 10 o posterior y tu propia copia de GTA San Andreas. SA-MP lo puede instalar el launcher.

## Un vistazo

### Conéctate y elige tu versión de SA-MP

<table>
<tr>
<td width="46%"><img src="./docs/images/es/connect.png" alt="Ventana para conectarse a un servidor"></td>
<td width="54%"><img src="./docs/images/es/samp.png" alt="Ventana para cambiar la versión de SA-MP"></td>
</tr>
<tr>
<td align="center">Los datos del servidor antes de entrar</td>
<td align="center">0.3.7-R1, R3-1, R5 o 0.3.DL</td>
</tr>
</table>

### Perfiles

Ten una copia del juego para cada cosa y cambia de una a otra con un botón. El launcher también revisa si a Windows le falta algo que necesiten el juego, SA-MP o los mods (DirectX 9, Visual C++ o el controlador gráfico), e instala DirectX y Visual C++.

<div align="center">
<img src="./docs/images/es/profiles.png" alt="Pestaña Perfiles, con tres copias del juego" width="850">
</div>

### Mods

Cada mod muestra su portada, su información y las versiones de SA-MP compatibles. Si necesita otro, se instalan los dos. Al desinstalarlo, vuelven los archivos del juego que había reemplazado.

<div align="center">
<img src="./docs/images/es/mods.png" alt="Pestaña Mods, con el catálogo" width="850">
<br><sub>Catálogo de ejemplo. Los mods disponibles son los publicados en <a href="https://github.com/mendohub/open-multiplayer-launcher-mods">open-multiplayer-launcher-mods</a>.</sub>
</div>

### A tu manera

Salta la pantalla de carga del juego, o deja que el launcher y los mods se actualicen solos. Las tres opciones vienen apagadas.

<div align="center">
<img src="./docs/images/es/settings.png" alt="Ajustes, sección Funciones" width="850">
</div>

## Preguntas frecuentes

<details>
<summary><b>¿Qué archivos crea?</b></summary>
<br>

Todo queda al lado del ejecutable:

| Archivo | Contenido |
|---|---|
| `omp-launcher.json` | Ajustes, favoritos y recientes, incluidas las contraseñas de servidores guardadas |
| `omp-launcher.log` | Registro de la última ejecución |
| `omp-launcher-files/` | `omp-client.dll`, el catálogo de mods y los archivos de SA-MP que se hayan descargado |

En la carpeta de un juego guarda `omp-launcher-mods.json`, con los mods que instaló ahí, y `omp-launcher-backup/`, con los archivos que reemplazaron.

Si no se puede escribir en la carpeta del launcher, por ejemplo dentro de `Archivos de programa`, usa `%LOCALAPPDATA%\mp.open.launcher`. En el registro solo escribe la carpeta de caché de modelos que necesita SA-MP y, si los activas, los enlaces.

</details>

<details>
<summary><b>¿A qué se conecta?</b></summary>
<br>

No hay telemetría. Solo usa la red para esto:

| Para qué | De dónde |
|---|---|
| Lista de servidores | `api.open.mp` y [SAMonitor](https://sam.markski.ar). Si una falla, usa la otra |
| `omp-client.dll` y SA-MP | `assets.open.mp`. Se comprueba su MD5 |
| DirectX y Visual C++ | `download.microsoft.com` y `download.visualstudio.microsoft.com`. Se comprueba su MD5 y Windows pide permiso |
| Versiones nuevas y mods | Los releases de este proyecto en GitHub, nunca los de open.mp. Se comprueba su SHA-256 |
| Ping, jugadores y reglas | Directamente de cada servidor |

Busca una versión nueva del launcher al abrirse, y de los mods al entrar en su pestaña o si el juego tiene alguno instalado.

</details>

<details>
<summary><b>¿Modifica el juego?</b></summary>
<br>

Solo cuando tú instalas SA-MP o un mod. La opción de saltar la pantalla de carga actúa en la memoria mientras el juego arranca, sin cambiar ningún archivo.

El launcher ajusta en tu computadora una copia de `omp-client.dll` antes de cargarla: no tiene el launcher dentro del juego (F9), sus opciones están en el menú de pausa, y se corrige su pantalla de carga, que podía quedar en negro. Los detalles están en `native/src/omp_client.rs`.

</details>

<details>
<summary><b>¿Hay un instalador?</b></summary>
<br>

Es opcional y se crea con [`build_installer.bat`](./build_installer.bat). El `.msi` instala el launcher solo para tu usuario, sin permisos de administrador, en `%LOCALAPPDATA%\Programs\Open Multiplayer Launcher`, con accesos directos en el menú Inicio y el escritorio.

Un instalador más nuevo actualiza el launcher y conserva los ajustes. Al desinstalar se borran el launcher, sus descargas y sus enlaces, pero queda `omp-launcher.json`, para recuperar tus ajustes y favoritos si lo vuelves a instalar.

</details>

<details>
<summary><b>¿Se puede usar desde la línea de comandos?</b></summary>
<br>

```text
omp-launcher [samp://HOST:PORT]
omp-launcher --host HOST --port PORT --name NAME --gamepath PATH [--password PASSWORD] [--no-omp]
```

Con todos los datos de un servidor, el juego arranca sin mostrar el launcher.

</details>

## Compilar

Necesitas:

- Rust, instalado con [`rustup`](https://www.rust-lang.org/tools/install). `native/rust-toolchain.toml` elige la versión y el destino.
- Microsoft C++ Build Tools, con **Desarrollo para el escritorio con C++** y el SDK de Windows.

Ejecuta [`build.bat`](./build.bat) y el launcher queda en `portable/omp-launcher.exe`. Es de 32 bits (`i686-pc-windows-msvc`), como el juego, porque tiene que cargar SA-MP en él.

<details>
<summary><b>Comandos y estructura del proyecto</b></summary>
<br>

Durante el desarrollo, desde `native/`:

| Comando | Para qué |
|---|---|
| `cargo run` | Compila y abre el launcher |
| `cargo test` | Ejecuta las pruebas |
| `cargo test -- --include-ignored` | También las que usan la red |
| `cargo fmt` | Da formato al código |

`build_installer.bat` deja el instalador en `dist/omp-launcher-VERSION.msi`. La primera vez descarga [WiX Toolset 3.14.1](https://github.com/wixtoolset/wix3/releases/tag/wix3141rtm) y comprueba su SHA-256.

```text
.
├── build.bat               # Crea portable/omp-launcher.exe
├── build_installer.bat     # Crea dist/omp-launcher-VERSION.msi
├── docs/                   # Cómo publicar versiones y mods, e imágenes
├── installer/              # Definición, textos e imágenes del instalador
└── native/
    ├── src/                # Lógica del launcher (Rust)
    │   └── texts.rs        # Textos en todos los idiomas
    ├── ui/                 # Interfaz (Slint), iconos y fuentes
    └── vendor/             # Renderizador de Slint, con cambios para un texto más nítido
```

Para publicar una versión del launcher o un mod, lee [docs/publicar.md](./docs/publicar.md).

</details>

## Licencia y créditos

- El código original es del equipo de [open.mp](https://github.com/openmultiplayer), y su historial está en el [repositorio original](https://github.com/openmultiplayer/launcher).
- Se distribuye según [`LICENSE`](./LICENSE): MPL-2.0 con condiciones adicionales sobre la marca. No cambies el nombre ni la imagen del launcher sin permiso por escrito de open.mp, y conserva los avisos de derechos de autor, licencia y atribución.
- La fuente es [Montserrat](https://github.com/JulietaUla/Montserrat), con la [SIL Open Font License](./native/ui/fonts/OFL.txt).

### Hecho con Slint

La interfaz usa [Slint](https://slint.dev) con su licencia gratuita, que pide mostrar esta insignia en una página pública al distribuir el launcher.

<a href="https://slint.dev"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-dark.svg"><img alt="#MadeWithSlint" src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-light.svg" height="97"></picture></a>

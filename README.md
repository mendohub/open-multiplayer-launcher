<div align="center">

<img src="./docs/images/logo.png" alt="Open Multiplayer" width="120">

# Open Multiplayer Launcher

**Un launcher portable, rápido y liviano, hecho en Rust, para jugar en servidores de SA-MP y open.mp**

**Español** · [English](./README.en.md)

[![Compilación](https://img.shields.io/github/actions/workflow/status/mendohub/open-multiplayer-launcher/build.yml?branch=master&style=flat-square&label=compilaci%C3%B3n)](https://github.com/mendohub/open-multiplayer-launcher/actions/workflows/build.yml)
![Windows 7/10/11](https://img.shields.io/badge/Windows-7%2F10%2F11-897AF1?style=flat-square)
![Rust](https://img.shields.io/badge/hecho%20con-Rust-897AF1?style=flat-square&logo=rust&logoColor=white)
![Portable](https://img.shields.io/badge/portable-15%2C7%20MB-897AF1?style=flat-square)
[![Licencia](https://img.shields.io/badge/licencia-MPL--2.0%20%2B%20marca-897AF1?style=flat-square)](./LICENSE)

[**Descargar**](https://github.com/mendohub/open-multiplayer-launcher/releases/latest) · [Instalación](#descarga-e-instalación) · [Funciones](#funciones) · [Rendimiento](#rendimiento) · [Mods](#mods) · [Preguntas frecuentes](#preguntas-frecuentes) · [Compilar](#compilar)

<img src="./docs/images/es/servers.png" alt="Lista de servidores, con los jugadores, las reglas y el ping del servidor elegido" width="900">

</div>

> [!IMPORTANT]
> **Esta es una versión modificada y no una versión oficial de open.mp.** Parte del [launcher de open.mp](https://github.com/openmultiplayer/launcher) y conserva su nombre, sus logos y sus iconos porque su [licencia](./LICENSE) solo permite distribuir versiones modificadas de esa manera. No está afiliada al equipo original ni cuenta con su respaldo.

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
Varias copias del juego, cada una con su versión de SA-MP y sus mods. Clónalas con un clic y elige con cuál entrar a cada servidor.
</td>
</tr>
<tr>
<td valign="top">
<img src="./docs/images/icons/mods.svg" width="28" alt=""><br>
<b>Catálogo de mods</b><br>
Instala, repara, actualiza, desactiva y desinstala con un clic.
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

- **Mientras juegas** se minimiza en la barra de tareas, sin usar recursos, y vuelve cuando cierras el juego. Si el juego se queda colgado al cerrarse, finaliza el proceso automáticamente.
- **Si el juego se cierra por un error**, te dice qué archivo falló y de qué mod es. En "Ajustes" > "Diagnóstico" revisa lo que suele causar problemas y prepara un informe para pedir soporte.
- **Ajustes de SA-MP** sin escribir comandos: límite de FPS, líneas y tamaño del chat, hora de los mensajes y más.
- **Capturas y chats** a mano, con un buscador para todos los chats y la opción de borrar uno o todos. Si quieres, guarda el de cada partida.
- **Tiempo jugado** en cada servidor.
- **Enlaces** `samp://` y `omp://`, si los activas en "Ajustes" > "Avanzado".
- **Importa** los ajustes y favoritos del launcher original, y el usuario y la carpeta de SA-MP, la primera vez que lo abres.
- **15 temas** en "Ajustes" > "Temas": de colores, minimalistas y retro. Cambian también los botones y las listas, y "SA-MP clásico" tiene todo en el lugar donde lo tenía el cliente original.
- **Tres idiomas:** español, inglés y portugués, también en los mensajes que SA-MP escribe en el chat.
- **Capturas sin pausa:** con F8 el juego ya no se queda congelado mientras se guarda la imagen.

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
| **Ejecutable** | 8,9 MB, y usa WebView2 | 15,7 MB, sin nada más | |

## Descarga e instalación

Hay dos formas de usar el launcher. Son el mismo programa: elige una.

| | Portable | Instalador |
|---|---|---|
| **Archivo** | `omp-launcher.exe` | `omp-launcher-VERSIÓN.msi` |
| **Para quién** | Quieres un solo archivo, o no instalar nada | Quieres accesos directos y desinstalarlo desde Windows |
| **Dónde queda** | En la carpeta que elijas | En `%LOCALAPPDATA%\Programs\Open Multiplayer Launcher` |
| **Permisos de administrador** | No | No |

Los dos están en [**Releases**](https://github.com/mendohub/open-multiplayer-launcher/releases/latest). Descárgalos solo de ahí.

**Necesitas** Windows 7 SP1 o posterior (32 o 64 bits) y tu propia copia de GTA San Andreas, con el `gta_sa.exe` de la versión 1.0 US. SA-MP lo puede instalar el launcher.

> En Windows 7 solo está probada la instalación del launcher y de sus componentes (SP1 de 32 bits). Todavía no se ha probado lanzar el juego.

### Portable

1. Crea una carpeta solo para el launcher, por ejemplo `C:\Juegos\Launcher`.
2. Pon ahí `omp-launcher.exe` y ábrelo. Los ajustes y las descargas se guardan a su lado.
3. En **Perfiles**, elige la carpeta de tu GTA San Andreas. Si no tiene SA-MP, usa **Instalar SA-MP**.
4. Elige un servidor y conéctate.

Para moverlo, ciérralo y mueve la carpeta entera. Para quitarlo, desactiva los enlaces en "Ajustes" > "Avanzado", si los activaste, y borra la carpeta. Para empezar de cero sin quitarlo, usa «Borrar todos los datos» en el mismo lugar: tus juegos no se tocan.

### Instalador

1. Abre `omp-launcher-VERSIÓN.msi` y sigue los pasos. Se instala solo para tu usuario.
2. Abre el launcher desde el escritorio o el menú Inicio.
3. Sigue los pasos 3 y 4 del portable.

Para quitarlo, ve a "Configuración" > "Aplicaciones" de Windows. Se conserva `omp-launcher.json`, con tus ajustes y favoritos, por si lo vuelves a instalar.

### Recomendaciones para evitar conflictos

- **No uses el portable y el instalador a la vez.** Cada uno tiene sus ajustes y sus favoritos, y si uno está abierto, al abrir el otro aparece el primero.
- **No pongas el portable** en `Archivos de programa`, en una carpeta sincronizada (OneDrive, Google Drive) ni dentro de la carpeta del juego.
- **Pon el juego fuera de `Archivos de programa`**, por ejemplo en `C:\Juegos`. Así no hacen falta permisos de administrador para jugar ni para instalar mods.
- **Si ya usas el launcher original de open.mp**, puedes conservarlo. Este copia sus ajustes y favoritos la primera vez, sin modificarlos. Cierra uno antes de abrir el otro. Los enlaces `samp://` los abre el último launcher que los registró.
- **Antes de instalar mods**, haz una copia de la carpeta del juego. Si ya tiene mods puestos a mano, es mejor crear otro perfil con una copia limpia o clonar alguno que ya tengas.
- **Si el juego no abre**, mira en "Perfiles" > "Componentes" si falta DirectX o Visual C++. El launcher los puede instalar.

### Si Windows o el antivirus lo bloquean

Puede pasar por dos motivos. El launcher **no tiene firma digital**, que es de pago, y Windows desconfía de los programas nuevos. Además, para jugar tiene que **cargar SA-MP dentro del proceso del juego**, una técnica que también usan algunos virus. Por lo mismo pueden dar falsos positivos CLEO, SAMPFUNCS, MoonLoader y otros mods.

**1. Comprueba primero que el archivo es el original.** Abre PowerShell en la carpeta donde lo descargaste y ejecuta:

```powershell
Get-FileHash .\omp-launcher.exe
```

El resultado tiene que ser igual al SHA-256 que muestra el [release](https://github.com/mendohub/open-multiplayer-launcher/releases/latest) junto a ese archivo, sin importar las mayúsculas. **Si no coincide, bórralo** y descárgalo de nuevo desde este repositorio.

**2. Según lo que veas:**

<details>
<summary><b>El navegador dice que no se descarga con frecuencia</b></summary>
<br>

En la lista de descargas, abre el menú del archivo y elige **Conservar**.

</details>

<details>
<summary><b>«Windows protegió su PC» (SmartScreen)</b></summary>
<br>

Pulsa **Más información** y después **Ejecutar de todas formas**. Solo aparece la primera vez.

</details>

<details>
<summary><b>Windows Defender lo borró o lo puso en cuarentena</b></summary>
<br>

1. Abre **Seguridad de Windows** > **Protección antivirus y contra amenazas** > **Historial de protección**.
2. Abre el aviso y comprueba que el archivo sea `omp-launcher.exe`, o el mod que acabas de instalar.
3. En **Acciones**, elige **Restaurar** o **Permitir en el dispositivo**.
4. Si vuelve a pasar, haz una exclusión, como se explica abajo.

También puedes [enviar el archivo a Microsoft](https://www.microsoft.com/wdsi/filesubmission) para que corrijan el falso positivo.

</details>

<details>
<summary><b>Cómo hacer una exclusión en Windows Defender</b></summary>
<br>

Hazla solo si Defender lo bloquea y el SHA-256 coincide. Lo que haya en una carpeta excluida deja de analizarse, así que excluye **solo la del launcher**: nunca `Descargas`, el disco entero ni una carpeta con otros programas.

1. Abre **Seguridad de Windows** desde el menú Inicio.
2. Entra en **Protección antivirus y contra amenazas**.
3. En **Configuración de antivirus y protección contra amenazas**, pulsa **Administrar la configuración**.
4. Baja hasta **Exclusiones** y pulsa **Agregar o quitar exclusiones**.
5. Pulsa **Agregar una exclusión** > **Carpeta** y elige la del launcher:
   - **Portable:** la que creaste, por ejemplo `C:\Juegos\Launcher`.
   - **Instalador:** pega `%LOCALAPPDATA%\Programs\Open Multiplayer Launcher` en la barra de la ventana y pulsa Intro.
6. Si el archivo se había borrado, restáuralo o descárgalo de nuevo en esa carpeta.

Si lo que borra son archivos de un mod que instalaste desde el launcher, puedes excluir también la carpeta de ese GTA San Andreas y usar **Reparar** en la pestaña Mods. Ten en cuenta que entonces tampoco se analizarán los mods que pongas a mano.

Para quitar la exclusión, vuelve al mismo sitio, ábrela y pulsa **Quitar**. No hace falta desactivar el antivirus en ningún momento.

</details>

<details>
<summary><b>«Control inteligente de aplicaciones» lo bloqueó (Windows 11)</b></summary>
<br>

Esa función bloquea los programas sin firma y [no permite excepciones](https://support.microsoft.com/en-us/windows/security/threat-malware-protection/smart-app-control-frequently-asked-questions): las exclusiones de Defender no le afectan. La única forma de usar el launcher es desactivarla en Seguridad de Windows > **Control de aplicaciones y navegador**. Protege todo el equipo, y en algunas versiones de Windows 11 no se puede volver a activar sin reinstalar el sistema, así que piénsalo antes.

</details>

<details>
<summary><b>No guarda los ajustes o no puede escribir en el juego</b></summary>
<br>

Si activaste **Acceso controlado a carpetas** en Seguridad de Windows, permite `omp-launcher.exe` en **Permitir que una aplicación acceda a través de Acceso controlado a carpetas**, o saca el launcher y el juego de `Documentos` y `Escritorio`.

</details>

Con otro antivirus los pasos cambian, pero la idea es la misma: comprobar el SHA-256, restaurar el archivo y excluir solo su carpeta.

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

Ten una copia del juego para cada cosa y cambia de una a otra con un botón. Para probar algo sin riesgo, clona una con todos sus mods. Al conectarte puedes elegir con qué perfil entrar, y el launcher lo recuerda para ese servidor. Para ordenarlas, mantén presionada una y arrástrala; los servidores favoritos se ordenan igual. El launcher también revisa si a Windows le falta algo que necesiten el juego, SA-MP o los mods (DirectX 9, Visual C++ o el controlador gráfico), e instala DirectX y Visual C++.

<div align="center">
<img src="./docs/images/es/profiles.png" alt="Pestaña Perfiles, con tres copias del juego" width="850">
</div>

### Mods

Cada mod muestra su portada, su información y las versiones de SA-MP compatibles, y todos están ordenados por categorías. Si necesita otro y no lo tienes, se instalan los dos; si ya lo tienes, en cualquier versión, se queda como está. Al desinstalarlo, vuelven los archivos del juego que había reemplazado. También puedes desactivarlo un tiempo: sus archivos se guardan aparte y vuelven como estaban. Antes del primero, el launcher avisa de los riesgos y pide aceptarlos: los mods se usan bajo tu propia responsabilidad.

Para instalar uno que no está en el catálogo, pulsa **Instalar uno tuyo** y elige su `.zip`, `.7z` o `.rar`. El launcher pone cada archivo en su sitio, muestra cuáles va a reemplazar y qué más necesita el mod, y después lo puedes desactivar o desinstalar como los demás. Nadie ha revisado ese archivo, así que usa solo los que sean de confianza.

<div align="center">
<img src="./docs/images/es/mods.png" alt="Pestaña Mods, con el catálogo" width="850">
<br><sub>Los mods se publican en <a href="https://github.com/mendohub/open-multiplayer-launcher-mods">open-multiplayer-launcher-mods</a>.</sub>
</div>

### A tu manera

Agrega una vista en primera persona a la tecla V, a pie y en vehículo, salta la cámara cinematográfica y elige el campo de visión (de 20 a 120), que también cambias mientras juegas con `/fov`. Cada captura con F8 puede guardar tres: la completa, otra solo con el chat y fondo transparente, y otra sin HUD ni chat. El menú de pausa tiene solo lo que se usa en SA-MP, con una opción para reconectar al servidor sin cerrar el juego, y puedes volver al original. También puedes saltar la pantalla de carga del juego, mostrar en Discord en qué servidor juegas, o dejar que el launcher y los mods se actualicen solos. Tú eliges qué encender.

<div align="center">
<img src="./docs/images/es/settings.png" alt="Ajustes, sección Funciones" width="850">
</div>

## Preguntas frecuentes

<details>
<summary><b>¿Qué archivos crea?</b></summary>
<br>

Todo queda al lado del ejecutable, menos los accesos directos a servidores que crees, que van a tu escritorio:

| Archivo | Contenido |
|---|---|
| `omp-launcher.json` | Ajustes, favoritos y recientes, incluidas las contraseñas de servidores guardadas |
| `omp-launcher.log` | Registro de lo que hace el launcher, para encontrar la causa de un fallo. No incluye contraseñas, tu nombre de jugador ni tu usuario de Windows. Al llegar a 512 KB pasa a `omp-launcher.old.log`, así que entre los dos nunca superan 1 MB |
| `omp-launcher-files/` | `omp-client.dll`, el catálogo de mods y los archivos de SA-MP que se hayan descargado |
| `omp-launcher-chats/` | El chat de cada partida, solo si lo activas |

En la carpeta de un juego guarda `omp-launcher-mods.json`, con los mods que instaló ahí, `omp-launcher-backup/`, con los archivos que reemplazaron, y `omp-launcher-disabled/`, con los de los mods desactivados. Si cambias los ajustes de SA-MP o de Discord, los escribe donde los lee el juego: `sa-mp.cfg` y `omp.cfg`, en `Documentos\GTA San Andreas User Files`.

Si no se puede escribir en la carpeta del launcher, por ejemplo dentro de `Archivos de programa`, usa `%LOCALAPPDATA%\mp.open.launcher`. En el registro solo escribe la carpeta de caché de modelos que necesita SA-MP y, si los activas, los enlaces.

</details>

<details>
<summary><b>¿A qué se conecta?</b></summary>
<br>

No hay telemetría. Solo usa la red para esto:

| Para qué | De dónde |
|---|---|
| Lista de servidores | `api.open.mp` y [SAMonitor](https://sam.markski.ar). Si una falla, usa la otra. Un servidor que aparece con varias direcciones se muestra una sola vez |
| `omp-client.dll` y SA-MP | `assets.open.mp`. Se comprueba su MD5 |
| DirectX y Visual C++ | `download.microsoft.com` y `download.visualstudio.microsoft.com`. Se comprueba su MD5 y Windows pide permiso |
| Versiones nuevas y mods | Los releases de este proyecto en GitHub y, para ModernCore, los de su autor. Nunca los de open.mp. Se comprueba su SHA-256 |
| Ping, jugadores y reglas | Directamente de cada servidor |

Busca una versión nueva del launcher al abrirse, y de los mods al entrar en su pestaña o si el juego tiene alguno instalado.

</details>

<details>
<summary><b>¿Modifica el juego?</b></summary>
<br>

Solo cuando tú instalas SA-MP o un mod. Las opciones de saltar la pantalla de carga y de las cámaras, el menú de pausa, las capturas y los mensajes traducidos se cambian en la memoria mientras el juego arranca, sin cambiar ningún archivo.

El launcher ajusta en tu computadora una copia de `omp-client.dll` antes de cargarla: no tiene el launcher dentro del juego (F9) ni agrega sus opciones al menú de pausa, porque están en Ajustes > Funciones, se corrige su pantalla de carga, que podía quedar en negro, y sus mensajes están en tu idioma. Los detalles están en `native/src/omp_client.rs`.

</details>

<details>
<summary><b>¿Se puede usar desde la línea de comandos?</b></summary>
<br>

```text
omp-launcher [samp://HOST:PORT]
omp-launcher --play HOST:PORT
omp-launcher --host HOST --port PORT --name NAME --gamepath PATH [--password PASSWORD] [--no-omp]
```

`--play` entra a ese servidor con el nombre, el perfil y la contraseña que el launcher tenga guardados para él, y solo muestra su ventana si falta algo. Es lo que usan los accesos directos: haz clic derecho en un servidor y elige **Crear acceso directo**.

Con todos los datos de un servidor, como en la última línea, el juego arranca sin el launcher.

</details>

## Compilar

Necesitas:

- Rust, instalado con [`rustup`](https://www.rust-lang.org/tools/install). `native/rust-toolchain.toml` elige la versión y el destino.
- Microsoft C++ Build Tools, con **Desarrollo para el escritorio con C++** y el SDK de Windows.

Ejecuta [`build.bat`](./build.bat) y el launcher queda en `portable/omp-launcher.exe`. Es de 32 bits (`i686-win7-windows-msvc`), como el juego, porque tiene que cargar SA-MP en él.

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

`build_installer.bat` deja en `dist/omp-launcher-VERSION.msi` el mismo instalador de los releases. La primera vez descarga [WiX Toolset 3.14.1](https://github.com/wixtoolset/wix3/releases/tag/wix3141rtm) y comprueba su SHA-256.

```text
.
├── build.bat               # Crea portable/omp-launcher.exe
├── build_installer.bat     # Crea dist/omp-launcher-VERSION.msi
├── AGENTS.md               # Reglas para trabajar en el proyecto, también para IA
├── docs/                   # Cómo publicar versiones y mods, e imágenes
│   └── dev/                # Documentación para desarrollar (en inglés)
├── installer/              # Definición, textos e imágenes del instalador
└── native/
    ├── src/                # Lógica del launcher (Rust)
    │   └── texts.rs        # Textos en todos los idiomas
    ├── tests/              # Comprobación de la documentación y archivos de prueba
    ├── ui/                 # Interfaz (Slint), iconos y fuentes
    └── vendor/             # Bibliotecas con cambios: texto más nítido y Windows 7
```

Para entender el código o cambiar algo, empieza por la [documentación para desarrollar](./docs/dev/README.md) (en inglés): qué hace cada archivo, cómo se relacionan las partes y recetas paso a paso. Para publicar una versión del launcher o un mod, lee [docs/publicar.md](./docs/publicar.md).

</details>

## Licencia y créditos

- El código original es del equipo de [open.mp](https://github.com/openmultiplayer), y su historial está en el [repositorio original](https://github.com/openmultiplayer/launcher).
- Se distribuye según [`LICENSE`](./LICENSE): MPL-2.0 con condiciones adicionales sobre la marca. No cambies el nombre ni la imagen del launcher sin permiso por escrito de open.mp, y conserva los avisos de derechos de autor, licencia y atribución.
- La fuente es [Montserrat](https://github.com/JulietaUla/Montserrat), con la [SIL Open Font License](./native/ui/fonts/OFL.txt).

### Hecho con Slint

La interfaz usa [Slint](https://slint.dev) con su licencia gratuita, que pide mostrar esta insignia en una página pública al distribuir el launcher.

<a href="https://slint.dev"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-dark.svg"><img alt="#MadeWithSlint" src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-light.svg" height="97"></picture></a>

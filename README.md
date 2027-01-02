<div align="center">

<img src="./docs/images/logo.png" alt="Open Multiplayer" width="120">

# Open Multiplayer Launcher

### Abre, elige servidor y juega. Tu PC, para el juego.

Un launcher para **SA-MP y open.mp** que pesa poco, no instala nada y trae lo que siempre hacías a mano:<br>
mods con un clic, varias copias del juego, reconexión sin cerrar y capturas sin tirones.

[![Descargar para Windows](https://img.shields.io/badge/Descargar%20para%20Windows-omp--launcher.exe-2ea043?style=for-the-badge)](https://github.com/mendohub/open-multiplayer-launcher/releases/latest/download/omp-launcher.exe)
[![Instalador .msi](https://img.shields.io/badge/Instalador-.msi-897AF1?style=for-the-badge)](https://github.com/mendohub/open-multiplayer-launcher/releases/latest)

**Español** · [English](./README.en.md)

[![Versión](https://img.shields.io/github/v/release/mendohub/open-multiplayer-launcher?style=flat-square&label=versi%C3%B3n&color=897AF1)](https://github.com/mendohub/open-multiplayer-launcher/releases/latest)
[![Compilación](https://img.shields.io/github/actions/workflow/status/mendohub/open-multiplayer-launcher/build.yml?branch=master&style=flat-square&label=compilaci%C3%B3n)](https://github.com/mendohub/open-multiplayer-launcher/actions/workflows/build.yml)
![Windows 7/10/11](https://img.shields.io/badge/Windows-7%2F10%2F11-897AF1?style=flat-square)
![Hecho con Rust](https://img.shields.io/badge/hecho%20con-Rust-897AF1?style=flat-square&logo=rust&logoColor=white)
[![Licencia](https://img.shields.io/badge/licencia-MPL--2.0%20%2B%20marca-897AF1?style=flat-square)](./LICENSE)

<img src="./docs/images/es/servers.png" alt="Lista de servidores, con los jugadores, las reglas y el ping del servidor elegido" width="900">

[Por qué usarlo](#por-qué-te-va-a-gustar) · [Rendimiento](#rendimiento) · [Funciones](#todo-lo-que-puedes-hacer) · [Temas](#temas) · [**Instalación**](#descarga-e-instalación) · [Preguntas](#preguntas-frecuentes) · [Compilar](#compilar)

</div>

> [!IMPORTANT]
> **Esta es una versión modificada y no una versión oficial de open.mp.** Parte del [launcher de open.mp](https://github.com/openmultiplayer/launcher) y conserva su nombre, sus logos y sus iconos porque su [licencia](./LICENSE) solo permite distribuir versiones modificadas de esa manera. No está afiliada al equipo original ni cuenta con su respaldo.

<table align="center">
<tr>
<td align="center" valign="top" width="20%"><h3>20×</h3>menos memoria que el launcher original</td>
<td align="center" valign="top" width="20%"><h3>1</h3>archivo de 17,1 MB, sin nada que instalar</td>
<td align="center" valign="top" width="20%"><h3>14</h3>mods listos para instalar con un clic</td>
<td align="center" valign="top" width="20%"><h3>15</h3>temas, también con el aspecto clásico de SA-MP</td>
<td align="center" valign="top" width="20%"><h3>0</h3>telemetría: no envía nada sobre ti</td>
</tr>
</table>

## Por qué te va a gustar

<table>
<tr>
<td width="33%" valign="top">
<img src="./docs/images/icons/ping.svg" width="28" alt=""><br>
<b>Más PC para el juego</b><br>
Gasta unos 8,6 MB de memoria con la lista abierta. Mientras juegas se minimiza y no usa casi nada.
</td>
<td width="33%" valign="top">
<img src="./docs/images/icons/features.svg" width="28" alt=""><br>
<b>Directo al servidor</b><br>
Crea un acceso directo en el escritorio y entra con doble clic. Recuerda tu nombre, tu perfil y la contraseña de cada servidor.
</td>
<td width="33%" valign="top">
<img src="./docs/images/icons/update.svg" width="28" alt=""><br>
<b>¿Se cayó? Reconecta</b><br>
Pulsa ESC y elige <b>Reconectar</b>. Vuelves al servidor sin cerrar el juego ni esperar a que GTA cargue otra vez.
</td>
</tr>
<tr>
<td valign="top">
<img src="./docs/images/icons/mods.svg" width="28" alt=""><br>
<b>SA-MP y mods con un clic</b><br>
Nada de copiar archivos a mano. El launcher los instala, los desactiva y los quita, y devuelve los archivos que reemplazaron.
</td>
<td valign="top">
<img src="./docs/images/icons/profiles.svg" width="28" alt=""><br>
<b>Una copia para cada cosa</b><br>
Una para roleplay, otra para probar mods, otra con 0.3.DL. Cambia de una a otra con un botón.
</td>
<td valign="top">
<img src="./docs/images/icons/info.svg" width="28" alt=""><br>
<b>Te dice qué falló</b><br>
Si el juego se cierra por un error, ves qué archivo lo causó y de qué mod es, en vez de quedarte adivinando.
</td>
</tr>
</table>

## Rendimiento

Mientras juegas, cada MB que no usa el launcher queda para GTA. Esto es lo que consume cada uno, medido en el mismo equipo y de la misma forma:

<div align="center">
<picture>
<source media="(prefers-color-scheme: dark)" srcset="./docs/images/es/memory-dark.svg">
<img src="./docs/images/es/memory-light.svg" alt="Memoria usada. Con la lista abierta: launcher original 170 MB, este launcher 8,6 MB. Minimizado: launcher original 152 MB, este launcher 5,8 MB." width="760">
</picture>
</div>

| | Launcher original 1.8.0 | Este launcher 0.3.0 | Diferencia |
|---|:---:|:---:|:---:|
| **Memoria** con la lista abierta | 170 MB | **8,6 MB** | 20 veces menos |
| **Memoria** minimizado | 152 MB | **5,8 MB** | 26 veces menos |
| **Procesador** con la lista abierta | 1,4 % | **0,4 %** | 3 veces menos |
| **Procesador** minimizado | 0,5 % | **0 %** | |
| **Procesos** | 7 | **1** | |
| **Ejecutable** | 8,9 MB, y usa WebView2 | 17,1 MB, sin nada más | |

**¿Por qué tanta diferencia?** La interfaz del original es una página web, y para mostrarla abre un navegador (WebView2). Aquí todo es código nativo en Rust: la ventana la dibuja [Slint](https://slint.dev) en el mismo proceso, sin navegador ni JavaScript.

<details>
<summary><b>¿Cómo se midió?</b></summary>
<br>

Con la versión publicada de cada uno, la ventana del mismo tamaño y la lista de servidores cargada. La memoria es la privada, la que no se comparte con otros programas, sumando todos los procesos de cada launcher. El procesador es el promedio sobre el total del equipo. El original se midió el 29 de diciembre de 2026, y este el 2 de enero de 2027. En tu equipo los números pueden variar. Para repetirlo con este launcher está [`docs/tools/launcher.py`](./docs/tools/launcher.py).

</details>

## Todo lo que puedes hacer

### Encuentra tu servidor

Más de 1.500 servidores de SA-MP y open.mp, con búsqueda, orden y filtros. Elige uno y mira **quién está dentro, sus reglas y su ping en vivo** antes de entrar. Guarda tus favoritos, vuelve a los recientes o agrega uno por su dirección. El launcher también cuenta el tiempo que llevas jugado en cada uno.

<table>
<tr>
<td width="46%"><img src="./docs/images/es/connect.png" alt="Ventana para conectarse a un servidor, con el perfil y el usuario"></td>
<td width="54%"><img src="./docs/images/es/samp.png" alt="Ventana para cambiar la versión de SA-MP"></td>
</tr>
<tr>
<td align="center">Elige con qué perfil y qué nombre entrar.<br>La próxima vez lo recuerda</td>
<td align="center">¿Sin SA-MP, o con otra versión? Instala<br>0.3.7-R1, R3-1, R5 o 0.3.DL desde aquí</td>
</tr>
</table>

### Un menú de pausa pensado para SA-MP

El de GTA tiene opciones que en línea no sirven. Este tiene solo las que usas, en tu idioma, y la que siempre faltó: **Reconectar**. Si prefieres el original, lo recuperas con un interruptor.

<div align="center">
<img src="./docs/images/es/pause.png" alt="Menú de pausa con Continuar, Reconectar, Ver mapa, Opciones y Salir del juego" width="850">
</div>

### Juega a tu manera

Cada función es un interruptor. Enciende solo lo que quieras:

- **Primera persona** con la tecla V, a pie y en vehículo.
- **Campo de visión** de 20 a 120. También lo cambias mientras juegas, con `/fov`.
- **Sin cámara cinematográfica:** la tecla V pasa directo a la vista siguiente.
- **Sin pantalla de carga**, para entrar antes al servidor.
- **Mensajes de SA-MP en tu idioma**, en vez de los de siempre en inglés.
- **Discord:** muestra en qué servidor estás jugando.
- **Ajustes de SA-MP** sin escribir comandos: límite de FPS, líneas y tamaño del chat, hora de los mensajes y más.

<div align="center">
<img src="./docs/images/es/settings.png" alt="Ajustes, sección Funciones, con un interruptor para cada una" width="800">
</div>

### Mods sin complicaciones

**14 mods elegidos y ordenados por categorías**, con su portada, su autor y las versiones de SA-MP compatibles. Instala, actualiza, repara, desactiva o quita cada uno con un clic. Si necesita otro, se instalan los dos. Al quitarlo, vuelven los archivos que había reemplazado.

¿El tuyo no está? Pulsa **Instalar uno tuyo** y elige su `.zip`, `.7z` o `.rar`: el launcher pone cada archivo en su sitio y antes te muestra cuáles va a reemplazar. Nadie ha revisado ese archivo, así que usa solo los que sean de confianza.

<div align="center">
<img src="./docs/images/es/mods.png" alt="Pestaña Mods, con el catálogo" width="850">
<br><sub>Los mods se publican en <a href="https://github.com/mendohub/open-multiplayer-launcher-mods">open-multiplayer-launcher-mods</a>. Se usan bajo tu propia responsabilidad.</sub>
</div>

### Perfiles: una copia del juego para cada cosa

Cada perfil tiene su versión de SA-MP y sus mods. ¿Quieres probar algo sin riesgo? **Clona** uno entero con un clic. El launcher recuerda con cuál entras a cada servidor, y revisa si a Windows le falta DirectX 9 o Visual C++, para instalarlos por ti.

<div align="center">
<img src="./docs/images/es/profiles.png" alt="Pestaña Perfiles, con tres copias del juego" width="850">
</div>

### Capturas sin congelarse

Con F8 el juego ya no se detiene mientras guarda la imagen. Y si quieres, **cada captura guarda tres**: la completa, otra sin HUD ni chat, y otra solo con el chat y fondo transparente, lista para editar. Las ves todas en la galería, junto con tus chats, que tienen su propio buscador.

<div align="center">
<img src="./docs/images/es/gallery.png" alt="Galería con las capturas del juego" width="800">
</div>

### Cuando algo falla, lo sabes

**Diagnóstico** revisa lo que suele impedir que el juego abra y prepara un informe para pedir ayuda, sin contraseñas ni tu usuario. Y si el juego se queda colgado al cerrarse, el launcher termina el proceso por ti.

<div align="center">
<img src="./docs/images/es/diagnosis.png" alt="Diagnóstico, con la revisión del juego, SA-MP, los mods y los componentes de Windows" width="800">
</div>

## Temas

¿Echas de menos el cliente de siempre? **SA-MP clásico** tiene cada cosa donde la tenía el original, y también hay una versión oscura.

<table>
<tr>
<td width="50%"><img src="./docs/images/es/theme-classic.png" alt="Tema SA-MP clásico"></td>
<td width="50%"><img src="./docs/images/es/theme-classic-dark.png" alt="Tema SA-MP oscuro"></td>
</tr>
<tr>
<td align="center"><b>SA-MP clásico</b></td>
<td align="center"><b>SA-MP oscuro</b></td>
</tr>
<tr>
<td><img src="./docs/images/es/theme-98.png" alt="Tema Retro 98"></td>
<td><img src="./docs/images/es/theme-olive.png" alt="Tema Oliva"></td>
</tr>
<tr>
<td align="center"><b>Retro 98</b></td>
<td align="center"><b>Oliva</b></td>
</tr>
<tr>
<td colspan="2" align="center"><img src="./docs/images/es/theme-terminal.png" alt="Tema Terminal" width="50%"></td>
</tr>
<tr>
<td colspan="2" align="center"><b>Terminal</b></td>
</tr>
</table>

**Y hay diez más:** Original (el de las demás imágenes), Negro, Azul, Verde, Naranja, Rosa, open.mp, open.mp claro, Mono y Papel. Se cambian al instante en "Ajustes" > "Temas".

## Descarga e instalación

**Necesitas** Windows 7 SP1 o posterior (32 o 64 bits) y tu propia copia de GTA San Andreas, con el `gta_sa.exe` de la versión 1.0 US. SA-MP lo puede instalar el launcher.

1. **Descarga** [`omp-launcher.exe`](https://github.com/mendohub/open-multiplayer-launcher/releases/latest/download/omp-launcher.exe) y ponlo en una carpeta solo para él, por ejemplo `C:\Juegos\Launcher`.
2. **Ábrelo.** Si ya usabas el launcher original, copia sus ajustes y favoritos sin modificarlos.
3. En **Perfiles**, elige la carpeta de tu GTA San Andreas. Si no tiene SA-MP, usa **Instalar SA-MP**.
4. **Elige un servidor y juega.**

¿Windows o el antivirus se quejan? Es normal en un programa nuevo sin firma: [aquí está el motivo y qué hacer](#si-windows-o-el-antivirus-lo-bloquean).

### Portable o instalador

Son el mismo programa: elige uno. Descárgalos solo de [**Releases**](https://github.com/mendohub/open-multiplayer-launcher/releases/latest).

| | Portable | Instalador |
|---|---|---|
| **Archivo** | `omp-launcher.exe` | `omp-launcher-VERSIÓN.msi` |
| **Para quién** | Quieres un solo archivo, o no instalar nada | Quieres accesos directos y desinstalarlo desde Windows |
| **Dónde queda** | En la carpeta que elijas, con sus ajustes y descargas al lado | En `%LOCALAPPDATA%\Programs\Open Multiplayer Launcher` |
| **Permisos de administrador** | No | No |
| **Para quitarlo** | Borra la carpeta. Si activaste los enlaces, desactívalos antes en "Ajustes" > "Avanzado" | En "Configuración" > "Aplicaciones" de Windows. Conserva `omp-launcher.json`, con tus ajustes y favoritos |

> En Windows 7 solo está probada la instalación del launcher y de sus componentes (SP1 de 32 bits). Todavía no se ha probado lanzar el juego.

<details>
<summary><b>Recomendaciones para evitar conflictos</b></summary>
<br>

- **No uses el portable y el instalador a la vez.** Cada uno tiene sus ajustes y sus favoritos, y si uno está abierto, al abrir el otro aparece el primero.
- **No pongas el portable** en `Archivos de programa`, en una carpeta sincronizada (OneDrive, Google Drive) ni dentro de la carpeta del juego. Para moverlo, ciérralo y mueve la carpeta entera.
- **Pon el juego fuera de `Archivos de programa`**, por ejemplo en `C:\Juegos`. Así no hacen falta permisos de administrador para jugar ni para instalar mods.
- **Si ya usas el launcher original de open.mp**, puedes conservarlo. Cierra uno antes de abrir el otro. Los enlaces `samp://` los abre el último launcher que los registró.
- **Antes de instalar mods**, haz una copia de la carpeta del juego. Si ya tiene mods puestos a mano, es mejor crear otro perfil con una copia limpia o clonar alguno que ya tengas.
- **Si el juego no abre**, mira en "Perfiles" > "Componentes" si falta DirectX o Visual C++. El launcher los puede instalar.
- **Para empezar de cero**, usa «Borrar todos los datos» en "Ajustes" > "Avanzado". Tus juegos no se tocan.

</details>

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

## Preguntas frecuentes

<details>
<summary><b>¿Puedo volver al launcher original?</b></summary>
<br>

Cuando quieras. Este no lo desinstala ni cambia sus ajustes: solo los copia la primera vez. Puedes tener los dos y usar uno a la vez.

</details>

<details>
<summary><b>¿Qué tiene el original que este no?</b></summary>
<br>

Es el oficial, con el respaldo del equipo de open.mp. También está traducido a más de 30 idiomas, mientras que este tiene español, inglés y portugués, y tiene soporte para Wine, donde este no está probado.

</details>

<details>
<summary><b>¿Me pueden banear por usarlo?</b></summary>
<br>

Ninguna función da información ni acciones que el servidor no permita. Aun así, cada servidor tiene sus reglas, y algunos no aceptan ciertos mods, la primera persona o un campo de visión distinto. Ante la duda, pregunta a su equipo. Casi todas esas opciones vienen apagadas.

</details>

<details>
<summary><b>¿Se actualiza solo?</b></summary>
<br>

Solo si tú quieres. Te avisa cuando hay una versión nueva del launcher o de un mod, y tú decides. Si prefieres no ocuparte, activa las actualizaciones automáticas en "Ajustes" > "Funciones".

</details>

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
<summary><b>¿Abre los enlaces <code>samp://</code>?</b></summary>
<br>

Sí, y los `omp://`, si los activas en "Ajustes" > "Avanzado". Viene apagado para no quitárselos a otro launcher sin preguntarte.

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

El código es abierto: puedes leerlo, compilarlo y proponer cambios.

<details>
<summary><b>Requisitos, comandos y estructura del proyecto</b></summary>
<br>

Necesitas:

- Rust, instalado con [`rustup`](https://www.rust-lang.org/tools/install). `native/rust-toolchain.toml` elige la versión y el destino.
- Microsoft C++ Build Tools, con **Desarrollo para el escritorio con C++** y el SDK de Windows.

Ejecuta [`build.bat`](./build.bat) y el launcher queda en `portable/omp-launcher.exe`. Es de 32 bits (`i686-win7-windows-msvc`), como el juego, porque tiene que cargar SA-MP en él.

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
│   ├── dev/                # Documentación para desarrollar (en inglés)
│   └── tools/              # Hace las imágenes, el gráfico y las mediciones de esta página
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
- La interfaz usa [Slint](https://slint.dev) con su licencia gratuita, que pide mostrar esta insignia en una página pública al distribuir el launcher.

<a href="https://slint.dev"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-dark.svg"><img alt="#MadeWithSlint" src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-light.svg" height="97"></picture></a>

<div align="center">

**¿Listo para jugar?**

[![Descargar para Windows](https://img.shields.io/badge/Descargar%20para%20Windows-omp--launcher.exe-2ea043?style=for-the-badge)](https://github.com/mendohub/open-multiplayer-launcher/releases/latest/download/omp-launcher.exe)

</div>

# Publicar versiones del launcher y mods

El launcher lee los releases de dos repositorios, escritos en `native/src/github.rs`, y los de los autores que están en ese mismo archivo:

| Repositorio | Qué contiene |
|---|---|
| `mendohub/open-multiplayer-launcher` | Versiones del launcher |
| `mendohub/open-multiplayer-launcher-mods` | Mods |

**Los dos tienen que ser públicos.** GitHub no muestra los releases de un repositorio privado, y el launcher se comporta como si no hubiera ninguno. Nunca se lee nada de los repositorios de open.mp.

En ambos casos se ignoran los borradores (*draft*) y los marcados como *pre-release*: sirven para preparar algo sin que le llegue a nadie. GitHub calcula solo el SHA-256 de cada archivo que subes, y el launcher no usa nada que no coincida.

## Una versión del launcher

1. Sube el número de `version` en `native/Cargo.toml`, por ejemplo a `0.4.0`, y ejecuta `cargo check` una vez en `native/`, para que `Cargo.lock` tenga el mismo.
2. Ejecuta `build.bat` y después `build_installer.bat`. Los dos usan el mismo ejecutable, sin la carpeta de tu usuario dentro.
3. Prueba los dos antes de publicarlos: `cargo test`, abrir el portable en una carpeta vacía, entrar al juego, e instalar, actualizar y desinstalar el `.msi`.
4. En GitHub, crea un release con la etiqueta `v0.4.0`: el mismo número, con una `v` delante.
5. Adjunta `portable/omp-launcher.exe`, sin cambiarle el nombre, y `dist/omp-launcher-0.4.0.msi`. El launcher se actualiza solo con el primero, también si se instaló con el `.msi`.
6. Escribe las novedades en la descripción, en español y empezando por `## Changelog 0.4.0`. Se ven en la ventana de la actualización, que solo entiende títulos, listas y negritas: sin tablas, enlaces con texto ni HTML, y solo los primeros 3000 caracteres.
7. Anota la versión en [dev/status.md](./dev/status.md#versions), y revisa si los números y las imágenes de los dos README siguen siendo ciertos.

Es más seguro hacerlo como borrador, comprobar que están los dos archivos y publicarlo entonces: un release publicado sin el `.exe` no sirve para actualizar.

Se ofrece a quien tenga un número menor. Algunas personas tienen una 0.2.0 que se retiró, así que nunca uses un número menor que 0.3.0. Si olvidas el paso 1, quien ya tenga ese mismo archivo no volverá a recibirlo.

## Un mod

Cada versión de un mod es un release del repositorio de mods. La etiqueta es `identificador-versión`:

- `cleo-4.4.4`, `moonloader-0.26.5-beta`, `sampfuncs-5.4.1`.
- El identificador solo tiene minúsculas, números y guiones, y no cambia nunca entre versiones. La versión empieza en el primer guion seguido de un número.

Se adjuntan tres archivos:

| Archivo | Contenido |
|---|---|
| `mod.json` | La información. Hay una plantilla en [`mod.json`](./mod.json) |
| Un `.zip`, con cualquier nombre | Los archivos del mod, tal como van en la carpeta del juego |
| Un `.png` o `.jpg`, con cualquier nombre | La portada. Mejor de unos 1280 × 576 píxeles, y de menos de 8 MB. Es opcional |

Dentro del `.zip`, `CLEO.asi` tiene que estar en la raíz y no en una carpeta `CLEO 4/`.

### `mod.json`

| Campo | Qué es |
|---|---|
| `name` | Nombre. El único obligatorio |
| `author`, `website` | Autor y página web |
| `description` | Texto en `es`, `pt` y `en`. Si falta uno, se muestra otro |
| `samp` | Versiones compatibles: `0.3.7-R1`, `0.3.7-R2`, `0.3.7-R3`, `0.3.7-R3-1`, `0.3.7-R4`, `0.3.7-R5`, `0.3.DL`. Vacío: todas |
| `requires` | Identificadores de otros mods que necesita. Se instalan con él |
| `keep` | Archivos de configuración, o carpetas terminadas en `/`, que no se reemplazan al reparar o actualizar |
| `detect` | Archivos que indican que el juego ya lo tiene, aunque no lo instalara el launcher |
| `variants` | Solo para mods que son distintos en cada versión de SA-MP. Está explicado abajo |

### Mods distintos para cada versión de SA-MP

Algunos mods, como SAMPFUNCS, traen un archivo para cada versión de SA-MP. Todos van en el mismo `.zip`, cada uno en su carpeta, y `variants` dice qué carpeta corresponde a cada versión:

```json
"variants": {
  "0.3.7-R1": "SA-MP 0.3.7-R1",
  "0.3.7-R5": "SA-MP 0.3.7-R5"
}
```

- El launcher mira qué SA-MP tiene el perfil y pone en la carpeta del juego solo el contenido de esa carpeta. Lo que está fuera de ellas se instala siempre.
- Si después cambia el SA-MP del perfil, el mod aparece como "Para otro SA-MP" y el botón **Actualizar** pone el que corresponde.
- Si no hay carpeta para la versión del perfil, no se puede instalar.
- No hace falta escribir `samp`: se usan las versiones de `variants`.

### Mods para la carpeta `modloader`

Dentro del `.zip` van en `modloader/Nombre_del_mod/`, y `mod.json` lleva `"requires": ["modloader"]`. Así se instala también Mod Loader si falta.

Si dos mods traen el mismo archivo en la misma ruta, lo comparten: solo se borra al desinstalar el último que lo usa.

### Mods que se descargan del repositorio de su autor

El `.zip` puede salir de los releases del autor en vez de este repositorio. Así funciona ModernCore: aquí solo está su ficha.

```json
"source": "xKumorio/ModernCore",
"settings": { "ModernCore.ini": "[ModernCore]\r\nTelemetry=0\r\n" }
```

- El release de la ficha lleva `mod.json` y la portada, sin `.zip`. Su versión no se muestra: `moderncore-1` sirve siempre, y solo hace falta otro (`moderncore-2`) para cambiar la ficha.
- La versión y el archivo son los del último release del autor que tenga un `.zip`. Las versiones nuevas se ofrecen en cuanto el autor las publica, sin hacer nada aquí.
- El autor tiene que estar en `AUTHORS`, en `native/src/github.rs`. Si no, el mod no aparece.
- El SHA-256 es el que calcula GitHub al subir el archivo: asegura que llega completo, pero nadie revisa antes lo que publica el autor.
- `settings` es opcional: el texto de los archivos de configuración con los que se instala. Si el usuario ya tiene ese archivo, se queda el suyo.
- El `.zip` del autor tiene que traer los archivos tal como van en la carpeta del juego.

### Actualizar o retirar un mod

- **Actualizar:** crea otro release con la versión nueva. De cada mod se muestra el publicado más tarde.
- **Retirar:** borra todos sus releases. Quien lo tenga instalado lo podrá desinstalar.

### Essentials Pack

Lleva dentro otros mods del catálogo, y mientras está instalado el launcher no deja instalarlos aparte. Por eso tiene que ir siempre al día: al publicar un mod que incluye, la tarea `.github/workflows/packs.yml` del repositorio de mods publica sola otra versión del pack (`essentials-pack-VERSIÓN-N`). Después de publicar un mod, comprueba que esa tarea terminó bien.

CrashInfo, RepairGTA, RunDLL32 Fix y NoDEP también van dentro y no están en el catálogo: esos se actualizan a mano. Widescreen Fix y Windowed Mode se dejaron fuera a propósito.

### Categorías y orden

`categories.json`, en la raíz del repositorio de mods, dice en qué categoría va cada uno. En cada una salen primero los packs y después los mods subidos más tarde, contando su primer release.

## Qué hace el launcher en la carpeta del juego

- `omp-launcher-mods.json` tiene la lista de lo que instaló.
- `omp-launcher-backup/` guarda los archivos que un mod reemplazó. Vuelven a su sitio al desinstalarlo.
- Si algo falla a la mitad, todo queda como estaba.
- Un `.zip` no puede reemplazar `gta_sa.exe` ni `samp.dll`, ni escribir fuera de la carpeta del juego.

## Antes de publicar un mod

Comprueba que su licencia o su autor permitan volver a distribuirlo.

## Probar sin publicar

Con la variable de entorno `OMP_LAUNCHER_TEST_SERVER` al compilar (por ejemplo `http://127.0.0.1:8765`), el launcher lee los releases de ese servidor en vez de GitHub. Esa copia no es para distribuir.

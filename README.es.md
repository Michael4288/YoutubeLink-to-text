# Texto de YouTube

[Read this README in English](README.md).

Aplicación de escritorio para Windows que obtiene y copia subtítulos disponibles de YouTube. Pega el enlace del video, elige los idiomas y pulsa **Obtener texto**. No descarga el video.

## Funciones

- Ventana sencilla con campo para el enlace y cuadro de texto copiable.
- Consulta las pistas de subtítulos que ofrece cada video y elige una o más antes de obtenerlas. Se selecciona español por defecto, o inglés si el video no tiene subtítulos en español.
- Herramienta de consola para ejecutar la extracción desde PowerShell.
- Deno y `yt-dlp` se descargan en la carpeta del proyecto; no necesitas instalarlos ni añadirlos al `PATH`.

La aplicación acepta enlaces HTTP o HTTPS de videos con los formatos `watch`, `shorts`, `live` y `embed` de YouTube, incluidos sus subdominios, además de enlaces `youtu.be`. Rechaza enlaces que solo apunten a listas y otros hosts antes de iniciar `yt-dlp`.

## Requisitos

- Windows 10 u 11 de 64 bits para ejecutar la aplicación.
- Para compilar desde el código fuente: PowerShell, conexión a Internet y GCC para Windows (MinGW-w64) disponible como comando `gcc`.

Rustup usa `rsproxy.cn` como espejo de descarga. Las herramientas locales se guardan en `.tools/` y no se instalan globalmente.

## Descargar la aplicación lista para usar

Descarga el [paquete más reciente para Windows x64](https://github.com/Michael4288/YoutubeLink-to-text/releases/latest/download/texto-youtube-windows-x64.zip), extrae el ZIP y mantén sus cuatro archivos juntos en la misma carpeta. Haz doble clic en `texto-youtube.exe` para abrir la aplicación. No necesitas instalar Rust, Node.js ni Deno.

El mismo Release incluye un MSI por usuario con versión en el nombre (`texto-youtube-windows-x64-X.Y.Z.msi`). Haz doble clic para instalarlo en `%LOCALAPPDATA%\Programs\TextoYoutube`, sin privilegios de administrador. Un MSI más reciente actualiza la instalación existente. Desinstálalo desde **Configuración > Aplicaciones > Aplicaciones instaladas**. Para reparar la instalación, ejecuta `msiexec /fa "ruta\a\texto-youtube-windows-x64-X.Y.Z.msi"`. La desinstalación elimina la aplicación y el acceso directo, pero conserva las preferencias de `%APPDATA%\TextoYoutube` y los archivos externos a la carpeta de instalación. Elige el ZIP si prefieres la versión portátil sin instalador.

Para usar la aplicación de consola, abre PowerShell en la carpeta extraída y ejecuta:

```powershell
.\texto-youtube-cli.exe "https://www.youtube.com/watch?v=ID_DEL_VIDEO" es,en
```

## Compilar desde el código fuente

Abre PowerShell en la carpeta del proyecto y ejecuta:

```powershell
.\setup.ps1
.\build.ps1
```

La configuración descarga Rust, `yt-dlp` y Deno dentro de `.tools/`. La compilación coloca los ejecutables en `target\release`.

## Abrir la aplicación

Haz doble clic en `target\release\texto-youtube.exe`, o ejecútalo desde PowerShell:

```powershell
.\target\release\texto-youtube.exe
```

Al compartir la aplicación, mantén juntos estos cuatro archivos: `texto-youtube.exe`, `texto-youtube-cli.exe`, `yt-dlp.exe` y `deno.exe`.

## Elegir idiomas de subtítulos

1. Pega un enlace de YouTube y pulsa **Buscar idiomas**.
2. La lista muestra las pistas manuales y automáticas disponibles. Se selecciona español por defecto; si no existe, inglés; y si tampoco está, la primera pista disponible.
3. Elige una o más pistas. Mantén **Ctrl** mientras haces clic para agregar o quitar pistas y luego pulsa **Obtener texto**. Cada pista obtenida aparece en el resultado con su código de idioma.

Usa el filtro local sobre la lista para buscar por código de idioma, nombre visible o fuente manual/automática. Filtrar no cambia las selecciones: las pistas seleccionadas siguen seleccionadas aunque queden ocultas y se incluyen al obtener la transcripción.

Para procesar varios videos, pega una URL por línea. Busca los idiomas para cargar las pistas del primer enlace válido, selecciona los idiomas que se aplicarán a la cola y pulsa **Preparar cola**. Revisa las líneas inválidas en el resultado y pulsa **Iniciar cola** para procesar los enlaces válidos en orden. La app continúa si falla un video. **Cancelar cola** detiene el proceso `yt-dlp`, limpia sus archivos temporales y marca los videos pendientes como cancelados. Puedes copiar el resultado combinado con **Copiar texto**.

Pulsa **Guardar texto**, junto a **Copiar texto**, para guardar exactamente el contenido visible como texto UTF-8. El diálogo sugiere `transcript-<id-del-video>.txt`; cancelar no cambia el resultado.

Al iniciar la descarga, la aplicación recuerda los códigos elegidos en `%APPDATA%\TextoYoutube\preferences.json`. En la siguiente búsqueda selecciona todos los idiomas guardados que ofrezca el video. Si ninguno está disponible, usa español, luego inglés y finalmente la primera pista. Borra `preferences.json` para restablecer esta preferencia; el archivo solo guarda códigos de idioma.

La aplicación consulta qué pistas existen antes de descargar subtítulos. No descarga todas las pistas automáticamente. Para reducir errores por límite de solicitudes, espera entre solicitudes y reintenta las solicitudes HTTP fallidas. Si YouTube responde HTTP 429, espera unos minutos antes de volver a intentarlo.

Se quitan las etiquetas de WebVTT y se decodifican entidades comunes, como comillas, espacios no separables y referencias numéricas decimales o hexadecimales válidas. Las entidades desconocidas o malformadas se conservan visibles.
Los archivos de subtítulos descargados se guardan en una carpeta temporal por solicitud y se eliminan al terminar la recuperación.

## Usar la consola

El argumento de idiomas es opcional. Si lo omites, se solicitan subtítulos en español e inglés:

Usa `--help` o `-h` para ver el uso, y `--version` o `-V` para mostrar la versión del paquete. Los errores de uso van a stderr y terminan con el código 2.
Ejecuta la suite de regresión sin red desde la carpeta del proyecto con `cargo test --locked`.

```powershell
.\target\release\texto-youtube-cli.exe "https://www.youtube.com/watch?v=ID_DEL_VIDEO" es,en
```

## Límites y solución de problemas

- Solo se pueden obtener subtítulos publicados por el canal o generados automáticamente. Si no hay subtítulos en los idiomas elegidos, la aplicación no puede crear una transcripción.
- Si YouTube devuelve HTTP 429, limitó temporalmente las solicitudes. Espera unos minutos antes de volver a intentar y solicita solo los idiomas necesarios.
- Si falta `yt-dlp.exe` o `deno.exe`, ejecuta `setup.ps1` y luego `build.ps1` otra vez.
- Si la configuración no puede descargar las herramientas, comprueba la conexión a Internet y vuelve a ejecutar `setup.ps1`.

## Archivos locales

`.tools/` contiene las herramientas locales y `target/` los ejecutables compilados. Git ignora ambas carpetas; `Cargo.lock` se conserva en el repositorio.

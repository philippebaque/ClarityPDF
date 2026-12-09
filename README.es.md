[English](README.md) | [Français](README.fr.md) | Español | [Italiano](README.it.md) | [Deutsch](README.de.md)

# ClarityPDF

Una aplicación de escritorio ligera para comprimir archivos PDF en local en macOS, Windows y Linux, sin volver borrosos los textos ni los documentos escaneados. Desarrollada con Rust y Tauri.

## Por qué

Muchos compresores bajan las imágenes a 72 DPI por defecto: el archivo ocupa menos, pero el texto escaneado deja de leerse bien. ClarityPDF mantiene intactas las fuentes y los gráficos vectoriales, y solo reduce las imágenes respetando límites mínimos de resolución (135 DPI como mínimo).

## Qué hace

- Muestra el tamaño original, el número de páginas y de imágenes antes de comprimir.
- Calcula el tamaño final real y el porcentaje de reducción para cuatro niveles:
  - **Sin pérdida**: limpia objetos sobrantes y recomprime flujos sin modificar las imágenes.
  - **Alta calidad**: limita las imágenes a 220 DPI (calidad JPEG 88).
  - **Equilibrado**: limita las imágenes a 165 DPI (calidad JPEG 80).
  - **Compacto**: limita las imágenes a 135 DPI (calidad JPEG 72).
- Al hacer clic en cualquier nivel, muestra la vista previa real del resultado (con zoom y comparación lado a lado con el original) antes de guardar.
- Pregunta dónde guardar el archivo si todavía no has definido una carpeta predeterminada en los ajustes.
- Funciona sin conexión, con interfaz en español, inglés, francés, italiano y alemán.
- Usa Ghostscript automáticamente como respaldo si está instalado en el equipo para formatos como JPEG 2000 (`JPXDecode`).

## Descargas

Los instaladores están disponibles en la página de [Releases](https://github.com/philippebaque/ClarityPDF/releases):

- **macOS** (Universal Apple Silicon + Intel): `.dmg` o con Homebrew:
  ```bash
  brew install --cask --no-quarantine philippebaque/tap/claritypdf
  ```
- **Windows** (x64): `.zip` portable, `.msi` o `.exe`
- **Linux** (x64): `.AppImage`, `.deb` o `.rpm`

## Compilar desde el código fuente

Necesitas Node.js 20+ y Rust (`rustup` / `cargo`). En Linux también hacen falta los paquetes de desarrollo de WebKitGTK (`libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`).

```bash
npm install
npm run tauri dev
```

Para generar el paquete final:

```bash
npm run tauri build
```

Para un binario universal de macOS (Apple Silicon + Intel):

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
npm run tauri build -- --target universal-apple-darwin
```

## Autor

Philippe BAQUÉ — philippe@baque.fr

English | [Français](README.fr.md) | [Español](README.es.md) | [Italiano](README.it.md) | [Deutsch](README.de.md)

# ClarityPDF

A small desktop app to shrink PDF files locally on macOS, Windows, and Linux without turning text or scans blurry. Built with Rust and Tauri.

## Why

Many PDF compressors drop images down to 72 DPI by default, which saves space at the cost of making scanned text hard to read. ClarityPDF keeps fonts and vector graphics untouched and only downsamples raster images down to safe DPI thresholds (135 DPI minimum).

## What it does

- Shows the original file size, page count, and image count before you compress anything.
- Computes the exact output size and reduction percentage for four presets:
  - **Lossless**: cleans up unused objects and recompresses streams, without touching images.
  - **High Quality**: caps image resolution at 220 DPI (JPEG quality 88).
  - **Balanced**: caps image resolution at 165 DPI (JPEG quality 80).
  - **Compact**: caps image resolution at 135 DPI (JPEG quality 72).
- Lets you click any preset to preview the actual compressed pages (with zoom and side-by-side comparison) before saving.
- Asks where to save the output file if you haven't set a default folder in Settings yet.
- Works offline in English, French, Spanish, Italian, and German.
- Uses Ghostscript automatically when available on the system as a fallback for formats like JPEG 2000 (`JPXDecode`).

## Downloads

Installers are published on the [Releases](https://github.com/philippebaque/ClarityPDF/releases) page:

- **macOS** (Universal Apple Silicon + Intel): `.dmg` or via Homebrew:
  ```bash
  brew install --cask --no-quarantine philippebaque/tap/claritypdf
  ```
- **Windows** (x64): portable `.zip`, `.msi`, or `.exe`
- **Linux** (x64): `.AppImage`, `.deb`, or `.rpm`

## Building from source

You need Node.js 20+ and a Rust toolchain. On Linux, you also need the WebKitGTK development packages (`libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`).

```bash
npm install
npm run tauri dev
```

To build a release package:

```bash
npm run tauri build
```

For a macOS Universal binary (Apple Silicon + Intel):

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
npm run tauri build -- --target universal-apple-darwin
```

## Author

Philippe BAQUÉ — philippe@baque.fr

# ClarityPDF

Desktop application for compressing PDF files locally on macOS, Windows, and Linux, built with Rust and Tauri.

Text and vector graphics are kept intact. Raster images are downsampled and re-encoded only above safe DPI floors (135 DPI minimum) so scanned pages and small text remain readable.

## Features

- Displays original file size, page count, and embedded image count before compression.
- Computes actual output size and compression ratio for four presets:
  - **Lossless**: stream recompression and object cleanup only, no image resampling.
  - **High Quality**: up to 220 DPI, JPEG quality 88.
  - **Balanced**: up to 165 DPI, JPEG quality 80.
  - **Compact**: up to 135 DPI, JPEG quality 72.
- Live preview for each preset with page navigation, zoom, and original/compressed comparison.
- Configurable default output folder (prompts on save if none is set yet).
- Interface available in English, French, Spanish, Italian, and German.
- Runs offline; optional Ghostscript (`gs`) fallback is used automatically if installed on the system for formats such as JPEG 2000 (`JPXDecode`).

## Installation

Prebuilt packages are available on the [Releases](https://github.com/philippebaque/ClarityPDF/releases) page:

- **macOS** (Universal Apple Silicon + Intel): `.dmg`
- **Windows** (x64): portable `.zip`, `.msi`, or `.exe` installer
- **Linux** (x64): `.AppImage`, `.deb`, or `.rpm`

## Building from source

Requirements:

- Node.js 20+
- Rust toolchain (`rustup` / `cargo`)
- On Linux: `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`

```bash
npm install
npm run tauri dev
```

To build a release bundle:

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

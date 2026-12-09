[English](README.md) | [Français](README.fr.md) | [Español](README.es.md) | [Italiano](README.it.md) | Deutsch

# ClarityPDF

Eine schlanke Desktop-App zum lokalen Komprimieren von PDF-Dateien unter macOS, Windows und Linux, ohne dass Texte oder Scans unscharf werden. Entwickelt mit Rust und Tauri.

## Warum

Viele PDF-Kompressoren rechnen Bilder standardmäßig auf 72 DPI herunter. Das spart zwar Platz, macht gescannten Text aber oft unleserlich. ClarityPDF lässt Schriften und Vektorgrafiken unangetastet und skaliert Rasterbilder nur bis zu sicheren DPI-Untergrenzen (mindestens 135 DPI).

## Funktionen

- Zeigt Dateigröße, Seitenzahl und Anzahl der Bilder bereits vor dem Komprimieren an.
- Berechnet die exakte Zielgröße und Ersparnis für vier Stufen:
  - **Verlustfrei**: bereinigt ungenutzte Objekte und komprimiert Streams neu, ohne Bilder anzutasten.
  - **Hohe Qualität**: begrenzt Bilder auf 220 DPI (JPEG-Qualität 88).
  - **Ausgewogen**: begrenzt Bilder auf 165 DPI (JPEG-Qualität 80).
  - **Kompakt**: begrenzt Bilder auf 135 DPI (JPEG-Qualität 72).
- Ein Klick auf eine Stufe zeigt sofort die echte Vorschau des Ergebnisses (mit Zoom und direktem Vergleich zum Original).
- Fragt beim Speichern nach dem Zielort, solange in den Einstellungen noch kein Standardordner festgelegt wurde.
- Arbeitet komplett offline auf Deutsch, Englisch, Französisch, Spanisch und Italienisch.
- Nutzt bei Bedarf automatisch Ghostscript als Fallback, falls auf dem System installiert (etwa für JPEG 2000 / `JPXDecode`).

## Downloads

Fertige Pakete gibt es unter [Releases](https://github.com/philippebaque/ClarityPDF/releases):

- **macOS** (Universal Apple Silicon + Intel): `.dmg` oder über Homebrew:
  ```bash
  brew install --cask --no-quarantine philippebaque/tap/claritypdf
  ```
- **Windows** (x64): portables `.zip`, `.msi` oder `.exe`
- **Linux** (x64): `.AppImage`, `.deb` oder `.rpm`

## Selbst kompilieren

Benötigt werden Node.js 20+ und Rust (`rustup` / `cargo`). Unter Linux zusätzlich die WebKitGTK-Entwicklungspakete (`libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`).

```bash
npm install
npm run tauri dev
```

Release-Paket erstellen:

```bash
npm run tauri build
```

Für ein universelles macOS-Binary (Apple Silicon + Intel):

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
npm run tauri build -- --target universal-apple-darwin
```

## Autor

Philippe BAQUÉ — philippe@baque.fr

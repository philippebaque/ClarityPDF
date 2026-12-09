[English](README.md) | Français | [Español](README.es.md) | [Italiano](README.it.md) | [Deutsch](README.de.md)

# ClarityPDF

Une petite application bureau pour réduire le poids de vos fichiers PDF en local sur macOS, Windows et Linux, sans rendre les textes ou les scans flous. Développée en Rust et Tauri.

## Pourquoi

Beaucoup d'outils de compression descendent les images à 72 DPI par défaut : le fichier est léger, mais les pages scannées deviennent vite illisibles. ClarityPDF laisse les polices et les tracés vectoriels intacts, et ne réduit les images qu'en respectant des planchers de résolution sûrs (135 DPI minimum).

## Fonctionnement

- Affiche la taille d'origine, le nombre de pages et le nombre d'images dès l'ouverture du PDF.
- Calcule la taille réelle obtenue et le taux de compression pour quatre niveaux :
  - **Sans perte** : nettoie les objets inutiles et recompresse les flux sans toucher aux images.
  - **Haute qualité** : plafonne les images à 220 DPI (qualité JPEG 88).
  - **Équilibré** : plafonne les images à 165 DPI (qualité JPEG 80).
  - **Compact** : plafonne les images à 135 DPI (qualité JPEG 72).
- Permet de cliquer sur chaque niveau pour afficher l'aperçu réel du résultat (avec zoom et comparaison côte à côte avec l'original) avant d'enregistrer.
- Propose un choix de sauvegarde s'il n'y a pas encore de dossier par défaut configuré dans les paramètres.
- Fonctionne entièrement hors ligne, avec une interface en français, anglais, espagnol, italien et allemand.
- Utilise Ghostscript automatiquement en repli s'il est installé sur la machine pour certains formats comme le JPEG 2000 (`JPXDecode`).

## Téléchargement

Les installateurs sont disponibles dans la section [Releases](https://github.com/philippebaque/ClarityPDF/releases) :

- **macOS** (Universel Apple Silicon + Intel) : `.dmg` ou via Homebrew :
  ```bash
  brew install --cask --no-quarantine philippebaque/tap/claritypdf
  ```
- **Windows** (x64) : `.zip` portable, `.msi` ou `.exe`
- **Linux** (x64) : `.AppImage`, `.deb` ou `.rpm`

## Compiler depuis les sources

Prérequis : Node.js 20+ et Rust (`rustup` / `cargo`). Sous Linux, il faut aussi les paquets de développement WebKitGTK (`libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`).

```bash
npm install
npm run tauri dev
```

Pour générer un paquet de distribution :

```bash
npm run tauri build
```

Pour un binaire macOS universel (Apple Silicon + Intel) :

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
npm run tauri build -- --target universal-apple-darwin
```

## Auteur

Philippe BAQUÉ — philippe@baque.fr

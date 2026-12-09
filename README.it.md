[English](README.md) | [Français](README.fr.md) | [Español](README.es.md) | Italiano | [Deutsch](README.de.md)

# ClarityPDF

Una piccola app desktop per ridurre le dimensioni dei file PDF in locale su macOS, Windows e Linux, evitando che testi e scansioni diventino sfocati. Scritta in Rust e Tauri.

## Perché

Molti compressori riducono le immagini a 72 DPI in modo predefinito: il file pesa meno, ma i testi scansionati diventano difficili da leggere. ClarityPDF lascia intatti font e grafica vettoriale, e ridimensiona le immagini solo fino a soglie minime di risoluzione sicure (almeno 135 DPI).

## Come funziona

- Mostra la dimensione originale, il numero di pagine e di immagini prima di comprimere.
- Calcola la dimensione finale reale e la percentuale di riduzione per quattro livelli:
  - **Senza perdita**: rimuove gli oggetti inutili e ricomprime i flussi senza toccare le immagini.
  - **Alta qualità**: limita le immagini a 220 DPI (qualità JPEG 88).
  - **Bilanciato**: limita le immagini a 165 DPI (qualità JPEG 80).
  - **Compatto**: limita le immagini a 135 DPI (qualità JPEG 72).
- Facendo clic su un livello, mostra subito l'anteprima reale del risultato (con zoom e confronto affiancato con l'originale) prima del salvataggio.
- Chiede dove salvare il file se non è stata ancora impostata una cartella predefinita nelle impostazioni.
- Funziona offline, con interfaccia in italiano, inglese, francese, spagnolo e tedesco.
- Usa automaticamente Ghostscript se presente sul sistema per gestire formati come JPEG 2000 (`JPXDecode`).

## Download

I pacchetti pronti sono disponibili nella pagina [Releases](https://github.com/philippebaque/ClarityPDF/releases):

- **macOS** (Universale Apple Silicon + Intel): `.dmg` oppure tramite Homebrew:
  ```bash
  brew install --cask --no-quarantine philippebaque/tap/claritypdf
  ```
- **Windows** (x64): `.zip` portatile, `.msi` o `.exe`
- **Linux** (x64): `.AppImage`, `.deb` o `.rpm`

## Compilazione dai sorgenti

Servono Node.js 20+ e Rust (`rustup` / `cargo`). Su Linux sono necessari anche i pacchetti di sviluppo WebKitGTK (`libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`).

```bash
npm install
npm run tauri dev
```

Per compilare il pacchetto di rilascio:

```bash
npm run tauri build
```

Per un binario universale macOS (Apple Silicon + Intel):

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
npm run tauri build -- --target universal-apple-darwin
```

## Autore

Philippe BAQUÉ — philippe@baque.fr

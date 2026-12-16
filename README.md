# FlexUML

**Sketch UML 2.5 desktop, salvati in Markdown.**

FlexUML è un'applicazione desktop cross-platform (Linux, Windows, macOS) per disegnare tutti i **14 diagrammi UML 2.5** su una tela drag & drop moderna. Ogni diagramma vive in un file `.md` leggibile e modificabile a mano: il Markdown e la tela sono sincronizzati in modo **bidirezionale**.

![Editor di FlexUML](docs/assets/editor-dark.png)

## Caratteristiche

- **14 tipi di diagramma UML 2.5**: classi, oggetti, componenti, struttura composita, pacchetti, deployment, profili, casi d'uso, attività, macchina a stati, sequenza, comunicazione, panoramica delle interazioni, timing.
- **Catalogo UML completo**: 52 elementi e 29 relazioni, con forme, default, palette e validazione generati da un'unica fonte di verità nel dominio.
- **Tela interattiva**: trascinamento dalla palette o sulla tela, spostamento, ridimensionamento, connessioni da porta o click-click, pan/zoom, adattamento alla vista, selezione con inspector contestuale, annulla/ripristina, copia/duplica/elimina.
- **Markdown bidirezionale**: frontmatter YAML + descrizione Markdown + blocco ```` ```flexuml ```` con il modello completo (elementi, relazioni, posizioni, stili). Modifichi il file a mano e lo riapri, oppure incolli Markdown nella scheda **Markdown** dell'inspector e lo applichi alla tela.
- **Export Mermaid e PlantUML** per tutti i 14 tipi, con anteprima, copia negli appunti e salvataggio su file.
- **Tema chiaro e scuro**, schermata di benvenuto con 14 miniature e documenti recenti, esempi completi integrati, messaggi ed errori in italiano.
- **Architettura esagonale**: dominio puro senza dipendenze, porte e adapter, composition root unico; la stessa logica è pilotata dalla GUI Tauri e da una CLI.

## Requisiti

- **Rust** stable (≥ 1.77.2, richiesto da Tauri 2) con Cargo.
- Nessun Node.js o npm: il frontend è statico (HTML/CSS/moduli ES) e viene servito da Tauri.
- Dipendenze di sistema per Tauri 2:
  - **Linux (Debian/Ubuntu)**: `sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`
  - **Linux (Fedora)**: `sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget file libappindicator-gtk3-devel librsvg2-devel` e `sudo dnf group install "c-development"`
  - **Linux (Arch)**: `sudo pacman -S --needed base-devel webkit2gtk-4.1 curl wget file openssl libappindicator-gtk3 librsvg`
  - **Windows**: Microsoft C++ Build Tools, toolchain Rust MSVC; WebView2 è già presente su Windows 10/11.
  - **macOS**: Xcode Command Line Tools.

## Avvio rapido

```bash
# Avvia l'app desktop (debug)
cargo run -p flexuml-desktop

# Compila il binario ottimizzato: target/release/flexuml-desktop
cargo build --release -p flexuml-desktop
```

All'avvio si apre la schermata di benvenuto: scegli uno dei 14 diagrammi per partire da zero oppure apri un file `.md`. Ogni scheda della schermata di benvenuto ha anche un esempio completo precaricato, personalizzabile e salvabile.

![Schermata di benvenuto con i 14 diagrammi](docs/assets/welcome.png)

Per generare gli installer (`.deb`/`.rpm`/`.AppImage`, `.msi`, `.dmg`) installa la CLI di Tauri e abilita il bundling in `crates/flexuml-desktop/tauri.conf.json` (`"bundle": { "active": true, ... }`), poi esegui:

```bash
cargo install tauri-cli --version "^2"
cargo tauri build
```

> Le icone multipiattaforma sono già in `crates/flexuml-desktop/icons/` (PNG, `.ico`, `.icns`); `bundle.active` è `false` di default per permettere build con il solo Cargo.

## Uso dell'interfaccia

| Azione | Come |
| --- | --- |
| Aggiungere un elemento | Clicca una voce nella palette **Elementi** oppure trascinala sulla tela |
| Spostare / ridimensionare | Trascina l'elemento / trascina una delle 8 maniglie di selezione |
| Creare una relazione | Scegli il tipo nella palette **Relazioni**, poi seleziona sorgente e destinazione (oppure trascina da una porta dell'elemento selezionato verso un altro elemento) |
| Modificare le proprietà | Seleziona un elemento o una relazione: l'inspector mostra nome, stereotipo, attributi/metodi, colore, contenitore, molteplicità, etichetta, ordine… |
| Modificare il Markdown | Scheda **Markdown** → modifica il testo → **Applica** (o **Rigenera** per riscrivere il testo dal modello) |
| Esportare | Pulsante **Esporta** o `Ctrl+E`: anteprima Mermaid/PlantUML, copia o salva file |
| Spostare la tela | Trascina lo sfondo vuoto, oppure `Spazio` + trascina, oppure tasto centrale |
| Zoom | `Ctrl` + rotella, pulsanti `−` / `+`, `Ctrl+0` per adattare alla tela |

### Scorciatoie da tastiera

| Scorciatoia | Azione |
| --- | --- |
| `Ctrl+S` / `Ctrl+Shift+S` | Salva / Salva con nome |
| `Ctrl+O` | Apri file `.md` |
| `Ctrl+N` | Nuovo diagramma |
| `Ctrl+E` | Esporta |
| `Ctrl+Z` / `Ctrl+Shift+Z` / `Ctrl+Y` | Annulla / Ripristina |
| `Ctrl+D` | Duplica selezione |
| `Canc` / `Backspace` | Elimina selezione |
| `Esc` | Annulla la modalità connessione / deseleziona |
| Frecce (con `Shift`: 10 px) | Sposta l'elemento selezionato di 1 px |
| `Ctrl+0`, `Ctrl++`, `Ctrl+-` | Adatta alla tela, zoom avanti, zoom indietro |
| `Spazio` + trascina | Pan della tela |

## Formato Markdown

Ogni documento è Markdown con frontmatter YAML, descrizione libera e un blocco `flexuml` in YAML:

````markdown
---
flexuml: 1
type: usecase
title: Acquisti online
---

# Acquisti online

Descrizione libera in Markdown.

```flexuml
id: hand-made
elements:
  - id: cliente
    kind: actor
    name: Cliente
    x: 40
    y: 120
    width: 90
    height: 120
  - id: acquista
    kind: use_case
    name: Acquista
    x: 320
    y: 130
    width: 200
    height: 84
relationships:
  - id: r1
    kind: association
    from: cliente
    to: acquista
```
````

Il parser è tollerante (interi o decimali, scalari tra virgolette o no, CRLF/BOM, campi opzionali omessi) e la validazione del dominio garantisce che il diagramma sia coerente. Specifica completa: [docs/markdown-format.md](docs/markdown-format.md).

Tutti i 14 esempi pronti sono nella cartella [`examples/`](examples/).

## CLI

Il crate `flexuml-cli` usa gli stessi casi d'uso e gli stessi adapter della GUI:

```bash
cargo run -p flexuml-cli -- help
cargo run -p flexuml-cli -- new sequence --title "Checkout" -o checkout.md
cargo run -p flexuml-cli -- new class --sample -o esempio.md
cargo run -p flexuml-cli -- validate examples/sample-class.md
cargo run -p flexuml-cli -- export examples/sample-class.md --format mermaid -o classe.mmd
cargo run -p flexuml-cli -- export examples/sample-class.md --format plantuml -o classe.puml
cargo run -p flexuml-cli -- examples examples            # rigenera i 14 esempi
cargo run -p flexuml-cli -- catalog --out crates/flexuml-desktop/ui/catalog.json
```

## Architettura

FlexUML è organizzato secondo l'**Hexagonal Architecture (Ports & Adapters)**:

- `flexuml-domain` — modello UML, catalogo, validazione. **Zero dipendenze.**
- `flexuml-application` — porta driving `DiagramUseCases`, porte driven `MarkdownCodec`, `DocumentStore`, `DiagramExporter`, servizio `DiagramService`.
- `flexuml-markdown`, `flexuml-storage`, `flexuml-export` — adapter driven (codec canonico, filesystem, export Mermaid/PlantUML).
- `flexuml-samples` — i 14 esempi.
- `flexuml-desktop` — adapter driving Tauri, composition root e frontend statico in `crates/flexuml-desktop/ui/`.
- `flexuml-cli` — adapter driving da terminale e secondo composition root.

Dettagli, diagramma delle dipendenze, tabella delle porte, flussi e guida all'estensione: [docs/architecture.md](docs/architecture.md). Copertura UML ed export: [docs/uml-support.md](docs/uml-support.md).

## Struttura del repository

```
crates/
  flexuml-domain/       dominio puro: catalogo, modello, validazione
  flexuml-application/  porte e servizio applicativo
  flexuml-markdown/     codec FlexUML Markdown (bidirezionale)
  flexuml-storage/      store su filesystem
  flexuml-export/       exporter Mermaid e PlantUML
  flexuml-samples/      14 diagrammi di esempio
  flexuml-cli/          CLI
  flexuml-desktop/      app Tauri (backend Rust + ui/ statica)
docs/
  architecture.md       architettura esagonale e guida all'estensione
  markdown-format.md    specifica del formato FlexUML Markdown
  uml-support.md        elementi, relazioni ed export per i 14 diagrammi
examples/               14 file Markdown di esempio
```

## Test

```bash
cargo test --workspace
```

I test coprono dominio, servizio applicativo (con fake in-memory), codec Markdown (round-trip, CRLF/BOM, file manoscritti, errori), exporter (tutti i 14 tipi), storage ed esempi.

## Licenza

MIT.

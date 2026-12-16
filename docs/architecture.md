# Architettura

FlexUML segue l'**Hexagonal Architecture (Ports & Adapters)**: il dominio e i casi d'uso non conoscono Markdown, filesystem, Tauri o SVG; tutta la tecnologia vive negli adapter, collegati al centro tramite porte (trait) e assemblati in un unico *composition root*.

```
            ADAPTER DRIVING                                     ADAPTER DRIVEN
   ┌────────────────────────────────┐               ┌────────────────────────────────┐
   │ GUI desktop (Tauri + JS)       │               │ FlexMarkdownCodec              │
   │ CLI (flexuml-cli)              │               │ FileDocumentStore              │
   └───────────────┬────────────────┘               │ CompositeExporter              │
                   │ DiagramUseCases                └───────────────▲────────────────┘
                   │                                                │ porte driven:
   ┌───────────────▼────────────────────────────────────────────────┴────────────────┐
   │ APPLICAZIONE — DiagramService                                                 │
   │ implementa DiagramUseCases · orchestra validazione e porte driven             │
   └───────────────┬────────────────────────────────────────────────────────────────┘
                   │ usa
   ┌───────────────▼────────────────┐
   │ DOMINIO — flexuml-domain       │
   │ Diagram, Element, Relationship │
   │ catalogo UML, validazione      │
   │ (zero dipendenze)              │
   └────────────────────────────────┘
```

La regola delle dipendenze è rigorosa: **le frecce di compilazione puntano sempre verso l'interno** (dominio ← applicazione ← adapter). Il dominio non dipende da nessun crate; l'applicazione dipende solo dal dominio; gli adapter dipendono da applicazione e dominio (la storage solo dall'applicazione, che espone il trait `DocumentStore`).

## Mappa dei crate

| Crate | Ruolo | Dipendenze | Contenuto |
| --- | --- | --- | --- |
| `flexuml-domain` | **Nucleo** | nessuna | `DiagramKind` (14 tipi), catalogo (`ELEMENT_SPECS` 52 elementi, `RELATIONSHIP_SPECS` 29 relazioni, `DIAGRAM_SPECS`), modello `Diagram`/`Element`/`Relationship` con builder, `validate()`. |
| `flexuml-application` | **Applicazione** | `flexuml-domain` | Porte (`DiagramUseCases`, `MarkdownCodec`, `DocumentStore`, `DiagramExporter`), errori (`AppError`), `ExportFormat`, `DiagramService`. |
| `flexuml-markdown` | Adapter driven | `flexuml-application`, `flexuml-domain`, `serde`, `serde_yaml` | Codec canonico FlexUML Markdown (`FlexMarkdownCodec`), decodifica tollerante, test di round-trip. |
| `flexuml-storage` | Adapter driven | `flexuml-application` | `FileDocumentStore`: lettura/scrittura su filesystem, creazione cartelle padre. |
| `flexuml-export` | Adapter driven | `flexuml-application`, `flexuml-domain` | `CompositeExporter` con moduli `mermaid.rs` e `plantuml.rs` per tutti i 14 tipi. |
| `flexuml-samples` | Libreria di supporto | `flexuml-domain` | I 14 diagrammi di esempio ricchi usati da GUI e CLI. |
| `flexuml-cli` | **Adapter driving** + composition root | tutti i crate core, `serde_json` | Comandi `catalog`, `new`, `validate`, `export`, `examples`. |
| `flexuml-desktop` | **Adapter driving** Tauri + composition root | core, `tauri`, `tauri-plugin-dialog`, `serde`, `serde_json` | Comandi Tauri (`commands.rs`), DTO (`dto.rs`), finestra e frontend statico (`ui/`). |

## Porte

| Porta | Tipo | Trait | Metodi | Implementazioni |
| --- | --- | --- | --- | --- |
| Casi d'uso | **Driving** | `DiagramUseCases` | `new_diagram`, `validate`, `encode_markdown`, `parse_markdown`, `open`, `save`, `export`, `save_export` | `DiagramService` |
| Codec Markdown | Driven | `MarkdownCodec` | `encode(&Diagram)`, `decode(&str)` | `FlexMarkdownCodec` (e il codec JS del mock browser) |
| Persistenza | Driven | `DocumentStore` | `read(location)`, `write(location, contents)` | `FileDocumentStore` (e `localStorage` nel mock) |
| Esportazione | Driven | `DiagramExporter` | `export(&Diagram, ExportFormat)` | `CompositeExporter` (Mermaid, PlantUML) |

Note di design:

- **`location` è opaca** per l'applicazione: può essere un percorso, una chiave, un URL. Solo lo store sa cosa sia.
- **`AppError`** è un vocabolario stabile (`Validation`, `Codec`, `Storage`, `Export`, `InvalidInput`): gli adapter traducono i propri errori tecnologici in questi casi e il livello di presentazione li mostra così come sono.
- **La validazione vive nel dominio** (`Diagram::validate`), l'applicazione la invoca prima di ogni codifica, salvataggio o esportazione e dopo ogni decodifica.
- Il **formato di esportazione** è un tipo dell'applicazione (`ExportFormat::Mermaid | PlantUml`), non una stringa magica.

## Composition root

L'assemblaggio avviene in un solo punto per ciascun eseguibile.

**Desktop** — `crates/flexuml-desktop/src/lib.rs`:

```rust
pub fn build_service() -> Arc<dyn DiagramUseCases> {
    let codec: Arc<dyn MarkdownCodec> = Arc::new(FlexMarkdownCodec::new());
    let store: Arc<dyn DocumentStore> = Arc::new(FileDocumentStore::new());
    let exporter: Arc<dyn DiagramExporter> = Arc::new(CompositeExporter::new());
    Arc::new(DiagramService::new(codec, store, exporter))
}
```

`AppState` (in `commands.rs`) conserva `Arc<dyn DiagramUseCases>` e ogni comando Tauri traduce il payload JSON in tipi di dominio, chiama la porta driving e rimappa il risultato in DTO. **Nessuna logica di business vive nei comandi.**

**CLI** — `crates/flexuml-cli/src/main.rs` costruisce lo stesso `DiagramService` con gli stessi adapter: è la prova concreta che il core è indipendente dalla UI.

## Il frontend come adapter driving

Il frontend in `crates/flexuml-desktop/ui/` è un'applicazione statica (HTML + CSS + moduli ES, senza bundler né npm) servita da Tauri come `frontendDist`. Comunica con il core **solo** attraverso `js/bridge.js`:

- in desktop (`withGlobalTauri: true`) invoca i comandi Tauri con `window.__TAURI__.core.invoke` e usa `window.__TAURI__.dialog` per i selettori di file;
- in browser usa `js/mock.js`, che implementa gli stessi comandi con il codec YAML in JavaScript, `localStorage` come store e un export semplificato.

Il contratto tra frontend e core è un insieme di DTO in **camelCase** (definiti in `src/dto.rs` e speculari a `normalizeDiagram` in `js/main.js`).

| Comando Tauri | Porta / sorgente | Descrizione |
| --- | --- | --- |
| `get_catalog` | dominio (`DIAGRAM_SPECS`, `ELEMENT_SPECS`, `RELATIONSHIP_SPECS`) | Catalogo JSON per palette, default, validazione client. |
| `new_diagram(kind, title?)` | `DiagramUseCases::new_diagram` | Nuovo diagramma vuoto con id generato. |
| `encode_markdown(diagram)` | `DiagramUseCases::encode_markdown` | Diagramma → Markdown (scheda Markdown, salvataggio). |
| `parse_markdown(markdown)` | `DiagramUseCases::parse_markdown` | Markdown → Diagramma (scheda Markdown, apertura file). |
| `open_document(path)` | `DiagramUseCases::open` | Legge e decodifica un file `.md` restituendo `{path, markdown, diagram}`. |
| `save_document(path, diagram)` | `DiagramUseCases::save` | Valida, codifica e scrive il file. |
| `export_diagram(diagram, format)` | `DiagramUseCases::export` | Anteprima Mermaid/PlantUML. |
| `save_export_file(path, diagram, format)` | `DiagramUseCases::save_export` | Esporta e salva su file. |
| `get_example(kind)` | `flexuml-samples` + `encode_markdown` | Esempio integrato del tipo richiesto. |

### Stato e rendering nel frontend

- `js/main.js`: stato dell'applicazione (`S`), rendering pannelli, interazioni canvas (selezione, trascinamento, ridimensionamento, connessione da porte o click-click, pan/zoom, nudge da tastiera), inspector dinamico, scheda Markdown bidirezionale, modale export, conferma modifiche non salvate, recenti, tema, undo/redo a snapshot, scorciatoie.
- `js/shapes.js`: renderer SVG puro. Le forme sono disegnate in coordinate mondo dentro un `viewBox` che rappresenta il viewport; livelli separati per sfondo, relazioni, nodi, etichette delle relazioni e overlay di selezione. Contiene anche il layout automatico di sequence e timing.
- `js/thumbs.js`: miniature SVG dei 14 tipi per la schermata di benvenuto.
- `js/icons.js`: set di icone SVG inline.
- `styles.css`: design system con variabili CSS (tema chiaro/scuro).

La validazione lato client (`validateDiagramForSave`) duplica intenzionalmente i controlli principali del dominio per dare feedback immediato; la validazione autorevole resta comunque nel core Rust.

## Flussi principali

**Apertura di un documento**

1. La GUI ottiene il percorso dal dialogo Tauri (`chooseOpenPath`).
2. `open_document(path)` → `DiagramService::open` → `DocumentStore::read` → `MarkdownCodec::decode` → `Diagram::validate`.
3. Il DTO `{path, markdown, diagram}` popola tela, inspector, scheda Markdown e recenti.

**Salvataggio**

1. La GUI valida il modello locale (titolo, id, tipi ammessi, riferimenti, dimensioni).
2. `save_document(path, diagram)` → DTO → tipi di dominio → `DiagramService::save` → `Diagram::validate` → `MarkdownCodec::encode` → `DocumentStore::write`.
3. La GUI aggiorna `dirty`, percorso, scheda Markdown e recenti con il Markdown canonico restituito.

**Editing bidirezionale del Markdown**

- Tela → testo: `encode_markdown` rigenera il documento quando si apre la scheda Markdown o dopo modifiche al modello (se il testo non è stato modificato a mano).
- Testo → tela: **Applica** chiama `parse_markdown`; se il tipo coincide con quello aperto, il nuovo diagramma sostituisce il precedente in un unico passo di undo; altrimenti l'errore viene mostrato inline.

**Esportazione**

`export_diagram` produce l'anteprima; `save_export_file` scrive il file passando per `DiagramUseCases::save_export` (che valida, esporta e usa `DocumentStore::write`).

**Modifiche non salvate**

Alla chiusura del documento o all'apertura di un altro, la GUI chiede *Annulla / Non salvare / Salva*; il salvataggio passa dallo stesso caso d'uso.

## Come estendere FlexUML

### Aggiungere un adapter driven (es. store su database o cloud)

1. Crea un crate (o modulo) che dipenda da `flexuml-application` e implementi il trait, per esempio `DocumentStore`.
2. Traduci gli errori tecnologici in `AppError::Storage`.
3. Sostituisci la riga corrispondente nel composition root (`build_service` nel desktop e `service` nella CLI). Nessun'altra parte del codice cambia.

### Aggiungere un formato di esportazione

1. Aggiungi una variante a `ExportFormat` in `flexuml-application/src/ports.rs` (id, label, estensione) e il relativo ramo in `DiagramExporter`/`CompositeExporter`.
2. Estendi il frontend: pulsante/tab nel modale export e filtro del dialogo in `bridge.js`.
3. Aggiungi test in `flexuml-export` per tutti i 14 tipi.

### Aggiungere o modificare un tipo di diagramma / elemento / relazione

1. Modifica il catalogo in `flexuml-domain/src/catalog.rs` (`DIAGRAM_SPECS`, `ELEMENT_SPECS`, `RELATIONSHIP_SPECS`).
2. Aggiungi il rendering della forma in `ui/js/shapes.js`, la miniatura in `ui/js/thumbs.js` e, se serve, la sezione dedicata nell'inspector (`ui/js/main.js`).
3. Aggiorna exporter Mermaid/PlantUML e relativi test.
4. Rigenera il catalogo e gli esempi:
   ```bash
   cargo run -p flexuml-cli -- catalog --out crates/flexuml-desktop/ui/catalog.json
   cargo run -p flexuml-cli -- examples examples
   cp examples/sample-*.md crates/flexuml-desktop/ui/examples/
   ```
5. Aggiorna `docs/uml-support.md`.

### Aggiungere un comando Tauri

1. Implementa il comando in `crates/flexuml-desktop/src/commands.rs` delegando alla porta driving.
2. Registralo in `tauri::generate_handler![...]` in `lib.rs`.
3. Aggiungi il metodo in `api` di `ui/js/bridge.js` e il comando corrispondente in `ui/js/mock.js`.
4. Se introduce un nuovo permesso, aggiorna `capabilities/default.json`.

## Strategia di test

| Livello | Crate | Cosa verifica |
| --- | --- | --- |
| Dominio | `flexuml-domain` | catalogo coerente (spec uniche, riferimenti validi), builder, regole di validazione. |
| Applicazione | `flexuml-application` | casi d'uso con **fake in-memory** di codec, store ed exporter (nessun filesystem). |
| Codec | `flexuml-markdown` | round-trip senza perdite, stabilità della codifica, CRLF/BOM, YAML manoscritto, errori diagnostici. |
| Export | `flexuml-export` | sintassi Mermaid/PlantUML per tutti i 14 tipi, ordinamento messaggi, transizioni, timing. |
| Storage | `flexuml-storage` | scrittura/lettura file e creazione cartelle. |
| Esempi | `flexuml-samples` | i 14 esempi sono validi e coprono elementi/relazioni rappresentativi. |
| End-to-end | CLI | `validate` ed `export` sui 14 file in `examples/`. |
| UI | Firefox headless + bridge mock | boot, rendering dei 14 esempi, palette, drag/resize, connessioni, inspector, Markdown bidirezionale, export, tema, scorciatoie, recenti. |

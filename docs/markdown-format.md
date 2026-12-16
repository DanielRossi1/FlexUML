# Formato FlexUML Markdown

FlexUML salva ogni diagramma in un normale file `.md`: **Markdown leggibile** con un blocco di dati strutturato. Il file è la fonte di verità del diagramma e il round-trip è **bidirezionale e senza perdite**:

- la GUI modifica il modello e riscrive il file;
- il file può essere modificato a mano (o da un agente AI) e riaperto nella GUI, oppure incollato nella scheda **Markdown** dell'inspector e applicato alla tela.

Il codec canonico vive in `crates/flexuml-markdown` (`FlexMarkdownCodec`), il parser tollerante del browser in `ui/js/mock.js`.

## Struttura del documento

````markdown
---
flexuml: 1
type: class
title: Sistema di ordini
---

# Sistema di ordini

Modello del dominio per la gestione degli ordini.

```flexuml
id: sample-class
elements:
- id: customer
  kind: class
  name: Cliente
  x: 50.0
  y: 110.0
  width: 230.0
  height: 150.0
  stereotype: entity
  attributes:
  - '+ id: UUID'
  methods:
  - '+ effettuaOrdine(): Ordine'
- id: order
  kind: class
  name: Ordine
  x: 420.0
  y: 90.0
  width: 230.0
  height: 150.0
relationships:
- id: r1
  kind: association
  from: customer
  to: order
  label: effettua
  source_multiplicity: '1'
  target_multiplicity: 0..*
```
````

### 1. Frontmatter YAML

Delimitato da due righe `---` all'inizio del file (dopo un eventuale BOM).

| Campo | Obbligatorio | Descrizione |
| --- | --- | --- |
| `flexuml` | sì | Versione del formato. Attualmente `1`. |
| `type` | sì | Tipo di diagramma (uno dei 14 id elencati in [uml-support.md](uml-support.md#riepilogo)). |
| `title` | sì | Titolo del diagramma (stringa, anche vuota; il dominio richiede che non sia vuota). |

Campi aggiuntivi nel frontmatter vengono ignorati, quindi puoi annotare il documento con metadati tuoi.

### 2. Corpo Markdown

Il corpo contiene il titolo come primo heading `# Titolo`, poi la **descrizione libera** (Markdown qualsiasi: paragrafi, elenchi, link) e infine il blocco ```` ```flexuml ````.

- In lettura, il primo heading `# ...` viene rimosso dalla descrizione; tutto il resto del testo fuori dal blocco `flexuml` diventa il campo `description` del diagramma (spazi iniziali e finali rimossi).
- In scrittura, FlexUML genera `# <title>`, la descrizione (se presente) e il blocco `flexuml`.
- La descrizione è modificabile dalla scheda **Proprietà** dell'inspector e dalla scheda **Markdown**.

### 3. Blocco `flexuml`

È un blocco di codice recintato la cui lingua inizia per `flexuml` (```` ```flexuml ````). Il contenuto è YAML con tre chiavi, tutte facoltative:

| Chiave | Default | Descrizione |
| --- | --- | --- |
| `id` | `diagram` | Identificativo del diagramma (generato automaticamente come `diagram-<hex>-<n>` alla creazione). |
| `elements` | `[]` | Elenco degli elementi sulla tela. |
| `relationships` | `[]` | Elenco delle relazioni tra elementi. |

#### Elementi

| Campo | Obbligatorio | Tipo | Descrizione |
| --- | --- | --- | --- |
| `id` | sì | stringa | Identificativo univoco nel diagramma. |
| `kind` | sì | stringa | Tipo di elemento UML (es. `class`, `state`, `lifeline`). Deve essere ammesso nel tipo di diagramma. |
| `name` | sì | stringa | Testo mostrato. Può essere `""` per i nodi senza testo (pseudostati, fork/join). |
| `x`, `y` | sì | numero | Posizione in coordinate mondo (angolo in alto a sinistra). |
| `width`, `height` | sì | numero | Dimensioni (minimo 8). |
| `stereotype` | no | stringa | Stereotipo mostrato come `«...»`. |
| `attributes` | no | lista di stringhe | Attributi / valori enum / slot oggetto / note interne, una voce per riga. |
| `methods` | no | lista di stringhe | Metodi / operazioni. |
| `color` | no | stringa | Colore esadecimale (es. `#6366f1`). |
| `parent` | no | stringa | `id` di un elemento contenitore (confine, partizione, stato composto, frammento, lane temporale). |
| `props` | no | mappa stringa→stringa | Proprietà specifiche del tipo di elemento (es. `operator: alt` per un `fragment`). |

#### Relazioni

| Campo | Obbligatorio | Tipo | Descrizione |
| --- | --- | --- | --- |
| `id` | sì | stringa | Identificativo univoco nel diagramma. |
| `kind` | sì | stringa | Tipo di relazione (es. `association`, `transition`, `message_sync`). |
| `from` | sì | stringa | `id` dell'elemento di partenza. |
| `to` | sì | stringa | `id` dell'elemento di destinazione. |
| `label` | no | stringa | Etichetta (nome associazione, evento/guardia, nome messaggio, guardia di flusso…). |
| `source_multiplicity` | no | stringa | Molteplicità dal lato `from` (es. `'1'`, `0..*`). |
| `target_multiplicity` | no | stringa | Molteplicità dal lato `to`. |
| `stereotype` | no | stringa | Stereotipo della relazione. |
| `order` | no | intero ≥ 0 | Ordine progressivo per i messaggi (sequence, communication) e i flussi. |
| `props` | no | mappa stringa→stringa | Proprietà aggiuntive. |

## Tolleranza in lettura

Il parser accetta file scritti a mano senza essere fiscale sulla forma:

- numeri interi o decimali per `x`, `y`, `width`, `height` (`40` e `40.0` sono equivalenti);
- numeri, booleani o stringhe per i campi testuali opzionali (`stereotype`, `color`, `parent`, `label`, `source_multiplicity`, `target_multiplicity`, `props`), convertiti in stringa (`1` → `'1'`);
- `order` come numero o come stringa numerica;
- righe CRLF, CR o LF e BOM UTF-8 iniziale;
- campi opzionali omessi o espliciti come `null`;
- virgolette singole o doppie, commenti YAML, indentazione libera all'interno del blocco;
- il blocco `flexuml` può trovarsi in qualsiasi punto del corpo (viene comunque rimosso dalla descrizione).

Errori segnalati con messaggi in italiano: frontmatter mancante o non valido, versione non supportata, tipo di diagramma sconosciuto, blocco `flexuml` mancante o non chiuso, YAML del blocco non valido, campi obbligatori mancanti.

> Se modifichi il file nella scheda Markdown della GUI, il tipo (`type`) deve restare quello del documento aperto: per cambiare tipo di diagramma apri un nuovo documento.

## Validazione

Dopo la decodifica, il servizio applicativo valida sempre il diagramma con le regole del dominio (`Diagram::validate` in `crates/flexuml-domain`):

- titolo e `id` del diagramma non vuoti;
- `id` di elementi e relazioni univoci;
- ogni elemento e relazione deve avere un `kind` noto e ammesso nel tipo di diagramma;
- ogni elemento con nome predefinito nel catalogo deve avere un `name` non vuoto (i nodi senza testo possono ometterlo);
- `width` e `height` finiti, compresi tra 8 e 20000;
- `x` e `y` finiti;
- `parent`, `from`, `to` devono riferirsi a elementi esistenti; un elemento non può essere figlio di sé stesso;
- l'auto-collegamento è ammesso solo per le relazioni che lo prevedono (`allowSelf` nel catalogo).

## Esempio minimo scritto a mano

````markdown
---
flexuml: 1
type: usecase
title: Acquisti online
---

# Acquisti online

Versione modificata a mano.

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

Passando questo file a `flexuml validate file.md` (o aprendolo nella GUI) il diagramma viene caricato e può essere modificato trascinando gli elementi, aggiungendo relazioni o cambiando la descrizione. Salvando, FlexUML riscrive il documento nella forma canonica qui sopra.

## Proprietà specifiche (`props`)

| Proprietà | Elemento/Relazione | Valori | Note |
| --- | --- | --- | --- |
| `operator` | `fragment` | `alt` (default), `opt`, `loop`, `par`, `critical`, `neg`, `ref`, `break`, `assert`, `ignore`, `consider`, `strict` | Operatore del frammento combinato nel diagramma di sequenza. |

Le proprietà sconosciute vengono preservate nel round-trip.

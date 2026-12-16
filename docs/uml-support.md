# Supporto UML 2.5

FlexUML copre **tutti i 14 tipi di diagramma** della specifica UML 2.5 con **52 elementi** e **29 relazioni** definiti nel dominio (`crates/flexuml-domain/src/catalog.rs`). Il catalogo è la **fonte unica di verità**: da lì derivano la palette dell'interfaccia, i default di creazione, la validazione e il file `ui/catalog.json`.

Per rigenerare il catalogo JSON dal dominio:

```bash
cargo run -p flexuml-cli -- catalog --out crates/flexuml-desktop/ui/catalog.json
```

## Riepilogo

| Diagramma | `type` | Elementi | Relazioni | Export Mermaid | Export PlantUML |
| --- | --- | --- | --- | --- | --- |
| Diagramma delle classi | `class` | 5 | 8 | `classDiagram` nativo | Diagramma classi nativo |
| Diagramma degli oggetti | `object` | 2 | 2 | `classDiagram` (oggetti come classi con stereotipo/istanza) | Diagramma classi con oggetti |
| Diagramma dei componenti | `component` | 6 | 6 | `flowchart LR` con forma componente | Diagramma componenti (`package`/`component`) |
| Struttura composita | `composite` | 4 | 4 | `flowchart LR` | Diagramma componenti/oggetti con connettori |
| Diagramma dei pacchetti | `package` | 3 | 7 | `flowchart LR` con sotto-grafi per i pacchetti | Diagramma componenti con `package` |
| Diagramma di deployment | `deployment` | 6 | 5 | `flowchart LR` con nodi 3D | Diagramma deployment con nodi `node`/`artifact` |
| Diagramma dei profili | `profile` | 6 | 5 | `classDiagram` con stereotipi | Diagramma classi con profili/stereotipi |
| Diagramma dei casi d'uso | `usecase` | 4 | 5 | `flowchart LR` con attori e casi d'uso | Diagramma casi d'uso con attori e ovali |
| Diagramma di attività | `activity` | 13 | 2 | `flowchart TD` | Diagramma attività con partizioni e azioni |
| Macchina a stati | `state` | 9 | 2 | `stateDiagram-v2` nativo | Diagramma stati nativo |
| Diagramma di sequenza | `sequence` | 7 | 5 | `sequenceDiagram` nativo | Diagramma sequenza nativo |
| Diagramma di comunicazione | `communication` | 3 | 1 | `flowchart LR` con messaggi numerati sui link | Diagramma comunicazione/oggetti |
| Panoramica delle interazioni | `interaction-overview` | 8 | 1 | `flowchart TD` con nodi `ref` | Diagramma attività con `ref` |
| Diagramma di timing | `timing` | 3 | 1 | `flowchart LR` (linee come sotto-programmi) | Diagramma timing nativo semplificato (`robust` + `is`) |

Totale: **52 elementi** distinti e **29 relazioni** distinte, riutilizzabili in più tipi di diagramma.

## Dettaglio per tipo di diagramma

### Diagramma delle classi (`class`)

Classi, interfacce, enum e relazioni strutturali.

Relazione predefinita nella palette: `association`.

**Elementi**

| `kind` | Etichetta | Nome predefinito | Dimensioni predefinite | Compartimenti | Livello |
| --- | --- | --- | --- | --- | --- |
| `class` | Classe | `NuovaClasse` | 230×150 | sì | primo piano |
| `interface` | Interfaccia | `Interfaccia` | 220×130 | sì | primo piano |
| `abstract_class` | Classe astratta | `ClasseAstratta` | 230×150 | sì | primo piano |
| `enum` | Enumerazione | `Enumerazione` | 220×140 | sì | primo piano |
| `note` | Nota | `Nota` | 200×100 | no | primo piano |

**Relazioni**

| `kind` | Etichetta | Etichetta predefinita | Auto-collegamento |
| --- | --- | --- | --- |
| `association` | Associazione | — | sì |
| `directed_association` | Associazione direzionata | — | sì |
| `aggregation` | Aggregazione | — | sì |
| `composition` | Composizione | — | sì |
| `generalization` | Generalizzazione | — | no |
| `realization` | Realizzazione | — | no |
| `dependency` | Dipendenza | — | sì |
| `usage` | Uso | `«use»` | sì |

> **Sulla tela:** Classi, interfacce, classi astratte ed enum mostrano compartimenti per stereotipo, attributi e metodi. Le note sono collegate da dipendenze o associazioni.

### Diagramma degli oggetti (`object`)

Istanze e link in un momento specifico.

Relazione predefinita nella palette: `link`.

**Elementi**

| `kind` | Etichetta | Nome predefinito | Dimensioni predefinite | Compartimenti | Livello |
| --- | --- | --- | --- | --- | --- |
| `object` | Oggetto | `nuovoOggetto` | 230×140 | sì | primo piano |
| `note` | Nota | `Nota` | 200×100 | no | primo piano |

**Relazioni**

| `kind` | Etichetta | Etichetta predefinita | Auto-collegamento |
| --- | --- | --- | --- |
| `link` | Link | — | sì |
| `dependency` | Dipendenza | — | sì |

> **Sulla tela:** Gli oggetti mostrano nome e slot (`attributi` valorizzati); i link possono avere molteplicità e direzione.

### Diagramma dei componenti (`component`)

Componenti, interfacce fornite/richieste e dipendenze.

Relazione predefinita nella palette: `association`.

**Elementi**

| `kind` | Etichetta | Nome predefinito | Dimensioni predefinite | Compartimenti | Livello |
| --- | --- | --- | --- | --- | --- |
| `component` | Componente | `Componente` | 230×100 | no | primo piano |
| `provided_interface` | Interfaccia fornita | `Interfaccia` | 110×96 | no | primo piano |
| `required_interface` | Interfaccia richiesta | `Interfaccia` | 110×96 | no | primo piano |
| `port` | Porta | `porta` | 54×54 | no | primo piano |
| `artifact` | Artefatto | `Artefatto` | 180×90 | no | primo piano |
| `note` | Nota | `Nota` | 200×100 | no | primo piano |

**Relazioni**

| `kind` | Etichetta | Etichetta predefinita | Auto-collegamento |
| --- | --- | --- | --- |
| `association` | Associazione | — | sì |
| `composition` | Composizione | — | sì |
| `dependency` | Dipendenza | — | sì |
| `realization` | Realizzazione | — | no |
| `usage` | Uso | `«use»` | sì |
| `connector` | Connettore | — | sì |

> **Sulla tela:** Componenti con porte e interfacce fornite/richieste; i connettori collegano porte o componenti.

### Struttura composita (`composite`)

Classificatori strutturati, parti, porte e connettori.

Relazione predefinita nella palette: `connector`.

**Elementi**

| `kind` | Etichetta | Nome predefinito | Dimensioni predefinite | Compartimenti | Livello |
| --- | --- | --- | --- | --- | --- |
| `structured_classifier` | Classificatore strutturato | `Classificatore` | 300×200 | sì | primo piano |
| `part` | Parte | `parte` | 190×110 | sì | primo piano |
| `port` | Porta | `porta` | 54×54 | no | primo piano |
| `note` | Nota | `Nota` | 200×100 | no | primo piano |

**Relazioni**

| `kind` | Etichetta | Etichetta predefinita | Auto-collegamento |
| --- | --- | --- | --- |
| `connector` | Connettore | — | sì |
| `association` | Associazione | — | sì |
| `dependency` | Dipendenza | — | sì |
| `usage` | Uso | `«use»` | sì |

> **Sulla tela:** Classificatore strutturato con parti interne e porte sul bordo, collegate da connettori.

### Diagramma dei pacchetti (`package`)

Pacchetti e dipendenze tra gruppi di elementi.

Relazione predefinita nella palette: `dependency`.

**Elementi**

| `kind` | Etichetta | Nome predefinito | Dimensioni predefinite | Compartimenti | Livello |
| --- | --- | --- | --- | --- | --- |
| `package` | Pacchetto | `Pacchetto` | 200×120 | no | primo piano |
| `class` | Classe | `NuovaClasse` | 230×150 | sì | primo piano |
| `note` | Nota | `Nota` | 200×100 | no | primo piano |

**Relazioni**

| `kind` | Etichetta | Etichetta predefinita | Auto-collegamento |
| --- | --- | --- | --- |
| `dependency` | Dipendenza | — | sì |
| `import` | Import | `«import»` | no |
| `access` | Accesso | `«access»` | no |
| `merge` | Merge | `«merge»` | no |
| `realization` | Realizzazione | — | no |
| `generalization` | Generalizzazione | — | no |
| `association` | Associazione | — | sì |

> **Sulla tela:** I pacchetti possono contenere elementi figli tramite `parent`; le dipendenze possono essere `import`, `access`, `merge` o `realization`.

### Diagramma di deployment (`deployment`)

Nodi, dispositivi, artefatti e percorsi di comunicazione.

Relazione predefinita nella palette: `association`.

**Elementi**

| `kind` | Etichetta | Nome predefinito | Dimensioni predefinite | Compartimenti | Livello |
| --- | --- | --- | --- | --- | --- |
| `node` | Nodo | `Nodo` | 220×130 | no | primo piano |
| `device` | Dispositivo | `Dispositivo` | 220×140 | no | primo piano |
| `execution_environment` | Ambiente di esecuzione | `Ambiente` | 220×130 | no | primo piano |
| `artifact` | Artefatto | `Artefatto` | 180×90 | no | primo piano |
| `component` | Componente | `Componente` | 230×100 | no | primo piano |
| `note` | Nota | `Nota` | 200×100 | no | primo piano |

**Relazioni**

| `kind` | Etichetta | Etichetta predefinita | Auto-collegamento |
| --- | --- | --- | --- |
| `association` | Associazione | — | sì |
| `communication_path` | Percorso di comunicazione | — | no |
| `deployment` | Deployment | `«deploy»` | no |
| `dependency` | Dipendenza | — | sì |
| `manifest` | Manifest | `«manifest»` | no |

> **Sulla tela:** Nodi, dispositivi e ambienti di esecuzione possono contenere artefatti (`parent`); i percorsi di comunicazione collegano i nodi.

### Diagramma dei profili (`profile`)

Profili, stereotipi e metaclassi per estendere UML.

Relazione predefinita nella palette: `extension`.

**Elementi**

| `kind` | Etichetta | Nome predefinito | Dimensioni predefinite | Compartimenti | Livello |
| --- | --- | --- | --- | --- | --- |
| `profile` | Profilo | `Profilo` | 200×110 | no | primo piano |
| `stereotype` | Stereotipo | `Stereotipo` | 230×140 | sì | primo piano |
| `metaclass` | Metaclasse | `Metaclasse` | 220×120 | sì | primo piano |
| `class` | Classe | `NuovaClasse` | 230×150 | sì | primo piano |
| `package` | Pacchetto | `Pacchetto` | 200×120 | no | primo piano |
| `note` | Nota | `Nota` | 200×100 | no | primo piano |

**Relazioni**

| `kind` | Etichetta | Etichetta predefinita | Auto-collegamento |
| --- | --- | --- | --- |
| `extension` | Estensione | — | no |
| `generalization` | Generalizzazione | — | no |
| `dependency` | Dipendenza | — | sì |
| `association` | Associazione | — | sì |
| `composition` | Composizione | — | sì |

> **Sulla tela:** Profili con stereotipi e metaclassi; la relazione `extension` indica che uno stereotipo estende una metaclasse.

### Diagramma dei casi d'uso (`usecase`)

Attori, casi d'uso e confine del sistema.

Relazione predefinita nella palette: `association`.

**Elementi**

| `kind` | Etichetta | Nome predefinito | Dimensioni predefinite | Compartimenti | Livello |
| --- | --- | --- | --- | --- | --- |
| `actor` | Attore | `Attore` | 90×120 | no | primo piano |
| `use_case` | Caso d'uso | `Caso d'uso` | 200×84 | no | primo piano |
| `system_boundary` | Confine del sistema | `Sistema` | 480×340 | no | sfondo |
| `note` | Nota | `Nota` | 200×100 | no | primo piano |

**Relazioni**

| `kind` | Etichetta | Etichetta predefinita | Auto-collegamento |
| --- | --- | --- | --- |
| `association` | Associazione | — | sì |
| `include` | Include | `«include»` | no |
| `extend` | Extend | `«extend»` | no |
| `generalization` | Generalizzazione | — | no |
| `dependency` | Dipendenza | — | sì |

> **Sulla tela:** Il confine del sistema (`system_boundary`) è un elemento di sfondo; attori e casi d'uso sono posizionati liberamente sulla tela.

### Diagramma di attività (`activity`)

Azioni, decisioni, fork/join, partizioni e flussi.

Relazione predefinita nella palette: `flow`.

**Elementi**

| `kind` | Etichetta | Nome predefinito | Dimensioni predefinite | Compartimenti | Livello |
| --- | --- | --- | --- | --- | --- |
| `action` | Azione | `Azione` | 190×70 | no | primo piano |
| `initial_node` | Nodo iniziale | — | 34×34 | no | primo piano |
| `final_node` | Nodo finale | — | 40×40 | no | primo piano |
| `flow_final_node` | Fine flusso | — | 40×40 | no | primo piano |
| `decision_node` | Decisione | — | 70×70 | no | primo piano |
| `merge_node` | Merge | — | 70×70 | no | primo piano |
| `fork_node` | Fork | — | 120×12 | no | primo piano |
| `join_node` | Join | — | 120×12 | no | primo piano |
| `object_node` | Nodo oggetto | `Oggetto` | 190×70 | no | primo piano |
| `partition` | Partizione | `Partizione` | 420×320 | no | sfondo |
| `send_signal` | Invio segnale | `Segnale` | 190×70 | no | primo piano |
| `accept_event` | Attesa evento | `Evento` | 190×70 | no | primo piano |
| `note` | Nota | `Nota` | 200×100 | no | primo piano |

**Relazioni**

| `kind` | Etichetta | Etichetta predefinita | Auto-collegamento |
| --- | --- | --- | --- |
| `flow` | Flusso di controllo | — | sì |
| `object_flow` | Flusso di oggetti | — | sì |

> **Sulla tela:** I nodi di controllo (iniziale/finale, decisione, fork/join, merge) non hanno nome; le partizioni sono elementi di sfondo che contengono gli altri elementi.

### Macchina a stati (`state`)

Stati, pseudostati e transizioni con guardie.

Relazione predefinita nella palette: `transition`.

**Elementi**

| `kind` | Etichetta | Nome predefinito | Dimensioni predefinite | Compartimenti | Livello |
| --- | --- | --- | --- | --- | --- |
| `state` | Stato | `Stato` | 200×92 | sì | primo piano |
| `composite_state` | Stato composto | `StatoComposto` | 240×130 | sì | primo piano |
| `initial_pseudo` | Stato iniziale | — | 32×32 | no | primo piano |
| `final_state` | Stato finale | — | 40×40 | no | primo piano |
| `choice_pseudo` | Scelta | — | 66×66 | no | primo piano |
| `fork_bar` | Fork | — | 120×12 | no | primo piano |
| `join_bar` | Join | — | 120×12 | no | primo piano |
| `history_pseudo` | Storia | `H` | 40×40 | no | primo piano |
| `note` | Nota | `Nota` | 200×100 | no | primo piano |

**Relazioni**

| `kind` | Etichetta | Etichetta predefinita | Auto-collegamento |
| --- | --- | --- | --- |
| `transition` | Transizione | — | sì |
| `dependency` | Dipendenza | — | sì |

> **Sulla tela:** Gli pseudostati non hanno nome; gli stati composti e le note sono elementi normali. Le transizioni possono avere etichetta (evento/guardia/azione).

### Diagramma di sequenza (`sequence`)

Lifeline e messaggi ordinati nel tempo.

Relazione predefinita nella palette: `message_sync`.

**Elementi**

| `kind` | Etichetta | Nome predefinito | Dimensioni predefinite | Compartimenti | Livello |
| --- | --- | --- | --- | --- | --- |
| `lifeline` | Lifeline | `Oggetto` | 170×420 | no | primo piano |
| `actor_lifeline` | Attore | `Attore` | 110×420 | no | primo piano |
| `boundary_lifeline` | Boundary | `:Boundary` | 150×420 | no | primo piano |
| `control_lifeline` | Control | `:Control` | 150×420 | no | primo piano |
| `entity_lifeline` | Entity | `:Entity` | 150×420 | no | primo piano |
| `fragment` | Frammento combinato | `Condizione` | 420×220 | no | sfondo |
| `note` | Nota | `Nota` | 200×100 | no | primo piano |

**Relazioni**

| `kind` | Etichetta | Etichetta predefinita | Auto-collegamento |
| --- | --- | --- | --- |
| `message_sync` | Messaggio sincrono | — | sì |
| `message_async` | Messaggio asincrono | — | sì |
| `message_reply` | Risposta | — | sì |
| `message_create` | Creazione | `«create»` | sì |
| `message_destroy` | Distruzione | `«destroy»` | sì |

> **Sulla tela:** Le lifeline sono ordinate per posizione X; i messaggi sono disposti verticalmente in base a `order`. Il frammento combinato è un elemento di sfondo con `props.operator` (default `alt`).

### Diagramma di comunicazione (`communication`)

Oggetti collegati con messaggi numerati.

Relazione predefinita nella palette: `link`.

**Elementi**

| `kind` | Etichetta | Nome predefinito | Dimensioni predefinite | Compartimenti | Livello |
| --- | --- | --- | --- | --- | --- |
| `object` | Oggetto | `nuovoOggetto` | 230×140 | sì | primo piano |
| `actor` | Attore | `Attore` | 90×120 | no | primo piano |
| `note` | Nota | `Nota` | 200×100 | no | primo piano |

**Relazioni**

| `kind` | Etichetta | Etichetta predefinita | Auto-collegamento |
| --- | --- | --- | --- |
| `link` | Link | — | sì |

> **Sulla tela:** Oggetti e attori collegati da link; ogni messaggio è una relazione `link` con etichetta numerata (es. `1: avviaCheckout()`) e `order` per il numero.

### Panoramica delle interazioni (`interaction-overview`)

Flussi di controllo tra interazioni e decisioni.

Relazione predefinita nella palette: `control_flow`.

**Elementi**

| `kind` | Etichetta | Nome predefinito | Dimensioni predefinite | Compartimenti | Livello |
| --- | --- | --- | --- | --- | --- |
| `initial_node` | Nodo iniziale | — | 34×34 | no | primo piano |
| `final_node` | Nodo finale | — | 40×40 | no | primo piano |
| `interaction_use` | Uso di interazione | `ref: Interazione` | 240×100 | no | primo piano |
| `decision_node` | Decisione | — | 70×70 | no | primo piano |
| `fork_node` | Fork | — | 120×12 | no | primo piano |
| `join_node` | Join | — | 120×12 | no | primo piano |
| `action` | Azione | `Azione` | 190×70 | no | primo piano |
| `note` | Nota | `Nota` | 200×100 | no | primo piano |

**Relazioni**

| `kind` | Etichetta | Etichetta predefinita | Auto-collegamento |
| --- | --- | --- | --- |
| `control_flow` | Flusso di controllo | — | sì |

> **Sulla tela:** Nodi di controllo e `interaction_use` (riferimenti `ref: ...`), collegati da flussi di controllo con eventuali guardie `[condizione]`.

### Diagramma di timing (`timing`)

Linee temporali e stati nel tempo.

Relazione predefinita nella palette: `timing_transition`.

**Elementi**

| `kind` | Etichetta | Nome predefinito | Dimensioni predefinite | Compartimenti | Livello |
| --- | --- | --- | --- | --- | --- |
| `timing_lifeline` | Linea temporale | `Linea` | 620×64 | no | sfondo |
| `timing_state` | Stato nel tempo | `Stato` | 150×44 | no | primo piano |
| `note` | Nota | `Nota` | 200×100 | no | primo piano |

**Relazioni**

| `kind` | Etichetta | Etichetta predefinita | Auto-collegamento |
| --- | --- | --- | --- |
| `timing_transition` | Transizione di stato | — | sì |

> **Sulla tela:** Le lane (`timing_lifeline`) sono gli elementi di sfondo; ogni `timing_state` appartiene alla lane indicata da `parent` e è largo quanto la durata dello stato sull'asse del tempo.

## Note su tela e export

- **Tela**: il rendering è SVG vettoriale con vista pan/zoom; gli elementi di sfondo (`system_boundary`, `partition`, `fragment`, `timing_lifeline`) sono disegnati sotto gli altri e sotto le relazioni; le etichette delle relazioni sono in un livello superiore per restare leggibili sopra le forme.
- **Contenimento**: il campo `parent` di un elemento lo lega a un contenitore (confine, partizione, stato composto, frammento, lane temporale). Spostando il contenitore si spostano anche i figli.
- **Frammenti combinati**: il diagramma di sequenza disegna il frammento con l'operatore scelto (`alt`, `opt`, `loop`, `par`, `critical`, `neg`, `ref`, `break`, `assert`, `ignore`, `consider`, `strict`). Nell'export Mermaid/PlantUML il frammento è documentato come commento (`%% ...` / `' ...`) e i messaggi sono esportati in sequenza; non viene generato un blocco `alt ... end`.
- **Diagrammi di sequenza**: l'ordine verticale dei messaggi dipende da `order` (0-based, crescente); in assenza di `order` vale l'ordine dell'array `relationships`. I messaggi di risposta usano la freccia tratteggiata, quelli asincroni la punta aperta, `create`/`destroy` hanno le etichette predefinite `«create»`/`«destroy»`.
- **Diagrammi di timing**: gli stati sono rettangoli colorati lungo la lane; la larghezza rappresenta la durata. L'export PlantUML usa la sintassi `robust` + `@tempo ... is ...`, l'export Mermaid approssima con un flowchart.
- **Diagrammi di attività e interaction overview**: i flussi di controllo sono frecce; le guardie sono etichette tra parentesi quadre (es. `[valido]`); il testo di un nodo decisione è il nome dell'elemento.
- **Diagrammi di comunicazione**: ogni messaggio è una relazione `link` tra oggetti/attori con etichetta nel formato `N: messaggio` (il numero è `order + 1` se non specificato nel testo).
- **Colori**: il campo `color` (esadecimale, es. `#6366f1`) tinta la forma; le esportazioni Mermaid/PlantUML applicano gli stessi colori dove supportato.
- **Stereotipi**: mostrati come `«stereotipo»` sulla tela ed esportati come `<<stereotipo>>`.

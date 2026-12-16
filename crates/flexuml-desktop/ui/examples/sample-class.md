---
flexuml: 1
type: class
title: Sistema di ordini
---

# Sistema di ordini

Modello del dominio per la gestione degli ordini: entità principali, servizio di pagamento e stati dell'ordine. Modifica liberamente il Markdown e applicalo alla tela.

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
  - '+ nome: String'
  - '+ email: String'
  methods:
  - '+ effettuaOrdine(): Ordine'
- id: order
  kind: class
  name: Ordine
  x: 420.0
  y: 90.0
  width: 230.0
  height: 150.0
  stereotype: entity
  attributes:
  - '- numero: String'
  - '- data: Data'
  - '- totale: Denaro'
  methods:
  - '+ aggiungiRiga(r: RigaOrdine)'
  - '+ conferma(): void'
- id: line
  kind: class
  name: RigaOrdine
  x: 770.0
  y: 110.0
  width: 230.0
  height: 150.0
  attributes:
  - '- quantita: int'
  - '- prezzo: Denaro'
- id: payable
  kind: interface
  name: Pagabile
  x: 420.0
  y: 390.0
  width: 220.0
  height: 130.0
  methods:
  - '+ paga(importo: Denaro): bool'
- id: card
  kind: class
  name: PagamentoCarta
  x: 770.0
  y: 390.0
  width: 230.0
  height: 150.0
  attributes:
  - '- circuito: String'
  methods:
  - '+ paga(importo: Denaro): bool'
- id: status
  kind: enum
  name: StatoOrdine
  x: 50.0
  y: 390.0
  width: 220.0
  height: 140.0
  attributes:
  - BOZZA
  - CONFERMATO
  - SPEDITO
  - ANNULLATO
relationships:
- id: r1
  kind: association
  from: customer
  to: order
  label: effettua
  source_multiplicity: '1'
  target_multiplicity: 0..*
- id: r2
  kind: composition
  from: order
  to: line
  label: contiene
  source_multiplicity: '1'
  target_multiplicity: 1..*
- id: r3
  kind: realization
  from: card
  to: payable
- id: r4
  kind: dependency
  from: order
  to: payable
  label: usa
- id: r5
  kind: dependency
  from: order
  to: status
  label: stato
```

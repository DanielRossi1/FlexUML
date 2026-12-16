---
flexuml: 1
type: package
title: Organizzazione dei pacchetti
---

# Organizzazione dei pacchetti

Suddivisione in pacchetti dell'applicazione e dipendenze tra presentazione, dominio e infrastruttura.

```flexuml
id: sample-package
elements:
- id: ui
  kind: package
  name: presentazione
  x: 60.0
  y: 80.0
  width: 200.0
  height: 120.0
- id: domain
  kind: package
  name: dominio
  x: 390.0
  y: 80.0
  width: 200.0
  height: 120.0
- id: infra
  kind: package
  name: infrastruttura
  x: 720.0
  y: 80.0
  width: 200.0
  height: 120.0
- id: customer
  kind: class
  name: Cliente
  x: 40.0
  y: 340.0
  width: 230.0
  height: 150.0
  attributes:
  - '+ nome: String'
- id: order
  kind: class
  name: Ordine
  x: 370.0
  y: 340.0
  width: 230.0
  height: 150.0
  attributes:
  - '+ id: UUID'
  - '+ totale: Denaro'
- id: repo
  kind: class
  name: OrdineRepository
  x: 700.0
  y: 340.0
  width: 230.0
  height: 150.0
  attributes:
  - '- db: Connessione'
  methods:
  - '+ salva(o: Ordine): void'
  - '+ trova(id: UUID): Ordine'
relationships:
- id: d1
  kind: dependency
  from: ui
  to: domain
- id: d2
  kind: dependency
  from: domain
  to: infra
  label: «import»
- id: d3
  kind: association
  from: order
  to: customer
  label: appartiene a
  source_multiplicity: 0..*
  target_multiplicity: '1'
- id: d4
  kind: dependency
  from: repo
  to: order
  label: gestisce
- id: d5
  kind: realization
  from: infra
  to: domain
```

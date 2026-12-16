---
flexuml: 1
type: composite
title: Veicolo — struttura interna
---

# Veicolo — struttura interna

Classificatore strutturato Veicolo con porte, parti interne e connettori.

```flexuml
id: sample-composite
elements:
- id: vehicle
  kind: structured_classifier
  name: Veicolo
  x: 60.0
  y: 120.0
  width: 330.0
  height: 270.0
  attributes:
  - '- targa: String'
  - '- modello: String'
- id: port
  kind: port
  name: accensione
  x: 363.0
  y: 135.0
  width: 54.0
  height: 54.0
- id: engine
  kind: part
  name: 'motore : Motore'
  x: 620.0
  y: 75.0
  width: 190.0
  height: 110.0
  attributes:
  - '- cilindrata: int'
- id: wheel
  kind: part
  name: 'ruota : Ruota'
  x: 620.0
  y: 245.0
  width: 190.0
  height: 110.0
  attributes:
  - '- pressione: bar'
- id: ecu
  kind: part
  name: 'centralina : Centralina'
  x: 620.0
  y: 415.0
  width: 190.0
  height: 110.0
  attributes:
  - '- firmware: String'
relationships:
- id: c1
  kind: connector
  from: port
  to: engine
  label: 12V
- id: c2
  kind: connector
  from: port
  to: wheel
  label: freni
- id: c3
  kind: connector
  from: port
  to: ecu
  label: CAN bus
- id: c4
  kind: connector
  from: engine
  to: wheel
  label: coppia
```

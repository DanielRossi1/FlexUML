---
flexuml: 1
type: activity
title: Elaborazione ordine
---

# Elaborazione ordine

Flusso di attività per la validazione e la conferma di un ordine, con decisione e nodi finali.

```flexuml
id: sample-activity
elements:
- id: partition
  kind: partition
  name: Gestione ordine
  x: 40.0
  y: 30.0
  width: 920.0
  height: 660.0
- id: start
  kind: initial_node
  name: ''
  x: 480.0
  y: 80.0
  width: 34.0
  height: 34.0
- id: receive
  kind: action
  name: Ricevi ordine
  x: 395.0
  y: 155.0
  width: 190.0
  height: 70.0
- id: validate
  kind: action
  name: Valida dati
  x: 395.0
  y: 270.0
  width: 190.0
  height: 70.0
- id: decision
  kind: decision_node
  name: ''
  x: 462.0
  y: 385.0
  width: 70.0
  height: 70.0
- id: confirm
  kind: action
  name: Conferma ordine
  x: 170.0
  y: 510.0
  width: 190.0
  height: 70.0
- id: notify
  kind: send_signal
  name: Notifica errore
  x: 620.0
  y: 510.0
  width: 190.0
  height: 70.0
- id: final
  kind: final_node
  name: ''
  x: 250.0
  y: 620.0
  width: 40.0
  height: 40.0
- id: flow_final
  kind: flow_final_node
  name: ''
  x: 700.0
  y: 620.0
  width: 40.0
  height: 40.0
relationships:
- id: f1
  kind: flow
  from: start
  to: receive
- id: f2
  kind: flow
  from: receive
  to: validate
- id: f3
  kind: flow
  from: validate
  to: decision
- id: f4
  kind: flow
  from: decision
  to: confirm
  label: '[valido]'
- id: f5
  kind: flow
  from: decision
  to: notify
  label: '[non valido]'
- id: f6
  kind: flow
  from: confirm
  to: final
- id: f7
  kind: flow
  from: notify
  to: flow_final
```

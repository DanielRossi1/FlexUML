---
flexuml: 1
type: interaction-overview
title: Flusso di checkout
---

# Flusso di checkout

Panoramica del flusso di checkout: interazioni riutilizzabili, decisione e azione di errore.

```flexuml
id: sample-interaction-overview
elements:
- id: start
  kind: initial_node
  name: ''
  x: 55.0
  y: 95.0
  width: 34.0
  height: 34.0
- id: browse
  kind: interaction_use
  name: 'ref: Sfoglia catalogo'
  x: 150.0
  y: 65.0
  width: 240.0
  height: 100.0
- id: cart
  kind: interaction_use
  name: 'ref: Gestisci carrello'
  x: 450.0
  y: 65.0
  width: 240.0
  height: 100.0
- id: decision
  kind: decision_node
  name: Scorte?
  x: 535.0
  y: 220.0
  width: 70.0
  height: 70.0
- id: pay
  kind: interaction_use
  name: 'ref: Paga ordine'
  x: 450.0
  y: 360.0
  width: 240.0
  height: 100.0
- id: notify
  kind: action
  name: Notifica errore
  x: 160.0
  y: 370.0
  width: 190.0
  height: 70.0
- id: end_ok
  kind: final_node
  name: ''
  x: 550.0
  y: 510.0
  width: 40.0
  height: 40.0
- id: end_ko
  kind: final_node
  name: ''
  x: 240.0
  y: 510.0
  width: 40.0
  height: 40.0
relationships:
- id: f1
  kind: control_flow
  from: start
  to: browse
- id: f2
  kind: control_flow
  from: browse
  to: cart
- id: f3
  kind: control_flow
  from: cart
  to: decision
- id: f4
  kind: control_flow
  from: decision
  to: pay
  label: '[sì]'
- id: f5
  kind: control_flow
  from: decision
  to: notify
  label: '[no]'
- id: f6
  kind: control_flow
  from: pay
  to: end_ok
- id: f7
  kind: control_flow
  from: notify
  to: end_ko
```

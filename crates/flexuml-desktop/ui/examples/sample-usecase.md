---
flexuml: 1
type: usecase
title: Piattaforma e-commerce
---

# Piattaforma e-commerce

Attori e casi d'uso principali della piattaforma, con relazioni include ed extend.

```flexuml
id: sample-usecase
elements:
- id: system
  kind: system_boundary
  name: Piattaforma e-commerce
  x: 250.0
  y: 50.0
  width: 590.0
  height: 530.0
- id: customer
  kind: actor
  name: Cliente
  x: 55.0
  y: 160.0
  width: 90.0
  height: 120.0
- id: admin
  kind: actor
  name: Amministratore
  x: 55.0
  y: 420.0
  width: 90.0
  height: 120.0
- id: browse
  kind: use_case
  name: Sfoglia catalogo
  x: 330.0
  y: 100.0
  width: 200.0
  height: 84.0
- id: cart
  kind: use_case
  name: Gestisci carrello
  x: 330.0
  y: 235.0
  width: 200.0
  height: 84.0
- id: order
  kind: use_case
  name: Effettua ordine
  x: 580.0
  y: 235.0
  width: 200.0
  height: 84.0
- id: pay
  kind: use_case
  name: Paga ordine
  x: 580.0
  y: 380.0
  width: 200.0
  height: 84.0
- id: manage
  kind: use_case
  name: Gestisci prodotti
  x: 330.0
  y: 430.0
  width: 200.0
  height: 84.0
relationships:
- id: r1
  kind: association
  from: customer
  to: browse
- id: r2
  kind: association
  from: customer
  to: cart
- id: r3
  kind: include
  from: order
  to: cart
- id: r4
  kind: extend
  from: pay
  to: order
- id: r5
  kind: association
  from: admin
  to: manage
```

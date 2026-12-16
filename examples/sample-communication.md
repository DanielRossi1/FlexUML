---
flexuml: 1
type: communication
title: Collaborazione checkout
---

# Collaborazione checkout

Oggetti che collaborano al checkout; i messaggi sono numerati lungo i link.

```flexuml
id: sample-communication
elements:
- id: customer
  kind: actor
  name: Cliente
  x: 55.0
  y: 250.0
  width: 90.0
  height: 120.0
- id: portal
  kind: object
  name: 'portale : Portale'
  x: 330.0
  y: 240.0
  width: 230.0
  height: 140.0
  attributes:
  - '- sessione: Sessione'
- id: orders
  kind: object
  name: 'ordini : ServizioOrdini'
  x: 700.0
  y: 110.0
  width: 230.0
  height: 140.0
- id: payments
  kind: object
  name: 'pagamenti : ServizioPagamenti'
  x: 700.0
  y: 300.0
  width: 230.0
  height: 140.0
- id: stock
  kind: object
  name: 'magazzino : Magazzino'
  x: 700.0
  y: 470.0
  width: 230.0
  height: 140.0
relationships:
- id: k1
  kind: link
  from: customer
  to: portal
  label: '1: avviaCheckout()'
- id: k2
  kind: link
  from: portal
  to: orders
  label: '2: creaOrdine()'
- id: k3
  kind: link
  from: portal
  to: payments
  label: '3: autorizza(importo)'
- id: k4
  kind: link
  from: portal
  to: stock
  label: '4: riservaScorte()'
```

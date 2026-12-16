---
flexuml: 1
type: sequence
title: Checkout ordine
---

# Checkout ordine

Interazione tra cliente e servizi durante il checkout; i messaggi sono ordinati dal basso verso il basso.

```flexuml
id: sample-sequence
elements:
- id: customer
  kind: actor_lifeline
  name: Cliente
  x: 60.0
  y: 60.0
  width: 110.0
  height: 470.0
- id: portal
  kind: lifeline
  name: Portale
  x: 250.0
  y: 60.0
  width: 170.0
  height: 470.0
- id: orders
  kind: lifeline
  name: Ordini
  x: 500.0
  y: 60.0
  width: 170.0
  height: 470.0
- id: payments
  kind: lifeline
  name: Pagamenti
  x: 760.0
  y: 60.0
  width: 170.0
  height: 470.0
- id: fragment
  kind: fragment
  name: '[pagamento riuscito]'
  x: 230.0
  y: 222.0
  width: 720.0
  height: 248.0
  props:
    operator: alt
relationships:
- id: m1
  kind: message_sync
  from: customer
  to: portal
  label: avviaCheckout()
  order: 1
- id: m2
  kind: message_sync
  from: portal
  to: orders
  label: creaOrdine()
  order: 2
- id: m3
  kind: message_sync
  from: portal
  to: payments
  label: autorizza(importo)
  order: 3
- id: m4
  kind: message_reply
  from: payments
  to: portal
  label: 'esito: OK'
  order: 4
- id: m5
  kind: message_sync
  from: portal
  to: orders
  label: confermaOrdine()
  order: 5
- id: m6
  kind: message_async
  from: orders
  to: customer
  label: email di conferma
  order: 6
```

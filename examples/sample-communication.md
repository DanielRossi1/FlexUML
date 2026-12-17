---
flexuml: 1
type: communication
title: Checkout collaboration
---

# Checkout collaboration

Objects collaborating at checkout; messages are numbered along links.

```flexuml
id: sample-communication
elements:
- id: customer
  kind: actor
  name: Customer
  x: 55.0
  y: 250.0
  width: 90.0
  height: 120.0
- id: portal
  kind: object
  name: 'portal : Portal'
  x: 330.0
  y: 240.0
  width: 230.0
  height: 140.0
  attributes:
  - '- session: Session'
- id: orders
  kind: object
  name: 'orders : OrderService'
  x: 700.0
  y: 110.0
  width: 230.0
  height: 140.0
- id: payments
  kind: object
  name: 'payments : PaymentService'
  x: 700.0
  y: 300.0
  width: 230.0
  height: 140.0
- id: stock
  kind: object
  name: 'inventory : Inventory'
  x: 700.0
  y: 470.0
  width: 230.0
  height: 140.0
relationships:
- id: k1
  kind: link
  from: customer
  to: portal
  label: '1: startCheckout()'
- id: k2
  kind: link
  from: portal
  to: orders
  label: '2: createOrder()'
- id: k3
  kind: link
  from: portal
  to: payments
  label: '3: authorize(amount)'
- id: k4
  kind: link
  from: portal
  to: stock
  label: '4: reserveStock()'
```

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
  y: 210.0
  width: 90.0
  height: 120.0
- id: portal
  kind: object
  name: 'portal : Portal'
  x: 287.0
  y: 234.0
  width: 230.0
  height: 72.0
  attributes:
  - '- session: Session'
- id: orders
  kind: object
  name: 'orders : OrderService'
  x: 677.0
  y: 110.0
  width: 230.0
  height: 60.0
- id: payments
  kind: object
  name: 'payments : PaymentService'
  x: 677.0
  y: 242.0
  width: 230.0
  height: 60.0
- id: stock
  kind: object
  name: 'inventory : Inventory'
  x: 677.0
  y: 374.0
  width: 230.0
  height: 60.0
relationships:
- id: k1
  kind: link
  from: customer
  to: portal
  label: '1: startCheckout()'
  waypoints:
  - x: 216.0
    y: 258.0
- id: k2
  kind: link
  from: portal
  to: orders
  label: '2: createOrder()'
  waypoints:
  - x: 542.0
    y: 249.5
  - x: 542.0
    y: 150.0
- id: k3
  kind: link
  from: portal
  to: payments
  label: '3: authorize(amount)'
  waypoints:
  - x: 597.0
    y: 272.0
- id: k4
  kind: link
  from: portal
  to: stock
  label: '4: reserveStock()'
  waypoints:
  - x: 440.3333333333333
    y: 394.0
```

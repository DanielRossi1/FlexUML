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
  y: 320.0
  width: 90.0
  height: 120.0
- id: portal
  kind: object
  name: 'portal : Portal'
  x: 290.0
  y: 310.0
  width: 230.0
  height: 140.0
  attributes:
  - '- session: Session'
- id: orders
  kind: object
  name: 'orders : OrderService'
  x: 678.0
  y: 110.0
  width: 230.0
  height: 140.0
- id: payments
  kind: object
  name: 'payments : PaymentService'
  x: 678.0
  y: 310.0
  width: 230.0
  height: 140.0
- id: stock
  kind: object
  name: 'inventory : Inventory'
  x: 678.0
  y: 510.0
  width: 230.0
  height: 140.0
relationships:
- id: k1
  kind: link
  from: customer
  to: portal
  label: '1: startCheckout()'
  waypoints:
  - x: 265.0
    y: 368.0
  - x: 265.0
    y: 367.0
- id: k2
  kind: link
  from: portal
  to: orders
  label: '2: createOrder()'
  waypoints:
  - x: 443.3333333333333
    y: 203.33333333333331
- id: k3
  kind: link
  from: portal
  to: payments
  label: '3: authorize(amount)'
  waypoints:
  - x: 599.0
    y: 354.0
- id: k4
  kind: link
  from: portal
  to: stock
  label: '4: reserveStock()'
  waypoints:
  - x: 653.0
    y: 403.3333333333333
  - x: 653.0
    y: 556.6666666666666
```

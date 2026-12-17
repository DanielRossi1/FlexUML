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
  y: 110.0
  width: 90.0
  height: 120.0
- id: portal
  kind: object
  name: 'portal : Portal'
  x: 290.0
  y: 110.0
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
  - x: 273.0
    y: 158.0
  - x: 273.0
    y: 156.66666666666666
- id: k2
  kind: link
  from: portal
  to: orders
  label: '2: createOrder()'
  waypoints:
  - x: 599.0
    y: 156.66666666666666
- id: k3
  kind: link
  from: portal
  to: payments
  label: '3: authorize(amount)'
  waypoints:
  - x: 661.0
    y: 203.33333333333331
  - x: 661.0
    y: 356.6666666666667
- id: k4
  kind: link
  from: portal
  to: stock
  label: '4: reserveStock()'
  waypoints:
  - x: 537.0
    y: 203.33333333333331
  - x: 537.0
    y: 556.6666666666666
```

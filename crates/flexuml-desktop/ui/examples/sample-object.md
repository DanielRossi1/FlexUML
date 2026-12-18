---
flexuml: 1
type: object
title: 'Order #1042'
---

# Order #1042

Snapshot of the objects involved in order #1042 at checkout completion.

```flexuml
id: sample-object
elements:
- id: customer
  kind: object
  name: 'customer : Customer'
  x: 70.0
  y: 260.0
  width: 230.0
  height: 140.0
  attributes:
  - name = "Alice Johnson"
  - email = "alice@example.com"
- id: order
  kind: object
  name: 'order : Order'
  x: 372.0
  y: 260.0
  width: 230.0
  height: 140.0
  attributes:
  - number = "1042"
  - total = "249.90 USD"
- id: line1
  kind: object
  name: 'line1 : OrderLine'
  x: 686.0
  y: 60.0
  width: 230.0
  height: 140.0
  attributes:
  - quantity = 2
  - title = "UML 2.5"
- id: line2
  kind: object
  name: 'line2 : OrderLine'
  x: 686.0
  y: 260.0
  width: 230.0
  height: 140.0
  attributes:
  - quantity = 1
  - title = "Headphones"
- id: payment
  kind: object
  name: 'payment : CardPayment'
  x: 686.0
  y: 460.0
  width: 230.0
  height: 140.0
  attributes:
  - amount = "249.90 USD"
  - result = OK
relationships:
- id: l1
  kind: link
  from: customer
  to: order
  label: places
  waypoints:
  - x: 336.0
    y: 304.0
- id: l2
  kind: link
  from: order
  to: line1
  label: contains
  source_multiplicity: '1'
  target_multiplicity: '1'
  waypoints:
  - x: 525.3333333333333
    y: 153.33333333333331
- id: l3
  kind: link
  from: order
  to: line2
  label: contains
  source_multiplicity: '1'
  target_multiplicity: '1'
  waypoints:
  - x: 644.0
    y: 304.0
- id: l4
  kind: link
  from: order
  to: payment
  label: pays with
  waypoints:
  - x: 661.0
    y: 353.3333333333333
  - x: 661.0
    y: 506.6666666666667
```

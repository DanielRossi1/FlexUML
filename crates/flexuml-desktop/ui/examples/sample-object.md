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
  y: 160.0
  width: 230.0
  height: 140.0
  attributes:
  - name = "Alice Johnson"
  - email = "alice@example.com"
- id: order
  kind: object
  name: 'order : Order'
  x: 390.0
  y: 150.0
  width: 230.0
  height: 140.0
  attributes:
  - number = "1042"
  - total = "249.90 USD"
- id: line1
  kind: object
  name: 'line1 : OrderLine'
  x: 720.0
  y: 60.0
  width: 230.0
  height: 140.0
  attributes:
  - quantity = 2
  - title = "UML 2.5"
- id: line2
  kind: object
  name: 'line2 : OrderLine'
  x: 720.0
  y: 260.0
  width: 230.0
  height: 140.0
  attributes:
  - quantity = 1
  - title = "Headphones"
- id: payment
  kind: object
  name: 'payment : CardPayment'
  x: 710.0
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
  - x: 373.0
    y: 206.66666666666666
  - x: 373.0
    y: 196.66666666666666
- id: l2
  kind: link
  from: order
  to: line1
  label: contains
  source_multiplicity: '1'
  target_multiplicity: '1'
  waypoints:
  - x: 703.0
    y: 196.66666666666666
  - x: 703.0
    y: 153.33333333333331
- id: l3
  kind: link
  from: order
  to: line2
  label: contains
  source_multiplicity: '1'
  target_multiplicity: '1'
  waypoints:
  - x: 717.0
    y: 243.33333333333331
  - x: 717.0
    y: 306.6666666666667
- id: l4
  kind: link
  from: order
  to: payment
  label: pays with
  waypoints:
  - x: 637.0
    y: 243.33333333333331
  - x: 637.0
    y: 506.6666666666667
```

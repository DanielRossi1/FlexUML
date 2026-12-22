---
flexuml: 1
type: class
title: Order system
---

# Order system

Domain model for order management: main entities, payment service and order states. Freely edit the Markdown and apply it to the canvas.

```flexuml
id: sample-class
elements:
- id: customer
  kind: class
  name: Customer
  x: 50.0
  y: 216.0
  width: 230.0
  height: 133.0
  stereotype: entity
  attributes:
  - '+ id: UUID'
  - '+ name: String'
  - '+ email: String'
  methods:
  - '+ placeOrder(): Order'
- id: order
  kind: class
  name: Order
  x: 369.0
  y: 208.0
  width: 230.0
  height: 149.0
  stereotype: entity
  attributes:
  - '- number: String'
  - '- date: Date'
  - '- total: Money'
  methods:
  - '+ addLine(l: OrderLine)'
  - '+ confirm(): void'
- id: line
  kind: class
  name: OrderLine
  x: 688.0
  y: 90.0
  width: 230.0
  height: 80.0
  attributes:
  - '- quantity: int'
  - '- price: Money'
- id: payable
  kind: interface
  name: Payable
  x: 688.0
  y: 242.0
  width: 220.0
  height: 73.0
  methods:
  - '+ pay(amount: Money): bool'
- id: card
  kind: class
  name: CardPayment
  x: 990.0
  y: 234.0
  width: 230.0
  height: 90.0
  attributes:
  - '- network: String'
  methods:
  - '+ pay(amount: Money): bool'
- id: status
  kind: enum
  name: OrderStatus
  x: 688.0
  y: 387.0
  width: 220.0
  height: 113.0
  attributes:
  - DRAFT
  - CONFIRMED
  - SHIPPED
  - CANCELLED
relationships:
- id: r1
  kind: association
  from: customer
  to: order
  label: places
  source_multiplicity: '1'
  target_multiplicity: 0..*
  waypoints:
  - x: 324.5
    y: 254.1
- id: r2
  kind: composition
  from: order
  to: line
  label: contains
  source_multiplicity: '1'
  target_multiplicity: 1..*
  waypoints:
  - x: 663.0
    y: 239.5
  - x: 663.0
    y: 143.33333333333331
- id: r3
  kind: realization
  from: card
  to: payable
  waypoints:
  - x: 949.0
    y: 261.5
- id: r4
  kind: dependency
  from: order
  to: payable
  label: uses
  waypoints:
  - x: 643.5
    y: 278.5
- id: r5
  kind: dependency
  from: order
  to: status
  label: status
  waypoints:
  - x: 663.0
    y: 325.5
  - x: 663.0
    y: 424.6666666666667
```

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
  y: 110.0
  width: 230.0
  height: 150.0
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
  x: 420.0
  y: 90.0
  width: 230.0
  height: 150.0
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
  x: 770.0
  y: 110.0
  width: 230.0
  height: 150.0
  attributes:
  - '- quantity: int'
  - '- price: Money'
- id: payable
  kind: interface
  name: Payable
  x: 420.0
  y: 390.0
  width: 220.0
  height: 130.0
  methods:
  - '+ pay(amount: Money): bool'
- id: card
  kind: class
  name: CardPayment
  x: 770.0
  y: 390.0
  width: 230.0
  height: 150.0
  attributes:
  - '- network: String'
  methods:
  - '+ pay(amount: Money): bool'
- id: status
  kind: enum
  name: OrderStatus
  x: 50.0
  y: 390.0
  width: 220.0
  height: 140.0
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
- id: r2
  kind: composition
  from: order
  to: line
  label: contains
  source_multiplicity: '1'
  target_multiplicity: 1..*
- id: r3
  kind: realization
  from: card
  to: payable
- id: r4
  kind: dependency
  from: order
  to: payable
  label: uses
- id: r5
  kind: dependency
  from: order
  to: status
  label: status
```

---
flexuml: 1
type: c4-code
title: Order component code
---

# Order component code

C4 code view of the order component: classes, interface and enumeration.

```flexuml
id: sample-c4-code
elements:
- id: orders
  kind: c4_component
  name: Order Component
  x: 40.0
  y: 90.0
  width: 240.0
  height: 73.0
  attributes:
  - '[Component]'
- id: order
  kind: c4_code
  name: Order
  x: 378.0
  y: 387.0
  width: 230.0
  height: 116.0
  attributes:
  - '+ id: UUID'
  - '+ total: Money'
  methods:
  - '+ confirm(): void'
- id: service
  kind: c4_code
  name: OrderService
  x: 378.0
  y: 153.0
  width: 230.0
  height: 100.0
  attributes:
  - '- repository: OrderRepository'
  methods:
  - '+ place(order: Order): Receipt'
- id: repo
  kind: interface
  name: OrderRepository
  x: 40.0
  y: 235.0
  width: 230.0
  height: 90.0
  methods:
  - '+ save(o: Order): void'
  - '+ find(id: UUID): Order'
- id: status
  kind: enum
  name: OrderStatus
  x: 86.0
  y: 389.0
  width: 220.0
  height: 113.0
  attributes:
  - DRAFT
  - CONFIRMED
  - SHIPPED
  - CANCELLED
relationships:
- id: u1
  kind: c4_uses
  from: orders
  to: service
  label: Delegates
  waypoints:
  - x: 354.0
    y: 138.66666666666666
  - x: 354.0
    y: 186.33333333333331
- id: u2
  kind: dependency
  from: service
  to: order
  label: creates
  waypoints:
  - x: 436.2
    y: 320.0
- id: u3
  kind: realization
  from: service
  to: repo
  waypoints:
  - x: 294.0
    y: 219.66666666666666
  - x: 294.0
    y: 265.0
- id: u4
  kind: association
  from: order
  to: status
  label: has
  waypoints:
  - x: 342.0
    y: 417.1
```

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
  y: 188.0
  width: 240.0
  height: 120.0
  attributes:
  - '[Component]'
- id: order
  kind: c4_code
  name: Order
  x: 666.0
  y: 90.0
  width: 230.0
  height: 130.0
  attributes:
  - '+ id: UUID'
  - '+ total: Money'
  methods:
  - '+ confirm(): void'
- id: service
  kind: c4_code
  name: OrderService
  x: 364.0
  y: 183.0
  width: 230.0
  height: 130.0
  attributes:
  - '- repository: OrderRepository'
  methods:
  - '+ place(order: Order): Receipt'
- id: repo
  kind: interface
  name: OrderRepository
  x: 666.0
  y: 280.0
  width: 230.0
  height: 120.0
  methods:
  - '+ save(o: Order): void'
  - '+ find(id: UUID): Order'
- id: status
  kind: enum
  name: OrderStatus
  x: 968.0
  y: 95.0
  width: 220.0
  height: 120.0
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
  - x: 322.0
    y: 222.0
- id: u2
  kind: dependency
  from: service
  to: order
  label: creates
  waypoints:
  - x: 630.0
    y: 201.5
- id: u3
  kind: realization
  from: service
  to: repo
  waypoints:
  - x: 630.0
    y: 296.5
- id: u4
  kind: association
  from: order
  to: status
  label: has
  waypoints:
  - x: 932.0
    y: 129.0
```

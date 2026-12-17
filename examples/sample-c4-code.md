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
  y: 160.0
  width: 240.0
  height: 120.0
  attributes:
  - '[Component]'
- id: order
  kind: c4_code
  name: Order
  x: 360.0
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
  x: 360.0
  y: 320.0
  width: 230.0
  height: 130.0
  attributes:
  - '- repository: OrderRepository'
  methods:
  - '+ place(order: Order): Receipt'
- id: repo
  kind: interface
  name: OrderRepository
  x: 700.0
  y: 90.0
  width: 230.0
  height: 120.0
  methods:
  - '+ save(o: Order): void'
  - '+ find(id: UUID): Order'
- id: status
  kind: enum
  name: OrderStatus
  x: 700.0
  y: 320.0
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
  - x: 343.0
    y: 240.0
  - x: 343.0
    y: 363.3333333333333
- id: u2
  kind: dependency
  from: service
  to: order
  label: creates
  waypoints:
  - x: 436.66666666666663
    y: 270.0
- id: u3
  kind: realization
  from: service
  to: repo
  waypoints:
  - x: 683.0
    y: 363.3333333333333
  - x: 683.0
    y: 170.0
- id: u4
  kind: association
  from: order
  to: status
  label: has
  waypoints:
  - x: 669.0
    y: 176.66666666666666
  - x: 669.0
    y: 380.0
```

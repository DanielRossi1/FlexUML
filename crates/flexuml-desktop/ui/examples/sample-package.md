---
flexuml: 1
type: package
title: Package organization
---

# Package organization

Application package breakdown and dependencies between presentation, domain and infrastructure.

```flexuml
id: sample-package
elements:
- id: ui
  kind: package
  name: presentation
  x: 60.0
  y: 80.0
  width: 200.0
  height: 120.0
- id: domain
  kind: package
  name: domain
  x: 390.0
  y: 80.0
  width: 200.0
  height: 120.0
- id: infra
  kind: package
  name: infrastructure
  x: 720.0
  y: 80.0
  width: 200.0
  height: 120.0
- id: customer
  kind: class
  name: Customer
  x: 40.0
  y: 340.0
  width: 230.0
  height: 150.0
  attributes:
  - '+ name: String'
- id: order
  kind: class
  name: Order
  x: 370.0
  y: 340.0
  width: 230.0
  height: 150.0
  attributes:
  - '+ id: UUID'
  - '+ total: Money'
- id: repo
  kind: class
  name: OrderRepository
  x: 700.0
  y: 340.0
  width: 230.0
  height: 150.0
  attributes:
  - '- db: Connection'
  methods:
  - '+ save(o: Order): void'
  - '+ find(id: UUID): Order'
relationships:
- id: d1
  kind: dependency
  from: ui
  to: domain
  waypoints:
  - x: 325.0
    y: 114.0
- id: d2
  kind: dependency
  from: domain
  to: infra
  label: «import»
  waypoints:
  - x: 655.0
    y: 114.0
- id: d3
  kind: association
  from: order
  to: customer
  label: belongs to
  source_multiplicity: 0..*
  target_multiplicity: '1'
  waypoints:
  - x: 320.0
    y: 389.0
- id: d4
  kind: dependency
  from: repo
  to: order
  label: manages
  waypoints:
  - x: 650.0
    y: 389.0
- id: d5
  kind: realization
  from: infra
  to: domain
  waypoints:
  - x: 655.0
    y: 140.0
```

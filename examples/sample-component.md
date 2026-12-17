---
flexuml: 1
type: component
title: Application architecture
---

# Application architecture

Layered components with nested modules, package grouping, provided/required interfaces and cross-container dependencies.

```flexuml
id: sample-component
elements:
- id: boundary
  kind: architecture_boundary
  name: E-commerce platform
  x: 20.0
  y: 20.0
  width: 1050.0
  height: 640.0
  color: '#6366f1'
  props:
    style: dashed
- id: web
  kind: component
  name: Web Portal
  x: 70.0
  y: 120.0
  width: 200.0
  height: 110.0
- id: core
  kind: package
  name: Core services
  x: 320.0
  y: 60.0
  width: 660.0
  height: 310.0
- id: api
  kind: component
  name: API Gateway
  x: 350.0
  y: 100.0
  width: 220.0
  height: 170.0
  parent: core
- id: auth
  kind: component
  name: Auth Module
  x: 370.0
  y: 170.0
  width: 180.0
  height: 70.0
  parent: api
- id: orders
  kind: component
  name: Order Service
  x: 610.0
  y: 100.0
  width: 230.0
  height: 100.0
  parent: core
- id: iface
  kind: provided_interface
  name: IOrders
  x: 835.0
  y: 230.0
  width: 110.0
  height: 96.0
  parent: core
- id: req
  kind: required_interface
  name: ICatalog
  x: 610.0
  y: 235.0
  width: 110.0
  height: 96.0
  parent: core
- id: inventory
  kind: component
  name: Inventory Service
  x: 70.0
  y: 400.0
  width: 220.0
  height: 100.0
- id: data
  kind: package
  name: Data access
  x: 330.0
  y: 420.0
  width: 560.0
  height: 170.0
- id: db
  kind: component
  name: PostgreSQL
  x: 360.0
  y: 470.0
  width: 220.0
  height: 90.0
  parent: data
- id: schema
  kind: artifact
  name: schema.sql
  x: 650.0
  y: 480.0
  width: 180.0
  height: 80.0
  parent: data
relationships:
- id: r1
  kind: dependency
  from: web
  to: api
  label: HTTPS
  waypoints:
  - x: 310.0
    y: 156.66666666666666
- id: r2
  kind: dependency
  from: api
  to: orders
  label: REST
  waypoints:
  - x: 604.0
    y: 156.66666666666666
  - x: 604.0
    y: 150.0
- id: r3
  kind: interface_provided
  from: orders
  to: iface
  waypoints:
  - x: 871.6666666666666
    y: 166.66666666666666
- id: r4
  kind: interface_required
  from: api
  to: req
  waypoints:
  - x: 646.6666666666666
    y: 213.33333333333331
- id: r5
  kind: dependency
  from: inventory
  to: orders
  label: events
  waypoints:
  - x: 313.0
    y: 433.3333333333333
  - x: 313.0
    y: 170.66666666666666
  - x: 594.0
    y: 170.66666666666666
  - x: 594.0
    y: 166.66666666666666
- id: r6
  kind: interface_required
  from: inventory
  to: req
  waypoints:
  - x: 299.0
    y: 433.3333333333333
  - x: 299.0
    y: 299.0
- id: r7
  kind: dependency
  from: orders
  to: db
  label: SQL
  waypoints:
  - x: 593.0
    y: 166.66666666666666
  - x: 593.0
    y: 500.0
- id: r8
  kind: dependency
  from: schema
  to: db
  waypoints:
  - x: 590.0
    y: 533.3333333333334
  - x: 590.0
    y: 530.0
```

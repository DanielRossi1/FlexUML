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
  y: 173.0
  width: 200.0
  height: 110.0
- id: core
  kind: package
  name: Core services
  x: 381.0
  y: 60.0
  width: 800.0
  height: 336.0
- id: api
  kind: component
  name: API Gateway
  x: 405.0
  y: 166.0
  width: 230.0
  height: 158.0
  parent: core
- id: auth
  kind: component
  name: Auth Module
  x: 429.0
  y: 230.0
  width: 180.0
  height: 70.0
  parent: api
- id: orders
  kind: component
  name: Order Service
  x: 726.0
  y: 116.0
  width: 230.0
  height: 100.0
  parent: core
- id: iface
  kind: provided_interface
  name: IOrders
  x: 1047.0
  y: 118.0
  width: 110.0
  height: 96.0
  parent: core
- id: req
  kind: required_interface
  name: ICatalog
  x: 726.0
  y: 276.0
  width: 110.0
  height: 96.0
  parent: core
- id: inventory
  kind: component
  name: Inventory Service
  x: 70.0
  y: 343.0
  width: 220.0
  height: 100.0
- id: data
  kind: package
  name: Data access
  x: 1253.0
  y: 143.0
  width: 520.0
  height: 170.0
- id: db
  kind: component
  name: PostgreSQL
  x: 1529.0
  y: 199.0
  width: 220.0
  height: 90.0
  parent: data
- id: schema
  kind: artifact
  name: schema.sql
  x: 1277.0
  y: 204.0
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
  - x: 337.5
    y: 202.0
- id: r2
  kind: dependency
  from: api
  to: orders
  label: REST
  waypoints:
  - x: 680.5
    y: 178.0
- id: r3
  kind: interface_provided
  from: orders
  to: iface
  waypoints:
  - x: 1001.5
    y: 140.0
- id: r4
  kind: interface_required
  from: api
  to: req
  waypoints:
  - x: 680.5
    y: 287.0
- id: r5
  kind: dependency
  from: inventory
  to: orders
  label: events
  waypoints:
  - x: 879.3333333333333
    y: 409.66666666666663
- id: r6
  kind: interface_required
  from: inventory
  to: req
  waypoints:
  - x: 508.0
    y: 357.5
- id: r7
  kind: dependency
  from: orders
  to: db
  label: SQL
  waypoints:
  - x: 1022.0
    y: 182.66666666666666
  - x: 1022.0
    y: 309.0
  - x: 1602.3333333333333
    y: 309.0
- id: r8
  kind: dependency
  from: schema
  to: db
  waypoints:
  - x: 1493.0
    y: 218.0
```

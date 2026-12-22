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
  width: 1905.0
  height: 516.0
  color: '#6366f1'
  props:
    style: dashed
- id: web
  kind: component
  name: Web Portal
  x: 61.0
  y: 105.0
  width: 200.0
  height: 110.0
- id: core
  kind: package
  name: Core services
  x: 388.0
  y: 105.0
  width: 898.0
  height: 390.0
- id: api
  kind: component
  name: API Gateway
  x: 429.0
  y: 215.0
  width: 262.0
  height: 216.0
  parent: core
- id: auth
  kind: component
  name: Auth Module
  x: 470.0
  y: 320.0
  width: 180.0
  height: 70.0
  parent: api
- id: orders
  kind: component
  name: Order Service
  x: 798.0
  y: 202.0
  width: 230.0
  height: 100.0
  parent: core
- id: iface
  kind: provided_interface
  name: IOrders
  x: 1135.0
  y: 204.0
  width: 110.0
  height: 96.0
  parent: core
- id: req
  kind: required_interface
  name: ICatalog
  x: 798.0
  y: 358.0
  width: 110.0
  height: 96.0
  parent: core
- id: inventory
  kind: component
  name: Inventory Service
  x: 61.0
  y: 271.0
  width: 220.0
  height: 100.0
- id: data
  kind: package
  name: Data access
  x: 1346.0
  y: 186.0
  width: 538.0
  height: 228.0
- id: db
  kind: component
  name: PostgreSQL
  x: 1623.0
  y: 283.0
  width: 220.0
  height: 90.0
  parent: data
- id: schema
  kind: artifact
  name: schema.sql
  x: 1387.0
  y: 288.0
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
  - x: 516.3333333333334
    y: 178.33333333333331
- id: r2
  kind: dependency
  from: api
  to: orders
  label: REST
  waypoints:
  - x: 744.5
    y: 230.1
- id: r3
  kind: interface_provided
  from: orders
  to: iface
  waypoints:
  - x: 1081.5
    y: 234.0
- id: r4
  kind: interface_required
  from: api
  to: req
  waypoints:
  - x: 744.5
    y: 379.5
- id: r5
  kind: dependency
  from: inventory
  to: orders
  label: events
  waypoints:
  - x: 207.66666666666666
    y: 512.0
  - x: 951.3333333333333
    y: 512.0
- id: r6
  kind: interface_required
  from: inventory
  to: req
  waypoints:
  - x: 404.0
    y: 337.66666666666663
  - x: 404.0
    y: 456.0
  - x: 716.0
    y: 456.0
  - x: 716.0
    y: 396.5
- id: r7
  kind: dependency
  from: orders
  to: db
  label: SQL
  waypoints:
  - x: 1110.0
    y: 268.66666666666663
  - x: 1110.0
    y: 393.0
  - x: 1599.0
    y: 393.0
  - x: 1599.0
    y: 343.0
- id: r8
  kind: dependency
  from: schema
  to: db
  waypoints:
  - x: 1595.0
    y: 311.0
```

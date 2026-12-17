---
flexuml: 1
type: c4-component
title: API components
---

# API components

C4 component view inside the API application.

```flexuml
id: sample-c4-component
elements:
- id: boundary
  kind: system_boundary
  name: API Application
  x: 40.0
  y: 40.0
  width: 990.0
  height: 520.0
- id: controller
  kind: c4_component
  name: Order Controller
  x: 90.0
  y: 120.0
  width: 230.0
  height: 120.0
  attributes:
  - '[Component: Spring MVC]'
- id: service
  kind: c4_component
  name: Order Service
  x: 478.0
  y: 120.0
  width: 230.0
  height: 120.0
  attributes:
  - '[Component: Spring Bean]'
- id: repo
  kind: c4_component
  name: Order Repository
  x: 894.0
  y: 120.0
  width: 230.0
  height: 120.0
  attributes:
  - '[Component: JPA]'
- id: payment
  kind: c4_external_system
  name: Payment Provider
  x: 894.0
  y: 300.0
  width: 230.0
  height: 120.0
  attributes:
  - '[External System]'
- id: db
  kind: c4_database
  name: Orders Database
  x: 1269.0
  y: 120.0
  width: 230.0
  height: 120.0
  attributes:
  - '[Container: PostgreSQL]'
relationships:
- id: u1
  kind: c4_uses
  from: controller
  to: service
  label: Invokes
  waypoints:
  - x: 399.0
    y: 160.0
  props:
    technology: in-process
- id: u2
  kind: c4_uses
  from: service
  to: repo
  label: Persists via
  waypoints:
  - x: 801.0
    y: 160.0
  props:
    technology: interface
- id: u3
  kind: c4_uses
  from: repo
  to: db
  label: Reads/writes
  waypoints:
  - x: 1196.5
    y: 160.0
  props:
    technology: SQL
- id: u4
  kind: c4_uses
  from: service
  to: payment
  label: Authorizes
  waypoints:
  - x: 877.0
    y: 200.0
  - x: 877.0
    y: 340.0
  props:
    technology: REST
```

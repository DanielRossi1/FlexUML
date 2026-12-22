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
  width: 701.0
  height: 463.0
- id: controller
  kind: c4_component
  name: Order Controller
  x: 81.0
  y: 125.0
  width: 230.0
  height: 73.0
  attributes:
  - '[Component: Spring MVC]'
  parent: boundary
- id: service
  kind: c4_component
  name: Order Service
  x: 470.0
  y: 125.0
  width: 230.0
  height: 73.0
  attributes:
  - '[Component: Spring Bean]'
  parent: boundary
- id: repo
  kind: c4_component
  name: Order Repository
  x: 470.0
  y: 260.0
  width: 230.0
  height: 73.0
  attributes:
  - '[Component: JPA]'
  parent: boundary
- id: payment
  kind: c4_external_system
  name: Payment Provider
  x: 470.0
  y: 389.0
  width: 230.0
  height: 73.0
  attributes:
  - '[External System]'
  parent: boundary
- id: db
  kind: c4_database
  name: Orders Database
  x: 89.0
  y: 260.0
  width: 230.0
  height: 73.0
  attributes:
  - '[Container: PostgreSQL]'
  parent: boundary
relationships:
- id: u1
  kind: c4_uses
  from: controller
  to: service
  label: Invokes
  waypoints:
  - x: 390.5
    y: 149.33333333333334
  props:
    technology: in-process
- id: u2
  kind: c4_uses
  from: service
  to: repo
  label: Persists via
  waypoints:
  - x: 528.2
    y: 229.0
  props:
    technology: interface
- id: u3
  kind: c4_uses
  from: repo
  to: db
  label: Reads/writes
  waypoints:
  - x: 394.5
    y: 296.5
  props:
    technology: SQL
- id: u4
  kind: c4_uses
  from: service
  to: payment
  label: Authorizes
  waypoints:
  - x: 725.0
    y: 173.66666666666666
  - x: 725.0
    y: 413.3333333333333
  props:
    technology: REST
```

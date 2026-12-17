---
flexuml: 1
type: c4-container
title: Shop containers
---

# Shop containers

C4 container view: web app, API, database and an external payment provider.

```flexuml
id: sample-c4-container
elements:
- id: person
  kind: c4_person
  name: Customer
  x: 40.0
  y: 110.0
  width: 200.0
  height: 120.0
  attributes:
  - '[Person]'
- id: boundary
  kind: system_boundary
  name: E-commerce System
  x: 290.0
  y: 60.0
  width: 740.0
  height: 430.0
- id: web
  kind: c4_container
  name: Web Application
  x: 345.0
  y: 110.0
  width: 240.0
  height: 130.0
  attributes:
  - '[Container: SPA]'
  - React
- id: api
  kind: c4_container
  name: API Application
  x: 730.0
  y: 110.0
  width: 250.0
  height: 130.0
  attributes:
  - '[Container: Java]'
  - Spring Boot
- id: db
  kind: c4_database
  name: Orders Database
  x: 1151.0
  y: 290.0
  width: 240.0
  height: 120.0
  attributes:
  - '[Container: PostgreSQL]'
- id: payment
  kind: c4_external_system
  name: Payment Provider
  x: 1151.0
  y: 110.0
  width: 240.0
  height: 120.0
  attributes:
  - '[External System]'
relationships:
- id: u1
  kind: c4_uses
  from: person
  to: web
  label: Uses
  waypoints:
  - x: 328.0
    y: 150.0
  - x: 328.0
    y: 153.33333333333331
  props:
    technology: HTTPS
- id: u2
  kind: c4_uses
  from: web
  to: api
  label: Calls
  waypoints:
  - x: 657.5
    y: 153.33333333333331
  props:
    technology: JSON/HTTPS
- id: u3
  kind: c4_uses
  from: api
  to: db
  label: Reads/writes
  waypoints:
  - x: 1134.0
    y: 196.66666666666666
  - x: 1134.0
    y: 330.0
  props:
    technology: SQL/TCP
- id: u4
  kind: c4_uses
  from: api
  to: payment
  label: Authorizes
  waypoints:
  - x: 1148.0
    y: 153.33333333333331
  - x: 1148.0
    y: 150.0
  props:
    technology: HTTPS
```

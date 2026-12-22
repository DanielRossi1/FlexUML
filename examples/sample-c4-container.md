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
  y: 194.0
  width: 200.0
  height: 73.0
  attributes:
  - '[Person]'
- id: boundary
  kind: system_boundary
  name: E-commerce System
  x: 361.0
  y: 60.0
  width: 1161.0
  height: 340.0
- id: web
  kind: c4_container
  name: Web Application
  x: 402.0
  y: 165.0
  width: 240.0
  height: 90.0
  attributes:
  - '[Container: SPA]'
  - React
  parent: boundary
- id: api
  kind: c4_container
  name: API Application
  x: 803.0
  y: 165.0
  width: 250.0
  height: 90.0
  attributes:
  - '[Container: Java]'
  - Spring Boot
  parent: boundary
- id: db
  kind: c4_database
  name: Orders Database
  x: 1241.0
  y: 174.0
  width: 240.0
  height: 73.0
  attributes:
  - '[Container: PostgreSQL]'
  parent: boundary
- id: payment
  kind: c4_external_system
  name: Payment Provider
  x: 1683.0
  y: 194.0
  width: 240.0
  height: 73.0
  attributes:
  - '[External System]'
relationships:
- id: u1
  kind: c4_uses
  from: person
  to: web
  label: Uses
  waypoints:
  - x: 321.0
    y: 224.5
  props:
    technology: HTTPS
- id: u2
  kind: c4_uses
  from: web
  to: api
  label: Calls
  waypoints:
  - x: 722.5
    y: 181.6
  props:
    technology: JSON/HTTPS
- id: u3
  kind: c4_uses
  from: api
  to: db
  label: Reads/writes
  waypoints:
  - x: 1147.0
    y: 210.5
  props:
    technology: SQL/TCP
- id: u4
  kind: c4_uses
  from: api
  to: payment
  label: Authorizes
  waypoints:
  - x: 1078.0
    y: 233.5
  - x: 1078.0
    y: 272.0
  - x: 1659.0
    y: 272.0
  - x: 1659.0
    y: 242.66666666666666
  props:
    technology: HTTPS
```

---
flexuml: 1
type: c4-context
title: Shop system context
---

# Shop system context

C4 context view: the customer, the e-commerce software system and an external payment provider.

```flexuml
id: sample-c4-context
elements:
- id: person
  kind: c4_person
  name: Customer
  x: 60.0
  y: 215.0
  width: 210.0
  height: 90.0
  attributes:
  - '[Person]'
  - Browses and buys products
- id: boundary
  kind: system_boundary
  name: E-commerce System
  x: 451.0
  y: 160.0
  width: 480.0
  height: 200.0
- id: shop
  kind: c4_system
  name: Shop Platform
  x: 492.0
  y: 200.0
  width: 240.0
  height: 90.0
  attributes:
  - '[Software System]'
  - Order and catalog management
- id: payments
  kind: c4_external_system
  name: Payment Provider
  x: 1186.0
  y: 216.0
  width: 240.0
  height: 90.0
  attributes:
  - '[External System]'
  - Card authorization
relationships:
- id: u1
  kind: c4_uses
  from: person
  to: shop
  label: Browses, buys
  waypoints:
  - x: 381.0
    y: 245.0
  props:
    technology: HTTPS
- id: u2
  kind: c4_uses
  from: shop
  to: payments
  label: Authorizes payments
  waypoints:
  - x: 959.0
    y: 253.0
  props:
    technology: REST/HTTPS
```

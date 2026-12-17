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
  y: 145.0
  width: 210.0
  height: 120.0
  attributes:
  - '[Person]'
  - Browses and buys products
- id: boundary
  kind: system_boundary
  name: E-commerce System
  x: 340.0
  y: 90.0
  width: 340.0
  height: 240.0
- id: shop
  kind: c4_system
  name: Shop Platform
  x: 435.0
  y: 145.0
  width: 240.0
  height: 140.0
  attributes:
  - '[Software System]'
  - Order and catalog management
- id: payments
  kind: c4_external_system
  name: Payment Provider
  x: 914.0
  y: 145.0
  width: 240.0
  height: 125.0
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
  - x: 418.0
    y: 185.0
  - x: 418.0
    y: 191.66666666666666
  props:
    technology: HTTPS
- id: u2
  kind: c4_uses
  from: shop
  to: payments
  label: Authorizes payments
  waypoints:
  - x: 897.0
    y: 191.66666666666666
  - x: 897.0
    y: 186.66666666666666
  props:
    technology: REST/HTTPS
```

---
flexuml: 1
type: usecase
title: E-commerce platform
---

# E-commerce platform

Main actors and use cases of the platform, with include and extend relationships.

```flexuml
id: sample-usecase
elements:
- id: system
  kind: system_boundary
  name: E-commerce platform
  x: 250.0
  y: 50.0
  width: 590.0
  height: 530.0
- id: customer
  kind: actor
  name: Customer
  x: 55.0
  y: 160.0
  width: 90.0
  height: 120.0
- id: admin
  kind: actor
  name: Administrator
  x: 55.0
  y: 420.0
  width: 90.0
  height: 120.0
- id: browse
  kind: use_case
  name: Browse catalog
  x: 330.0
  y: 100.0
  width: 200.0
  height: 84.0
- id: cart
  kind: use_case
  name: Manage cart
  x: 330.0
  y: 235.0
  width: 200.0
  height: 84.0
- id: order
  kind: use_case
  name: Place order
  x: 580.0
  y: 235.0
  width: 200.0
  height: 84.0
- id: pay
  kind: use_case
  name: Pay for order
  x: 580.0
  y: 380.0
  width: 200.0
  height: 84.0
- id: manage
  kind: use_case
  name: Manage products
  x: 330.0
  y: 430.0
  width: 200.0
  height: 84.0
relationships:
- id: r1
  kind: association
  from: customer
  to: browse
  waypoints:
  - x: 170.0
    y: 194.0
  - x: 170.0
    y: 156.0
- id: r2
  kind: association
  from: customer
  to: cart
  waypoints:
  - x: 305.0
    y: 218.0
  - x: 305.0
    y: 257.5
- id: r3
  kind: include
  from: order
  to: cart
  waypoints:
  - x: 555.0
    y: 248.6
- id: r4
  kind: extend
  from: pay
  to: order
  waypoints:
  - x: 623.2
    y: 349.5
- id: r5
  kind: association
  from: admin
  to: manage
  waypoints:
  - x: 237.5
    y: 468.0
```

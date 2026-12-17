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
  y: 100.0
  width: 90.0
  height: 120.0
- id: admin
  kind: actor
  name: Administrator
  x: 55.0
  y: 424.0
  width: 90.0
  height: 120.0
- id: browse
  kind: use_case
  name: Browse catalog
  x: 333.0
  y: 100.0
  width: 200.0
  height: 84.0
- id: cart
  kind: use_case
  name: Manage cart
  x: 617.0
  y: 100.0
  width: 200.0
  height: 84.0
- id: order
  kind: use_case
  name: Place order
  x: 333.0
  y: 244.0
  width: 200.0
  height: 84.0
- id: pay
  kind: use_case
  name: Pay for order
  x: 55.0
  y: 280.0
  width: 200.0
  height: 84.0
- id: manage
  kind: use_case
  name: Manage products
  x: 333.0
  y: 388.0
  width: 200.0
  height: 84.0
relationships:
- id: r1
  kind: association
  from: customer
  to: browse
  waypoints:
  - x: 316.0
    y: 148.0
  - x: 316.0
    y: 142.0
- id: r2
  kind: association
  from: customer
  to: cart
  waypoints:
  - x: 162.0
    y: 148.0
  - x: 162.0
    y: 201.0
  - x: 600.0
    y: 201.0
  - x: 600.0
    y: 156.0
- id: r3
  kind: include
  from: order
  to: cart
  waypoints:
  - x: 614.0
    y: 272.0
  - x: 614.0
    y: 156.0
- id: r4
  kind: extend
  from: pay
  to: order
  waypoints:
  - x: 330.0
    y: 308.0
  - x: 330.0
    y: 300.0
- id: r5
  kind: association
  from: admin
  to: manage
  waypoints:
  - x: 330.0
    y: 472.0
  - x: 330.0
    y: 444.0
```

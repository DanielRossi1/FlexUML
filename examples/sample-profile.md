---
flexuml: 1
type: profile
title: «Web Application» profile
---

# «Web Application» profile

UML profile introducing the Controller and Service stereotypes for web classes.

```flexuml
id: sample-profile
elements:
- id: profile
  kind: profile
  name: WebApp
  x: 60.0
  y: 80.0
  width: 200.0
  height: 110.0
- id: controller
  kind: stereotype
  name: Controller
  x: 380.0
  y: 70.0
  width: 230.0
  height: 140.0
  attributes:
  - '+ route: String'
  - '+ auth: bool'
- id: service
  kind: stereotype
  name: Service
  x: 730.0
  y: 70.0
  width: 230.0
  height: 140.0
  attributes:
  - '+ transactional: bool'
- id: metaclass
  kind: metaclass
  name: Class
  x: 380.0
  y: 380.0
  width: 220.0
  height: 120.0
  attributes:
  - '+ name: String'
- id: order_controller
  kind: class
  name: OrderController
  x: 65.0
  y: 370.0
  width: 230.0
  height: 150.0
  stereotype: Controller
  attributes:
  - '- repo: OrderRepository'
  methods:
  - '+ list(): List<Order>'
relationships:
- id: e1
  kind: extension
  from: controller
  to: metaclass
  waypoints:
  - x: 456.66666666666663
    y: 370.0
  - x: 453.3333333333333
    y: 370.0
- id: e2
  kind: extension
  from: service
  to: metaclass
  waypoints:
  - x: 627.0
    y: 163.33333333333331
  - x: 627.0
    y: 420.0
- id: e3
  kind: extension
  from: profile
  to: controller
  label: defines
  waypoints:
  - x: 320.0
    y: 116.66666666666666
- id: e4
  kind: dependency
  from: order_controller
  to: controller
  waypoints:
  - x: 363.0
    y: 420.0
  - x: 363.0
    y: 163.33333333333331
```

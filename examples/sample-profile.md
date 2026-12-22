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
  y: 70.0
  width: 200.0
  height: 110.0
- id: controller
  kind: stereotype
  name: Controller
  x: 373.0
  y: 70.0
  width: 230.0
  height: 90.0
  attributes:
  - '+ route: String'
  - '+ auth: bool'
- id: service
  kind: stereotype
  name: Service
  x: 373.0
  y: 232.0
  width: 230.0
  height: 73.0
  attributes:
  - '+ transactional: bool'
- id: metaclass
  kind: metaclass
  name: Class
  x: 713.0
  y: 155.0
  width: 220.0
  height: 73.0
  attributes:
  - '+ name: String'
- id: order_controller
  kind: class
  name: OrderController
  x: 60.0
  y: 252.0
  width: 230.0
  height: 100.0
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
  - x: 689.0
    y: 130.0
  - x: 689.0
    y: 179.33333333333334
- id: e2
  kind: extension
  from: service
  to: metaclass
  waypoints:
  - x: 689.0
    y: 256.3333333333333
  - x: 689.0
    y: 203.66666666666666
- id: e3
  kind: extension
  from: profile
  to: controller
  label: defines
  waypoints:
  - x: 316.5
    y: 86.6
- id: e4
  kind: dependency
  from: order_controller
  to: controller
  waypoints:
  - x: 348.0
    y: 285.3333333333333
  - x: 348.0
    y: 130.0
```

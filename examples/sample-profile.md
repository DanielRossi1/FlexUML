---
flexuml: 1
type: profile
title: Profilo «Web Application»
---

# Profilo «Web Application»

Profilo UML che introduce gli stereotipi Controller e Service per classi web.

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
  - '+ transazionale: bool'
- id: metaclass
  kind: metaclass
  name: Class
  x: 380.0
  y: 380.0
  width: 220.0
  height: 120.0
  attributes:
  - '+ nome: String'
- id: order_controller
  kind: class
  name: OrdineController
  x: 65.0
  y: 370.0
  width: 230.0
  height: 150.0
  stereotype: Controller
  attributes:
  - '- repo: OrdineRepository'
  methods:
  - '+ lista(): List<Ordine>'
relationships:
- id: e1
  kind: extension
  from: controller
  to: metaclass
- id: e2
  kind: extension
  from: service
  to: metaclass
- id: e3
  kind: extension
  from: profile
  to: controller
  label: definisce
- id: e4
  kind: dependency
  from: order_controller
  to: controller
```

---
flexuml: 1
type: interaction-overview
title: Checkout flow
---

# Checkout flow

Overview of the checkout flow: reusable interactions, decision and error action.

```flexuml
id: sample-interaction-overview
elements:
- id: start
  kind: initial_node
  name: ''
  x: 55.0
  y: 95.0
  width: 34.0
  height: 34.0
- id: browse
  kind: interaction_use
  name: 'ref: Browse catalog'
  x: 150.0
  y: 65.0
  width: 240.0
  height: 100.0
- id: cart
  kind: interaction_use
  name: 'ref: Manage cart'
  x: 450.0
  y: 65.0
  width: 240.0
  height: 100.0
- id: decision
  kind: decision_node
  name: In stock?
  x: 535.0
  y: 220.0
  width: 70.0
  height: 70.0
- id: pay
  kind: interaction_use
  name: 'ref: Pay for order'
  x: 450.0
  y: 360.0
  width: 240.0
  height: 100.0
- id: notify
  kind: action
  name: Notify error
  x: 160.0
  y: 370.0
  width: 190.0
  height: 70.0
- id: end_ok
  kind: final_node
  name: ''
  x: 550.0
  y: 510.0
  width: 40.0
  height: 40.0
- id: end_ko
  kind: final_node
  name: ''
  x: 240.0
  y: 510.0
  width: 40.0
  height: 40.0
relationships:
- id: f1
  kind: control_flow
  from: start
  to: browse
  waypoints:
  - x: 77.66666666666666
    y: 131.66666666666666
- id: f2
  kind: control_flow
  from: browse
  to: cart
  waypoints:
  - x: 420.0
    y: 98.33333333333333
- id: f3
  kind: control_flow
  from: cart
  to: decision
  waypoints:
  - x: 570.0
    y: 192.5
- id: f4
  kind: control_flow
  from: decision
  to: pay
  label: '[yes]'
  waypoints:
  - x: 570.0
    y: 325.0
- id: f5
  kind: control_flow
  from: decision
  to: notify
  label: '[no]'
  waypoints:
  - x: 367.0
    y: 255.0
  - x: 367.0
    y: 393.3333333333333
- id: f6
  kind: control_flow
  from: pay
  to: end_ok
  waypoints:
  - x: 570.0
    y: 485.0
- id: f7
  kind: control_flow
  from: notify
  to: end_ko
  waypoints:
  - x: 255.0
    y: 493.0
  - x: 253.33333333333334
    y: 493.0
```

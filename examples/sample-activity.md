---
flexuml: 1
type: activity
title: Order processing
---

# Order processing

Activity flow with a horizontal swimlane, guarded branches, decision and explicit exception handling.

```flexuml
id: sample-activity
elements:
- id: partition
  kind: partition
  name: Order management
  x: 40.0
  y: 30.0
  width: 940.0
  height: 670.0
  props:
    orientation: horizontal
- id: start
  kind: initial_node
  name: ''
  x: 480.0
  y: 80.0
  width: 34.0
  height: 34.0
- id: receive
  kind: action
  name: Receive order
  x: 395.0
  y: 155.0
  width: 190.0
  height: 70.0
- id: validate
  kind: action
  name: Validate data
  x: 395.0
  y: 270.0
  width: 190.0
  height: 70.0
- id: decision
  kind: decision_node
  name: ''
  x: 462.0
  y: 385.0
  width: 70.0
  height: 70.0
- id: confirm
  kind: action
  name: Confirm order
  x: 170.0
  y: 510.0
  width: 190.0
  height: 70.0
- id: notify
  kind: send_signal
  name: Notify error
  x: 620.0
  y: 510.0
  width: 190.0
  height: 70.0
- id: final
  kind: final_node
  name: ''
  x: 250.0
  y: 620.0
  width: 40.0
  height: 40.0
- id: flow_final
  kind: flow_final_node
  name: ''
  x: 700.0
  y: 620.0
  width: 40.0
  height: 40.0
relationships:
- id: f1
  kind: flow
  from: start
  to: receive
  waypoints:
  - x: 491.3333333333333
    y: 138.0
  - x: 490.0
    y: 138.0
- id: f2
  kind: flow
  from: receive
  to: validate
  waypoints:
  - x: 458.3333333333333
    y: 247.5
- id: f3
  kind: flow
  from: validate
  to: decision
  waypoints:
  - x: 490.0
    y: 368.0
  - x: 497.0
    y: 368.0
- id: f4
  kind: flow
  from: decision
  to: confirm
  label: '[valid]'
  waypoints:
  - x: 497.0
    y: 533.3333333333334
  props:
    guard: valid
- id: f5
  kind: flow
  from: decision
  to: notify
  label: '[invalid]'
  waypoints:
  - x: 497.0
    y: 382.0
  - x: 603.0
    y: 382.0
  - x: 603.0
    y: 533.3333333333334
  props:
    guard: invalid
- id: f6
  kind: flow
  from: confirm
  to: final
  waypoints:
  - x: 265.0
    y: 603.0
  - x: 263.3333333333333
    y: 603.0
- id: f7
  kind: flow
  from: notify
  to: flow_final
  waypoints:
  - x: 715.0
    y: 603.0
  - x: 713.3333333333334
    y: 603.0
- id: f8
  kind: exception_handler
  from: validate
  to: notify
  label: validation error
  waypoints:
  - x: 617.0
    y: 316.6666666666667
  - x: 617.0
    y: 533.3333333333334
```

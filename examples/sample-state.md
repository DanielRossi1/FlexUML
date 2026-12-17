---
flexuml: 1
type: state
title: Order lifecycle
---

# Order lifecycle

States and transitions of an order, with a composite state, a concurrent region, internal transitions and exception handling.

```flexuml
id: sample-state
elements:
- id: start
  kind: initial_pseudo
  name: ''
  x: 55.0
  y: 135.0
  width: 32.0
  height: 32.0
- id: draft
  kind: state
  name: Draft
  x: 150.0
  y: 105.0
  width: 200.0
  height: 92.0
- id: processing
  kind: composite_state
  name: Processing
  x: 470.0
  y: 55.0
  width: 610.0
  height: 220.0
- id: processing_region
  kind: state_region
  name: fulfilment
  x: 490.0
  y: 95.0
  width: 570.0
  height: 160.0
  parent: processing
- id: confirmed
  kind: state
  name: Confirmed
  x: 505.0
  y: 125.0
  width: 200.0
  height: 92.0
  attributes:
  - entry / reserveStock()
  - internal / recalcTotal()
  parent: processing_region
- id: shipped
  kind: state
  name: Shipped
  x: 835.0
  y: 125.0
  width: 200.0
  height: 92.0
  attributes:
  - do / track shipment
  parent: processing_region
- id: delivered
  kind: state
  name: Delivered
  x: 835.0
  y: 320.0
  width: 200.0
  height: 92.0
- id: cancelled
  kind: state
  name: Cancelled
  x: 150.0
  y: 320.0
  width: 200.0
  height: 92.0
- id: end_ok
  kind: final_state
  name: ''
  x: 915.0
  y: 470.0
  width: 40.0
  height: 40.0
- id: end_ko
  kind: final_state
  name: ''
  x: 230.0
  y: 470.0
  width: 40.0
  height: 40.0
relationships:
- id: t1
  kind: transition
  from: start
  to: draft
  waypoints:
  - x: 118.5
    y: 151.0
- id: t2
  kind: transition
  from: draft
  to: confirmed
  label: confirm [lines > 0]
  waypoints:
  - x: 489.0
    y: 151.0
  - x: 489.0
    y: 155.66666666666666
- id: t3
  kind: transition
  from: confirmed
  to: shipped
  label: ship()
  waypoints:
  - x: 770.0
    y: 155.66666666666666
- id: t4
  kind: transition
  from: shipped
  to: delivered
  label: deliver()
  waypoints:
  - x: 901.6666666666666
    y: 268.5
- id: t5
  kind: transition
  from: delivered
  to: end_ok
  label: signed
  waypoints:
  - x: 935.0
    y: 441.0
- id: t6
  kind: transition
  from: draft
  to: cancelled
  label: cancel
  waypoints:
  - x: 216.66666666666666
    y: 258.5
- id: t7
  kind: transition
  from: confirmed
  to: cancelled
  label: cancel [unpaid]
  waypoints:
  - x: 367.0
    y: 186.33333333333331
  - x: 367.0
    y: 350.6666666666667
- id: t8
  kind: transition
  from: cancelled
  to: end_ko
  waypoints:
  - x: 250.0
    y: 441.0
- id: t9
  kind: exception_handler
  from: shipped
  to: cancelled
  label: delivery failed
  waypoints:
  - x: 503.0
    y: 186.33333333333331
  - x: 503.0
    y: 350.6666666666667
```

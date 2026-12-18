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
  y: 127.0
  width: 32.0
  height: 32.0
- id: draft
  kind: state
  name: Draft
  x: 159.0
  y: 97.0
  width: 200.0
  height: 92.0
- id: processing
  kind: composite_state
  name: Processing
  x: 527.0
  y: 55.0
  width: 576.0
  height: 268.0
- id: processing_region
  kind: state_region
  name: fulfilment
  x: 551.0
  y: 119.0
  width: 528.0
  height: 180.0
  parent: processing
- id: confirmed
  kind: state
  name: Confirmed
  x: 575.0
  y: 163.0
  width: 200.0
  height: 92.0
  attributes:
  - entry / reserveStock()
  - internal / recalcTotal()
  parent: processing_region
- id: shipped
  kind: state
  name: Shipped
  x: 855.0
  y: 163.0
  width: 200.0
  height: 92.0
  attributes:
  - do / track shipment
  parent: processing_region
- id: delivered
  kind: state
  name: Delivered
  x: 1243.0
  y: 219.0
  width: 200.0
  height: 92.0
- id: cancelled
  kind: state
  name: Cancelled
  x: 1243.0
  y: 55.0
  width: 200.0
  height: 92.0
- id: end_ok
  kind: final_state
  name: ''
  x: 1524.0
  y: 245.0
  width: 40.0
  height: 40.0
- id: end_ko
  kind: final_state
  name: ''
  x: 1524.0
  y: 81.0
  width: 40.0
  height: 40.0
relationships:
- id: t1
  kind: transition
  from: start
  to: draft
  waypoints:
  - x: 123.0
    y: 143.0
- id: t2
  kind: transition
  from: draft
  to: confirmed
  label: confirm [lines > 0]
  waypoints:
  - x: 467.0
    y: 176.0
- id: t3
  kind: transition
  from: confirmed
  to: shipped
  label: ship()
  waypoints:
  - x: 815.0
    y: 183.0
- id: t4
  kind: transition
  from: shipped
  to: delivered
  label: deliver()
  waypoints:
  - x: 1149.0
    y: 237.0
- id: t5
  kind: transition
  from: delivered
  to: end_ok
  label: signed
  waypoints:
  - x: 1483.5
    y: 265.0
- id: t6
  kind: transition
  from: draft
  to: cancelled
  label: cancel
  waypoints:
  - x: 502.0
    y: 109.0
  - x: 502.0
    y: 30.0
  - x: 1309.6666666666667
    y: 30.0
- id: t7
  kind: transition
  from: confirmed
  to: cancelled
  label: cancel [unpaid]
  waypoints:
  - x: 708.3333333333333
    y: 336.0
  - x: 1589.0
    y: 336.0
  - x: 1589.0
    y: 159.8
  - x: 1376.3333333333333
    y: 159.8
- id: t8
  kind: transition
  from: cancelled
  to: end_ko
  waypoints:
  - x: 1483.5
    y: 101.0
- id: t9
  kind: exception_handler
  from: shipped
  to: cancelled
  label: delivery failed
  waypoints:
  - x: 1107.75
    y: 193.66666666666666
  - x: 1107.75
    y: 85.66666666666666
```

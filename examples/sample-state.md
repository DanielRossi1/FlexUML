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
  y: 129.0
  width: 32.0
  height: 32.0
- id: draft
  kind: state
  name: Draft
  x: 159.0
  y: 99.0
  width: 200.0
  height: 92.0
- id: processing
  kind: composite_state
  name: Processing
  x: 527.0
  y: 55.0
  width: 610.0
  height: 276.0
- id: processing_region
  kind: state_region
  name: fulfilment
  x: 551.0
  y: 105.0
  width: 562.0
  height: 202.0
  parent: processing
- id: confirmed
  kind: state
  name: Confirmed
  x: 592.0
  y: 174.0
  width: 200.0
  height: 92.0
  attributes:
  - entry / reserveStock()
  - internal / recalcTotal()
  parent: processing_region
- id: shipped
  kind: state
  name: Shipped
  x: 872.0
  y: 174.0
  width: 200.0
  height: 92.0
  attributes:
  - do / track shipment
  parent: processing_region
- id: delivered
  kind: state
  name: Delivered
  x: 1277.0
  y: 219.0
  width: 200.0
  height: 92.0
- id: cancelled
  kind: state
  name: Cancelled
  x: 1277.0
  y: 55.0
  width: 200.0
  height: 92.0
- id: end_ok
  kind: final_state
  name: ''
  x: 1558.0
  y: 245.0
  width: 40.0
  height: 40.0
- id: end_ko
  kind: final_state
  name: ''
  x: 1558.0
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
    y: 145.0
- id: t2
  kind: transition
  from: draft
  to: confirmed
  label: confirm [lines > 0]
  waypoints:
  - x: 568.0
    y: 160.33333333333331
  - x: 568.0
    y: 204.66666666666666
- id: t3
  kind: transition
  from: confirmed
  to: shipped
  label: ship()
  waypoints:
  - x: 832.0
    y: 191.6
- id: t4
  kind: transition
  from: shipped
  to: delivered
  label: deliver()
  waypoints:
  - x: 1174.5
    y: 242.5
- id: t5
  kind: transition
  from: delivered
  to: end_ok
  label: signed
  waypoints:
  - x: 1517.5
    y: 265.0
- id: t6
  kind: transition
  from: draft
  to: cancelled
  label: cancel
  waypoints:
  - x: 502.0
    y: 123.0
  - x: 502.0
    y: 30.0
  - x: 1343.6666666666667
    y: 30.0
- id: t7
  kind: transition
  from: confirmed
  to: cancelled
  label: cancel [unpaid]
  waypoints:
  - x: 725.3333333333333
    y: 149.0
  - x: 1235.5
    y: 149.0
  - x: 1235.5
    y: 83.0
- id: t8
  kind: transition
  from: cancelled
  to: end_ko
  waypoints:
  - x: 1517.5
    y: 101.0
- id: t9
  kind: exception_handler
  from: shipped
  to: cancelled
  label: delivery failed
  waypoints:
  - x: 1252.0
    y: 204.66666666666666
  - x: 1252.0
    y: 119.0
```

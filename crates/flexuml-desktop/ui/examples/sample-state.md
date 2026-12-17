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
- id: t2
  kind: transition
  from: draft
  to: confirmed
  label: confirm [lines > 0]
- id: t3
  kind: transition
  from: confirmed
  to: shipped
  label: ship()
- id: t4
  kind: transition
  from: shipped
  to: delivered
  label: deliver()
- id: t5
  kind: transition
  from: delivered
  to: end_ok
  label: signed
- id: t6
  kind: transition
  from: draft
  to: cancelled
  label: cancel
- id: t7
  kind: transition
  from: confirmed
  to: cancelled
  label: cancel [unpaid]
- id: t8
  kind: transition
  from: cancelled
  to: end_ko
- id: t9
  kind: exception_handler
  from: shipped
  to: cancelled
  label: delivery failed
```

---
flexuml: 1
type: state
title: Order lifecycle
---

# Order lifecycle

States and transitions of an order, from draft to delivery or cancellation.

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
- id: confirmed
  kind: state
  name: Confirmed
  x: 500.0
  y: 105.0
  width: 200.0
  height: 92.0
  attributes:
  - entry / reserveStock()
- id: shipped
  kind: state
  name: Shipped
  x: 830.0
  y: 105.0
  width: 200.0
  height: 92.0
  attributes:
  - do / track shipment
- id: delivered
  kind: state
  name: Delivered
  x: 830.0
  y: 310.0
  width: 200.0
  height: 92.0
- id: cancelled
  kind: state
  name: Cancelled
  x: 150.0
  y: 310.0
  width: 200.0
  height: 92.0
- id: end_ok
  kind: final_state
  name: ''
  x: 910.0
  y: 460.0
  width: 40.0
  height: 40.0
- id: end_ko
  kind: final_state
  name: ''
  x: 230.0
  y: 460.0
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
```

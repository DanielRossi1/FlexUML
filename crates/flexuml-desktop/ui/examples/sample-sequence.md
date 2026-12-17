---
flexuml: 1
type: sequence
title: Order checkout
---

# Order checkout

Interaction between customer and services during checkout; messages are ordered from top to bottom.

```flexuml
id: sample-sequence
elements:
- id: customer
  kind: actor_lifeline
  name: Customer
  x: 60.0
  y: 60.0
  width: 110.0
  height: 470.0
- id: portal
  kind: lifeline
  name: Portal
  x: 250.0
  y: 60.0
  width: 170.0
  height: 470.0
- id: orders
  kind: lifeline
  name: Orders
  x: 500.0
  y: 60.0
  width: 170.0
  height: 470.0
- id: payments
  kind: lifeline
  name: Payments
  x: 760.0
  y: 60.0
  width: 170.0
  height: 470.0
- id: fragment
  kind: fragment
  name: '[payment successful]'
  x: 230.0
  y: 222.0
  width: 720.0
  height: 248.0
  props:
    operator: alt
relationships:
- id: m1
  kind: message_sync
  from: customer
  to: portal
  label: startCheckout()
  order: 1
- id: m2
  kind: message_sync
  from: portal
  to: orders
  label: createOrder()
  order: 2
- id: m3
  kind: message_sync
  from: portal
  to: payments
  label: authorize(amount)
  order: 3
- id: m4
  kind: message_reply
  from: payments
  to: portal
  label: 'result: OK'
  order: 4
- id: m5
  kind: message_sync
  from: portal
  to: orders
  label: confirmOrder()
  order: 5
- id: m6
  kind: message_async
  from: orders
  to: customer
  label: confirmation email
  order: 6
```

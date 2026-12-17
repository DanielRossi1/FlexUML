---
flexuml: 1
type: sequence
title: Order checkout
---

# Order checkout

Checkout interaction with nested combined fragments (alt/else with an inner loop), guard conditions and activation bars.

```flexuml
id: sample-sequence
elements:
- id: customer
  kind: actor_lifeline
  name: Customer
  x: 60.0
  y: 60.0
  width: 110.0
  height: 540.0
- id: portal
  kind: lifeline
  name: Portal
  x: 250.0
  y: 60.0
  width: 170.0
  height: 540.0
- id: orders
  kind: lifeline
  name: Orders
  x: 500.0
  y: 60.0
  width: 170.0
  height: 540.0
- id: payments
  kind: lifeline
  name: Payments
  x: 760.0
  y: 60.0
  width: 170.0
  height: 540.0
- id: fragment
  kind: fragment
  name: Payment
  x: 190.0
  y: 240.0
  width: 760.0
  height: 350.0
  attributes:
  - '[payment successful]'
  - '[payment failed]'
  props:
    operator: alt
- id: retry
  kind: fragment
  name: '[retry up to 3]'
  x: 470.0
  y: 272.0
  width: 470.0
  height: 144.0
  parent: fragment
  props:
    operator: loop
- id: portal_active
  kind: activation
  name: ''
  x: 328.0
  y: 250.0
  width: 24.0
  height: 300.0
  parent: portal
- id: payments_active
  kind: activation
  name: ''
  x: 838.0
  y: 300.0
  width: 24.0
  height: 100.0
  parent: payments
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
  props:
    branch: '0'
    fragment: fragment
- id: m3
  kind: message_sync
  from: portal
  to: payments
  label: authorize(amount)
  order: 3
  props:
    branch: '0'
    fragment: retry
    guard: amount > 0
- id: m4
  kind: message_reply
  from: payments
  to: portal
  label: 'result: OK'
  order: 4
  props:
    branch: '0'
    fragment: retry
- id: m5
  kind: message_sync
  from: portal
  to: orders
  label: confirmOrder()
  order: 5
  props:
    branch: '0'
    fragment: fragment
- id: m6
  kind: message_async
  from: orders
  to: customer
  label: confirmation email
  order: 6
  props:
    branch: '0'
    fragment: fragment
- id: m7
  kind: message_async
  from: payments
  to: orders
  label: declineOrder()
  order: 7
  props:
    branch: '1'
    fragment: fragment
```

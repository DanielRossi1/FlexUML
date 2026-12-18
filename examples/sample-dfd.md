---
flexuml: 1
type: dfd
title: Order data flow
---

# Order data flow

Data flow view: customer order, validation, persistent stores and supplier reordering.

```flexuml
id: sample-dfd
elements:
- id: customer
  kind: dfd_external_entity
  name: Customer
  x: 40.0
  y: 115.0
  width: 180.0
  height: 90.0
- id: validate
  kind: dfd_process
  name: Validate order
  x: 331.0
  y: 110.0
  width: 190.0
  height: 100.0
- id: fulfil
  kind: dfd_process
  name: Fulfil order
  x: 944.0
  y: 110.0
  width: 190.0
  height: 100.0
- id: orders
  kind: dfd_data_store
  name: Orders
  x: 619.0
  y: 120.0
  width: 200.0
  height: 80.0
- id: inventory
  kind: dfd_data_store
  name: Inventory
  x: 1245.0
  y: 120.0
  width: 200.0
  height: 80.0
- id: supplier
  kind: dfd_external_entity
  name: Supplier
  x: 1570.0
  y: 115.0
  width: 180.0
  height: 90.0
relationships:
- id: f1
  kind: data_flow
  from: customer
  to: validate
  label: order details
  waypoints:
  - x: 275.5
    y: 134.0
- id: f2
  kind: data_flow
  from: validate
  to: orders
  label: valid order
  waypoints:
  - x: 570.0
    y: 134.0
- id: f3
  kind: data_flow
  from: orders
  to: fulfil
  label: order to fulfil
  waypoints:
  - x: 881.5
    y: 134.0
- id: f4
  kind: data_flow
  from: fulfil
  to: inventory
  label: reserve items
  waypoints:
  - x: 1189.5
    y: 134.0
- id: f5
  kind: data_flow
  from: inventory
  to: supplier
  label: reorder request
  waypoints:
  - x: 1507.5
    y: 134.0
```

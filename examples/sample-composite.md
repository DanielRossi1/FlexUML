---
flexuml: 1
type: composite
title: Vehicle — internal structure
---

# Vehicle — internal structure

Structured classifier Vehicle with ports, internal parts and connectors.

```flexuml
id: sample-composite
elements:
- id: vehicle
  kind: structured_classifier
  name: Vehicle
  x: 60.0
  y: 75.0
  width: 330.0
  height: 150.0
  attributes:
  - '- plate: String'
  - '- model: String'
- id: port
  kind: port
  name: ignition
  x: 363.0
  y: 90.0
  width: 54.0
  height: 54.0
- id: engine
  kind: part
  name: 'engine : Engine'
  x: 481.0
  y: 75.0
  width: 190.0
  height: 73.0
  attributes:
  - '- displacement: int'
- id: wheel
  kind: part
  name: 'wheel : Wheel'
  x: 748.0
  y: 124.0
  width: 190.0
  height: 73.0
  attributes:
  - '- pressure: bar'
- id: ecu
  kind: part
  name: 'ecu : ControlUnit'
  x: 481.0
  y: 236.0
  width: 190.0
  height: 73.0
  attributes:
  - '- firmware: String'
relationships:
- id: c1
  kind: connector
  from: port
  to: engine
  label: 12V
  waypoints:
  - x: 449.0
    y: 108.0
- id: c2
  kind: connector
  from: port
  to: wheel
  label: brakes
  waypoints:
  - x: 442.0
    y: 100.0
  - x: 442.0
    y: 50.0
  - x: 811.3333333333334
    y: 50.0
- id: c3
  kind: connector
  from: port
  to: ecu
  label: CAN bus
  waypoints:
  - x: 441.0
    y: 116.0
  - x: 441.0
    y: 260.3333333333333
- id: c4
  kind: connector
  from: engine
  to: wheel
  label: torque
  waypoints:
  - x: 709.5
    y: 136.0
```

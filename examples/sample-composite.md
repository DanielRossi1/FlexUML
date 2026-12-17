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
  y: 120.0
  width: 330.0
  height: 270.0
  attributes:
  - '- plate: String'
  - '- model: String'
- id: port
  kind: port
  name: ignition
  x: 363.0
  y: 135.0
  width: 54.0
  height: 54.0
- id: engine
  kind: part
  name: 'engine : Engine'
  x: 620.0
  y: 75.0
  width: 190.0
  height: 110.0
  attributes:
  - '- displacement: int'
- id: wheel
  kind: part
  name: 'wheel : Wheel'
  x: 620.0
  y: 245.0
  width: 190.0
  height: 110.0
  attributes:
  - '- pressure: bar'
- id: ecu
  kind: part
  name: 'ecu : ControlUnit'
  x: 620.0
  y: 415.0
  width: 190.0
  height: 110.0
  attributes:
  - '- firmware: String'
relationships:
- id: c1
  kind: connector
  from: port
  to: engine
  label: 12V
  waypoints:
  - x: 603.0
    y: 153.0
  - x: 603.0
    y: 148.33333333333331
- id: c2
  kind: connector
  from: port
  to: wheel
  label: brakes
  waypoints:
  - x: 603.0
    y: 171.0
  - x: 603.0
    y: 281.6666666666667
- id: c3
  kind: connector
  from: port
  to: ecu
  label: CAN bus
  waypoints:
  - x: 434.0
    y: 171.0
  - x: 434.0
    y: 451.6666666666667
- id: c4
  kind: connector
  from: engine
  to: wheel
  label: torque
  waypoints:
  - x: 683.3333333333334
    y: 215.0
```

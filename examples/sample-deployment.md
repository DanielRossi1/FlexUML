---
flexuml: 1
type: deployment
title: Production infrastructure
---

# Production infrastructure

Physical devices, nodes, nested execution environments, containers and processes with protocol-aware communication paths.

```flexuml
id: sample-deployment
elements:
- id: client
  kind: device
  name: Web Client
  x: 40.0
  y: 189.0
  width: 220.0
  height: 140.0
- id: lb
  kind: node
  name: Load Balancer
  x: 351.0
  y: 194.0
  width: 220.0
  height: 130.0
- id: app
  kind: node
  name: Application Server
  x: 662.0
  y: 60.0
  width: 316.0
  height: 398.0
- id: runtime
  kind: execution_environment
  name: JVM runtime
  x: 686.0
  y: 124.0
  width: 260.0
  height: 80.0
  parent: app
- id: app_container
  kind: container
  name: app-container
  x: 686.0
  y: 264.0
  width: 268.0
  height: 170.0
  parent: app
- id: worker
  kind: process
  name: order-worker
  x: 710.0
  y: 328.0
  width: 220.0
  height: 60.0
  parent: app_container
- id: war
  kind: artifact
  name: orders.war
  x: 40.0
  y: 389.0
  width: 180.0
  height: 90.0
- id: db
  kind: node
  name: Database Server
  x: 1170.0
  y: 194.0
  width: 220.0
  height: 130.0
relationships:
- id: c1
  kind: communication_path
  from: client
  to: lb
  label: HTTPS :443
  waypoints:
  - x: 305.5
    y: 233.0
  props:
    direction: forward
    protocol: HTTPS
- id: c2
  kind: communication_path
  from: lb
  to: app
  label: HTTP :8080
  waypoints:
  - x: 616.5
    y: 233.0
  props:
    direction: forward
    protocol: HTTP
- id: c3
  kind: communication_path
  from: app
  to: db
  label: TCP :5432
  waypoints:
  - x: 1074.0
    y: 233.0
  props:
    direction: bidirectional
    protocol: TCP
- id: c4
  kind: deployment
  from: war
  to: app
  waypoints:
  - x: 441.0
    y: 410.5
```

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
  y: 110.0
  width: 220.0
  height: 140.0
- id: lb
  kind: node
  name: Load Balancer
  x: 320.0
  y: 110.0
  width: 220.0
  height: 130.0
- id: app
  kind: node
  name: Application Server
  x: 640.0
  y: 60.0
  width: 300.0
  height: 260.0
- id: runtime
  kind: execution_environment
  name: JVM runtime
  x: 660.0
  y: 95.0
  width: 260.0
  height: 80.0
  parent: app
- id: app_container
  kind: container
  name: app-container
  x: 660.0
  y: 200.0
  width: 260.0
  height: 100.0
  parent: app
- id: worker
  kind: process
  name: order-worker
  x: 680.0
  y: 220.0
  width: 220.0
  height: 60.0
  parent: app_container
- id: war
  kind: artifact
  name: orders.war
  x: 350.0
  y: 440.0
  width: 180.0
  height: 90.0
- id: db
  kind: node
  name: Database Server
  x: 640.0
  y: 430.0
  width: 220.0
  height: 130.0
relationships:
- id: c1
  kind: communication_path
  from: client
  to: lb
  label: HTTPS :443
  props:
    direction: forward
    protocol: HTTPS
- id: c2
  kind: communication_path
  from: lb
  to: app
  label: HTTP :8080
  props:
    direction: forward
    protocol: HTTP
- id: c3
  kind: communication_path
  from: app
  to: db
  label: TCP :5432
  props:
    direction: bidirectional
    protocol: TCP
- id: c4
  kind: deployment
  from: war
  to: app
```

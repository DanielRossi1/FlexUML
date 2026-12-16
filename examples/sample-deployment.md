---
flexuml: 1
type: deployment
title: Infrastruttura di produzione
---

# Infrastruttura di produzione

Nodi, artefatti distribuiti e percorsi di comunicazione dell'ambiente di produzione.

```flexuml
id: sample-deployment
elements:
- id: client
  kind: device
  name: Client Web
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
  y: 70.0
  width: 220.0
  height: 130.0
- id: war
  kind: artifact
  name: ordini.war
  x: 330.0
  y: 420.0
  width: 180.0
  height: 90.0
- id: db
  kind: node
  name: Database Server
  x: 640.0
  y: 410.0
  width: 220.0
  height: 130.0
relationships:
- id: c1
  kind: communication_path
  from: client
  to: lb
  label: HTTPS :443
- id: c2
  kind: communication_path
  from: lb
  to: app
  label: HTTP :8080
- id: c3
  kind: communication_path
  from: app
  to: db
  label: TCP :5432
- id: c4
  kind: deployment
  from: war
  to: app
```

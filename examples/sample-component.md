---
flexuml: 1
type: component
title: Architettura applicativa
---

# Architettura applicativa

Componenti principali del sistema, interfacce fornite/richieste e dipendenze di comunicazione.

```flexuml
id: sample-component
elements:
- id: web
  kind: component
  name: Portale Web
  x: 40.0
  y: 80.0
  width: 230.0
  height: 100.0
- id: api
  kind: component
  name: API Gateway
  x: 320.0
  y: 80.0
  width: 230.0
  height: 100.0
- id: orders
  kind: component
  name: Servizio Ordini
  x: 640.0
  y: 80.0
  width: 230.0
  height: 100.0
- id: iface
  kind: provided_interface
  name: IRegistraOrdini
  x: 700.0
  y: 260.0
  width: 110.0
  height: 96.0
- id: req
  kind: required_interface
  name: ICatalogo
  x: 470.0
  y: 465.0
  width: 110.0
  height: 96.0
- id: inventory
  kind: component
  name: Servizio Magazzino
  x: 640.0
  y: 440.0
  width: 230.0
  height: 100.0
- id: db
  kind: component
  name: Database PostgreSQL
  x: 40.0
  y: 420.0
  width: 230.0
  height: 100.0
- id: schema
  kind: artifact
  name: schema.sql
  x: 65.0
  y: 260.0
  width: 180.0
  height: 90.0
relationships:
- id: r1
  kind: dependency
  from: web
  to: api
  label: HTTPS
- id: r2
  kind: dependency
  from: api
  to: orders
  label: REST
- id: r3
  kind: association
  from: orders
  to: iface
- id: r4
  kind: usage
  from: api
  to: iface
- id: r5
  kind: dependency
  from: inventory
  to: orders
  label: eventi
- id: r6
  kind: association
  from: inventory
  to: req
- id: r7
  kind: dependency
  from: orders
  to: db
  label: SQL
- id: r8
  kind: dependency
  from: schema
  to: db
```

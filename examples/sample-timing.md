---
flexuml: 1
type: timing
title: Latenza della richiesta
---

# Latenza della richiesta

Diagramma di timing della richiesta: stati di Browser, Rete e Server lungo l'asse del tempo.

```flexuml
id: sample-timing
elements:
- id: browser
  kind: timing_lifeline
  name: Browser
  x: 40.0
  y: 80.0
  width: 880.0
  height: 64.0
- id: network
  kind: timing_lifeline
  name: Rete
  x: 40.0
  y: 215.0
  width: 880.0
  height: 64.0
- id: server
  kind: timing_lifeline
  name: Server
  x: 40.0
  y: 350.0
  width: 880.0
  height: 64.0
- id: b1
  kind: timing_state
  name: idle
  x: 190.0
  y: 90.0
  width: 140.0
  height: 44.0
  color: '#94a3b8'
  parent: browser
- id: b2
  kind: timing_state
  name: attesa
  x: 360.0
  y: 90.0
  width: 320.0
  height: 44.0
  color: '#6366f1'
  parent: browser
- id: b3
  kind: timing_state
  name: render
  x: 720.0
  y: 90.0
  width: 170.0
  height: 44.0
  color: '#10b981'
  parent: browser
- id: n1
  kind: timing_state
  name: idle
  x: 190.0
  y: 225.0
  width: 170.0
  height: 44.0
  color: '#94a3b8'
  parent: network
- id: n2
  kind: timing_state
  name: trasferimento
  x: 410.0
  y: 225.0
  width: 230.0
  height: 44.0
  color: '#f59e0b'
  parent: network
- id: n3
  kind: timing_state
  name: idle
  x: 680.0
  y: 225.0
  width: 210.0
  height: 44.0
  color: '#94a3b8'
  parent: network
- id: s1
  kind: timing_state
  name: idle
  x: 190.0
  y: 360.0
  width: 200.0
  height: 44.0
  color: '#94a3b8'
  parent: server
- id: s2
  kind: timing_state
  name: elaborazione
  x: 420.0
  y: 360.0
  width: 190.0
  height: 44.0
  color: '#ec4899'
  parent: server
- id: s3
  kind: timing_state
  name: idle
  x: 650.0
  y: 360.0
  width: 240.0
  height: 44.0
  color: '#94a3b8'
  parent: server
relationships: []
```

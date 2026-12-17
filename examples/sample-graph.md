---
flexuml: 1
type: graph
title: Publishing pipeline graph
---

# Publishing pipeline graph

Generic graph with custom node shapes, colors and edge styles, grouped in a cluster.

```flexuml
id: sample-graph
elements:
- id: group
  kind: graph_group
  name: Publishing pipeline
  x: 280.0
  y: 40.0
  width: 540.0
  height: 450.0
- id: idea
  kind: graph_node
  name: Idea
  x: 40.0
  y: 220.0
  width: 190.0
  height: 100.0
  color: '#6366f1'
  props:
    shape: hexagon
- id: draft
  kind: graph_node
  name: Draft
  x: 310.0
  y: 90.0
  width: 180.0
  height: 90.0
  props:
    shape: rounded
- id: review
  kind: graph_node
  name: Review
  x: 310.0
  y: 320.0
  width: 180.0
  height: 130.0
  props:
    shape: diamond
- id: publish
  kind: graph_node
  name: Publish
  x: 600.0
  y: 90.0
  width: 190.0
  height: 90.0
  props:
    shape: ellipse
- id: archive
  kind: graph_node
  name: Archive
  x: 600.0
  y: 330.0
  width: 180.0
  height: 90.0
  color: '#64748b'
  props:
    shape: box
relationships:
- id: g1
  kind: graph_edge
  from: idea
  to: draft
  label: creates
  waypoints:
  - x: 293.0
    y: 253.33333333333331
  - x: 293.0
    y: 150.0
- id: g2
  kind: graph_edge
  from: draft
  to: review
  label: review
  waypoints:
  - x: 370.0
    y: 250.0
  props:
    style: dashed
- id: g3
  kind: graph_edge
  from: review
  to: archive
  label: publish
  waypoints:
  - x: 583.0
    y: 363.3333333333333
  - x: 583.0
    y: 360.0
- id: g4
  kind: graph_link
  from: draft
  to: publish
  label: shares
  waypoints:
  - x: 545.0
    y: 120.0
- id: g5
  kind: graph_link
  from: publish
  to: archive
  label: syncs
  waypoints:
  - x: 663.3333333333334
    y: 320.0
  - x: 660.0
    y: 320.0
```

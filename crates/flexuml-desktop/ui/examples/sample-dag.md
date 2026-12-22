---
flexuml: 1
type: dag
title: Analytics pipeline
---

# Analytics pipeline

Directed acyclic pipeline: ingest raw data, branch into clean and enrich tasks, then merge and load.

```flexuml
id: sample-dag
elements:
- id: source
  kind: dag_input
  name: Raw events
  x: 40.0
  y: 180.0
  width: 170.0
  height: 70.0
- id: extract
  kind: dag_node
  name: Extract
  x: 280.0
  y: 170.0
  width: 190.0
  height: 80.0
- id: clean
  kind: dag_node
  name: Clean
  x: 540.0
  y: 80.0
  width: 190.0
  height: 80.0
- id: enrich
  kind: dag_node
  name: Enrich
  x: 540.0
  y: 280.0
  width: 190.0
  height: 80.0
- id: merge
  kind: dag_node
  name: Merge
  x: 800.0
  y: 170.0
  width: 190.0
  height: 80.0
- id: load
  kind: dag_output
  name: Load warehouse
  x: 1060.0
  y: 180.0
  width: 170.0
  height: 70.0
relationships:
- id: d1
  kind: dag_dependency
  from: source
  to: extract
  waypoints:
  - x: 245.0
    y: 198.0
- id: d2
  kind: dag_dependency
  from: extract
  to: clean
  waypoints:
  - x: 603.3333333333334
    y: 196.66666666666666
- id: d3
  kind: dag_dependency
  from: extract
  to: enrich
  waypoints:
  - x: 603.3333333333334
    y: 223.33333333333331
- id: d4
  kind: dag_dependency
  from: clean
  to: merge
  waypoints:
  - x: 863.3333333333334
    y: 133.33333333333331
- id: d5
  kind: dag_dependency
  from: enrich
  to: merge
  waypoints:
  - x: 863.3333333333334
    y: 306.6666666666667
- id: d6
  kind: dag_dependency
  from: merge
  to: load
  waypoints:
  - x: 1025.0
    y: 198.0
```

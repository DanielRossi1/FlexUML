---
flexuml: 1
type: class
title: Flat dense (synthetic)
---

# Flat dense (synthetic)

```flexuml
id: diagram
elements:
- id: node_00
  kind: class
  name: Service 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_01
  kind: class
  name: Store 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_02
  kind: class
  name: Registry 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_03
  kind: class
  name: Gateway 3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_04
  kind: class
  name: Adapter 4
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_05
  kind: class
  name: Worker 5
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_06
  kind: class
  name: Service 6
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_07
  kind: class
  name: Store 7
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_08
  kind: class
  name: Registry 8
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_09
  kind: class
  name: Gateway 9
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_10
  kind: class
  name: Adapter 10
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_11
  kind: class
  name: Worker 11
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_12
  kind: class
  name: Service 12
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_13
  kind: class
  name: Store 13
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_14
  kind: class
  name: Registry 14
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_15
  kind: class
  name: Gateway 15
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_16
  kind: class
  name: Adapter 16
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_17
  kind: class
  name: Worker 17
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_18
  kind: class
  name: Service 18
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_19
  kind: class
  name: Store 19
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_20
  kind: class
  name: Registry 20
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_21
  kind: class
  name: Gateway 21
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_22
  kind: class
  name: Adapter 22
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_23
  kind: class
  name: Worker 23
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
- id: node_24
  kind: class
  name: Service 24
  x: 0.0
  y: 0.0
  width: 230.0
  height: 150.0
relationships:
- id: r01
  kind: association
  from: node_00
  to: node_01
- id: r02
  kind: dependency
  from: node_00
  to: node_04
- id: r03
  kind: aggregation
  from: node_00
  to: node_09
- id: r04
  kind: usage
  from: node_01
  to: node_02
- id: r05
  kind: association
  from: node_01
  to: node_05
- id: r06
  kind: dependency
  from: node_01
  to: node_10
- id: r07
  kind: aggregation
  from: node_02
  to: node_03
- id: r08
  kind: usage
  from: node_02
  to: node_06
- id: r09
  kind: association
  from: node_02
  to: node_11
- id: r10
  kind: dependency
  from: node_03
  to: node_04
- id: r11
  kind: aggregation
  from: node_03
  to: node_07
- id: r12
  kind: usage
  from: node_03
  to: node_12
- id: r13
  kind: association
  from: node_04
  to: node_05
- id: r14
  kind: dependency
  from: node_04
  to: node_08
- id: r15
  kind: aggregation
  from: node_04
  to: node_13
- id: r16
  kind: usage
  from: node_05
  to: node_06
- id: r17
  kind: association
  from: node_05
  to: node_09
- id: r18
  kind: dependency
  from: node_05
  to: node_14
- id: r19
  kind: aggregation
  from: node_06
  to: node_07
- id: r20
  kind: usage
  from: node_06
  to: node_10
- id: r21
  kind: association
  from: node_06
  to: node_15
- id: r22
  kind: dependency
  from: node_07
  to: node_08
- id: r23
  kind: aggregation
  from: node_07
  to: node_11
- id: r24
  kind: usage
  from: node_07
  to: node_16
- id: r25
  kind: association
  from: node_08
  to: node_09
- id: r26
  kind: dependency
  from: node_08
  to: node_12
- id: r27
  kind: aggregation
  from: node_08
  to: node_17
- id: r28
  kind: usage
  from: node_09
  to: node_10
- id: r29
  kind: association
  from: node_09
  to: node_13
- id: r30
  kind: dependency
  from: node_09
  to: node_18
- id: r31
  kind: aggregation
  from: node_10
  to: node_11
- id: r32
  kind: usage
  from: node_10
  to: node_14
- id: r33
  kind: association
  from: node_10
  to: node_19
- id: r34
  kind: dependency
  from: node_11
  to: node_12
- id: r35
  kind: aggregation
  from: node_11
  to: node_15
- id: r36
  kind: usage
  from: node_11
  to: node_20
- id: r37
  kind: association
  from: node_12
  to: node_13
- id: r38
  kind: dependency
  from: node_12
  to: node_16
- id: r39
  kind: aggregation
  from: node_12
  to: node_21
- id: r40
  kind: usage
  from: node_13
  to: node_14
- id: r41
  kind: association
  from: node_13
  to: node_17
- id: r42
  kind: dependency
  from: node_13
  to: node_22
- id: r43
  kind: aggregation
  from: node_14
  to: node_15
- id: r44
  kind: usage
  from: node_14
  to: node_18
- id: r45
  kind: association
  from: node_14
  to: node_23
- id: r46
  kind: dependency
  from: node_15
  to: node_16
- id: r47
  kind: aggregation
  from: node_15
  to: node_19
- id: r48
  kind: usage
  from: node_15
  to: node_24
- id: r49
  kind: association
  from: node_16
  to: node_17
- id: r50
  kind: dependency
  from: node_16
  to: node_20
- id: r51
  kind: aggregation
  from: node_16
  to: node_00
- id: r52
  kind: usage
  from: node_17
  to: node_18
- id: r53
  kind: association
  from: node_17
  to: node_21
- id: r54
  kind: dependency
  from: node_17
  to: node_01
- id: r55
  kind: aggregation
  from: node_18
  to: node_19
- id: r56
  kind: usage
  from: node_18
  to: node_22
- id: r57
  kind: association
  from: node_18
  to: node_02
- id: r58
  kind: dependency
  from: node_19
  to: node_20
- id: r59
  kind: aggregation
  from: node_19
  to: node_23
- id: r60
  kind: usage
  from: node_19
  to: node_03
```

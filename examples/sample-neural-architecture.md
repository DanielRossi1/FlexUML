---
flexuml: 1
type: neural-architecture
title: Hybrid vision transformer
---

# Hybrid vision transformer

An image classifier: a convolutional stem cuts the picture into patch features, a transformer encoder block repeated 12 times mixes them and a linear head predicts the class.

```flexuml
id: sample-neural-architecture
elements:
- id: image
  kind: nn_data
  name: Image
  x: 40.0
  y: 265.0
  width: 110.0
  height: 56.0
  props:
    dims: 3×224×224
- id: stem
  kind: nn_conv
  name: Conv stem
  x: 206.0
  y: 208.0
  width: 64.0
  height: 170.0
  props:
    params: 16×16, s=16
    text_orientation: vertical
- id: features
  kind: nn_tensor
  name: Feature map
  x: 326.0
  y: 233.0
  width: 120.0
  height: 158.1
  props:
    depth: '26'
    dims: d_{model}×14×14
- id: tokens
  kind: nn_tokens
  name: Patch tokens
  x: 539.0
  y: 271.0
  width: 220.0
  height: 82.1
  props:
    cells: '[CLS],x_{1},x_{2},…,x_{196}'
    dims: 197×d_{model}
- id: encoder
  kind: nn_group
  name: Encoder block
  x: 830.0
  y: 126.0
  width: 778.0
  height: 283.0
  props:
    repeat: '12'
    stroke_style: dashed
- id: split
  kind: nn_op
  name: ''
  x: 871.0
  y: 271.0
  width: 44.0
  height: 44.0
  parent: encoder
  props:
    op: split
- id: norm1
  kind: nn_norm
  name: LayerNorm
  x: 971.0
  y: 218.0
  width: 50.0
  height: 150.0
  parent: encoder
  props:
    text_orientation: vertical
- id: attention
  kind: nn_attention
  name: Self-attention
  x: 1077.0
  y: 218.0
  width: 64.0
  height: 150.0
  parent: encoder
  props:
    params: 12 heads
    shadow: strong
    text_orientation: vertical
- id: add1
  kind: nn_op
  name: ''
  x: 1197.0
  y: 271.0
  width: 44.0
  height: 44.0
  parent: encoder
  props:
    op: add
- id: norm2
  kind: nn_norm
  name: LayerNorm
  x: 1297.0
  y: 218.0
  width: 50.0
  height: 150.0
  parent: encoder
  props:
    text_orientation: vertical
- id: mlp
  kind: nn_module
  name: MLP
  x: 1403.0
  y: 218.0
  width: 64.0
  height: 150.0
  parent: encoder
  props:
    params: 4 d_{model}, GELU
    text_orientation: vertical
- id: add2
  kind: nn_op
  name: ''
  x: 1523.0
  y: 271.0
  width: 44.0
  height: 44.0
  parent: encoder
  props:
    op: add
- id: head
  kind: nn_linear
  name: Linear head
  x: 1681.0
  y: 218.0
  width: 64.0
  height: 150.0
  props:
    dims: '1000'
    text_orientation: vertical
- id: softmax
  kind: nn_activation
  name: Softmax
  x: 1801.0
  y: 218.0
  width: 50.0
  height: 150.0
  props:
    text_orientation: vertical
- id: loss
  kind: nn_loss
  name: \mathcal{L}_{CE}
  x: 1907.0
  y: 261.0
  width: 130.0
  height: 64.0
  props:
    params: cross entropy
relationships:
- id: f1
  kind: nn_flow
  from: image
  to: stem
  waypoints:
  - x: 178.0
    y: 293.0
- id: f2
  kind: nn_flow
  from: stem
  to: features
  waypoints:
  - x: 298.0
    y: 293.0
- id: f3
  kind: nn_flow
  from: features
  to: tokens
  label: flatten
  waypoints:
  - x: 492.5
    y: 293.0
- id: f4
  kind: nn_flow
  from: tokens
  to: split
  label: x^{(l)}
  waypoints:
  - x: 815.0
    y: 293.0
- id: f13
  kind: nn_flow
  from: split
  to: norm1
  waypoints:
  - x: 943.0
    y: 293.0
- id: f5
  kind: nn_flow
  from: norm1
  to: attention
  waypoints:
  - x: 1049.0
    y: 293.0
- id: f6
  kind: nn_flow
  from: attention
  to: add1
  waypoints:
  - x: 1169.0
    y: 293.0
- id: f7
  kind: nn_flow
  from: add1
  to: norm2
  waypoints:
  - x: 1269.0
    y: 293.0
- id: f8
  kind: nn_flow
  from: norm2
  to: mlp
  waypoints:
  - x: 1375.0
    y: 293.0
- id: f9
  kind: nn_flow
  from: mlp
  to: add2
  waypoints:
  - x: 1495.0
    y: 293.0
- id: f10
  kind: nn_flow
  from: add2
  to: head
  label: x^{(L)}
  waypoints:
  - x: 1624.0
    y: 293.0
- id: f11
  kind: nn_flow
  from: head
  to: softmax
  waypoints:
  - x: 1773.0
    y: 293.0
- id: f12
  kind: nn_flow
  from: softmax
  to: loss
  waypoints:
  - x: 1879.0
    y: 293.0
- id: s1
  kind: nn_skip
  from: split
  to: add1
  waypoints:
  - x: 893.0
    y: 190.0
  - x: 1209.0
    y: 190.0
- id: s2
  kind: nn_skip
  from: add1
  to: add2
  waypoints:
  - x: 1229.0
    y: 190.0
  - x: 1545.0
    y: 190.0
```

---
flexuml: 1
type: component
title: Medium (synthetic)
---

# Medium (synthetic)

```flexuml
id: diagram
elements:
- id: app
  kind: package
  name: App
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: app_c0
  kind: component
  name: Service 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: app
- id: app_c1
  kind: component
  name: Store 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: app
- id: app_c2
  kind: component
  name: Registry 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: app
- id: app_c3
  kind: component
  name: Gateway 3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: app
- id: app_if
  kind: provided_interface
  name: IApp
  x: 0.0
  y: 0.0
  width: 110.0
  height: 96.0
  parent: app
- id: core
  kind: package
  name: Core
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: core_c0
  kind: component
  name: Service 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: core
- id: core_c1
  kind: component
  name: Store 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: core
- id: core_c2
  kind: component
  name: Registry 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: core
- id: core_c3
  kind: component
  name: Gateway 3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: core
- id: core_if
  kind: provided_interface
  name: ICore
  x: 0.0
  y: 0.0
  width: 110.0
  height: 96.0
  parent: core
- id: plugins
  kind: package
  name: Plugins
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: plugins_c0
  kind: component
  name: Service 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: plugins
- id: plugins_c1
  kind: component
  name: Store 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: plugins
- id: plugins_c2
  kind: component
  name: Registry 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: plugins
- id: plugins_c3
  kind: component
  name: Gateway 3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: plugins
- id: plugins_if
  kind: provided_interface
  name: IPlugins
  x: 0.0
  y: 0.0
  width: 110.0
  height: 96.0
  parent: plugins
- id: store
  kind: package
  name: Store
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: store_c0
  kind: component
  name: Service 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: store
- id: store_c1
  kind: component
  name: Store 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: store
- id: store_c2
  kind: component
  name: Registry 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: store
- id: store_c3
  kind: component
  name: Gateway 3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: store
- id: store_if
  kind: provided_interface
  name: IStore
  x: 0.0
  y: 0.0
  width: 110.0
  height: 96.0
  parent: store
- id: gateway
  kind: package
  name: Gateway
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: gateway_c0
  kind: component
  name: Service 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: gateway
- id: gateway_c1
  kind: component
  name: Store 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: gateway
- id: gateway_c2
  kind: component
  name: Registry 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: gateway
- id: gateway_c3
  kind: component
  name: Gateway 3
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: gateway
- id: gateway_if
  kind: provided_interface
  name: IGateway
  x: 0.0
  y: 0.0
  width: 110.0
  height: 96.0
  parent: gateway
relationships:
- id: r01
  kind: dependency
  from: app_c0
  to: app_c1
  label: call
- id: r02
  kind: dependency
  from: app_c1
  to: app_c2
  label: event
- id: r03
  kind: dependency
  from: app_c2
  to: app_c3
  label: event
- id: r04
  kind: interface_provided
  from: app_c1
  to: app_if
- id: r05
  kind: dependency
  from: app_c3
  to: core_c0
  label: rpc
- id: r06
  kind: dependency
  from: app_c0
  to: app_c0
- id: r07
  kind: dependency
  from: core_c0
  to: core_c1
  label: call
- id: r08
  kind: dependency
  from: core_c1
  to: core_c2
  label: event
- id: r09
  kind: dependency
  from: core_c2
  to: core_c3
  label: event
- id: r10
  kind: interface_provided
  from: core_c1
  to: core_if
- id: r11
  kind: dependency
  from: core_c3
  to: plugins_c0
  label: rpc
- id: r12
  kind: dependency
  from: core_c0
  to: app_c0
- id: r13
  kind: dependency
  from: plugins_c0
  to: plugins_c1
  label: call
- id: r14
  kind: dependency
  from: plugins_c1
  to: plugins_c2
  label: event
- id: r15
  kind: dependency
  from: plugins_c2
  to: plugins_c3
  label: event
- id: r16
  kind: interface_provided
  from: plugins_c1
  to: plugins_if
- id: r17
  kind: dependency
  from: plugins_c3
  to: store_c0
  label: rpc
- id: r18
  kind: dependency
  from: plugins_c0
  to: app_c0
- id: r19
  kind: dependency
  from: store_c0
  to: store_c1
  label: call
- id: r20
  kind: dependency
  from: store_c1
  to: store_c2
  label: event
- id: r21
  kind: dependency
  from: store_c2
  to: store_c3
  label: event
- id: r22
  kind: interface_provided
  from: store_c1
  to: store_if
- id: r23
  kind: dependency
  from: store_c3
  to: gateway_c0
  label: rpc
- id: r24
  kind: dependency
  from: store_c0
  to: app_c0
- id: r25
  kind: dependency
  from: gateway_c0
  to: gateway_c1
  label: call
- id: r26
  kind: dependency
  from: gateway_c1
  to: gateway_c2
  label: event
- id: r27
  kind: dependency
  from: gateway_c2
  to: gateway_c3
  label: event
- id: r28
  kind: interface_provided
  from: gateway_c1
  to: gateway_if
- id: r29
  kind: dependency
  from: gateway_c3
  to: app_c0
  label: rpc
- id: r30
  kind: dependency
  from: gateway_c0
  to: app_c0
```

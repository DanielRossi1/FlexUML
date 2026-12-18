---
flexuml: 1
type: component
title: Large compound (synthetic)
---

# Large compound (synthetic)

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
- id: core
  kind: package
  name: Core
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: core_c0
  kind: component
  name: Store 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: core
- id: core_c1
  kind: component
  name: Registry 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: core
- id: core_c2
  kind: component
  name: Gateway 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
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
  name: Registry 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: plugins
- id: plugins_c1
  kind: component
  name: Gateway 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: plugins
- id: plugins_c2
  kind: component
  name: Adapter 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: plugins
- id: gateway
  kind: package
  name: Gateway
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: gateway_c0
  kind: component
  name: Gateway 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: gateway
- id: gateway_c1
  kind: component
  name: Adapter 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: gateway
- id: gateway_c2
  kind: component
  name: Worker 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: gateway
- id: store
  kind: package
  name: Store
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: store_c0
  kind: component
  name: Adapter 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: store
- id: store_c1
  kind: component
  name: Worker 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: store
- id: store_c2
  kind: component
  name: Service 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: store
- id: registry
  kind: package
  name: Registry
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: registry_c0
  kind: component
  name: Worker 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: registry
- id: registry_c1
  kind: component
  name: Service 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: registry
- id: registry_c2
  kind: component
  name: Store 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: registry
- id: auth
  kind: package
  name: Auth
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: auth_c0
  kind: component
  name: Service 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: auth
- id: auth_c1
  kind: component
  name: Store 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: auth
- id: auth_c2
  kind: component
  name: Registry 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: auth
- id: orders
  kind: package
  name: Orders
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: orders_c0
  kind: component
  name: Store 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: orders
- id: orders_c1
  kind: component
  name: Registry 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: orders
- id: orders_c2
  kind: component
  name: Gateway 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: orders
- id: billing
  kind: package
  name: Billing
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: billing_c0
  kind: component
  name: Registry 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: billing
- id: billing_c1
  kind: component
  name: Gateway 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: billing
- id: billing_c2
  kind: component
  name: Adapter 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: billing
- id: catalog
  kind: package
  name: Catalog
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: catalog_c0
  kind: component
  name: Gateway 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: catalog
- id: catalog_c1
  kind: component
  name: Adapter 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: catalog
- id: catalog_c2
  kind: component
  name: Worker 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: catalog
- id: telemetry
  kind: package
  name: Telemetry
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: telemetry_c0
  kind: component
  name: Adapter 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: telemetry
- id: telemetry_c1
  kind: component
  name: Worker 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: telemetry
- id: telemetry_c2
  kind: component
  name: Service 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: telemetry
- id: scheduler
  kind: package
  name: Scheduler
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: scheduler_c0
  kind: component
  name: Worker 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: scheduler
- id: scheduler_c1
  kind: component
  name: Service 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: scheduler
- id: scheduler_c2
  kind: component
  name: Store 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: scheduler
- id: ui
  kind: package
  name: Ui
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: ui_c0
  kind: component
  name: Service 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: ui
- id: ui_c1
  kind: component
  name: Store 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: ui
- id: ui_c2
  kind: component
  name: Registry 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: ui
- id: search
  kind: package
  name: Search
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: search_c0
  kind: component
  name: Store 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: search
- id: search_c1
  kind: component
  name: Registry 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: search
- id: search_c2
  kind: component
  name: Gateway 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: search
- id: queue
  kind: package
  name: Queue
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: queue_c0
  kind: component
  name: Registry 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: queue
- id: queue_c1
  kind: component
  name: Gateway 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: queue
- id: queue_c2
  kind: component
  name: Adapter 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: queue
- id: audit
  kind: package
  name: Audit
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
- id: audit_c0
  kind: component
  name: Gateway 0
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: audit
- id: audit_c1
  kind: component
  name: Adapter 1
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: audit
- id: audit_c2
  kind: component
  name: Worker 2
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: audit
- id: core_engine
  kind: package
  name: engine
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
  parent: core
- id: engine
  kind: component
  name: Engine
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: core_engine
- id: plugins_vendor_a
  kind: package
  name: vendor_a
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
  parent: plugins
- id: plugins_vendor_a_svc
  kind: component
  name: Service
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: plugins_vendor_a
- id: store_cache
  kind: package
  name: cache
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
  parent: store
- id: store_cache_svc
  kind: component
  name: Service
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: store_cache
- id: app_views
  kind: package
  name: views
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
  parent: app
- id: app_views_svc
  kind: component
  name: Service
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: app_views
- id: orders_pricing
  kind: package
  name: pricing
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
  parent: orders
- id: orders_pricing_svc
  kind: component
  name: Service
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: orders_pricing
- id: billing_invoices
  kind: package
  name: invoices
  x: 0.0
  y: 0.0
  width: 200.0
  height: 120.0
  parent: billing
- id: billing_invoices_svc
  kind: component
  name: Service
  x: 0.0
  y: 0.0
  width: 230.0
  height: 100.0
  parent: billing_invoices
- id: iport_01
  kind: interface
  name: IPort01
  x: 0.0
  y: 0.0
  width: 220.0
  height: 130.0
  parent: app
- id: iport_02
  kind: interface
  name: IPort02
  x: 0.0
  y: 0.0
  width: 220.0
  height: 130.0
  parent: core
- id: iport_03
  kind: interface
  name: IPort03
  x: 0.0
  y: 0.0
  width: 220.0
  height: 130.0
  parent: plugins
- id: iport_04
  kind: interface
  name: IPort04
  x: 0.0
  y: 0.0
  width: 220.0
  height: 130.0
  parent: gateway
- id: iport_05
  kind: interface
  name: IPort05
  x: 0.0
  y: 0.0
  width: 220.0
  height: 130.0
  parent: store
- id: iport_06
  kind: interface
  name: IPort06
  x: 0.0
  y: 0.0
  width: 220.0
  height: 130.0
  parent: registry
- id: iport_07
  kind: interface
  name: IPort07
  x: 0.0
  y: 0.0
  width: 220.0
  height: 130.0
  parent: auth
- id: iport_08
  kind: interface
  name: IPort08
  x: 0.0
  y: 0.0
  width: 220.0
  height: 130.0
  parent: orders
- id: iport_09
  kind: interface
  name: IPort09
  x: 0.0
  y: 0.0
  width: 220.0
  height: 130.0
  parent: billing
- id: iport_10
  kind: interface
  name: IPort10
  x: 0.0
  y: 0.0
  width: 220.0
  height: 130.0
  parent: catalog
- id: iport_11
  kind: interface
  name: IPort11
  x: 0.0
  y: 0.0
  width: 220.0
  height: 130.0
  parent: telemetry
- id: iport_12
  kind: interface
  name: IPort12
  x: 0.0
  y: 0.0
  width: 220.0
  height: 130.0
  parent: scheduler
- id: note_1
  kind: note
  name: 'Hot path: keep latency low'
  x: 0.0
  y: 0.0
  width: 200.0
  height: 100.0
relationships:
- id: r01
  kind: dependency
  from: app_c0
  to: engine
  label: rpc
- id: r02
  kind: dependency
  from: core_c0
  to: engine
  label: rpc
- id: r03
  kind: dependency
  from: plugins_c0
  to: engine
  label: rpc
- id: r04
  kind: dependency
  from: gateway_c0
  to: engine
  label: rpc
- id: r05
  kind: dependency
  from: store_c0
  to: engine
  label: rpc
- id: r06
  kind: dependency
  from: registry_c0
  to: engine
  label: rpc
- id: r07
  kind: dependency
  from: auth_c0
  to: engine
  label: rpc
- id: r08
  kind: dependency
  from: orders_c0
  to: engine
  label: rpc
- id: r09
  kind: dependency
  from: billing_c0
  to: engine
  label: rpc
- id: r10
  kind: dependency
  from: catalog_c0
  to: engine
  label: rpc
- id: r11
  kind: realization
  from: app_c1
  to: iport_01
- id: r12
  kind: realization
  from: core_c1
  to: iport_02
- id: r13
  kind: realization
  from: plugins_c1
  to: iport_03
- id: r14
  kind: realization
  from: gateway_c1
  to: iport_04
- id: r15
  kind: realization
  from: store_c1
  to: iport_05
- id: r16
  kind: realization
  from: registry_c1
  to: iport_06
- id: r17
  kind: realization
  from: auth_c1
  to: iport_07
- id: r18
  kind: realization
  from: orders_c1
  to: iport_08
- id: r19
  kind: realization
  from: billing_c1
  to: iport_09
- id: r20
  kind: realization
  from: catalog_c1
  to: iport_10
- id: r21
  kind: realization
  from: telemetry_c1
  to: iport_11
- id: r22
  kind: realization
  from: scheduler_c1
  to: iport_12
- id: r23
  kind: dependency
  from: app_c0
  to: app_c1
  label: sql
- id: r24
  kind: dependency
  from: app_c1
  to: app_c2
  label: bus
- id: r25
  kind: dependency
  from: core_c0
  to: core_c1
  label: evt
- id: r26
  kind: dependency
  from: core_c1
  to: core_c2
  label: bus
- id: r27
  kind: dependency
  from: plugins_c0
  to: plugins_c1
  label: sql
- id: r28
  kind: dependency
  from: plugins_c1
  to: plugins_c2
  label: bus
- id: r29
  kind: dependency
  from: gateway_c0
  to: gateway_c1
  label: evt
- id: r30
  kind: dependency
  from: gateway_c1
  to: gateway_c2
  label: bus
- id: r31
  kind: dependency
  from: store_c0
  to: store_c1
  label: sql
- id: r32
  kind: dependency
  from: store_c1
  to: store_c2
  label: bus
- id: r33
  kind: dependency
  from: registry_c0
  to: registry_c1
  label: evt
- id: r34
  kind: dependency
  from: registry_c1
  to: registry_c2
  label: bus
- id: r35
  kind: dependency
  from: auth_c0
  to: auth_c1
  label: sql
- id: r36
  kind: dependency
  from: auth_c1
  to: auth_c2
  label: bus
- id: r37
  kind: dependency
  from: orders_c0
  to: orders_c1
  label: evt
- id: r38
  kind: dependency
  from: orders_c1
  to: orders_c2
  label: bus
- id: r39
  kind: dependency
  from: billing_c0
  to: billing_c1
  label: sql
- id: r40
  kind: dependency
  from: billing_c1
  to: billing_c2
  label: bus
- id: r41
  kind: dependency
  from: catalog_c0
  to: catalog_c1
  label: evt
- id: r42
  kind: dependency
  from: catalog_c1
  to: catalog_c2
  label: bus
- id: r43
  kind: dependency
  from: telemetry_c0
  to: telemetry_c1
  label: sql
- id: r44
  kind: dependency
  from: telemetry_c1
  to: telemetry_c2
  label: bus
- id: r45
  kind: dependency
  from: scheduler_c0
  to: scheduler_c1
  label: evt
- id: r46
  kind: dependency
  from: scheduler_c1
  to: scheduler_c2
  label: bus
- id: r47
  kind: dependency
  from: ui_c0
  to: ui_c1
  label: sql
- id: r48
  kind: dependency
  from: ui_c1
  to: ui_c2
  label: bus
- id: r49
  kind: dependency
  from: search_c0
  to: search_c1
  label: evt
- id: r50
  kind: dependency
  from: search_c1
  to: search_c2
  label: bus
- id: r51
  kind: dependency
  from: queue_c0
  to: queue_c1
  label: sql
- id: r52
  kind: dependency
  from: queue_c1
  to: queue_c2
  label: bus
- id: r53
  kind: dependency
  from: audit_c0
  to: audit_c1
  label: evt
- id: r54
  kind: dependency
  from: audit_c1
  to: audit_c2
  label: bus
- id: r55
  kind: dependency
  from: plugins_c2
  to: plugins_vendor_a_svc
  label: api
- id: r56
  kind: dependency
  from: store_c2
  to: store_cache_svc
  label: api
- id: r57
  kind: dependency
  from: app_c2
  to: app_views_svc
  label: api
- id: r58
  kind: dependency
  from: orders_c2
  to: orders_pricing_svc
  label: api
- id: r59
  kind: dependency
  from: billing_c2
  to: billing_invoices_svc
  label: api
- id: r60
  kind: dependency
  from: app_c2
  to: registry_c0
  label: evt
- id: r61
  kind: dependency
  from: core_c2
  to: auth_c0
  label: evt
- id: r62
  kind: dependency
  from: plugins_c2
  to: orders_c0
  label: evt
- id: r63
  kind: dependency
  from: gateway_c2
  to: billing_c0
  label: evt
- id: r64
  kind: dependency
  from: store_c2
  to: catalog_c0
  label: evt
- id: r65
  kind: dependency
  from: registry_c2
  to: telemetry_c0
  label: evt
- id: r66
  kind: dependency
  from: auth_c2
  to: scheduler_c0
  label: evt
- id: r67
  kind: dependency
  from: orders_c2
  to: ui_c0
  label: evt
- id: r68
  kind: dependency
  from: billing_c2
  to: search_c0
  label: evt
- id: r69
  kind: dependency
  from: catalog_c2
  to: queue_c0
  label: evt
- id: r70
  kind: dependency
  from: telemetry_c2
  to: audit_c0
  label: evt
- id: r71
  kind: dependency
  from: scheduler_c2
  to: app_c0
  label: evt
- id: r72
  kind: dependency
  from: ui_c2
  to: core_c0
  label: evt
- id: r73
  kind: dependency
  from: search_c2
  to: plugins_c0
  label: evt
- id: r74
  kind: dependency
  from: queue_c2
  to: gateway_c0
  label: evt
- id: r75
  kind: dependency
  from: audit_c2
  to: store_c0
  label: evt
- id: r76
  kind: dependency
  from: engine
  to: store_c0
  label: sql
- id: r77
  kind: dependency
  from: engine
  to: registry_c0
  label: sql
- id: r78
  kind: dependency
  from: engine
  to: queue_c0
  label: sql
- id: r79
  kind: association
  from: note_1
  to: engine
```

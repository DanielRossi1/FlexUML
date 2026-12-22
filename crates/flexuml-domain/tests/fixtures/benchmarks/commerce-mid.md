---
flexuml: 1
type: class
title: Commerce platform
---

# Commerce platform

```flexuml
id: mega
elements:
- id: entity
  kind: interface
  name: 'Entity'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 124.0
  methods:
  - '+ id() EntityId'
  - '+ equals(o Entity) bool'
- id: aggregateroot
  kind: interface
  name: 'AggregateRoot'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 124.0
  methods:
  - '+ pullEvents() List<DomainEvent>'
  - '+ version() long'
- id: valueobject
  kind: interface
  name: 'ValueObject'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  methods:
  - '+ validate() void'
- id: domainevent
  kind: interface
  name: 'DomainEvent'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  methods:
  - '+ occurredAt() Instant'
- id: repository
  kind: interface
  name: 'Repository<T>'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 141.0
  methods:
  - '+ find(id EntityId) T'
  - '+ save(t T) void'
  - '+ delete(t T) void'
- id: specification
  kind: interface
  name: 'Specification<T>'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 124.0
  methods:
  - '+ isSatisfiedBy(t T) bool'
  - '+ and(o Specification<T>) Specification<T>'
- id: baseentity
  kind: abstract_class
  name: 'BaseEntity'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 141.0
  attributes:
  - '- id: EntityId'
  - '- createdAt: Instant'
  methods:
  - '+ id() EntityId'
- id: baseaggregate
  kind: abstract_class
  name: 'BaseAggregate'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 141.0
  attributes:
  - '- events: List<DomainEvent>'
  - '- version: long'
  methods:
  - '+ raise(e DomainEvent) void'
- id: baseevent
  kind: abstract_class
  name: 'BaseEvent'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 141.0
  attributes:
  - '- eventId: UUID'
  - '- at: Instant'
  methods:
  - '+ occurredAt() Instant'
- id: money
  kind: class
  name: 'Money'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 141.0
  attributes:
  - '- amount: Decimal'
  - '- currency: Currency'
  methods:
  - '+ add(m Money) Money'
- id: entityid
  kind: class
  name: 'EntityId'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  attributes:
  - '- value: UUID'
- id: order
  kind: class
  name: 'Order'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 175.0
  attributes:
  - '- number: String'
  - '- total: Money'
  methods:
  - '+ addLine(l OrderLine) void'
  - '+ confirm() void'
  - '+ cancel(reason String) void'
- id: orderline
  kind: class
  name: 'OrderLine'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 141.0
  attributes:
  - '- quantity: int'
  - '- unitPrice: Money'
  methods:
  - '+ subtotal() Money'
- id: orderstate
  kind: interface
  name: 'OrderState'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 124.0
  methods:
  - '+ next(o Order) OrderState'
  - '+ canCancel() bool'
- id: baseorderstate
  kind: abstract_class
  name: 'BaseOrderState'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  attributes:
  - '- enteredAt: Instant'
- id: draftstate
  kind: class
  name: 'DraftState'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 90.0
- id: confirmedstate
  kind: class
  name: 'ConfirmedState'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 90.0
- id: shippedstate
  kind: class
  name: 'ShippedState'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 90.0
- id: cancelledstate
  kind: class
  name: 'CancelledState'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  attributes:
  - '- reason: String'
- id: orderplaced
  kind: class
  name: 'OrderPlaced'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  attributes:
  - '- orderId: EntityId'
- id: ordercancelled
  kind: class
  name: 'OrderCancelled'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  attributes:
  - '- reason: String'
- id: orderrepository
  kind: interface
  name: 'OrderRepository'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  methods:
  - '+ byCustomer(id EntityId) List<Order>'
- id: orderservice
  kind: class
  name: 'OrderService'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 124.0
  methods:
  - '+ place(cmd PlaceOrder) EntityId'
  - '+ cancel(cmd CancelOrder) void'
- id: paymentgateway
  kind: interface
  name: 'PaymentGateway'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 141.0
  methods:
  - '+ authorize(p Payment) AuthResult'
  - '+ capture(id String) void'
  - '+ refund(id String, m Money) void'
- id: abstractgateway
  kind: abstract_class
  name: 'AbstractGateway'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 141.0
  attributes:
  - '- timeout: Duration'
  - '- retry: RetryPolicy'
  methods:
  - '+ authorize(p Payment) AuthResult'
- id: cardgateway
  kind: class
  name: 'CardGateway'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  attributes:
  - '- merchantId: String'
- id: walletgateway
  kind: class
  name: 'WalletGateway'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  attributes:
  - '- apiKey: Secret'
- id: banktransfergateway
  kind: class
  name: 'BankTransferGateway'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  attributes:
  - '- iban: Iban'
- id: gatewayfactory
  kind: class
  name: 'GatewayFactory'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  methods:
  - '+ create(m PaymentMethod) PaymentGateway'
- id: payment
  kind: abstract_class
  name: 'Payment'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 141.0
  attributes:
  - '- amount: Money'
  - '- status: PaymentStatus'
  methods:
  - '+ settle() void'
- id: cardpayment
  kind: class
  name: 'CardPayment'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  attributes:
  - '- maskedPan: String'
- id: walletpayment
  kind: class
  name: 'WalletPayment'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  attributes:
  - '- walletId: String'
- id: paymentstatus
  kind: enum
  name: 'PaymentStatus'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 175.0
  attributes:
  - 'PENDING'
  - 'AUTHORIZED'
  - 'CAPTURED'
  - 'REFUNDED'
  - 'FAILED'
- id: paymentcaptured
  kind: class
  name: 'PaymentCaptured'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  attributes:
  - '- paymentId: EntityId'
relationships:
- id: r1
  kind: realization
  from: baseentity
  to: entity
- id: r2
  kind: realization
  from: baseaggregate
  to: aggregateroot
- id: r3
  kind: generalization
  from: aggregateroot
  to: entity
- id: r4
  kind: generalization
  from: baseaggregate
  to: baseentity
- id: r5
  kind: realization
  from: baseevent
  to: domainevent
- id: r6
  kind: realization
  from: money
  to: valueobject
- id: r7
  kind: realization
  from: entityid
  to: valueobject
- id: r8
  kind: composition
  from: baseentity
  to: entityid
- id: r9
  kind: generalization
  from: order
  to: baseaggregate
- id: r10
  kind: composition
  from: order
  to: orderline
  label: lines
  source_multiplicity: '1'
  target_multiplicity: 0..*
- id: r11
  kind: association
  from: order
  to: orderstate
  label: state
  source_multiplicity: '1'
  target_multiplicity: 0..*
- id: r12
  kind: realization
  from: baseorderstate
  to: orderstate
- id: r13
  kind: generalization
  from: draftstate
  to: baseorderstate
- id: r14
  kind: generalization
  from: confirmedstate
  to: baseorderstate
- id: r15
  kind: generalization
  from: shippedstate
  to: baseorderstate
- id: r16
  kind: generalization
  from: cancelledstate
  to: baseorderstate
- id: r17
  kind: generalization
  from: orderplaced
  to: baseevent
- id: r18
  kind: generalization
  from: ordercancelled
  to: baseevent
- id: r19
  kind: realization
  from: orderrepository
  to: repository
- id: r20
  kind: dependency
  from: orderservice
  to: orderrepository
- id: r21
  kind: dependency
  from: orderservice
  to: paymentgateway
- id: r22
  kind: association
  from: order
  to: payment
  label: payments
  source_multiplicity: '1'
  target_multiplicity: 0..*
- id: r23
  kind: dependency
  from: order
  to: orderplaced
  label: raises
- id: r24
  kind: dependency
  from: order
  to: ordercancelled
  label: raises
- id: r25
  kind: realization
  from: abstractgateway
  to: paymentgateway
- id: r26
  kind: generalization
  from: cardgateway
  to: abstractgateway
- id: r27
  kind: generalization
  from: walletgateway
  to: abstractgateway
- id: r28
  kind: generalization
  from: banktransfergateway
  to: abstractgateway
- id: r29
  kind: dependency
  from: gatewayfactory
  to: paymentgateway
  label: creates
- id: r30
  kind: generalization
  from: payment
  to: baseentity
- id: r31
  kind: generalization
  from: cardpayment
  to: payment
- id: r32
  kind: generalization
  from: walletpayment
  to: payment
- id: r33
  kind: association
  from: payment
  to: paymentstatus
- id: r34
  kind: generalization
  from: paymentcaptured
  to: baseevent
- id: r35
  kind: dependency
  from: payment
  to: paymentcaptured
  label: raises
```

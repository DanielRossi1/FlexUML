---
flexuml: 1
type: class
title: Commerce platform
---

# Commerce platform

```flexuml
id: mega
elements:
- id: p_kernel
  kind: package
  name: kernel
  x: 0.0
  y: 0.0
  width: 300.0
  height: 200.0
- id: entity
  kind: interface
  name: 'Entity'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 124.0
  parent: p_kernel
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
  parent: p_kernel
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
  parent: p_kernel
  methods:
  - '+ validate() void'
- id: domainevent
  kind: interface
  name: 'DomainEvent'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_kernel
  methods:
  - '+ occurredAt() Instant'
- id: repository
  kind: interface
  name: 'Repository<T>'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 141.0
  parent: p_kernel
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
  parent: p_kernel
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
  parent: p_kernel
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
  parent: p_kernel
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
  parent: p_kernel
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
  parent: p_kernel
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
  parent: p_kernel
  attributes:
  - '- value: UUID'
- id: p_catalog
  kind: package
  name: catalog
  x: 0.0
  y: 0.0
  width: 300.0
  height: 200.0
- id: product
  kind: abstract_class
  name: 'Product'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 158.0
  parent: p_catalog
  attributes:
  - '- sku: Sku'
  - '- name: String'
  - '- price: Money'
  methods:
  - '+ price(ctx PricingContext) Money'
- id: physicalproduct
  kind: class
  name: 'PhysicalProduct'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 141.0
  parent: p_catalog
  attributes:
  - '- weight: Weight'
  - '- stock: int'
  methods:
  - '+ ship() Parcel'
- id: digitalproduct
  kind: class
  name: 'DigitalProduct'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 124.0
  parent: p_catalog
  attributes:
  - '- licence: Licence'
  methods:
  - '+ download() Url'
- id: subscriptionproduct
  kind: class
  name: 'SubscriptionProduct'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 124.0
  parent: p_catalog
  attributes:
  - '- period: Period'
  methods:
  - '+ renew() void'
- id: bundleproduct
  kind: class
  name: 'BundleProduct'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 124.0
  parent: p_catalog
  attributes:
  - '- discount: Percent'
  methods:
  - '+ price(ctx PricingContext) Money'
- id: category
  kind: class
  name: 'Category'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 124.0
  parent: p_catalog
  attributes:
  - '- name: String'
  - '- path: String'
- id: pricingstrategy
  kind: interface
  name: 'PricingStrategy'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_catalog
  methods:
  - '+ apply(p Product, ctx PricingContext) Money'
- id: discountstrategy
  kind: abstract_class
  name: 'DiscountStrategy'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 124.0
  parent: p_catalog
  attributes:
  - '- percent: Percent'
  methods:
  - '+ apply(p Product, ctx PricingContext) Money'
- id: seasonaldiscount
  kind: class
  name: 'SeasonalDiscount'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_catalog
  attributes:
  - '- season: Season'
- id: loyaltydiscount
  kind: class
  name: 'LoyaltyDiscount'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_catalog
  attributes:
  - '- tier: LoyaltyTier'
- id: tieredpricing
  kind: class
  name: 'TieredPricing'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_catalog
  attributes:
  - '- tiers: List<Tier>'
- id: p_ordering
  kind: package
  name: ordering
  x: 0.0
  y: 0.0
  width: 300.0
  height: 200.0
- id: order
  kind: class
  name: 'Order'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 175.0
  parent: p_ordering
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
  parent: p_ordering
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
  parent: p_ordering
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
  parent: p_ordering
  attributes:
  - '- enteredAt: Instant'
- id: draftstate
  kind: class
  name: 'DraftState'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 90.0
  parent: p_ordering
- id: confirmedstate
  kind: class
  name: 'ConfirmedState'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 90.0
  parent: p_ordering
- id: shippedstate
  kind: class
  name: 'ShippedState'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 90.0
  parent: p_ordering
- id: cancelledstate
  kind: class
  name: 'CancelledState'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_ordering
  attributes:
  - '- reason: String'
- id: orderplaced
  kind: class
  name: 'OrderPlaced'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_ordering
  attributes:
  - '- orderId: EntityId'
- id: ordercancelled
  kind: class
  name: 'OrderCancelled'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_ordering
  attributes:
  - '- reason: String'
- id: orderrepository
  kind: interface
  name: 'OrderRepository'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_ordering
  methods:
  - '+ byCustomer(id EntityId) List<Order>'
- id: orderservice
  kind: class
  name: 'OrderService'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 124.0
  parent: p_ordering
  methods:
  - '+ place(cmd PlaceOrder) EntityId'
  - '+ cancel(cmd CancelOrder) void'
- id: p_payment
  kind: package
  name: payment
  x: 0.0
  y: 0.0
  width: 300.0
  height: 200.0
- id: paymentgateway
  kind: interface
  name: 'PaymentGateway'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 141.0
  parent: p_payment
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
  parent: p_payment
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
  parent: p_payment
  attributes:
  - '- merchantId: String'
- id: walletgateway
  kind: class
  name: 'WalletGateway'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_payment
  attributes:
  - '- apiKey: Secret'
- id: banktransfergateway
  kind: class
  name: 'BankTransferGateway'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_payment
  attributes:
  - '- iban: Iban'
- id: gatewayfactory
  kind: class
  name: 'GatewayFactory'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_payment
  methods:
  - '+ create(m PaymentMethod) PaymentGateway'
- id: payment
  kind: abstract_class
  name: 'Payment'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 141.0
  parent: p_payment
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
  parent: p_payment
  attributes:
  - '- maskedPan: String'
- id: walletpayment
  kind: class
  name: 'WalletPayment'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_payment
  attributes:
  - '- walletId: String'
- id: paymentstatus
  kind: enum
  name: 'PaymentStatus'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 175.0
  parent: p_payment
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
  parent: p_payment
  attributes:
  - '- paymentId: EntityId'
- id: p_customer
  kind: package
  name: customer
  x: 0.0
  y: 0.0
  width: 300.0
  height: 200.0
- id: party
  kind: abstract_class
  name: 'Party'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 141.0
  parent: p_customer
  attributes:
  - '- name: String'
  - '- email: Email'
  methods:
  - '+ contact() Email'
- id: person
  kind: class
  name: 'Person'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_customer
  attributes:
  - '- birthDate: Date'
- id: company
  kind: class
  name: 'Company'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_customer
  attributes:
  - '- vatNumber: String'
- id: customer
  kind: class
  name: 'Customer'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 124.0
  parent: p_customer
  attributes:
  - '- tier: LoyaltyTier'
  methods:
  - '+ promote() void'
- id: address
  kind: class
  name: 'Address'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 141.0
  parent: p_customer
  attributes:
  - '- street: String'
  - '- city: String'
  - '- country: Country'
- id: customerrepository
  kind: interface
  name: 'CustomerRepository'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_customer
  methods:
  - '+ byEmail(e Email) Customer'
- id: loyaltytier
  kind: enum
  name: 'LoyaltyTier'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 141.0
  parent: p_customer
  attributes:
  - 'BRONZE'
  - 'SILVER'
  - 'GOLD'
- id: p_messaging
  kind: package
  name: messaging
  x: 0.0
  y: 0.0
  width: 300.0
  height: 200.0
- id: eventbus
  kind: interface
  name: 'EventBus'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 124.0
  parent: p_messaging
  methods:
  - '+ publish(e DomainEvent) void'
  - '+ subscribe(h EventHandler) void'
- id: eventhandler
  kind: interface
  name: 'EventHandler<E>'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_messaging
  methods:
  - '+ handle(e E) void'
- id: basehandler
  kind: abstract_class
  name: 'BaseHandler'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 124.0
  parent: p_messaging
  attributes:
  - '- log: Logger'
  methods:
  - '+ handle(e DomainEvent) void'
- id: kafkaeventbus
  kind: class
  name: 'KafkaEventBus'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_messaging
  attributes:
  - '- brokers: List<String>'
- id: inmemoryeventbus
  kind: class
  name: 'InMemoryEventBus'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 90.0
  parent: p_messaging
- id: sendconfirmationhandler
  kind: class
  name: 'SendConfirmationHandler'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 90.0
  parent: p_messaging
- id: reservestockhandler
  kind: class
  name: 'ReserveStockHandler'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 90.0
  parent: p_messaging
- id: refundhandler
  kind: class
  name: 'RefundHandler'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 90.0
  parent: p_messaging
- id: notifier
  kind: interface
  name: 'Notifier'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_messaging
  methods:
  - '+ send(to Party, msg Message) void'
- id: emailnotifier
  kind: class
  name: 'EmailNotifier'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_messaging
  attributes:
  - '- smtp: Host'
- id: smsnotifier
  kind: class
  name: 'SmsNotifier'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_messaging
  attributes:
  - '- provider: String'
- id: p_persistence
  kind: package
  name: persistence
  x: 0.0
  y: 0.0
  width: 300.0
  height: 200.0
- id: jparepository
  kind: abstract_class
  name: 'JpaRepository<T>'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 141.0
  parent: p_persistence
  attributes:
  - '- em: EntityManager'
  methods:
  - '+ find(id EntityId) T'
  - '+ save(t T) void'
- id: jpaorderrepository
  kind: class
  name: 'JpaOrderRepository'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 90.0
  parent: p_persistence
- id: jpacustomerrepository
  kind: class
  name: 'JpaCustomerRepository'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 90.0
  parent: p_persistence
- id: cachedorderrepository
  kind: class
  name: 'CachedOrderRepository'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 124.0
  parent: p_persistence
  attributes:
  - '- ttl: Duration'
  methods:
  - '+ find(id EntityId) Order'
- id: unitofwork
  kind: interface
  name: 'UnitOfWork'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 141.0
  parent: p_persistence
  methods:
  - '+ begin() void'
  - '+ commit() void'
  - '+ rollback() void'
- id: jpaunitofwork
  kind: class
  name: 'JpaUnitOfWork'
  x: 0.0
  y: 0.0
  width: 220.0
  height: 107.0
  parent: p_persistence
  attributes:
  - '- em: EntityManager'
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
  from: product
  to: baseaggregate
- id: r10
  kind: generalization
  from: physicalproduct
  to: product
- id: r11
  kind: generalization
  from: digitalproduct
  to: product
- id: r12
  kind: generalization
  from: subscriptionproduct
  to: digitalproduct
- id: r13
  kind: generalization
  from: bundleproduct
  to: product
- id: r14
  kind: aggregation
  from: bundleproduct
  to: product
  label: items
  source_multiplicity: '1'
  target_multiplicity: 0..*
- id: r15
  kind: association
  from: product
  to: category
  label: categories
  source_multiplicity: '1'
  target_multiplicity: 0..*
- id: r16
  kind: dependency
  from: product
  to: pricingstrategy
  label: uses
- id: r17
  kind: realization
  from: discountstrategy
  to: pricingstrategy
- id: r18
  kind: realization
  from: tieredpricing
  to: pricingstrategy
- id: r19
  kind: generalization
  from: seasonaldiscount
  to: discountstrategy
- id: r20
  kind: generalization
  from: loyaltydiscount
  to: discountstrategy
- id: r21
  kind: association
  from: product
  to: money
  label: price
  source_multiplicity: '1'
  target_multiplicity: 0..*
- id: r22
  kind: dependency
  from: loyaltydiscount
  to: loyaltytier
- id: r23
  kind: generalization
  from: order
  to: baseaggregate
- id: r24
  kind: composition
  from: order
  to: orderline
  label: lines
  source_multiplicity: '1'
  target_multiplicity: 0..*
- id: r25
  kind: association
  from: orderline
  to: product
  label: product
  source_multiplicity: '1'
  target_multiplicity: 0..*
- id: r26
  kind: association
  from: order
  to: orderstate
  label: state
  source_multiplicity: '1'
  target_multiplicity: 0..*
- id: r27
  kind: realization
  from: baseorderstate
  to: orderstate
- id: r28
  kind: generalization
  from: draftstate
  to: baseorderstate
- id: r29
  kind: generalization
  from: confirmedstate
  to: baseorderstate
- id: r30
  kind: generalization
  from: shippedstate
  to: baseorderstate
- id: r31
  kind: generalization
  from: cancelledstate
  to: baseorderstate
- id: r32
  kind: generalization
  from: orderplaced
  to: baseevent
- id: r33
  kind: generalization
  from: ordercancelled
  to: baseevent
- id: r34
  kind: realization
  from: orderrepository
  to: repository
- id: r35
  kind: dependency
  from: orderservice
  to: orderrepository
- id: r36
  kind: dependency
  from: orderservice
  to: paymentgateway
- id: r37
  kind: dependency
  from: orderservice
  to: eventbus
  label: publishes
- id: r38
  kind: dependency
  from: orderservice
  to: unitofwork
- id: r39
  kind: association
  from: order
  to: customer
  label: buyer
  source_multiplicity: '1'
  target_multiplicity: 0..*
- id: r40
  kind: association
  from: order
  to: payment
  label: payments
  source_multiplicity: '1'
  target_multiplicity: 0..*
- id: r41
  kind: dependency
  from: order
  to: orderplaced
  label: raises
- id: r42
  kind: dependency
  from: order
  to: ordercancelled
  label: raises
- id: r43
  kind: realization
  from: abstractgateway
  to: paymentgateway
- id: r44
  kind: generalization
  from: cardgateway
  to: abstractgateway
- id: r45
  kind: generalization
  from: walletgateway
  to: abstractgateway
- id: r46
  kind: generalization
  from: banktransfergateway
  to: abstractgateway
- id: r47
  kind: dependency
  from: gatewayfactory
  to: paymentgateway
  label: creates
- id: r48
  kind: generalization
  from: payment
  to: baseentity
- id: r49
  kind: generalization
  from: cardpayment
  to: payment
- id: r50
  kind: generalization
  from: walletpayment
  to: payment
- id: r51
  kind: association
  from: payment
  to: paymentstatus
- id: r52
  kind: generalization
  from: paymentcaptured
  to: baseevent
- id: r53
  kind: dependency
  from: payment
  to: paymentcaptured
  label: raises
- id: r54
  kind: generalization
  from: party
  to: baseaggregate
- id: r55
  kind: generalization
  from: person
  to: party
- id: r56
  kind: generalization
  from: company
  to: party
- id: r57
  kind: association
  from: customer
  to: party
  label: identity
  source_multiplicity: '1'
  target_multiplicity: 0..*
- id: r58
  kind: composition
  from: customer
  to: address
  label: addresses
  source_multiplicity: '1'
  target_multiplicity: 0..*
- id: r59
  kind: realization
  from: address
  to: valueobject
- id: r60
  kind: realization
  from: customerrepository
  to: repository
- id: r61
  kind: association
  from: customer
  to: loyaltytier
- id: r62
  kind: realization
  from: kafkaeventbus
  to: eventbus
- id: r63
  kind: realization
  from: inmemoryeventbus
  to: eventbus
- id: r64
  kind: dependency
  from: eventbus
  to: eventhandler
- id: r65
  kind: dependency
  from: eventbus
  to: domainevent
- id: r66
  kind: realization
  from: basehandler
  to: eventhandler
- id: r67
  kind: generalization
  from: sendconfirmationhandler
  to: basehandler
- id: r68
  kind: generalization
  from: reservestockhandler
  to: basehandler
- id: r69
  kind: generalization
  from: refundhandler
  to: basehandler
- id: r70
  kind: dependency
  from: sendconfirmationhandler
  to: notifier
- id: r71
  kind: realization
  from: emailnotifier
  to: notifier
- id: r72
  kind: realization
  from: smsnotifier
  to: notifier
- id: r73
  kind: dependency
  from: refundhandler
  to: paymentgateway
- id: r74
  kind: dependency
  from: sendconfirmationhandler
  to: orderplaced
- id: r75
  kind: dependency
  from: refundhandler
  to: ordercancelled
- id: r76
  kind: dependency
  from: notifier
  to: party
- id: r77
  kind: realization
  from: jparepository
  to: repository
- id: r78
  kind: generalization
  from: jpaorderrepository
  to: jparepository
- id: r79
  kind: generalization
  from: jpacustomerrepository
  to: jparepository
- id: r80
  kind: realization
  from: jpaorderrepository
  to: orderrepository
- id: r81
  kind: realization
  from: jpacustomerrepository
  to: customerrepository
- id: r82
  kind: realization
  from: cachedorderrepository
  to: orderrepository
- id: r83
  kind: aggregation
  from: cachedorderrepository
  to: orderrepository
  label: delegate
  source_multiplicity: '1'
  target_multiplicity: 0..*
- id: r84
  kind: realization
  from: jpaunitofwork
  to: unitofwork
```

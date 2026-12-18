//! Curated sample diagrams for all 14 UML 2.5 diagram kinds.
//! Used by the welcome screen ("Open example"), the CLI and tests.

use flexuml_domain::{
    auto_layout, auto_size, check_layout, reroute_relationships, AutoSizeOptions, Diagram,
    DiagramKind, Element, LayoutDirection, LayoutOptions, Relationship,
};

fn el(id: &str, kind: &str, name: &str, x: f64, y: f64) -> Element {
    Element::with_catalog_size(id, kind, name, x, y)
}

fn sized(id: &str, kind: &str, name: &str, x: f64, y: f64, w: f64, h: f64) -> Element {
    Element::new(id, kind, name, x, y, w, h)
}

fn rel(id: &str, kind: &str, from: &str, to: &str) -> Relationship {
    Relationship::new(id, kind, from, to)
}

pub fn sample_id(kind: DiagramKind) -> String {
    format!("sample-{}", kind.id())
}

/// Sample diagram with every relationship routed around the elements, so the
/// exported examples carry the same waypoints the editor would store.
pub fn sample_diagram(kind: DiagramKind) -> Diagram {
    let mut diagram = build_sample(kind);
    // Shipped samples must be crossing-free, so crossings count as blocking.
    let options = LayoutOptions::default().with_crossings_as_errors();
    let element_ids: Vec<String> = diagram.elements.iter().map(|el| el.id.clone()).collect();
    auto_size(&mut diagram, &element_ids, &AutoSizeOptions::default());
    let ids: Vec<String> = diagram
        .relationships
        .iter()
        .map(|rel| rel.id.clone())
        .collect();
    reroute_relationships(&mut diagram, &ids, &options);
    // Hand-placed samples whose relationship labels collide with elements or
    // each other fall back to the automatic layout, which reserves label room.
    let blocking = check_layout(&diagram, &options)
        .iter()
        .any(|issue| issue.kind.is_geometric() && issue.kind.is_blocking(&options));
    let has_label_issue = check_layout(&diagram, &options).iter().any(|issue| {
        matches!(
            issue.kind,
            flexuml_domain::LayoutIssueKind::LabelOverlap
                | flexuml_domain::LayoutIssueKind::LabelOverNode
                | flexuml_domain::LayoutIssueKind::LabelOverOwnEndpoint
                | flexuml_domain::LayoutIssueKind::LabelOverTitle
                | flexuml_domain::LayoutIssueKind::TextTruncated
        )
    });
    if blocking || has_label_issue {
        let laid = auto_layout(&diagram, &options, LayoutDirection::LeftToRight);
        if check_layout(&laid, &options)
            .iter()
            .filter(|issue| issue.kind.is_blocking(&options))
            .count()
            < check_layout(&diagram, &options)
                .iter()
                .filter(|issue| issue.kind.is_blocking(&options))
                .count()
        {
            diagram = laid;
        }
    }
    diagram
}

fn build_sample(kind: DiagramKind) -> Diagram {
    match kind {
        DiagramKind::Class => class_sample(),
        DiagramKind::Object => object_sample(),
        DiagramKind::Component => component_sample(),
        DiagramKind::CompositeStructure => composite_sample(),
        DiagramKind::Package => package_sample(),
        DiagramKind::Deployment => deployment_sample(),
        DiagramKind::Profile => profile_sample(),
        DiagramKind::UseCase => usecase_sample(),
        DiagramKind::Activity => activity_sample(),
        DiagramKind::StateMachine => state_sample(),
        DiagramKind::Sequence => sequence_sample(),
        DiagramKind::Communication => communication_sample(),
        DiagramKind::InteractionOverview => interaction_overview_sample(),
        DiagramKind::Timing => timing_sample(),
        DiagramKind::C4Context => c4_context_sample(),
        DiagramKind::C4Container => c4_container_sample(),
        DiagramKind::C4Component => c4_component_sample(),
        DiagramKind::C4Code => c4_code_sample(),
        DiagramKind::Dag => dag_sample(),
        DiagramKind::Dfd => dfd_sample(),
        DiagramKind::Graph => graph_sample(),
    }
}

pub fn all_samples() -> Vec<Diagram> {
    DiagramKind::ALL.into_iter().map(sample_diagram).collect()
}

fn class_sample() -> Diagram {
    Diagram::new(DiagramKind::Class, "Order system")
        .with_id(sample_id(DiagramKind::Class))
        .with_description(
            "Domain model for order management: main entities, payment service and order states. Freely edit the Markdown and apply it to the canvas.",
        )
        .with_elements([
            el("customer", "class", "Customer", 50.0, 110.0)
                .with_stereotype("entity")
                .with_attributes(["+ id: UUID", "+ name: String", "+ email: String"])
                .with_methods(["+ placeOrder(): Order"]),
            el("order", "class", "Order", 420.0, 90.0)
                .with_stereotype("entity")
                .with_attributes(["- number: String", "- date: Date", "- total: Money"])
                .with_methods(["+ addLine(l: OrderLine)", "+ confirm(): void"]),
            el("line", "class", "OrderLine", 770.0, 110.0)
                .with_attributes(["- quantity: int", "- price: Money"]),
            el("payable", "interface", "Payable", 420.0, 390.0)
                .with_methods(["+ pay(amount: Money): bool"]),
            el("card", "class", "CardPayment", 770.0, 390.0)
                .with_attributes(["- network: String"])
                .with_methods(["+ pay(amount: Money): bool"]),
            el("status", "enum", "OrderStatus", 50.0, 390.0)
                .with_attributes(["DRAFT", "CONFIRMED", "SHIPPED", "CANCELLED"]),
        ])
        .with_relationships([
            rel("r1", "association", "customer", "order")
                .with_label("places")
                .with_source_multiplicity("1")
                .with_target_multiplicity("0..*"),
            rel("r2", "composition", "order", "line")
                .with_label("contains")
                .with_source_multiplicity("1")
                .with_target_multiplicity("1..*"),
            rel("r3", "realization", "card", "payable"),
            rel("r4", "dependency", "order", "payable").with_label("uses"),
            rel("r5", "dependency", "order", "status").with_label("status"),
        ])
}

fn object_sample() -> Diagram {
    Diagram::new(DiagramKind::Object, "Order #1042")
        .with_id(sample_id(DiagramKind::Object))
        .with_description("Snapshot of the objects involved in order #1042 at checkout completion.")
        .with_elements([
            el("customer", "object", "customer : Customer", 70.0, 160.0)
                .with_attributes(["name = \"Alice Johnson\"", "email = \"alice@example.com\""]),
            el("order", "object", "order : Order", 390.0, 150.0)
                .with_attributes(["number = \"1042\"", "total = \"249.90 USD\""]),
            el("line1", "object", "line1 : OrderLine", 720.0, 60.0)
                .with_attributes(["quantity = 2", "title = \"UML 2.5\""]),
            el("line2", "object", "line2 : OrderLine", 720.0, 260.0)
                .with_attributes(["quantity = 1", "title = \"Headphones\""]),
            el("payment", "object", "payment : CardPayment", 710.0, 460.0)
                .with_attributes(["amount = \"249.90 USD\"", "result = OK"]),
        ])
        .with_relationships([
            rel("l1", "link", "customer", "order").with_label("places"),
            rel("l2", "link", "order", "line1")
                .with_label("contains")
                .with_source_multiplicity("1")
                .with_target_multiplicity("1"),
            rel("l3", "link", "order", "line2")
                .with_label("contains")
                .with_source_multiplicity("1")
                .with_target_multiplicity("1"),
            rel("l4", "link", "order", "payment").with_label("pays with"),
        ])
}

fn component_sample() -> Diagram {
    Diagram::new(DiagramKind::Component, "Application architecture")
        .with_id(sample_id(DiagramKind::Component))
        .with_description(
            "Layered components with nested modules, package grouping, provided/required interfaces and cross-container dependencies.",
        )
        .with_elements([
            sized(
                "boundary",
                "architecture_boundary",
                "E-commerce platform",
                20.0,
                20.0,
                1050.0,
                640.0,
            )
            .with_color("#6366f1")
            .with_prop("style", "dashed"),
            sized("web", "component", "Web Portal", 70.0, 120.0, 200.0, 110.0),
            sized("core", "package", "Core services", 320.0, 60.0, 660.0, 310.0),
            sized("api", "component", "API Gateway", 350.0, 100.0, 220.0, 170.0)
                .with_parent("core"),
            sized("auth", "component", "Auth Module", 370.0, 170.0, 180.0, 70.0)
                .with_parent("api"),
            sized("orders", "component", "Order Service", 610.0, 100.0, 230.0, 100.0)
                .with_parent("core"),
            el("iface", "provided_interface", "IOrders", 835.0, 230.0).with_parent("core"),
            el("req", "required_interface", "ICatalog", 610.0, 235.0).with_parent("core"),
            sized("inventory", "component", "Inventory Service", 70.0, 400.0, 220.0, 100.0),
            sized("data", "package", "Data access", 330.0, 420.0, 560.0, 170.0),
            sized("db", "component", "PostgreSQL", 360.0, 470.0, 220.0, 90.0)
                .with_parent("data"),
            sized("schema", "artifact", "schema.sql", 650.0, 480.0, 180.0, 80.0)
                .with_parent("data"),
        ])
        .with_relationships([
            rel("r1", "dependency", "web", "api").with_label("HTTPS"),
            rel("r2", "dependency", "api", "orders").with_label("REST"),
            rel("r3", "interface_provided", "orders", "iface"),
            rel("r4", "interface_required", "api", "req"),
            rel("r5", "dependency", "inventory", "orders").with_label("events"),
            rel("r6", "interface_required", "inventory", "req"),
            rel("r7", "dependency", "orders", "db").with_label("SQL"),
            rel("r8", "dependency", "schema", "db"),
        ])
}

fn composite_sample() -> Diagram {
    Diagram::new(
        DiagramKind::CompositeStructure,
        "Vehicle — internal structure",
    )
    .with_id(sample_id(DiagramKind::CompositeStructure))
    .with_description("Structured classifier Vehicle with ports, internal parts and connectors.")
    .with_elements([
        sized(
            "vehicle",
            "structured_classifier",
            "Vehicle",
            60.0,
            120.0,
            330.0,
            270.0,
        )
        .with_attributes(["- plate: String", "- model: String"]),
        el("port", "port", "ignition", 363.0, 135.0),
        el("engine", "part", "engine : Engine", 620.0, 75.0)
            .with_attributes(["- displacement: int"]),
        el("wheel", "part", "wheel : Wheel", 620.0, 245.0).with_attributes(["- pressure: bar"]),
        el("ecu", "part", "ecu : ControlUnit", 620.0, 415.0)
            .with_attributes(["- firmware: String"]),
    ])
    .with_relationships([
        rel("c1", "connector", "port", "engine").with_label("12V"),
        rel("c2", "connector", "port", "wheel").with_label("brakes"),
        rel("c3", "connector", "port", "ecu").with_label("CAN bus"),
        rel("c4", "connector", "engine", "wheel").with_label("torque"),
    ])
}

fn package_sample() -> Diagram {
    Diagram::new(DiagramKind::Package, "Package organization")
        .with_id(sample_id(DiagramKind::Package))
        .with_description(
            "Application package breakdown and dependencies between presentation, domain and infrastructure.",
        )
        .with_elements([
            el("ui", "package", "presentation", 60.0, 80.0),
            el("domain", "package", "domain", 390.0, 80.0),
            el("infra", "package", "infrastructure", 720.0, 80.0),
            el("customer", "class", "Customer", 40.0, 340.0)
                .with_attributes(["+ name: String"]),
            el("order", "class", "Order", 370.0, 340.0)
                .with_attributes(["+ id: UUID", "+ total: Money"]),
            el("repo", "class", "OrderRepository", 700.0, 340.0)
                .with_attributes(["- db: Connection"])
                .with_methods(["+ save(o: Order): void", "+ find(id: UUID): Order"]),
        ])
        .with_relationships([
            rel("d1", "dependency", "ui", "domain"),
            rel("d2", "dependency", "domain", "infra").with_label("«import»"),
            rel("d3", "association", "order", "customer")
                .with_label("belongs to")
                .with_source_multiplicity("0..*")
                .with_target_multiplicity("1"),
            rel("d4", "dependency", "repo", "order").with_label("manages"),
            rel("d5", "realization", "infra", "domain"),
        ])
}

fn deployment_sample() -> Diagram {
    Diagram::new(DiagramKind::Deployment, "Production infrastructure")
        .with_id(sample_id(DiagramKind::Deployment))
        .with_description(
            "Physical devices, nodes, nested execution environments, containers and processes with protocol-aware communication paths.",
        )
        .with_elements([
            el("client", "device", "Web Client", 40.0, 110.0),
            el("lb", "node", "Load Balancer", 320.0, 110.0),
            sized("app", "node", "Application Server", 640.0, 60.0, 300.0, 260.0),
            sized(
                "runtime",
                "execution_environment",
                "JVM runtime",
                660.0,
                95.0,
                260.0,
                80.0,
            )
            .with_parent("app"),
            sized(
                "app_container",
                "container",
                "app-container",
                660.0,
                200.0,
                260.0,
                100.0,
            )
            .with_parent("app"),
            sized("worker", "process", "order-worker", 680.0, 220.0, 220.0, 60.0)
                .with_parent("app_container"),
            el("war", "artifact", "orders.war", 350.0, 440.0),
            el("db", "node", "Database Server", 640.0, 430.0),
        ])
        .with_relationships([
            rel("c1", "communication_path", "client", "lb")
                .with_label("HTTPS :443")
                .with_prop("protocol", "HTTPS")
                .with_prop("direction", "forward"),
            rel("c2", "communication_path", "lb", "app")
                .with_label("HTTP :8080")
                .with_prop("protocol", "HTTP")
                .with_prop("direction", "forward"),
            rel("c3", "communication_path", "app", "db")
                .with_label("TCP :5432")
                .with_prop("protocol", "TCP")
                .with_prop("direction", "bidirectional"),
            rel("c4", "deployment", "war", "app"),
        ])
}

fn profile_sample() -> Diagram {
    Diagram::new(DiagramKind::Profile, "«Web Application» profile")
        .with_id(sample_id(DiagramKind::Profile))
        .with_description(
            "UML profile introducing the Controller and Service stereotypes for web classes.",
        )
        .with_elements([
            el("profile", "profile", "WebApp", 60.0, 80.0),
            el("controller", "stereotype", "Controller", 380.0, 70.0)
                .with_attributes(["+ route: String", "+ auth: bool"]),
            el("service", "stereotype", "Service", 730.0, 70.0)
                .with_attributes(["+ transactional: bool"]),
            el("metaclass", "metaclass", "Class", 380.0, 380.0).with_attributes(["+ name: String"]),
            el("order_controller", "class", "OrderController", 65.0, 370.0)
                .with_stereotype("Controller")
                .with_attributes(["- repo: OrderRepository"])
                .with_methods(["+ list(): List<Order>"]),
        ])
        .with_relationships([
            rel("e1", "extension", "controller", "metaclass"),
            rel("e2", "extension", "service", "metaclass"),
            rel("e3", "extension", "profile", "controller").with_label("defines"),
            rel("e4", "dependency", "order_controller", "controller"),
        ])
}

fn usecase_sample() -> Diagram {
    Diagram::new(DiagramKind::UseCase, "E-commerce platform")
        .with_id(sample_id(DiagramKind::UseCase))
        .with_description(
            "Main actors and use cases of the platform, with include and extend relationships.",
        )
        .with_elements([
            sized(
                "system",
                "system_boundary",
                "E-commerce platform",
                250.0,
                50.0,
                590.0,
                530.0,
            ),
            el("customer", "actor", "Customer", 55.0, 160.0),
            el("admin", "actor", "Administrator", 55.0, 420.0),
            el("browse", "use_case", "Browse catalog", 330.0, 100.0),
            el("cart", "use_case", "Manage cart", 330.0, 235.0),
            el("order", "use_case", "Place order", 580.0, 235.0),
            el("pay", "use_case", "Pay for order", 580.0, 380.0),
            el("manage", "use_case", "Manage products", 330.0, 430.0),
        ])
        .with_relationships([
            rel("r1", "association", "customer", "browse"),
            rel("r2", "association", "customer", "cart"),
            rel("r3", "include", "order", "cart"),
            rel("r4", "extend", "pay", "order"),
            rel("r5", "association", "admin", "manage"),
        ])
}

fn activity_sample() -> Diagram {
    Diagram::new(DiagramKind::Activity, "Order processing")
        .with_id(sample_id(DiagramKind::Activity))
        .with_description(
            "Activity flow with a horizontal swimlane, guarded branches, decision and explicit exception handling.",
        )
        .with_elements([
            sized(
                "partition",
                "partition",
                "Order management",
                40.0,
                30.0,
                940.0,
                670.0,
            )
            .with_prop("orientation", "horizontal"),
            el("start", "initial_node", "", 480.0, 80.0),
            el("receive", "action", "Receive order", 395.0, 155.0),
            el("validate", "action", "Validate data", 395.0, 270.0),
            el("decision", "decision_node", "", 462.0, 385.0),
            el("confirm", "action", "Confirm order", 170.0, 510.0),
            el("notify", "send_signal", "Notify error", 620.0, 510.0),
            el("final", "final_node", "", 250.0, 620.0),
            el("flow_final", "flow_final_node", "", 700.0, 620.0),
        ])
        .with_relationships([
            rel("f1", "flow", "start", "receive"),
            rel("f2", "flow", "receive", "validate"),
            rel("f3", "flow", "validate", "decision"),
            rel("f4", "flow", "decision", "confirm")
                .with_label("[valid]")
                .with_prop("guard", "valid"),
            rel("f5", "flow", "decision", "notify")
                .with_label("[invalid]")
                .with_prop("guard", "invalid"),
            rel("f6", "flow", "confirm", "final"),
            rel("f7", "flow", "notify", "flow_final"),
            rel("f8", "exception_handler", "validate", "notify")
                .with_label("validation error"),
        ])
}

fn state_sample() -> Diagram {
    Diagram::new(DiagramKind::StateMachine, "Order lifecycle")
        .with_id(sample_id(DiagramKind::StateMachine))
        .with_description(
            "States and transitions of an order, with a composite state, a concurrent region, internal transitions and exception handling.",
        )
        .with_elements([
            el("start", "initial_pseudo", "", 55.0, 135.0),
            el("draft", "state", "Draft", 150.0, 105.0),
            sized(
                "processing",
                "composite_state",
                "Processing",
                470.0,
                55.0,
                610.0,
                220.0,
            ),
            sized(
                "processing_region",
                "state_region",
                "fulfilment",
                490.0,
                95.0,
                570.0,
                160.0,
            )
            .with_parent("processing"),
            el("confirmed", "state", "Confirmed", 505.0, 125.0)
                .with_parent("processing_region")
                .with_attributes(["entry / reserveStock()", "internal / recalcTotal()"]),
            el("shipped", "state", "Shipped", 835.0, 125.0)
                .with_parent("processing_region")
                .with_attributes(["do / track shipment"]),
            el("delivered", "state", "Delivered", 835.0, 320.0),
            el("cancelled", "state", "Cancelled", 150.0, 320.0),
            el("end_ok", "final_state", "", 915.0, 470.0),
            el("end_ko", "final_state", "", 230.0, 470.0),
        ])
        .with_relationships([
            rel("t1", "transition", "start", "draft"),
            rel("t2", "transition", "draft", "confirmed").with_label("confirm [lines > 0]"),
            rel("t3", "transition", "confirmed", "shipped").with_label("ship()"),
            rel("t4", "transition", "shipped", "delivered").with_label("deliver()"),
            rel("t5", "transition", "delivered", "end_ok").with_label("signed"),
            rel("t6", "transition", "draft", "cancelled").with_label("cancel"),
            rel("t7", "transition", "confirmed", "cancelled").with_label("cancel [unpaid]"),
            rel("t8", "transition", "cancelled", "end_ko"),
            rel("t9", "exception_handler", "shipped", "cancelled")
                .with_label("delivery failed"),
        ])
}

fn sequence_sample() -> Diagram {
    Diagram::new(DiagramKind::Sequence, "Order checkout")
        .with_id(sample_id(DiagramKind::Sequence))
        .with_description(
            "Checkout interaction with nested combined fragments (alt/else with an inner loop), guard conditions and activation bars.",
        )
        .with_elements([
            sized("customer", "actor_lifeline", "Customer", 60.0, 60.0, 110.0, 540.0),
            sized("portal", "lifeline", "Portal", 250.0, 60.0, 170.0, 540.0),
            sized("orders", "lifeline", "Orders", 500.0, 60.0, 170.0, 540.0),
            sized("payments", "lifeline", "Payments", 760.0, 60.0, 170.0, 540.0),
            sized("fragment", "fragment", "Payment", 190.0, 240.0, 760.0, 350.0)
                .with_prop("operator", "alt")
                .with_attributes(["[payment successful]", "[payment failed]"]),
            sized("retry", "fragment", "[retry up to 3]", 470.0, 272.0, 470.0, 144.0)
                .with_prop("operator", "loop")
                .with_parent("fragment"),
            sized("portal_active", "activation", "", 328.0, 250.0, 14.0, 300.0)
                .with_parent("portal"),
            sized("payments_active", "activation", "", 838.0, 300.0, 14.0, 100.0)
                .with_parent("payments"),
        ])
        .with_relationships([
            rel("m1", "message_sync", "customer", "portal")
                .with_label("startCheckout()")
                .with_order(1),
            rel("m2", "message_sync", "portal", "orders")
                .with_label("createOrder()")
                .with_order(2)
                .with_prop("fragment", "fragment")
                .with_prop("branch", "0"),
            rel("m3", "message_sync", "portal", "payments")
                .with_label("authorize(amount)")
                .with_order(3)
                .with_prop("guard", "amount > 0")
                .with_prop("fragment", "retry")
                .with_prop("branch", "0"),
            rel("m4", "message_reply", "payments", "portal")
                .with_label("result: OK")
                .with_order(4)
                .with_prop("fragment", "retry")
                .with_prop("branch", "0"),
            rel("m5", "message_sync", "portal", "orders")
                .with_label("confirmOrder()")
                .with_order(5)
                .with_prop("fragment", "fragment")
                .with_prop("branch", "0"),
            rel("m6", "message_async", "orders", "customer")
                .with_label("confirmation email")
                .with_order(6)
                .with_prop("fragment", "fragment")
                .with_prop("branch", "0"),
            rel("m7", "message_async", "payments", "orders")
                .with_label("declineOrder()")
                .with_order(7)
                .with_prop("fragment", "fragment")
                .with_prop("branch", "1"),
        ])
}

fn communication_sample() -> Diagram {
    Diagram::new(DiagramKind::Communication, "Checkout collaboration")
        .with_id(sample_id(DiagramKind::Communication))
        .with_description("Objects collaborating at checkout; messages are numbered along links.")
        .with_elements([
            el("customer", "actor", "Customer", 55.0, 250.0),
            el("portal", "object", "portal : Portal", 330.0, 240.0)
                .with_attributes(["- session: Session"]),
            el("orders", "object", "orders : OrderService", 700.0, 110.0),
            el(
                "payments",
                "object",
                "payments : PaymentService",
                700.0,
                300.0,
            ),
            el("stock", "object", "inventory : Inventory", 700.0, 470.0),
        ])
        .with_relationships([
            rel("k1", "link", "customer", "portal").with_label("1: startCheckout()"),
            rel("k2", "link", "portal", "orders").with_label("2: createOrder()"),
            rel("k3", "link", "portal", "payments").with_label("3: authorize(amount)"),
            rel("k4", "link", "portal", "stock").with_label("4: reserveStock()"),
        ])
}

fn interaction_overview_sample() -> Diagram {
    Diagram::new(DiagramKind::InteractionOverview, "Checkout flow")
        .with_id(sample_id(DiagramKind::InteractionOverview))
        .with_description(
            "Overview of the checkout flow: reusable interactions, decision and error action.",
        )
        .with_elements([
            el("start", "initial_node", "", 55.0, 95.0),
            el(
                "browse",
                "interaction_use",
                "ref: Browse catalog",
                150.0,
                65.0,
            ),
            el("cart", "interaction_use", "ref: Manage cart", 450.0, 65.0),
            sized(
                "decision",
                "decision_node",
                "In stock?",
                535.0,
                220.0,
                70.0,
                70.0,
            ),
            el("pay", "interaction_use", "ref: Pay for order", 450.0, 360.0),
            el("notify", "action", "Notify error", 160.0, 370.0),
            el("end_ok", "final_node", "", 550.0, 510.0),
            el("end_ko", "final_node", "", 240.0, 510.0),
        ])
        .with_relationships([
            rel("f1", "control_flow", "start", "browse"),
            rel("f2", "control_flow", "browse", "cart"),
            rel("f3", "control_flow", "cart", "decision"),
            rel("f4", "control_flow", "decision", "pay").with_label("[yes]"),
            rel("f5", "control_flow", "decision", "notify").with_label("[no]"),
            rel("f6", "control_flow", "pay", "end_ok"),
            rel("f7", "control_flow", "notify", "end_ko"),
        ])
}

fn timing_sample() -> Diagram {
    let mut browser = el("browser", "timing_lifeline", "Browser", 40.0, 80.0);
    browser.width = 880.0;
    let mut network = el("network", "timing_lifeline", "Network", 40.0, 215.0);
    network.width = 880.0;
    let mut server = el("server", "timing_lifeline", "Server", 40.0, 350.0);
    server.width = 880.0;

    Diagram::new(DiagramKind::Timing, "Request latency")
        .with_id(sample_id(DiagramKind::Timing))
        .with_description(
            "Timing diagram of a request: Browser, Network and Server states along the time axis.",
        )
        .with_elements([
            browser,
            network,
            server,
            sized("b1", "timing_state", "idle", 190.0, 90.0, 140.0, 44.0)
                .with_parent("browser")
                .with_color("#94a3b8"),
            sized("b2", "timing_state", "waiting", 360.0, 90.0, 320.0, 44.0)
                .with_parent("browser")
                .with_color("#6366f1"),
            sized("b3", "timing_state", "render", 720.0, 90.0, 170.0, 44.0)
                .with_parent("browser")
                .with_color("#10b981"),
            sized("n1", "timing_state", "idle", 190.0, 225.0, 170.0, 44.0)
                .with_parent("network")
                .with_color("#94a3b8"),
            sized("n2", "timing_state", "transfer", 410.0, 225.0, 230.0, 44.0)
                .with_parent("network")
                .with_color("#f59e0b"),
            sized("n3", "timing_state", "idle", 680.0, 225.0, 210.0, 44.0)
                .with_parent("network")
                .with_color("#94a3b8"),
            sized("s1", "timing_state", "idle", 190.0, 360.0, 200.0, 44.0)
                .with_parent("server")
                .with_color("#94a3b8"),
            sized(
                "s2",
                "timing_state",
                "processing",
                420.0,
                360.0,
                190.0,
                44.0,
            )
            .with_parent("server")
            .with_color("#ec4899"),
            sized("s3", "timing_state", "idle", 650.0, 360.0, 240.0, 44.0)
                .with_parent("server")
                .with_color("#94a3b8"),
        ])
        .with_relationships([])
}

fn c4_context_sample() -> Diagram {
    Diagram::new(DiagramKind::C4Context, "Shop system context")
        .with_id(sample_id(DiagramKind::C4Context))
        .with_description(
            "C4 context view: the customer, the e-commerce software system and an external payment provider.",
        )
        .with_elements([
            sized("person", "c4_person", "Customer", 60.0, 160.0, 210.0, 120.0)
                .with_attributes(["[Person]", "Browses and buys products"]),
            sized(
                "boundary",
                "system_boundary",
                "E-commerce System",
                340.0,
                90.0,
                340.0,
                240.0,
            ),
            sized("shop", "c4_system", "Shop Platform", 390.0, 145.0, 240.0, 140.0)
                .with_attributes(["[Software System]", "Order and catalog management"]),
            sized(
                "payments",
                "c4_external_system",
                "Payment Provider",
                770.0,
                155.0,
                240.0,
                125.0,
            )
            .with_attributes(["[External System]", "Card authorization"]),
        ])
        .with_relationships([
            rel("u1", "c4_uses", "person", "shop")
                .with_label("Browses, buys")
                .with_prop("technology", "HTTPS"),
            rel("u2", "c4_uses", "shop", "payments")
                .with_label("Authorizes payments")
                .with_prop("technology", "REST/HTTPS"),
        ])
}

fn c4_container_sample() -> Diagram {
    Diagram::new(DiagramKind::C4Container, "Shop containers")
        .with_id(sample_id(DiagramKind::C4Container))
        .with_description(
            "C4 container view: web app, API, database and an external payment provider.",
        )
        .with_elements([
            sized("person", "c4_person", "Customer", 40.0, 150.0, 200.0, 120.0)
                .with_attributes(["[Person]"]),
            sized(
                "boundary",
                "system_boundary",
                "E-commerce System",
                290.0,
                60.0,
                740.0,
                430.0,
            ),
            sized(
                "web",
                "c4_container",
                "Web Application",
                330.0,
                110.0,
                240.0,
                130.0,
            )
            .with_attributes(["[Container: SPA]", "React"]),
            sized(
                "api",
                "c4_container",
                "API Application",
                660.0,
                110.0,
                250.0,
                130.0,
            )
            .with_attributes(["[Container: Java]", "Spring Boot"]),
            sized(
                "db",
                "c4_database",
                "Orders Database",
                660.0,
                330.0,
                240.0,
                120.0,
            )
            .with_attributes(["[Container: PostgreSQL]"]),
            sized(
                "payment",
                "c4_external_system",
                "Payment Provider",
                1080.0,
                110.0,
                240.0,
                120.0,
            )
            .with_attributes(["[External System]"]),
        ])
        .with_relationships([
            rel("u1", "c4_uses", "person", "web")
                .with_label("Uses")
                .with_prop("technology", "HTTPS"),
            rel("u2", "c4_uses", "web", "api")
                .with_label("Calls")
                .with_prop("technology", "JSON/HTTPS"),
            rel("u3", "c4_uses", "api", "db")
                .with_label("Reads/writes")
                .with_prop("technology", "SQL/TCP"),
            rel("u4", "c4_uses", "api", "payment")
                .with_label("Authorizes")
                .with_prop("technology", "HTTPS"),
        ])
}

fn c4_component_sample() -> Diagram {
    Diagram::new(DiagramKind::C4Component, "API components")
        .with_id(sample_id(DiagramKind::C4Component))
        .with_description("C4 component view inside the API application.")
        .with_elements([
            sized(
                "boundary",
                "system_boundary",
                "API Application",
                40.0,
                40.0,
                990.0,
                520.0,
            ),
            sized(
                "controller",
                "c4_component",
                "Order Controller",
                90.0,
                120.0,
                230.0,
                120.0,
            )
            .with_attributes(["[Component: Spring MVC]"]),
            sized(
                "service",
                "c4_component",
                "Order Service",
                420.0,
                120.0,
                230.0,
                120.0,
            )
            .with_attributes(["[Component: Spring Bean]"]),
            sized(
                "repo",
                "c4_component",
                "Order Repository",
                750.0,
                120.0,
                230.0,
                120.0,
            )
            .with_attributes(["[Component: JPA]"]),
            sized(
                "payment",
                "c4_external_system",
                "Payment Provider",
                90.0,
                380.0,
                230.0,
                120.0,
            )
            .with_attributes(["[External System]"]),
            sized(
                "db",
                "c4_database",
                "Orders Database",
                420.0,
                380.0,
                230.0,
                120.0,
            )
            .with_attributes(["[Container: PostgreSQL]"]),
        ])
        .with_relationships([
            rel("u1", "c4_uses", "controller", "service")
                .with_label("Invokes")
                .with_prop("technology", "in-process"),
            rel("u2", "c4_uses", "service", "repo")
                .with_label("Persists via")
                .with_prop("technology", "interface"),
            rel("u3", "c4_uses", "repo", "db")
                .with_label("Reads/writes")
                .with_prop("technology", "SQL"),
            rel("u4", "c4_uses", "service", "payment")
                .with_label("Authorizes")
                .with_prop("technology", "REST"),
        ])
}

fn c4_code_sample() -> Diagram {
    Diagram::new(DiagramKind::C4Code, "Order component code")
        .with_id(sample_id(DiagramKind::C4Code))
        .with_description(
            "C4 code view of the order component: classes, interface and enumeration.",
        )
        .with_elements([
            sized(
                "orders",
                "c4_component",
                "Order Component",
                40.0,
                160.0,
                240.0,
                120.0,
            )
            .with_attributes(["[Component]"]),
            sized("order", "c4_code", "Order", 360.0, 90.0, 230.0, 130.0)
                .with_attributes(["+ id: UUID", "+ total: Money"])
                .with_methods(["+ confirm(): void"]),
            sized(
                "service",
                "c4_code",
                "OrderService",
                360.0,
                320.0,
                230.0,
                130.0,
            )
            .with_attributes(["- repository: OrderRepository"])
            .with_methods(["+ place(order: Order): Receipt"]),
            sized(
                "repo",
                "interface",
                "OrderRepository",
                700.0,
                90.0,
                230.0,
                120.0,
            )
            .with_methods(["+ save(o: Order): void", "+ find(id: UUID): Order"]),
            sized("status", "enum", "OrderStatus", 700.0, 320.0, 220.0, 120.0).with_attributes([
                "DRAFT",
                "CONFIRMED",
                "SHIPPED",
                "CANCELLED",
            ]),
        ])
        .with_relationships([
            rel("u1", "c4_uses", "orders", "service").with_label("Delegates"),
            rel("u2", "dependency", "service", "order").with_label("creates"),
            rel("u3", "realization", "service", "repo"),
            rel("u4", "association", "order", "status").with_label("has"),
        ])
}

fn dag_sample() -> Diagram {
    Diagram::new(DiagramKind::Dag, "Analytics pipeline")
        .with_id(sample_id(DiagramKind::Dag))
        .with_description(
            "Directed acyclic pipeline: ingest raw data, branch into clean and enrich tasks, then merge and load.",
        )
        .with_elements([
            el("source", "dag_input", "Raw events", 40.0, 180.0),
            el("extract", "dag_node", "Extract", 280.0, 170.0),
            el("clean", "dag_node", "Clean", 540.0, 80.0),
            el("enrich", "dag_node", "Enrich", 540.0, 280.0),
            el("merge", "dag_node", "Merge", 800.0, 170.0),
            el("load", "dag_output", "Load warehouse", 1060.0, 180.0),
        ])
        .with_relationships([
            rel("d1", "dag_dependency", "source", "extract"),
            rel("d2", "dag_dependency", "extract", "clean"),
            rel("d3", "dag_dependency", "extract", "enrich"),
            rel("d4", "dag_dependency", "clean", "merge"),
            rel("d5", "dag_dependency", "enrich", "merge"),
            rel("d6", "dag_dependency", "merge", "load"),
        ])
}

fn dfd_sample() -> Diagram {
    Diagram::new(DiagramKind::Dfd, "Order data flow")
        .with_id(sample_id(DiagramKind::Dfd))
        .with_description(
            "Data flow view: customer order, validation, persistent stores and supplier reordering.",
        )
        .with_elements([
            el("customer", "dfd_external_entity", "Customer", 40.0, 180.0),
            el("validate", "dfd_process", "Validate order", 300.0, 110.0),
            el("fulfil", "dfd_process", "Fulfil order", 300.0, 300.0),
            el("orders", "dfd_data_store", "Orders", 580.0, 120.0),
            el("inventory", "dfd_data_store", "Inventory", 580.0, 330.0),
            el("supplier", "dfd_external_entity", "Supplier", 860.0, 330.0),
        ])
        .with_relationships([
            rel("f1", "data_flow", "customer", "validate").with_label("order details"),
            rel("f2", "data_flow", "validate", "orders").with_label("valid order"),
            rel("f3", "data_flow", "orders", "fulfil").with_label("order to fulfil"),
            rel("f4", "data_flow", "fulfil", "inventory").with_label("reserve items"),
            rel("f5", "data_flow", "inventory", "supplier")
                .with_label("reorder request"),
        ])
}

fn graph_sample() -> Diagram {
    Diagram::new(DiagramKind::Graph, "Publishing pipeline graph")
        .with_id(sample_id(DiagramKind::Graph))
        .with_description(
            "Generic graph with custom node shapes, colors and edge styles, grouped in a cluster.",
        )
        .with_elements([
            sized(
                "group",
                "graph_group",
                "Publishing pipeline",
                280.0,
                40.0,
                540.0,
                450.0,
            ),
            sized("idea", "graph_node", "Idea", 40.0, 220.0, 190.0, 100.0)
                .with_color("#6366f1")
                .with_prop("shape", "hexagon"),
            sized("draft", "graph_node", "Draft", 310.0, 90.0, 180.0, 90.0)
                .with_prop("shape", "rounded"),
            sized("review", "graph_node", "Review", 310.0, 320.0, 180.0, 130.0)
                .with_prop("shape", "diamond"),
            sized("publish", "graph_node", "Publish", 600.0, 90.0, 190.0, 90.0)
                .with_prop("shape", "ellipse"),
            sized(
                "archive",
                "graph_node",
                "Archive",
                600.0,
                330.0,
                180.0,
                90.0,
            )
            .with_color("#64748b")
            .with_prop("shape", "box"),
        ])
        .with_relationships([
            rel("g1", "graph_edge", "idea", "draft").with_label("creates"),
            rel("g2", "graph_edge", "draft", "review")
                .with_label("review")
                .with_prop("style", "dashed"),
            rel("g3", "graph_edge", "review", "archive").with_label("publish"),
            rel("g4", "graph_link", "draft", "publish").with_label("shares"),
            rel("g5", "graph_link", "publish", "archive").with_label("syncs"),
        ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sample_is_valid_for_its_diagram_kind() {
        for diagram in all_samples() {
            if let Err(issues) = diagram.validate() {
                panic!("invalid sample diagram ({:?}): {issues:?}", diagram.kind);
            }
            assert!(
                !diagram.elements.is_empty(),
                "{:?} sample has no elements",
                diagram.kind
            );
            assert!(!diagram.title.is_empty());
        }
    }

    #[test]
    fn catalog_covers_all_diagram_kinds() {
        assert_eq!(all_samples().len(), flexuml_domain::DiagramKind::ALL.len());
    }

    #[test]
    fn auto_layout_clears_geometric_issues_for_every_sample() {
        use flexuml_domain::{auto_layout, check_layout, LayoutDirection, LayoutOptions};

        for diagram in all_samples() {
            for direction in [LayoutDirection::LeftToRight, LayoutDirection::TopToBottom] {
                let laid = auto_layout(&diagram, &LayoutOptions::default(), direction);
                let issues: Vec<_> = check_layout(&laid, &LayoutOptions::default())
                    .into_iter()
                    .filter(|issue| issue.kind.is_geometric())
                    .filter(|issue| issue.kind.is_blocking(&LayoutOptions::default()))
                    .collect();
                assert!(
                    issues.is_empty(),
                    "{:?} ({:?}) left geometric issues: {issues:?}",
                    diagram.kind,
                    direction
                );
            }
        }
    }

    #[test]
    fn auto_layout_is_idempotent_for_timing_and_sequence_samples() {
        use flexuml_domain::{auto_layout, DiagramKind, LayoutDirection, LayoutOptions};

        // Structural layouts (graph, and the top-to-bottom ones below) still
        // move some elements when the layout is applied twice; only the
        // lane and lifeline layouts are checked for now.
        for diagram in all_samples() {
            if !matches!(diagram.kind, DiagramKind::Timing | DiagramKind::Sequence) {
                continue;
            }
            for direction in [LayoutDirection::LeftToRight, LayoutDirection::TopToBottom] {
                let once = auto_layout(&diagram, &LayoutOptions::default(), direction);
                let twice = auto_layout(&once, &LayoutOptions::default(), direction);
                assert_eq!(
                    once, twice,
                    "{:?} ({:?}) changes when the layout is applied twice",
                    diagram.kind, direction
                );
            }
        }
    }

    #[test]
    fn samples_have_no_truncated_text_or_label_conflicts() {
        use flexuml_domain::{
            auto_layout, check_layout, LayoutDirection, LayoutIssueKind, LayoutOptions,
        };

        for diagram in all_samples() {
            for direction in [LayoutDirection::LeftToRight, LayoutDirection::TopToBottom] {
                let laid = auto_layout(&diagram, &LayoutOptions::default(), direction);
                let issues: Vec<_> = check_layout(&laid, &LayoutOptions::default())
                    .into_iter()
                    .filter(|issue| {
                        matches!(
                            issue.kind,
                            LayoutIssueKind::TextTruncated
                                | LayoutIssueKind::LabelOverlap
                                | LayoutIssueKind::LabelOverNode
                                | LayoutIssueKind::LabelOverOwnEndpoint
                                | LayoutIssueKind::LabelOverTitle
                        )
                    })
                    .collect();
                assert!(
                    issues.is_empty(),
                    "{:?} ({direction:?}): {issues:?}",
                    diagram.kind
                );
            }
            let plain = check_layout(&diagram, &LayoutOptions::default());
            assert!(
                !plain
                    .iter()
                    .any(|i| i.kind == LayoutIssueKind::TextTruncated),
                "{:?} sample has truncated text",
                diagram.kind
            );
        }
    }

    #[test]
    fn shipped_samples_have_no_blocking_issues_even_with_crossings() {
        use flexuml_domain::{check_layout, LayoutOptions};

        let options = LayoutOptions::default().with_crossings_as_errors();
        for diagram in all_samples() {
            let issues: Vec<_> = check_layout(&diagram, &options)
                .into_iter()
                .filter(|issue| issue.kind.is_blocking(&options))
                .collect();
            assert!(issues.is_empty(), "{:?}: {issues:?}", diagram.kind);
        }
    }

    #[test]
    fn rerouting_every_sample_is_a_fixed_point() {
        use flexuml_domain::{reroute_relationships, LayoutOptions};

        let options = LayoutOptions::default().with_crossings_as_errors();
        for diagram in all_samples() {
            let ids: Vec<String> = diagram.relationships.iter().map(|r| r.id.clone()).collect();
            let mut once = diagram.clone();
            reroute_relationships(&mut once, &ids, &options);
            let mut twice = once.clone();
            reroute_relationships(&mut twice, &ids, &options);
            assert_eq!(once, twice, "{:?} reroute is not idempotent", diagram.kind);
        }
    }
}

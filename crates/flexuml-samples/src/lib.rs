//! Curated sample diagrams for all 14 UML 2.5 diagram kinds.
//! Used by the welcome screen ("Apri esempio"), the CLI and tests.

use flexuml_domain::{Diagram, DiagramKind, Element, Relationship};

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

pub fn sample_diagram(kind: DiagramKind) -> Diagram {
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
    }
}

pub fn all_samples() -> Vec<Diagram> {
    DiagramKind::ALL.into_iter().map(sample_diagram).collect()
}

fn class_sample() -> Diagram {
    Diagram::new(DiagramKind::Class, "Sistema di ordini")
        .with_id(sample_id(DiagramKind::Class))
        .with_description(
            "Modello del dominio per la gestione degli ordini: entità principali, servizio di pagamento e stati dell'ordine. Modifica liberamente il Markdown e applicalo alla tela.",
        )
        .with_elements([
            el("customer", "class", "Cliente", 50.0, 110.0)
                .with_stereotype("entity")
                .with_attributes(["+ id: UUID", "+ nome: String", "+ email: String"])
                .with_methods(["+ effettuaOrdine(): Ordine"]),
            el("order", "class", "Ordine", 420.0, 90.0)
                .with_stereotype("entity")
                .with_attributes(["- numero: String", "- data: Data", "- totale: Denaro"])
                .with_methods(["+ aggiungiRiga(r: RigaOrdine)", "+ conferma(): void"]),
            el("line", "class", "RigaOrdine", 770.0, 110.0)
                .with_attributes(["- quantita: int", "- prezzo: Denaro"]),
            el("payable", "interface", "Pagabile", 420.0, 390.0)
                .with_methods(["+ paga(importo: Denaro): bool"]),
            el("card", "class", "PagamentoCarta", 770.0, 390.0)
                .with_attributes(["- circuito: String"])
                .with_methods(["+ paga(importo: Denaro): bool"]),
            el("status", "enum", "StatoOrdine", 50.0, 390.0)
                .with_attributes(["BOZZA", "CONFERMATO", "SPEDITO", "ANNULLATO"]),
        ])
        .with_relationships([
            rel("r1", "association", "customer", "order")
                .with_label("effettua")
                .with_source_multiplicity("1")
                .with_target_multiplicity("0..*"),
            rel("r2", "composition", "order", "line")
                .with_label("contiene")
                .with_source_multiplicity("1")
                .with_target_multiplicity("1..*"),
            rel("r3", "realization", "card", "payable"),
            rel("r4", "dependency", "order", "payable").with_label("usa"),
            rel("r5", "dependency", "order", "status").with_label("stato"),
        ])
}

fn object_sample() -> Diagram {
    Diagram::new(DiagramKind::Object, "Ordine #1042")
        .with_id(sample_id(DiagramKind::Object))
        .with_description(
            "Istantanea degli oggetti coinvolti nell'ordine #1042 al termine del checkout.",
        )
        .with_elements([
            el("customer", "object", "cliente : Cliente", 70.0, 160.0)
                .with_attributes(["nome = \"Giulia Rossi\"", "email = \"giulia@example.it\""]),
            el("order", "object", "ordine : Ordine", 390.0, 150.0)
                .with_attributes(["numero = \"1042\"", "totale = 249,90 €"]),
            el("line1", "object", "riga1 : RigaOrdine", 720.0, 60.0)
                .with_attributes(["quantita = 2", "titolo = \"UML 2.5\""]),
            el("line2", "object", "riga2 : RigaOrdine", 720.0, 260.0)
                .with_attributes(["quantita = 1", "titolo = \"Cuffie\""]),
            el("payment", "object", "pagamento : PagamentoCarta", 710.0, 460.0)
                .with_attributes(["importo = 249,90 €", "esito = OK"]),
        ])
        .with_relationships([
            rel("l1", "link", "customer", "order").with_label("effettua"),
            rel("l2", "link", "order", "line1")
                .with_label("contiene")
                .with_source_multiplicity("1")
                .with_target_multiplicity("1"),
            rel("l3", "link", "order", "line2")
                .with_label("contiene")
                .with_source_multiplicity("1")
                .with_target_multiplicity("1"),
            rel("l4", "link", "order", "payment").with_label("paga con"),
        ])
}

fn component_sample() -> Diagram {
    Diagram::new(DiagramKind::Component, "Architettura applicativa")
        .with_id(sample_id(DiagramKind::Component))
        .with_description(
            "Componenti principali del sistema, interfacce fornite/richieste e dipendenze di comunicazione.",
        )
        .with_elements([
            el("web", "component", "Portale Web", 40.0, 80.0),
            el("api", "component", "API Gateway", 320.0, 80.0),
            el("orders", "component", "Servizio Ordini", 640.0, 80.0),
            el("iface", "provided_interface", "IRegistraOrdini", 700.0, 260.0),
            el("req", "required_interface", "ICatalogo", 470.0, 465.0),
            el("inventory", "component", "Servizio Magazzino", 640.0, 440.0),
            el("db", "component", "Database PostgreSQL", 40.0, 420.0),
            el("schema", "artifact", "schema.sql", 65.0, 260.0),
        ])
        .with_relationships([
            rel("r1", "dependency", "web", "api").with_label("HTTPS"),
            rel("r2", "dependency", "api", "orders").with_label("REST"),
            rel("r3", "association", "orders", "iface"),
            rel("r4", "usage", "api", "iface"),
            rel("r5", "dependency", "inventory", "orders").with_label("eventi"),
            rel("r6", "association", "inventory", "req"),
            rel("r7", "dependency", "orders", "db").with_label("SQL"),
            rel("r8", "dependency", "schema", "db"),
        ])
}

fn composite_sample() -> Diagram {
    Diagram::new(DiagramKind::CompositeStructure, "Veicolo — struttura interna")
        .with_id(sample_id(DiagramKind::CompositeStructure))
        .with_description(
            "Classificatore strutturato Veicolo con porte, parti interne e connettori.",
        )
        .with_elements([
            sized("vehicle", "structured_classifier", "Veicolo", 60.0, 120.0, 330.0, 270.0)
                .with_attributes(["- targa: String", "- modello: String"]),
            el("port", "port", "accensione", 363.0, 135.0),
            el("engine", "part", "motore : Motore", 620.0, 75.0)
                .with_attributes(["- cilindrata: int"]),
            el("wheel", "part", "ruota : Ruota", 620.0, 245.0)
                .with_attributes(["- pressione: bar"]),
            el("ecu", "part", "centralina : Centralina", 620.0, 415.0)
                .with_attributes(["- firmware: String"]),
        ])
        .with_relationships([
            rel("c1", "connector", "port", "engine").with_label("12V"),
            rel("c2", "connector", "port", "wheel").with_label("freni"),
            rel("c3", "connector", "port", "ecu").with_label("CAN bus"),
            rel("c4", "connector", "engine", "wheel").with_label("coppia"),
        ])
}

fn package_sample() -> Diagram {
    Diagram::new(DiagramKind::Package, "Organizzazione dei pacchetti")
        .with_id(sample_id(DiagramKind::Package))
        .with_description(
            "Suddivisione in pacchetti dell'applicazione e dipendenze tra presentazione, dominio e infrastruttura.",
        )
        .with_elements([
            el("ui", "package", "presentazione", 60.0, 80.0),
            el("domain", "package", "dominio", 390.0, 80.0),
            el("infra", "package", "infrastruttura", 720.0, 80.0),
            el("customer", "class", "Cliente", 40.0, 340.0)
                .with_attributes(["+ nome: String"]),
            el("order", "class", "Ordine", 370.0, 340.0)
                .with_attributes(["+ id: UUID", "+ totale: Denaro"]),
            el("repo", "class", "OrdineRepository", 700.0, 340.0)
                .with_attributes(["- db: Connessione"])
                .with_methods(["+ salva(o: Ordine): void", "+ trova(id: UUID): Ordine"]),
        ])
        .with_relationships([
            rel("d1", "dependency", "ui", "domain"),
            rel("d2", "dependency", "domain", "infra").with_label("«import»"),
            rel("d3", "association", "order", "customer")
                .with_label("appartiene a")
                .with_source_multiplicity("0..*")
                .with_target_multiplicity("1"),
            rel("d4", "dependency", "repo", "order").with_label("gestisce"),
            rel("d5", "realization", "infra", "domain"),
        ])
}

fn deployment_sample() -> Diagram {
    Diagram::new(DiagramKind::Deployment, "Infrastruttura di produzione")
        .with_id(sample_id(DiagramKind::Deployment))
        .with_description(
            "Nodi, artefatti distribuiti e percorsi di comunicazione dell'ambiente di produzione.",
        )
        .with_elements([
            el("client", "device", "Client Web", 40.0, 110.0),
            el("lb", "node", "Load Balancer", 320.0, 110.0),
            el("app", "node", "Application Server", 640.0, 70.0),
            el("war", "artifact", "ordini.war", 330.0, 420.0),
            el("db", "node", "Database Server", 640.0, 410.0),
        ])
        .with_relationships([
            rel("c1", "communication_path", "client", "lb").with_label("HTTPS :443"),
            rel("c2", "communication_path", "lb", "app").with_label("HTTP :8080"),
            rel("c3", "communication_path", "app", "db").with_label("TCP :5432"),
            rel("c4", "deployment", "war", "app"),
        ])
}

fn profile_sample() -> Diagram {
    Diagram::new(DiagramKind::Profile, "Profilo «Web Application»")
        .with_id(sample_id(DiagramKind::Profile))
        .with_description(
            "Profilo UML che introduce gli stereotipi Controller e Service per classi web.",
        )
        .with_elements([
            el("profile", "profile", "WebApp", 60.0, 80.0),
            el("controller", "stereotype", "Controller", 380.0, 70.0)
                .with_attributes(["+ route: String", "+ auth: bool"]),
            el("service", "stereotype", "Service", 730.0, 70.0)
                .with_attributes(["+ transazionale: bool"]),
            el("metaclass", "metaclass", "Class", 380.0, 380.0)
                .with_attributes(["+ nome: String"]),
            el("order_controller", "class", "OrdineController", 65.0, 370.0)
                .with_stereotype("Controller")
                .with_attributes(["- repo: OrdineRepository"])
                .with_methods(["+ lista(): List<Ordine>"]),
        ])
        .with_relationships([
            rel("e1", "extension", "controller", "metaclass"),
            rel("e2", "extension", "service", "metaclass"),
            rel("e3", "extension", "profile", "controller").with_label("definisce"),
            rel("e4", "dependency", "order_controller", "controller"),
        ])
}

fn usecase_sample() -> Diagram {
    Diagram::new(DiagramKind::UseCase, "Piattaforma e-commerce")
        .with_id(sample_id(DiagramKind::UseCase))
        .with_description(
            "Attori e casi d'uso principali della piattaforma, con relazioni include ed extend.",
        )
        .with_elements([
            sized("system", "system_boundary", "Piattaforma e-commerce", 250.0, 50.0, 590.0, 530.0),
            el("customer", "actor", "Cliente", 55.0, 160.0),
            el("admin", "actor", "Amministratore", 55.0, 420.0),
            el("browse", "use_case", "Sfoglia catalogo", 330.0, 100.0),
            el("cart", "use_case", "Gestisci carrello", 330.0, 235.0),
            el("order", "use_case", "Effettua ordine", 580.0, 235.0),
            el("pay", "use_case", "Paga ordine", 580.0, 380.0),
            el("manage", "use_case", "Gestisci prodotti", 330.0, 430.0),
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
    Diagram::new(DiagramKind::Activity, "Elaborazione ordine")
        .with_id(sample_id(DiagramKind::Activity))
        .with_description(
            "Flusso di attività per la validazione e la conferma di un ordine, con decisione e nodi finali.",
        )
        .with_elements([
            sized("partition", "partition", "Gestione ordine", 40.0, 30.0, 920.0, 660.0),
            el("start", "initial_node", "", 480.0, 80.0),
            el("receive", "action", "Ricevi ordine", 395.0, 155.0),
            el("validate", "action", "Valida dati", 395.0, 270.0),
            el("decision", "decision_node", "", 462.0, 385.0),
            el("confirm", "action", "Conferma ordine", 170.0, 510.0),
            el("notify", "send_signal", "Notifica errore", 620.0, 510.0),
            el("final", "final_node", "", 250.0, 620.0),
            el("flow_final", "flow_final_node", "", 700.0, 620.0),
        ])
        .with_relationships([
            rel("f1", "flow", "start", "receive"),
            rel("f2", "flow", "receive", "validate"),
            rel("f3", "flow", "validate", "decision"),
            rel("f4", "flow", "decision", "confirm").with_label("[valido]"),
            rel("f5", "flow", "decision", "notify").with_label("[non valido]"),
            rel("f6", "flow", "confirm", "final"),
            rel("f7", "flow", "notify", "flow_final"),
        ])
}

fn state_sample() -> Diagram {
    Diagram::new(DiagramKind::StateMachine, "Ciclo di vita dell'ordine")
        .with_id(sample_id(DiagramKind::StateMachine))
        .with_description(
            "Stati e transizioni di un ordine, dal bozza alla consegna o all'annullamento.",
        )
        .with_elements([
            el("start", "initial_pseudo", "", 55.0, 135.0),
            el("draft", "state", "Bozza", 150.0, 105.0),
            el("confirmed", "state", "Confermato", 500.0, 105.0)
                .with_attributes(["entry / riservaScorte()"]),
            el("shipped", "state", "Spedito", 830.0, 105.0)
                .with_attributes(["do / traccia spedizione"]),
            el("delivered", "state", "Consegnato", 830.0, 310.0),
            el("cancelled", "state", "Annullato", 150.0, 310.0),
            el("end_ok", "final_state", "", 910.0, 460.0),
            el("end_ko", "final_state", "", 230.0, 460.0),
        ])
        .with_relationships([
            rel("t1", "transition", "start", "draft"),
            rel("t2", "transition", "draft", "confirmed").with_label("conferma [righe > 0]"),
            rel("t3", "transition", "confirmed", "shipped").with_label("spedisci()"),
            rel("t4", "transition", "shipped", "delivered").with_label("consegna()"),
            rel("t5", "transition", "delivered", "end_ok").with_label("firmato"),
            rel("t6", "transition", "draft", "cancelled").with_label("annulla"),
            rel("t7", "transition", "confirmed", "cancelled").with_label("annulla [non pagato]"),
            rel("t8", "transition", "cancelled", "end_ko"),
        ])
}

fn sequence_sample() -> Diagram {
    Diagram::new(DiagramKind::Sequence, "Checkout ordine")
        .with_id(sample_id(DiagramKind::Sequence))
        .with_description(
            "Interazione tra cliente e servizi durante il checkout; i messaggi sono ordinati dal basso verso il basso.",
        )
        .with_elements([
            sized("customer", "actor_lifeline", "Cliente", 60.0, 60.0, 110.0, 470.0),
            sized("portal", "lifeline", "Portale", 250.0, 60.0, 170.0, 470.0),
            sized("orders", "lifeline", "Ordini", 500.0, 60.0, 170.0, 470.0),
            sized("payments", "lifeline", "Pagamenti", 760.0, 60.0, 170.0, 470.0),
            sized("fragment", "fragment", "[pagamento riuscito]", 230.0, 222.0, 720.0, 248.0)
                .with_prop("operator", "alt"),
        ])
        .with_relationships([
            rel("m1", "message_sync", "customer", "portal")
                .with_label("avviaCheckout()")
                .with_order(1),
            rel("m2", "message_sync", "portal", "orders")
                .with_label("creaOrdine()")
                .with_order(2),
            rel("m3", "message_sync", "portal", "payments")
                .with_label("autorizza(importo)")
                .with_order(3),
            rel("m4", "message_reply", "payments", "portal")
                .with_label("esito: OK")
                .with_order(4),
            rel("m5", "message_sync", "portal", "orders")
                .with_label("confermaOrdine()")
                .with_order(5),
            rel("m6", "message_async", "orders", "customer")
                .with_label("email di conferma")
                .with_order(6),
        ])
}

fn communication_sample() -> Diagram {
    Diagram::new(DiagramKind::Communication, "Collaborazione checkout")
        .with_id(sample_id(DiagramKind::Communication))
        .with_description(
            "Oggetti che collaborano al checkout; i messaggi sono numerati lungo i link.",
        )
        .with_elements([
            el("customer", "actor", "Cliente", 55.0, 250.0),
            el("portal", "object", "portale : Portale", 330.0, 240.0)
                .with_attributes(["- sessione: Sessione"]),
            el("orders", "object", "ordini : ServizioOrdini", 700.0, 110.0),
            el("payments", "object", "pagamenti : ServizioPagamenti", 700.0, 300.0),
            el("stock", "object", "magazzino : Magazzino", 700.0, 470.0),
        ])
        .with_relationships([
            rel("k1", "link", "customer", "portal").with_label("1: avviaCheckout()"),
            rel("k2", "link", "portal", "orders").with_label("2: creaOrdine()"),
            rel("k3", "link", "portal", "payments").with_label("3: autorizza(importo)"),
            rel("k4", "link", "portal", "stock").with_label("4: riservaScorte()"),
        ])
}

fn interaction_overview_sample() -> Diagram {
    Diagram::new(DiagramKind::InteractionOverview, "Flusso di checkout")
        .with_id(sample_id(DiagramKind::InteractionOverview))
        .with_description(
            "Panoramica del flusso di checkout: interazioni riutilizzabili, decisione e azione di errore.",
        )
        .with_elements([
            el("start", "initial_node", "", 55.0, 95.0),
            el("browse", "interaction_use", "ref: Sfoglia catalogo", 150.0, 65.0),
            el("cart", "interaction_use", "ref: Gestisci carrello", 450.0, 65.0),
            sized("decision", "decision_node", "Scorte?", 535.0, 220.0, 70.0, 70.0),
            el("pay", "interaction_use", "ref: Paga ordine", 450.0, 360.0),
            el("notify", "action", "Notifica errore", 160.0, 370.0),
            el("end_ok", "final_node", "", 550.0, 510.0),
            el("end_ko", "final_node", "", 240.0, 510.0),
        ])
        .with_relationships([
            rel("f1", "control_flow", "start", "browse"),
            rel("f2", "control_flow", "browse", "cart"),
            rel("f3", "control_flow", "cart", "decision"),
            rel("f4", "control_flow", "decision", "pay").with_label("[sì]"),
            rel("f5", "control_flow", "decision", "notify").with_label("[no]"),
            rel("f6", "control_flow", "pay", "end_ok"),
            rel("f7", "control_flow", "notify", "end_ko"),
        ])
}

fn timing_sample() -> Diagram {
    let mut browser = el("browser", "timing_lifeline", "Browser", 40.0, 80.0);
    browser.width = 880.0;
    let mut network = el("network", "timing_lifeline", "Rete", 40.0, 215.0);
    network.width = 880.0;
    let mut server = el("server", "timing_lifeline", "Server", 40.0, 350.0);
    server.width = 880.0;

    Diagram::new(DiagramKind::Timing, "Latenza della richiesta")
        .with_id(sample_id(DiagramKind::Timing))
        .with_description(
            "Diagramma di timing della richiesta: stati di Browser, Rete e Server lungo l'asse del tempo.",
        )
        .with_elements([
            browser,
            network,
            server,
            sized("b1", "timing_state", "idle", 190.0, 90.0, 140.0, 44.0)
                .with_parent("browser")
                .with_color("#94a3b8"),
            sized("b2", "timing_state", "attesa", 360.0, 90.0, 320.0, 44.0)
                .with_parent("browser")
                .with_color("#6366f1"),
            sized("b3", "timing_state", "render", 720.0, 90.0, 170.0, 44.0)
                .with_parent("browser")
                .with_color("#10b981"),
            sized("n1", "timing_state", "idle", 190.0, 225.0, 170.0, 44.0)
                .with_parent("network")
                .with_color("#94a3b8"),
            sized("n2", "timing_state", "trasferimento", 410.0, 225.0, 230.0, 44.0)
                .with_parent("network")
                .with_color("#f59e0b"),
            sized("n3", "timing_state", "idle", 680.0, 225.0, 210.0, 44.0)
                .with_parent("network")
                .with_color("#94a3b8"),
            sized("s1", "timing_state", "idle", 190.0, 360.0, 200.0, 44.0)
                .with_parent("server")
                .with_color("#94a3b8"),
            sized("s2", "timing_state", "elaborazione", 420.0, 360.0, 190.0, 44.0)
                .with_parent("server")
                .with_color("#ec4899"),
            sized("s3", "timing_state", "idle", 650.0, 360.0, 240.0, 44.0)
                .with_parent("server")
                .with_color("#94a3b8"),
        ])
        .with_relationships([])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sample_is_valid_for_its_diagram_kind() {
        for diagram in all_samples() {
            if let Err(issues) = diagram.validate() {
                panic!("diagramma di esempio non valido ({:?}): {issues:?}", diagram.kind);
            }
            assert!(!diagram.elements.is_empty(), "{:?} sample has no elements", diagram.kind);
            assert!(!diagram.title.is_empty());
        }
    }

    #[test]
    fn catalog_covers_all_diagram_kinds() {
        assert_eq!(all_samples().len(), 14);
    }
}

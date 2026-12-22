//! MCP tests for the path rule, batch guardrails, notes, the abstract flag,
//! nested palettes and the search tools.

use std::sync::{Arc, Mutex};

use flexuml_domain::{LayoutIssue, LayoutIssueKind};
use serde_json::{json, Value};
use tokio::sync::mpsc;

use super::{manager, McpClient};
use crate::dto::DiagramDto;
use crate::mcp::server::BatchScope;
use crate::mcp::{BridgeRequest, BridgeResponse, LiveDocument};

fn elements_of(document: &Value) -> Vec<Value> {
    document["diagram"]["elements"].as_array().unwrap().clone()
}

fn element<'a>(elements: &'a [Value], id: &str) -> &'a Value {
    elements.iter().find(|el| el["id"] == id).unwrap()
}

async fn create(client: &mut McpClient, kind: &str) {
    let (error, created) = client
        .call_tool("create_diagram", json!({"kind": kind, "sync": false}))
        .await;
    assert!(!error, "{created}");
}

// ---- 1. path -------------------------------------------------------------

#[tokio::test]
async fn create_diagram_starts_without_the_path_of_the_open_document() {
    let manager = manager();
    manager.attach();
    let (sender, mut receiver) = mpsc::unbounded_channel::<BridgeRequest>();
    let responder = manager.clone();
    manager.set_emitter(Arc::new(move |request| {
        let _ = sender.send(request);
    }));
    // The editor shows a document that was saved in an earlier session.
    let editor = Arc::new(Mutex::new(LiveDocument {
        path: Some("/docs/previous_flexuml.md".to_owned()),
        markdown: String::new(),
        diagram: DiagramDto::from(&flexuml_domain::Diagram::new(
            flexuml_domain::DiagramKind::Class,
            "Previous",
        )),
    }));
    let applied = Arc::new(Mutex::new(Vec::<Value>::new()));
    let (editor_task, applied_task) = (editor.clone(), applied.clone());
    tokio::spawn(async move {
        while let Some(request) = receiver.recv().await {
            let result = match request.action.as_str() {
                "get_document" => {
                    serde_json::to_value(editor_task.lock().unwrap().clone()).unwrap()
                }
                _ => {
                    let payload = request.payload;
                    // What the fixed editor does: the payload decides the path.
                    let mut document = editor_task.lock().unwrap();
                    document.path = payload["path"].as_str().map(ToOwned::to_owned);
                    applied_task.lock().unwrap().push(payload);
                    json!({"applied": true})
                }
            };
            responder.resolve_bridge_response(BridgeResponse {
                id: request.id,
                ok: true,
                result: Some(result),
                error: None,
            });
        }
    });

    let mut client = McpClient::connect(manager.clone(), "token-path").await;
    let (error, created) = client
        .call_tool("create_diagram", json!({"kind": "class", "title": "Fresh"}))
        .await;
    assert!(!error, "{created}");
    let payloads = applied.lock().unwrap().clone();
    assert_eq!(payloads.len(), 1);
    assert!(payloads[0]["path"].is_null(), "{}", payloads[0]);
    assert_eq!(payloads[0]["open"], json!(true));

    let (error, document) = client.call_tool("get_document", json!({})).await;
    assert!(!error, "{document}");
    assert!(document["path"].is_null(), "{document}");
    let (error, saved) = client.call_tool("save_document", json!({})).await;
    assert!(error, "a new diagram has no file to save to: {saved}");
    assert!(saved.as_str().unwrap().contains("no file path"));
    client.server.stop().await;
}

#[tokio::test]
async fn create_diagram_after_a_saved_document_keeps_no_cached_path() {
    let manager = manager();
    manager.record_document(
        Some("/docs/previous_flexuml.md".to_owned()),
        String::new(),
        DiagramDto::from(&flexuml_domain::Diagram::new(
            flexuml_domain::DiagramKind::Class,
            "Previous",
        )),
    );
    let mut client = McpClient::connect(manager.clone(), "token-path-cache").await;
    create(&mut client, "component").await;
    assert!(manager.cached_document().unwrap().path.is_none());
    let (error, saved) = client
        .call_tool("save_document", json!({"path": "/nonexistent-dir/x/../out.md", "diagram": {"id": "d", "title": "t", "kind": "class", "description": "", "elements": [], "relationships": []}, "sync": false}))
        .await;
    // An explicit path is still honoured (the write itself may fail, never the lookup).
    assert!(
        !saved.to_string().contains("no file path"),
        "{saved} {error}"
    );
    client.server.stop().await;
}

// ---- 2. batch guardrails ---------------------------------------------------

fn issue(elements: &[&str], relationships: &[&str]) -> LayoutIssue {
    LayoutIssue {
        kind: LayoutIssueKind::EdgeTooClose,
        message: "too close".to_owned(),
        elements: elements.iter().map(|s| (*s).to_owned()).collect(),
        relationships: relationships.iter().map(|s| (*s).to_owned()).collect(),
    }
}

#[test]
fn only_issues_on_automatic_geometry_are_deferred() {
    let scope = BatchScope {
        elements: ["auto".to_owned()].into_iter().collect(),
        relationships: ["r-auto".to_owned()].into_iter().collect(),
    };
    assert!(scope.defers(&issue(&["auto", "fixed"], &[])));
    assert!(scope.defers(&issue(&[], &["r-auto", "r-pinned"])));
    assert!(!scope.defers(&issue(&["fixed"], &["r-pinned"])));
}

#[tokio::test]
async fn dense_batch_without_coordinates_is_not_rejected_for_layout_issues() {
    let manager = manager();
    let mut client = McpClient::connect(manager, "token-dense").await;
    create(&mut client, "class").await;
    let mut operations = Vec::new();
    for index in 0..16 {
        operations.push(json!({"op": "add_element", "kind": "class", "id": format!("n{index}"), "name": format!("Node {index}")}));
    }
    for from in 0..16 {
        for to in (from + 1)..16 {
            if (to - from) % 3 != 0 {
                operations.push(json!({"op": "add_relationship", "kind": "association", "from": format!("n{from}"), "to": format!("n{to}")}));
            }
        }
    }
    let (error, preview) = client
        .call_tool("preview_batch", json!({"operations": operations}))
        .await;
    assert!(!error, "{preview}");
    let (error, result) = client
        .call_tool("apply_batch", json!({"operations": operations}))
        .await;
    assert!(
        !error,
        "no override needed for automatic geometry: {result}"
    );
    assert_eq!(result["applied"]["elementsAdded"], 16);
    // Remaining layout issues are warnings that point at layout_diagram.
    if let Some(warnings) = result.get("layoutWarnings") {
        assert!(warnings["count"].as_u64().unwrap() > 0);
        assert!(warnings["hint"]
            .as_str()
            .unwrap()
            .contains("layout_diagram"));
        assert!(warnings["byKind"].is_object());
    }
    client.server.stop().await;
}

#[tokio::test]
async fn semantic_errors_and_explicit_overlaps_still_reject_a_batch() {
    let manager = manager();
    let mut client = McpClient::connect(manager, "token-strict").await;
    create(&mut client, "class").await;
    let (error, missing) = client
        .call_tool(
            "apply_batch",
            json!({"operations": [
                {"op": "add_element", "kind": "class", "id": "a", "name": "A"},
                {"op": "add_relationship", "kind": "association", "from": "a", "to": "ghost"}
            ]}),
        )
        .await;
    assert!(error, "{missing}");
    // Locked elements at explicit, overlapping coordinates cannot be laid out away.
    let overlapping = json!([
        {"op": "add_element", "kind": "class", "id": "p", "name": "P", "x": 0, "y": 0, "locked": true},
        {"op": "add_element", "kind": "class", "id": "q", "name": "Q", "x": 30, "y": 20, "locked": true},
    ]);
    let (error, rejected) = client
        .call_tool("apply_batch", json!({"operations": overlapping}))
        .await;
    assert!(error, "{rejected}");
    assert!(
        rejected.as_str().unwrap().contains("guardrails"),
        "{rejected}"
    );
    let (error, accepted) = client
        .call_tool(
            "apply_batch",
            json!({"operations": overlapping, "override": true}),
        )
        .await;
    assert!(
        !error,
        "override keeps its meaning for explicit geometry: {accepted}"
    );
    client.server.stop().await;
}

// ---- 3. notes -----------------------------------------------------------------

const BODY: &str = "Retries use exponential backoff and stop after five attempts.\nFailed messages stay in the dead letter queue for seven days.";

#[tokio::test]
async fn note_text_is_stored_sized_exported_and_editable() {
    let manager = manager();
    let mut client = McpClient::connect(manager, "token-notes").await;
    create(&mut client, "class").await;
    let (error, added) = client
        .call_tool(
            "add_element",
            json!({"kind": "note", "id": "retry", "name": "retry-note", "text": BODY, "includeDocument": true}),
        )
        .await;
    assert!(!error, "{added}");
    let elements = elements_of(&added);
    let note = element(&elements, "retry");
    assert_eq!(note["name"], "retry-note");
    assert_eq!(note["text"], BODY);
    let (width, height) = (
        note["width"].as_f64().unwrap(),
        note["height"].as_f64().unwrap(),
    );
    assert!((96.0..=280.0).contains(&width), "{width}");
    assert!(height > 60.0, "{height}");
    let issues = added["validation"]["layoutIssues"].to_string();
    assert!(!issues.contains("text_truncated"), "{issues}");
    assert!(added["markdown"].as_str().unwrap().contains("text:"));

    let (error, svg) = client
        .call_tool("export_diagram", json!({"format": "svg", "frame": false}))
        .await;
    assert!(!error, "{svg}");
    let svg = svg["text"].as_str().unwrap();
    // The last sentence wraps onto two lines.
    assert!(
        svg.contains("Failed messages stay in the dead letter"),
        "{svg}"
    );
    assert!(svg.contains("queue for seven days."), "{svg}");
    assert!(!svg.contains('…'), "{svg}");

    // An explicit size is kept.
    let (error, sized) = client
        .call_tool(
            "add_element",
            json!({"kind": "note", "id": "wide", "name": "w", "text": BODY, "width": 400, "height": 90, "includeDocument": true}),
        )
        .await;
    assert!(!error, "{sized}");
    let elements = elements_of(&sized);
    assert_eq!(element(&elements, "wide")["width"], json!(400.0));

    // Changing the text refits the note; clearing it falls back to the name.
    let (error, updated) = client
        .call_tool(
            "update_element",
            json!({"id": "retry", "text": "Short note", "includeDocument": true}),
        )
        .await;
    assert!(!error, "{updated}");
    let elements = elements_of(&updated);
    assert!(element(&elements, "retry")["height"].as_f64().unwrap() < height);
    let (error, cleared) = client
        .call_tool(
            "update_element",
            json!({"id": "retry", "text": "", "includeDocument": true}),
        )
        .await;
    assert!(!error, "{cleared}");
    let elements = elements_of(&cleared);
    assert!(element(&elements, "retry")
        .get("text")
        .is_none_or(|t| t == ""));
    let (_, svg) = client
        .call_tool("export_diagram", json!({"format": "svg", "frame": false}))
        .await;
    assert!(svg["text"].as_str().unwrap().contains("retry-note"));
    client.server.stop().await;
}

#[tokio::test]
async fn note_text_and_abstract_are_in_the_tool_schemas() {
    let tools = crate::mcp::server::FlexUmlServer::sanitized_tool_router().list_all();
    let schema_of = |name: &str| {
        Value::Object(
            tools
                .iter()
                .find(|tool| tool.name == name)
                .unwrap()
                .input_schema
                .as_ref()
                .clone(),
        )
    };
    for name in ["add_element", "update_element"] {
        let schema = schema_of(name);
        assert_eq!(schema["properties"]["text"]["type"], "string", "{name}");
        assert_eq!(
            schema["properties"]["isAbstract"]["type"], "boolean",
            "{name}"
        );
    }
    let batch = schema_of("apply_batch");
    let item = &batch["properties"]["operations"]["items"]["properties"];
    assert_eq!(item["text"]["type"], "string");
    assert_eq!(item["isAbstract"]["type"], "boolean");
}

// ---- 5. abstract --------------------------------------------------------------

#[tokio::test]
async fn is_abstract_is_a_boolean_field_and_legacy_props_are_converted() {
    let manager = manager();
    let mut client = McpClient::connect(manager, "token-abstract").await;
    create(&mut client, "class").await;
    let (error, result) = client
        .call_tool(
            "apply_batch",
            json!({"operations": [
                {"op": "add_element", "kind": "class", "id": "shape", "name": "Shape", "isAbstract": true},
                {"op": "add_element", "kind": "class", "id": "legacy", "name": "Legacy", "props": {"isAbstract": "true", "owner": "core"}},
                {"op": "add_element", "kind": "class", "id": "plain", "name": "Plain"}
            ], "includeDocument": true}),
        )
        .await;
    assert!(!error, "{result}");
    let elements = elements_of(&result);
    assert_eq!(element(&elements, "shape")["isAbstract"], json!(true));
    assert_eq!(element(&elements, "legacy")["isAbstract"], json!(true));
    assert_eq!(
        element(&elements, "legacy")["props"],
        json!({"owner": "core"})
    );
    assert_eq!(element(&elements, "plain")["isAbstract"], json!(false));
    assert!(result["markdown"]
        .as_str()
        .unwrap()
        .contains("abstract: true"));

    let (_, svg) = client
        .call_tool("export_diagram", json!({"format": "svg", "frame": false}))
        .await;
    let svg = svg["text"].as_str().unwrap();
    let italic = |name: &str| {
        let end = svg.find(&format!(">{name}</text>")).unwrap();
        svg[svg[..end].rfind("<text").unwrap()..end].contains("font-style=\"italic\"")
    };
    assert!(italic("Shape") && italic("Legacy") && !italic("Plain"));

    let (error, updated) = client
        .call_tool(
            "update_element",
            json!({"id": "shape", "isAbstract": false, "includeDocument": true}),
        )
        .await;
    assert!(!error, "{updated}");
    assert_eq!(
        element(&elements_of(&updated), "shape")["isAbstract"],
        json!(false)
    );
    client.server.stop().await;
}

// ---- 4. palette -----------------------------------------------------------------

#[tokio::test]
async fn apply_palette_colours_nested_packages_with_their_own_shade() {
    let manager = manager();
    let mut client = McpClient::connect(manager, "token-palette").await;
    create(&mut client, "package").await;
    let (error, built) = client
        .call_tool(
            "apply_batch",
            json!({"operations": [
                {"op": "add_element", "kind": "package", "id": "top", "name": "Top"},
                {"op": "add_element", "kind": "package", "id": "inner", "name": "Inner", "parent": "top"},
                {"op": "add_element", "kind": "class", "id": "leaf", "name": "Leaf", "parent": "inner"}
            ]}),
        )
        .await;
    assert!(!error, "{built}");
    let (error, result) = client
        .call_tool(
            "apply_palette",
            json!({"palette": "default", "includeDocument": true}),
        )
        .await;
    assert!(!error, "{result}");
    let elements = elements_of(&result);
    let top = element(&elements, "top")["color"]
        .as_str()
        .unwrap()
        .to_owned();
    let inner = element(&elements, "inner")["color"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_ne!(top, inner);
    assert!(element(&elements, "leaf")["color"].is_null());
    client.server.stop().await;
}

// ---- 6. search and ids ----------------------------------------------------------

async fn search_fixture(client: &mut McpClient) {
    create(client, "component").await;
    let (error, built) = client
        .call_tool(
            "apply_batch",
            json!({"operations": [
                {"op": "add_element", "kind": "package", "id": "core", "name": "Core"},
                {"op": "add_element", "kind": "component", "id": "billing", "name": "BillingService", "parent": "core", "stereotype": "service"},
                {"op": "add_element", "kind": "component", "id": "orders", "name": "OrderService", "parent": "core"},
                {"op": "add_element", "kind": "component", "id": "mailer", "name": "Mailer"},
                {"op": "add_relationship", "kind": "dependency", "id": "d1", "from": "orders", "to": "billing", "label": "Charges card"},
                {"op": "add_relationship", "kind": "dependency", "id": "d2", "from": "orders", "to": "mailer", "label": "sends mail"}
            ]}),
        )
        .await;
    assert!(!error, "{built}");
}

#[tokio::test]
async fn list_elements_filters_and_returns_compact_rows() {
    let manager = manager();
    let mut client = McpClient::connect(manager, "token-list-elements").await;
    search_fixture(&mut client).await;
    let ids = |value: &Value| -> Vec<String> {
        value["elements"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["id"].as_str().unwrap().to_owned())
            .collect()
    };
    let (error, all) = client.call_tool("list_elements", json!({})).await;
    assert!(!error, "{all}");
    assert_eq!(all["count"], 4);
    assert_eq!(all["truncated"], json!(false));
    let (_, by_name) = client
        .call_tool("list_elements", json!({"name": "SERVICE"}))
        .await;
    assert_eq!(ids(&by_name), ["billing", "orders"]);
    let (_, by_kind) = client
        .call_tool("list_elements", json!({"kind": "package"}))
        .await;
    assert_eq!(ids(&by_kind), ["core"]);
    let (_, by_parent) = client
        .call_tool("list_elements", json!({"parent": "core"}))
        .await;
    assert_eq!(ids(&by_parent), ["billing", "orders"]);
    let (_, by_stereotype) = client
        .call_tool("list_elements", json!({"stereotype": "Service"}))
        .await;
    assert_eq!(ids(&by_stereotype), ["billing"]);
    assert_eq!(by_stereotype["elements"][0]["parent"], "core");
    assert_eq!(by_stereotype["elements"][0]["stereotype"], "service");
    assert!(
        by_stereotype["elements"][0].get("x").is_none(),
        "rows are compact"
    );
    let (_, limited) = client.call_tool("list_elements", json!({"limit": 2})).await;
    assert_eq!(
        (limited["count"].as_u64(), limited["returned"].as_u64()),
        (Some(4), Some(2))
    );
    assert_eq!(limited["truncated"], json!(true));
    client.server.stop().await;
}

#[tokio::test]
async fn list_relationships_filters_by_kind_label_and_endpoints() {
    let manager = manager();
    let mut client = McpClient::connect(manager, "token-list-rels").await;
    search_fixture(&mut client).await;
    let ids = |value: &Value| -> Vec<String> {
        value["relationships"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["id"].as_str().unwrap().to_owned())
            .collect()
    };
    let (error, all) = client.call_tool("list_relationships", json!({})).await;
    assert!(!error, "{all}");
    assert_eq!(ids(&all), ["d1", "d2"]);
    let (_, by_label) = client
        .call_tool("list_relationships", json!({"label": "CHARGES"}))
        .await;
    assert_eq!(ids(&by_label), ["d1"]);
    assert_eq!(by_label["relationships"][0]["from"], "orders");
    assert_eq!(by_label["relationships"][0]["to"], "billing");
    let (_, to) = client
        .call_tool("list_relationships", json!({"to": "mailer"}))
        .await;
    assert_eq!(ids(&to), ["d2"]);
    let (_, none) = client
        .call_tool("list_relationships", json!({"kind": "association"}))
        .await;
    assert_eq!(none["count"], 0);
    client.server.stop().await;
}

#[tokio::test]
async fn generated_ids_do_not_reuse_the_ids_of_removed_elements() {
    let manager = manager();
    let mut client = McpClient::connect(manager, "token-ids").await;
    create(&mut client, "class").await;
    for _ in 0..3 {
        let (error, added) = client
            .call_tool("add_element", json!({"kind": "class"}))
            .await;
        assert!(!error, "{added}");
    }
    let (error, removed) = client
        .call_tool("remove_element", json!({"id": "class-2"}))
        .await;
    assert!(!error, "{removed}");
    let (_, next) = client
        .call_tool("add_element", json!({"kind": "class"}))
        .await;
    assert_eq!(next["elementId"], "class-4", "{next}");
    // Relationships follow the same rule.
    let (_, r1) = client
        .call_tool(
            "add_relationship",
            json!({"kind": "association", "from": "class-1", "to": "class-3"}),
        )
        .await;
    let (_, r2) = client
        .call_tool(
            "add_relationship",
            json!({"kind": "association", "from": "class-3", "to": "class-4"}),
        )
        .await;
    assert_eq!(
        (r1["relationshipId"].as_str(), r2["relationshipId"].as_str()),
        (Some("association-1"), Some("association-2")),
        "{r1} {r2}"
    );
    let (_, _) = client
        .call_tool("remove_relationship", json!({"id": "association-1"}))
        .await;
    let (_, r3) = client
        .call_tool(
            "add_relationship",
            json!({"kind": "association", "from": "class-1", "to": "class-4"}),
        )
        .await;
    assert_eq!(r3["relationshipId"], "association-3", "{r3}");
    client.server.stop().await;
}

#[tokio::test]
async fn issues_on_automatic_geometry_become_warnings_not_errors() {
    let manager = manager();
    let mut client = McpClient::connect(manager, "token-deferred").await;
    create(&mut client, "class").await;
    // A locked element sits inside a big locked one, so any new edge to it has
    // to cross the big element and the layout cannot move either of them.
    let (error, setup) = client
        .call_tool(
            "apply_batch",
            json!({"override": true, "operations": [
                {"op": "add_element", "kind": "class", "id": "wall", "name": "Wall", "x": 0, "y": 0, "width": 800, "height": 800, "locked": true},
                {"op": "add_element", "kind": "class", "id": "inner", "name": "Inner", "x": 300, "y": 300, "locked": true}
            ]}),
        )
        .await;
    assert!(!error, "{setup}");
    let operations = json!([
        {"op": "add_element", "kind": "class", "id": "client", "name": "Client"},
        {"op": "add_relationship", "kind": "association", "id": "uses", "from": "client", "to": "inner"}
    ]);
    let (error, result) = client
        .call_tool("apply_batch", json!({"operations": operations}))
        .await;
    assert!(
        !error,
        "no override needed for automatic geometry: {result}"
    );
    let warnings = &result["layoutWarnings"];
    assert!(warnings["count"].as_u64().unwrap_or(0) > 0, "{result}");
    assert!(warnings["hint"]
        .as_str()
        .unwrap()
        .contains("layout_diagram"));
    assert!(warnings["byKind"].is_object());
    client.server.stop().await;
}

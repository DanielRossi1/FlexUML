use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::{BridgeRequest, BridgeResponse, LiveDocument, McpManager};
use crate::build_service;
use crate::dto::DiagramDto;
use crate::mcp::server::build_router;

struct TestServer {
    port: u16,
    token: String,
    shutdown: CancellationToken,
    task: tokio::task::JoinHandle<()>,
}

impl TestServer {
    async fn start(manager: Arc<McpManager>, token: &str) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let router = build_router(manager, port, token.to_owned());
        let shutdown = CancellationToken::new();
        let cancellation = shutdown.clone();
        let task = tokio::spawn(async move {
            let _ = axum::serve(listener, router)
                .with_graceful_shutdown(async move { cancellation.cancelled_owned().await })
                .await;
        });
        Self {
            port,
            token: token.to_owned(),
            shutdown,
            task,
        }
    }

    async fn stop(self) {
        self.shutdown.cancel();
        let _ = self.task.await;
    }
}

struct HttpResponse {
    status: u16,
    headers: HashMap<String, String>,
    body: String,
}

impl HttpResponse {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|error| panic!("invalid JSON (`{error}`): {}", self.body))
    }
}

async fn raw_post(server: &TestServer, headers: &[(&str, &str)], body: &str) -> HttpResponse {
    let mut request = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\n",
        server.port,
        body.len()
    );
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str("\r\n");
    request.push_str(body);
    let mut stream = TcpStream::connect(("127.0.0.1", server.port))
        .await
        .unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).await.unwrap();
    let text = String::from_utf8_lossy(&response).to_string();
    let (head, raw_body) = text
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("malformed HTTP response: {text}"));
    let mut lines = head.lines();
    let status_line = lines.next().unwrap_or_default();
    let status = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse::<u16>().ok())
        .unwrap_or_else(|| panic!("bad status line: {status_line}"));
    let mut header_map = HashMap::new();
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            header_map.insert(name.trim().to_ascii_lowercase(), value.trim().to_owned());
        }
    }
    let body = if header_map
        .get("transfer-encoding")
        .map(|value| value.contains("chunked"))
        .unwrap_or(false)
    {
        decode_chunked(raw_body)
    } else {
        raw_body.to_owned()
    };
    HttpResponse {
        status,
        headers: header_map,
        body,
    }
}

fn decode_chunked(mut text: &str) -> String {
    let mut out = String::new();
    while let Some((size_line, rest)) = text.split_once("\r\n") {
        let size = usize::from_str_radix(size_line.trim(), 16).unwrap_or(0);
        if size == 0 {
            break;
        }
        let (chunk, next) = rest.split_at(size.min(rest.len()));
        out.push_str(chunk);
        text = next.strip_prefix("\r\n").unwrap_or(next);
    }
    out
}

struct McpClient {
    server: TestServer,
    session: Option<String>,
    next_id: u64,
}

impl McpClient {
    async fn connect(manager: Arc<McpManager>, token: &str) -> Self {
        let server = TestServer::start(manager, token).await;
        let mut client = Self {
            server,
            session: None,
            next_id: 1,
        };
        let response = client
            .post_raw(
                &json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "method": "initialize",
                    "params": {
                        "protocolVersion": "2025-03-26",
                        "capabilities": {},
                        "clientInfo": {"name": "flexuml-tests", "version": "1.0"}
                    }
                }),
                None,
                None,
            )
            .await;
        assert_eq!(response.status, 200, "initialize failed: {}", response.body);
        client.session = response.headers.get("mcp-session-id").cloned();
        let initialized = client
            .post_raw(
                &json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
                None,
                None,
            )
            .await;
        assert!(
            initialized.status == 202 || initialized.status == 200,
            "unexpected initialized status: {} {}",
            initialized.status,
            initialized.body
        );
        client
    }

    async fn post_raw(
        &self,
        body: &Value,
        origin: Option<&str>,
        host: Option<&str>,
    ) -> HttpResponse {
        let mut headers: Vec<(String, String)> = vec![(
            "Authorization".to_owned(),
            format!("Bearer {}", self.server.token),
        )];
        if let Some(session) = &self.session {
            headers.push(("Mcp-Session-Id".to_owned(), session.clone()));
        }
        headers.push(("MCP-Protocol-Version".to_owned(), "2025-03-26".to_owned()));
        if let Some(origin) = origin {
            headers.push(("Origin".to_owned(), origin.to_owned()));
        }
        if let Some(host) = host {
            headers.push(("Host".to_owned(), host.to_owned()));
        }
        let pairs = headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect::<Vec<_>>();
        raw_post(&self.server, &pairs, &body.to_string()).await
    }

    async fn rpc(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        let response = self
            .post_raw(
                &json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}),
                None,
                None,
            )
            .await;
        assert_eq!(
            response.status, 200,
            "RPC {method} failed ({}): {}",
            response.status, response.body
        );
        let body = if response
            .headers
            .get("content-type")
            .map(|value| value.contains("text/event-stream"))
            .unwrap_or(false)
        {
            response
                .body
                .lines()
                .filter_map(|line| line.strip_prefix("data: "))
                .filter_map(|data| serde_json::from_str::<Value>(data).ok())
                .find(|value| value.get("id").is_some())
                .unwrap_or_else(|| panic!("no JSON-RPC message in SSE: {}", response.body))
        } else {
            response.json()
        };
        assert!(
            body.get("error").is_none(),
            "RPC {method} returned error: {}",
            body
        );
        body["result"].clone()
    }

    async fn call_tool(&mut self, name: &str, arguments: Value) -> (bool, Value) {
        let result = self
            .rpc("tools/call", json!({"name": name, "arguments": arguments}))
            .await;
        let is_error = result
            .get("isError")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if let Some(structured) = result.get("structuredContent") {
            (is_error, structured.clone())
        } else {
            let text = result["content"][0]["text"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            let value = serde_json::from_str(&text).unwrap_or(Value::String(text));
            (is_error, value)
        }
    }
}

fn manager() -> Arc<McpManager> {
    Arc::new(McpManager::new(build_service()))
}

#[tokio::test]
async fn http_endpoint_enforces_bearer_token_host_and_origin() {
    let manager = manager();
    let server = TestServer::start(manager, "secret-token").await;
    let body = json!({"jsonrpc":"2.0","id":1,"method":"ping"}).to_string();

    let unauthenticated = raw_post(&server, &[], &body).await;
    assert_eq!(unauthenticated.status, 401);
    assert_eq!(
        unauthenticated
            .headers
            .get("www-authenticate")
            .map(String::as_str),
        Some("Bearer")
    );

    let wrong_token = raw_post(&server, &[("Authorization", "Bearer wrong-token")], &body).await;
    assert_eq!(wrong_token.status, 401);

    let bad_origin = raw_post(
        &server,
        &[
            ("Authorization", "Bearer secret-token"),
            ("Origin", "http://evil.example"),
        ],
        &body,
    )
    .await;
    assert!(
        bad_origin.status == 403 || bad_origin.status == 400,
        "foreign origin must be rejected, got {}",
        bad_origin.status
    );

    let bad_host = raw_post(
        &server,
        &[
            ("Authorization", "Bearer secret-token"),
            ("Host", "evil.example"),
        ],
        &body,
    )
    .await;
    assert!(
        bad_host.status == 403 || bad_host.status == 400,
        "foreign host must be rejected, got {}",
        bad_host.status
    );

    let allowed_origin = raw_post(
        &server,
        &[
            ("Authorization", "Bearer secret-token"),
            ("Origin", &format!("http://127.0.0.1:{}", server.port)),
        ],
        &json!({
            "jsonrpc":"2.0","id":1,"method":"initialize",
            "params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"t","version":"1"}}
        })
        .to_string(),
    )
    .await;
    assert_eq!(allowed_origin.status, 200);
    server.stop().await;
}

#[tokio::test]
async fn initialize_lists_tools_resources_and_instructions() {
    let manager = manager();
    let mut client = McpClient::connect(manager, "token-1").await;
    let instructions = client.rpc("tools/list", json!({})).await;
    assert!(instructions["tools"].is_array());
    let tools = client.rpc("tools/list", json!({})).await;
    let names: Vec<String> = tools["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_owned())
        .collect();
    for expected in super::server::TOOL_NAMES {
        assert!(
            names.iter().any(|name| name == expected),
            "missing tool {expected}"
        );
    }
    let resources = client.rpc("resources/list", json!({})).await;
    let uris: Vec<String> = resources["resources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|resource| resource["uri"].as_str().unwrap().to_owned())
        .collect();
    assert!(uris.contains(&"flexuml://guide".to_owned()));
    assert!(uris.contains(&"flexuml://markdown-format".to_owned()));
    assert!(uris.contains(&"flexuml://uml-support".to_owned()));
    assert!(uris
        .iter()
        .any(|uri| uri == "flexuml://examples/c4-context"));
    assert!(uris.len() >= 25);

    let guide = client
        .rpc("resources/read", json!({"uri": "flexuml://guide"}))
        .await;
    let guide_text = guide["contents"][0]["text"].as_str().unwrap();
    assert!(guide_text.contains("layout guardrails") || guide_text.contains("Layout guardrails"));
    let example = client
        .rpc(
            "resources/read",
            json!({"uri": "flexuml://examples/sequence"}),
        )
        .await;
    let example_text = example["contents"][0]["text"].as_str().unwrap();
    assert!(example_text.contains("```flexuml"));
    let support = client
        .rpc("resources/read", json!({"uri": "flexuml://uml-support"}))
        .await;
    let support_text = support["contents"][0]["text"].as_str().unwrap();
    assert!(support_text.contains("c4-context"));
    assert!(support_text.contains("generic-graph") || support_text.contains("graph"));

    let missing = client
        .post_raw(
            &json!({"jsonrpc":"2.0","id":999,"method":"resources/read","params":{"uri":"flexuml://nope"}}),
            None,
            None,
        )
        .await;
    assert!(
        missing.body.contains("error"),
        "unknown resource should return an error: {}",
        missing.body
    );
    client.server.stop().await;
}

#[tokio::test]
async fn tools_create_edit_guardrails_layout_export_and_persist() {
    let manager = manager();
    let mut client = McpClient::connect(manager.clone(), "token-2").await;

    let catalog = client.call_tool("get_catalog", json!({})).await;
    assert!(!catalog.0);
    assert_eq!(catalog.1["diagrams"].as_array().unwrap().len(), 21);

    let (error, created) = client
        .call_tool(
            "create_diagram",
            json!({"kind": "class", "title": "Agent demo", "sync": false}),
        )
        .await;
    assert!(!error, "{created}");
    assert_eq!(created["diagram"]["kind"], "class");
    assert_eq!(created["validation"]["semanticValid"], true);

    let (error, first) = client
        .call_tool("add_element", json!({"kind": "class", "name": "Customer"}))
        .await;
    assert!(!error, "{first}");
    assert_eq!(first["autoPlaced"], true);
    let first_id = first["elementId"].as_str().unwrap().to_owned();
    let first_pos = first["position"].clone();

    let (error, second) = client
        .call_tool("add_element", json!({"kind": "class", "name": "Order"}))
        .await;
    assert!(!error, "{second}");
    let second_id = second["elementId"].as_str().unwrap().to_owned();
    assert_ne!(first_pos, second["position"]);

    // Explicit overlapping position must be rejected unless override is true.
    let (error, rejected) = client
        .call_tool(
            "update_element",
            json!({
                "id": second_id,
                "x": first_pos["x"],
                "y": first_pos["y"]
            }),
        )
        .await;
    assert!(error, "overlap should be rejected: {rejected}");
    assert!(rejected.to_string().contains("guardrails"), "{rejected}");

    let (error, forced) = client
        .call_tool(
            "update_element",
            json!({
                "id": second_id,
                "x": first_pos["x"],
                "y": first_pos["y"],
                "override": true
            }),
        )
        .await;
    assert!(!error, "{forced}");

    let (error, rel) = client
        .call_tool(
            "add_relationship",
            json!({
                "kind": "association",
                "from": first_id,
                "to": second_id,
                "label": "places"
            }),
        )
        .await;
    assert!(!error, "{rel}");
    let _rel_id = rel["relationshipId"].as_str().unwrap().to_owned();

    let (error, _invalid_self) = client
        .call_tool(
            "add_relationship",
            json!({"kind": "dependency", "from": first_id, "to": first_id}),
        )
        .await;
    assert!(error, "self dependency must be rejected");

    let (error, unlocked_update) = client
        .call_tool("update_element", json!({"id": first_id, "locked": true}))
        .await;
    assert!(!error, "{unlocked_update}");

    let (error, locked_move) = client
        .call_tool(
            "update_element",
            json!({"id": first_id, "x": first_pos["x"].as_f64().unwrap() + 5.0}),
        )
        .await;
    assert!(error, "locked element must not move: {locked_move}");
    assert!(locked_move.to_string().contains("locked"));

    let (error, _locked_delete) = client
        .call_tool("remove_element", json!({"id": first_id}))
        .await;
    assert!(error, "locked element must not be deleted");

    let (error, laid_out) = client
        .call_tool(
            "layout_diagram",
            json!({"direction": "top-to-bottom", "sync": false}),
        )
        .await;
    assert!(!error, "{laid_out}");
    assert_eq!(laid_out["direction"], "top-to-bottom");
    let locked_after = laid_out["diagram"]["elements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|el| el["id"] == first_id.as_str())
        .unwrap();
    assert_eq!(locked_after["x"], first_pos["x"]);
    assert_eq!(locked_after["y"], first_pos["y"]);

    let (error, validation) = client.call_tool("validate_diagram", json!({})).await;
    assert!(!error, "{validation}");
    assert_eq!(validation["semanticValid"], true);

    let (error, mermaid) = client
        .call_tool("export_diagram", json!({"format": "mermaid"}))
        .await;
    assert!(!error, "{mermaid}");
    assert!(mermaid["text"].as_str().unwrap().contains("classDiagram"));

    let (error, svg) = client
        .call_tool("export_diagram", json!({"format": "svg"}))
        .await;
    assert!(!error, "{svg}");
    assert!(svg["text"].as_str().unwrap().contains("<svg"));

    let (error, png) = client
        .call_tool("export_diagram", json!({"format": "png"}))
        .await;
    assert!(!error, "{png}");
    assert_eq!(png["encoding"], "base64");
    assert!(png["byteLength"].as_u64().unwrap() > 100);

    let dir = std::env::temp_dir().join(format!("flexuml-mcp-test-{}", std::process::id()));
    let path = dir.join("agent-demo.md");
    let path_text = path.to_string_lossy().to_string();
    let (error, saved) = client
        .call_tool("save_document", json!({"path": path_text, "sync": false}))
        .await;
    assert!(!error, "{saved}");
    assert!(path.exists());
    let markdown = std::fs::read_to_string(&path).unwrap();
    assert!(markdown.contains("type: class"));

    let (error, opened) = client
        .call_tool("open_document", json!({"path": path_text, "sync": false}))
        .await;
    assert!(!error, "{opened}");
    assert_eq!(opened["diagram"]["elements"].as_array().unwrap().len(), 2);

    let (error, exported_png) = client
        .call_tool(
            "export_diagram",
            json!({"format": "png", "path": path_text.replace(".md", ".png")}),
        )
        .await;
    assert!(!error, "{exported_png}");
    assert!(exported_png["savedTo"].is_string());

    let (error, markdown_applied) = client
        .call_tool(
            "apply_markdown",
            json!({"markdown": markdown, "sync": false}),
        )
        .await;
    assert!(!error, "{markdown_applied}");
    assert_eq!(markdown_applied["diagram"]["title"], "Agent demo");

    let _ = std::fs::remove_dir_all(&dir);
    client.server.stop().await;
}

#[tokio::test]
async fn tools_bridge_live_frontend_and_fall_back_when_detached() {
    let manager = manager();
    manager.attach();
    let (sender, mut receiver) = mpsc::unbounded_channel::<BridgeRequest>();
    let emitter_manager = manager.clone();
    manager.set_emitter(Arc::new(move |request| {
        let _ = sender.send(request);
    }));
    let frontend_document = std::sync::Arc::new(std::sync::Mutex::new(LiveDocument {
        path: None,
        markdown: String::new(),
        diagram: DiagramDto {
            id: "diagram-live".to_owned(),
            title: "Live".to_owned(),
            kind: "class".to_owned(),
            description: String::new(),
            elements: Vec::new(),
            relationships: Vec::new(),
        },
    }));
    let frontend_document_for_task = frontend_document.clone();
    tokio::spawn(async move {
        while let Some(request) = receiver.recv().await {
            let response = match request.action.as_str() {
                "get_document" => {
                    let document = frontend_document_for_task.lock().unwrap().clone();
                    BridgeResponse {
                        id: request.id,
                        ok: true,
                        result: Some(serde_json::to_value(document).unwrap()),
                        error: None,
                    }
                }
                "apply_document" => {
                    let payload = request.payload;
                    if let Ok(diagram) =
                        serde_json::from_value::<DiagramDto>(payload["diagram"].clone())
                    {
                        let mut document = frontend_document_for_task.lock().unwrap();
                        document.path = payload["path"].as_str().map(ToOwned::to_owned);
                        document.markdown =
                            payload["markdown"].as_str().unwrap_or_default().to_owned();
                        document.diagram = diagram;
                    }
                    BridgeResponse {
                        id: request.id,
                        ok: true,
                        result: Some(json!({"applied": true})),
                        error: None,
                    }
                }
                _ => BridgeResponse {
                    id: request.id,
                    ok: false,
                    result: None,
                    error: Some("unsupported action".to_owned()),
                },
            };
            emitter_manager.resolve_bridge_response(response);
        }
    });

    let mut client = McpClient::connect(manager.clone(), "token-3").await;
    let (error, reading) = client.call_tool("get_document", json!({})).await;
    assert!(!error, "{reading}");
    assert_eq!(reading["diagram"]["title"], "Live");

    let (error, added) = client
        .call_tool("add_element", json!({"kind": "class", "name": "Bridged"}))
        .await;
    assert!(!error, "{added}");
    let live = frontend_document.lock().unwrap().clone();
    assert_eq!(live.diagram.elements.len(), 1);
    assert_eq!(live.diagram.elements[0].name, "Bridged");
    assert!(live.markdown.contains("Bridged"));

    manager.detach();
    let (error, detached) = client
        .call_tool(
            "add_element",
            json!({"kind": "class", "name": "Cached", "sync": false}),
        )
        .await;
    assert!(!error, "{detached}");
    let cached = manager.cached_document().unwrap();
    assert_eq!(cached.diagram.elements.len(), 2);

    // With the bridge detached, unknown tool calls still fail gracefully.
    let missing_tool = client
        .post_raw(
            &json!({
                "jsonrpc": "2.0",
                "id": 99,
                "method": "tools/call",
                "params": { "name": "does_not_exist", "arguments": {} }
            }),
            None,
            None,
        )
        .await;
    assert!(
        missing_tool.status == 200 && missing_tool.body.contains("error"),
        "unknown tool should be reported as an error: {} {}",
        missing_tool.status,
        missing_tool.body
    );
    tokio::time::sleep(Duration::from_millis(20)).await;
    client.server.stop().await;
}

#[tokio::test]
async fn get_example_returns_valid_markdown_for_all_kinds() {
    let manager = manager();
    let mut client = McpClient::connect(manager, "token-4").await;
    let catalog = client.call_tool("get_catalog", json!({})).await;
    assert!(!catalog.0);
    let kinds: Vec<String> = catalog.1["diagrams"]
        .as_array()
        .unwrap()
        .iter()
        .map(|diagram| diagram["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(kinds.len(), 21);
    for kind in kinds {
        let (error, example) = client.call_tool("get_example", json!({"kind": kind})).await;
        assert!(!error, "example for {kind}: {example}");
        assert!(example["markdown"].as_str().unwrap().contains("```flexuml"));
    }
    client.server.stop().await;
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn assert_reachable(port: u16) {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(2))
        .unwrap_or_else(|error| panic!("port {port} not reachable: {error}"));
}

#[test]
fn restart_on_same_port_succeeds() {
    let manager = manager();
    let port = free_port();
    manager.settings.lock().unwrap().port = port;

    manager.start().unwrap();
    assert_reachable(port);

    manager.regenerate_token().unwrap();
    assert!(manager.status().running);
    assert_reachable(port);

    manager.set_enabled(true).unwrap();
    assert!(manager.status().running);
    assert_reachable(port);

    manager.set_port(port).unwrap();
    assert_reachable(port);
    manager.stop();
}

#[test]
fn set_port_to_occupied_port_keeps_running_server() {
    let manager = manager();
    let port = free_port();
    manager.settings.lock().unwrap().port = port;
    manager.start().unwrap();

    let occupied = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let occupied_port = occupied.local_addr().unwrap().port();
    assert!(manager.set_port(occupied_port).is_err());

    assert_eq!(manager.settings().port, port);
    assert!(manager.status().running);
    assert_reachable(port);
    drop(occupied);
    manager.stop();
}

#[tokio::test]
async fn trimmed_element_id_duplicate_is_rejected() {
    let manager = manager();
    let mut client = McpClient::connect(manager.clone(), "token-trim").await;

    let (error, created) = client
        .call_tool(
            "create_diagram",
            json!({"kind": "class", "title": "Trim demo", "sync": false}),
        )
        .await;
    assert!(!error, "{created}");

    let (error, first) = client
        .call_tool("add_element", json!({"kind": "class", "id": "customer"}))
        .await;
    assert!(!error, "{first}");

    let (error, duplicate) = client
        .call_tool(
            "add_element",
            json!({"kind": "class", "id": "  customer  "}),
        )
        .await;
    assert!(error, "trimmed duplicate should be rejected: {duplicate}");
    assert!(
        duplicate.to_string().contains("already exists"),
        "{duplicate}"
    );
}

/// Walks a schema and records every construct that strict MCP clients reject.
fn schema_violations(value: &Value, path: &str, problems: &mut Vec<String>) {
    const BANNED: &[&str] = &[
        "$schema",
        "$ref",
        "$defs",
        "definitions",
        "nullable",
        "title",
    ];
    const STANDARD_FORMATS: &[&str] = &[
        "date-time",
        "date",
        "time",
        "email",
        "hostname",
        "ipv4",
        "ipv6",
        "uri",
        "uri-reference",
        "regex",
    ];
    match value {
        Value::Bool(_) => problems.push(format!("{path}: boolean schema")),
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                schema_violations(item, &format!("{path}[{index}]"), problems);
            }
        }
        Value::Object(map) => {
            for key in map.keys() {
                if BANNED.contains(&key.as_str()) && !path.ends_with("properties") {
                    problems.push(format!("{path}: banned keyword `{key}`"));
                }
            }
            if let Some(format) = map.get("format").and_then(Value::as_str) {
                if !STANDARD_FORMATS.contains(&format) {
                    problems.push(format!("{path}: non-standard format `{format}`"));
                }
            }
            if map.get("type").is_some_and(Value::is_array) {
                problems.push(format!("{path}: type union"));
            }
            if map
                .get("required")
                .and_then(Value::as_array)
                .is_some_and(Vec::is_empty)
            {
                problems.push(format!("{path}: empty required"));
            }
            for (key, child) in map {
                // Instance data, not schemas.
                if matches!(key.as_str(), "enum" | "const" | "default") {
                    continue;
                }
                // Property names are arbitrary, so only their schemas are checked.
                if key == "properties" {
                    if let Value::Object(properties) = child {
                        for (name, schema) in properties {
                            schema_violations(schema, &format!("{path}/{name}"), problems);
                        }
                    }
                    continue;
                }
                schema_violations(child, &format!("{path}.{key}"), problems);
            }
        }
        _ => {}
    }
}

#[test]
fn every_tool_schema_is_strict_client_compatible() {
    let tools = super::server::FlexUmlServer::sanitized_tool_router().list_all();
    assert_eq!(tools.len(), super::server::TOOL_NAMES.len());
    let mut problems = Vec::new();
    for tool in &tools {
        let name = tool.name.as_ref();
        let name_ok = !name.is_empty()
            && name.len() <= 64
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
        if !name_ok {
            problems.push(format!(
                "{name}: tool name does not match the allowed pattern"
            ));
        }
        if tool
            .description
            .as_deref()
            .unwrap_or_default()
            .trim()
            .is_empty()
        {
            problems.push(format!("{name}: missing description"));
        }
        if tool.output_schema.is_some() {
            problems.push(format!("{name}: output schema must not be emitted"));
        }
        let schema = Value::Object(tool.input_schema.as_ref().clone());
        if schema["type"] != "object" || !schema["properties"].is_object() {
            problems.push(format!("{name}: root must be an object with properties"));
        }
        if let Some(required) = schema.get("required").and_then(Value::as_array) {
            for field in required {
                let field = field.as_str().unwrap_or_default();
                if schema["properties"].get(field).is_none() {
                    problems.push(format!("{name}: required `{field}` is not a property"));
                }
            }
        }
        schema_violations(&schema, name, &mut problems);
    }
    assert!(
        problems.is_empty(),
        "incompatible schemas:\n{}",
        problems.join("\n")
    );
}

#[test]
fn optional_diagram_argument_is_typed_as_object() {
    let tools = super::server::FlexUmlServer::sanitized_tool_router().list_all();
    let add_element = tools
        .iter()
        .find(|tool| tool.name == "add_element")
        .unwrap();
    let diagram = &add_element.input_schema["properties"]["diagram"];
    assert_eq!(diagram["type"], "object");
    let required = add_element.input_schema["required"].clone();
    assert_eq!(required, json!(["kind"]));
}

#[tokio::test]
async fn apply_batch_commits_many_items_in_one_call() {
    let manager = manager();
    let mut client = McpClient::connect(manager.clone(), "token-batch").await;
    let (error, created) = client
        .call_tool(
            "create_diagram",
            json!({"kind": "class", "title": "Batch demo", "sync": false}),
        )
        .await;
    assert!(!error, "{created}");

    let mut operations = Vec::new();
    for index in 0..300 {
        operations.push(json!({
            "op": "add_element",
            "kind": "class",
            "id": format!("c{index}"),
            "name": format!("Class {index}"),
        }));
    }
    for index in 0..299 {
        operations.push(json!({
            "op": "add_relationship",
            "kind": "association",
            "from": format!("c{index}"),
            "to": format!("c{}", index + 1),
        }));
    }
    let started = std::time::Instant::now();
    let (error, result) = client
        .call_tool(
            "apply_batch",
            json!({"operations": operations, "sync": false}),
        )
        .await;
    let elapsed = started.elapsed();
    assert!(!error, "{result}");
    assert_eq!(result["applied"]["elementsAdded"], 300);
    assert_eq!(result["applied"]["relationshipsAdded"], 299);
    assert_eq!(
        result["createdIds"]["elements"].as_array().unwrap().len(),
        300
    );
    assert_eq!(result["validation"]["semanticValid"], true);
    // The 2 s target applies to optimized builds; debug builds get a looser bound.
    let limit = if cfg!(debug_assertions) {
        Duration::from_secs(5)
    } else {
        Duration::from_secs(2)
    };
    assert!(elapsed < limit, "batch took {elapsed:?}");
}

#[tokio::test]
async fn apply_batch_without_coordinates_ends_with_no_blocking_issues() {
    let manager = manager();
    let mut client = McpClient::connect(manager.clone(), "token-batch-semantic").await;
    let (error, created) = client
        .call_tool(
            "create_diagram",
            json!({"kind": "class", "title": "Semantic batch", "sync": false}),
        )
        .await;
    assert!(!error, "{created}");

    let mut operations = Vec::new();
    for index in 0..50 {
        operations.push(json!({
            "op": "add_element",
            "kind": "class",
            "id": format!("n{index}"),
            "name": format!("Node number {index} with a fairly long name"),
            "attributes": ["id: long-attribute-name-for-sizing"],
        }));
    }
    // Sixty distinct node pairs: parallel edges between the same two nodes
    // cannot be separated, so they are not a meaningful guardrail case.
    for index in 0..60 {
        let from = index % 50;
        let to = (from + if index < 50 { 2 } else { 5 }) % 50;
        operations.push(json!({
            "op": "add_relationship",
            "kind": "association",
            "from": format!("n{from}"),
            "to": format!("n{to}"),
        }));
    }
    let (error, result) = client
        .call_tool(
            "apply_batch",
            json!({"operations": operations, "sync": false}),
        )
        .await;
    assert!(!error, "{result}");
    assert_eq!(result["applied"]["elementsAdded"], 50);
    let blocking: Vec<&Value> = result["validation"]["layoutIssues"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|issue| {
            !matches!(
                issue["kind"].as_str(),
                Some("isolated_element") | Some("edge_crossing")
            )
        })
        .collect();
    assert!(blocking.is_empty(), "blocking issues: {blocking:?}");
}

#[tokio::test]
async fn apply_batch_with_invalid_operation_leaves_document_unchanged() {
    let manager = manager();
    let mut client = McpClient::connect(manager.clone(), "token-rollback").await;
    let (error, created) = client
        .call_tool(
            "create_diagram",
            json!({"kind": "class", "title": "Rollback demo", "sync": false}),
        )
        .await;
    assert!(!error, "{created}");
    let (error, seeded) = client
        .call_tool(
            "add_element",
            json!({"kind": "class", "id": "base", "sync": false}),
        )
        .await;
    assert!(!error, "{seeded}");
    let (_, before) = client.call_tool("get_document", json!({})).await;

    let (error, result) = client
        .call_tool(
            "apply_batch",
            json!({
                "sync": false,
                "operations": [
                    {"op": "add_element", "kind": "class", "id": "extra"},
                    {"op": "add_relationship", "kind": "association", "from": "extra", "to": "missing"},
                    {"op": "remove_element", "id": "base"}
                ]
            }),
        )
        .await;
    assert!(error, "invalid batch should fail: {result}");
    assert!(
        result.to_string().contains("operation 1"),
        "error should name the failing operation: {result}"
    );

    let (_, after) = client.call_tool("get_document", json!({})).await;
    assert_eq!(before["diagram"], after["diagram"]);
    assert_eq!(before["markdown"], after["markdown"]);
}

#[tokio::test]
async fn import_mermaid_tool_returns_markdown_and_opens_first_diagram() {
    let manager = manager();
    let mut client = McpClient::connect(manager.clone(), "token-import").await;

    let (error, imported) = client
        .call_tool(
            "import_mermaid",
            json!({"source": "flowchart LR\n  A[Web] --> B[(Store)]\n  B -->|sync| C[Cache]\n", "sync": false}),
        )
        .await;
    assert!(!error, "{imported}");
    let diagrams = imported["diagrams"].as_array().unwrap();
    assert_eq!(diagrams.len(), 1);
    assert_eq!(diagrams[0]["kind"], "graph");
    assert!(diagrams[0]["markdown"].as_str().unwrap().contains("# "));

    let (error, opened) = client
        .call_tool(
            "import_mermaid",
            json!({"source": "sequenceDiagram\n  A->>B: hi\n", "open": true}),
        )
        .await;
    assert!(!error, "{opened}");
    assert_eq!(opened["diagram"]["kind"], "sequence");
    assert_eq!(opened["validation"]["semanticValid"], true);

    let (error, failed) = client
        .call_tool("import_mermaid", json!({"source": "pie\n  title Pets\n"}))
        .await;
    assert!(error, "{failed}");
}

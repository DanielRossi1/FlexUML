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
    raw_request(server, "POST", "/mcp", headers, body).await
}

async fn raw_request(
    server: &TestServer,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> HttpResponse {
    let mut request = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\n",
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
    assert_eq!(catalog.1["diagrams"].as_array().unwrap().len(), 23);

    let (error, created) = client
        .call_tool(
            "create_diagram",
            json!({"kind": "class", "title": "Agent demo", "sync": false, "includeDocument": true}),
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
            json!({"direction": "top-to-bottom", "sync": false, "includeDocument": true}),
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
    assert!(svg["text"].as_str().unwrap().contains("title-block"));

    let (error, bare) = client
        .call_tool(
            "export_diagram",
            json!({"format": "svg", "frame": false, "showTitle": false, "titleBlock": false}),
        )
        .await;
    assert!(!error, "{bare}");
    let bare_text = bare["text"].as_str().unwrap();
    assert!(!bare_text.contains("title-block") && !bare_text.contains("font-size=\"20\""));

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
        .call_tool(
            "open_document",
            json!({"path": path_text, "sync": false, "includeDocument": true}),
        )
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
            json!({"markdown": markdown, "sync": false, "includeDocument": true}),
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
            images: Default::default(),
            id: "diagram-live".to_owned(),
            title: "Live".to_owned(),
            kind: "class".to_owned(),
            description: String::new(),
            meta: Default::default(),
            layout: None,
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
    assert_eq!(kinds.len(), 23);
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
    // The 2 s target applies to optimized builds; unoptimized layout and
    // routing run about 7x slower, so debug builds only catch gross regressions.
    let limit = if cfg!(debug_assertions) {
        Duration::from_secs(30)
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
            json!({"operations": operations, "sync": false, "includeDocument": true}),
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
    assert_eq!(opened["documentIncluded"], false);
    assert!(opened["counts"]["elements"].as_u64().unwrap() >= 2);
    assert_eq!(opened["synced"], false);
    assert_eq!(opened["validation"]["semanticValid"], true);

    let (error, failed) = client
        .call_tool("import_mermaid", json!({"source": "pie\n  title Pets\n"}))
        .await;
    assert!(error, "{failed}");
}

#[tokio::test]
async fn only_mcp_route_requires_auth_and_other_paths_are_404() {
    let server = TestServer::start(manager(), "secret-token").await;
    for path in [
        "/.well-known/oauth-protected-resource",
        "/.well-known/oauth-authorization-server",
        "/register",
        "/",
    ] {
        let response = raw_request(&server, "GET", path, &[], "").await;
        assert_eq!(response.status, 404, "{path} must be a plain 404");
        assert!(!response.headers.contains_key("www-authenticate"));
    }
    let unauthenticated = raw_post(&server, &[], "{}").await;
    assert_eq!(unauthenticated.status, 401);
    assert!(unauthenticated.json()["error"].is_string());
    server.stop().await;
}

#[tokio::test]
async fn bearer_scheme_is_case_insensitive() {
    let server = TestServer::start(manager(), "secret-token").await;
    let body = json!({"jsonrpc":"2.0","id":1,"method":"ping"}).to_string();
    for value in [
        "bearer secret-token",
        "BEARER secret-token",
        "Bearer secret-token",
    ] {
        let response = raw_post(&server, &[("Authorization", value)], &body).await;
        assert_ne!(response.status, 401, "{value} must pass authentication");
    }
    let basic = raw_post(&server, &[("Authorization", "Basic secret-token")], &body).await;
    assert_eq!(basic.status, 401);
    server.stop().await;
}

#[test]
fn sync_defaults_to_false_only_when_a_diagram_is_supplied() {
    use super::server::effective_sync;
    assert!(effective_sync(None, false));
    assert!(!effective_sync(None, true));
    assert!(effective_sync(Some(true), true));
    assert!(!effective_sync(Some(false), false));
}

#[tokio::test]
async fn tools_carry_annotations() {
    let manager = manager();
    let mut client = McpClient::connect(manager, "token-1").await;
    let tools = client.rpc("tools/list", json!({})).await;
    for tool in tools["tools"].as_array().unwrap() {
        let name = tool["name"].as_str().unwrap();
        let annotations = &tool["annotations"];
        assert!(annotations.is_object(), "{name} has no annotations");
        let read_only = [
            "get_catalog",
            "get_example",
            "get_document",
            "list_elements",
            "list_relationships",
            "validate_diagram",
            "render_diagram",
            "preview_batch",
            "diff_document",
        ]
        .contains(&name);
        assert_eq!(annotations["readOnlyHint"], json!(read_only), "{name}");
    }
}

#[tokio::test]
async fn attached_editor_that_does_not_answer_is_an_error_not_stale_data() {
    let manager = manager();
    let (sender, _receiver) = mpsc::unbounded_channel::<BridgeRequest>();
    manager.set_emitter(Arc::new(move |request| {
        let _ = sender.send(request);
    }));
    manager.attach();
    manager.record_document(
        None,
        String::new(),
        DiagramDto::from(
            &build_service()
                .new_diagram(flexuml_domain::DiagramKind::Class, None)
                .unwrap(),
        ),
    );
    let error = manager.load_document(None).await.unwrap_err();
    assert!(error.contains("did not answer"), "{error}");
    manager.detach();
    assert!(manager.load_document(None).await.is_ok());
}

#[tokio::test]
async fn concurrent_edits_are_serialized_by_the_edit_lock() {
    let manager = manager();
    let guard = manager.lock_edit().await;
    let second = {
        let manager = manager.clone();
        tokio::spawn(async move {
            let _guard = manager.lock_edit().await;
        })
    };
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!second.is_finished());
    drop(guard);
    second.await.unwrap();
}

fn tool_result_blocks(result: &Value) -> Vec<Value> {
    result["content"].as_array().cloned().unwrap_or_default()
}

async fn create_class_with(client: &mut McpClient, names: &[&str]) {
    let (error, created) = client
        .call_tool(
            "create_diagram",
            json!({"kind": "class", "title": "History"}),
        )
        .await;
    assert!(!error, "{created}");
    let operations: Vec<Value> = names
        .iter()
        .map(|name| json!({"op": "add_element", "kind": "class", "id": name, "name": name}))
        .collect();
    let (error, result) = client
        .call_tool("apply_batch", json!({"operations": operations}))
        .await;
    assert!(!error, "{result}");
}

fn element_ids(document: &Value) -> Vec<String> {
    document["diagram"]["elements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|element| element["id"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn export_and_render_expose_decoration_switches_as_plain_booleans() {
    let tools = super::server::FlexUmlServer::sanitized_tool_router().list_all();
    for name in ["export_diagram", "render_diagram"] {
        let tool = tools.iter().find(|tool| tool.name == name).unwrap();
        let schema = Value::Object(tool.input_schema.as_ref().clone());
        for key in ["frame", "showTitle", "titleBlock"] {
            assert_eq!(schema["properties"][key]["type"], "boolean", "{name}.{key}");
        }
        let text = schema.to_string();
        for forbidden in ["$ref", "anyOf", "oneOf", "\"null\""] {
            assert!(!text.contains(forbidden), "{name} contains {forbidden}");
        }
    }
}

#[test]
fn new_tool_schemas_are_strict_and_typed() {
    let tools = super::server::FlexUmlServer::sanitized_tool_router().list_all();
    let find = |name: &str| tools.iter().find(|tool| tool.name == name).unwrap();
    for name in [
        "render_diagram",
        "preview_batch",
        "diff_document",
        "apply_palette",
        "update_document",
        "undo",
        "redo",
    ] {
        let schema = Value::Object(find(name).input_schema.as_ref().clone());
        assert_eq!(schema["type"], "object", "{name}");
        assert!(schema["properties"].is_object(), "{name}");
        let text = schema.to_string();
        for forbidden in ["$ref", "anyOf", "oneOf", "\"null\""] {
            assert!(
                !text.contains(forbidden),
                "{name} contains {forbidden}: {text}"
            );
        }
    }
    assert_eq!(
        find("preview_batch").input_schema["required"],
        json!(["operations"])
    );
    assert!(find("render_diagram")
        .input_schema
        .get("required")
        .is_none());
    assert_eq!(
        find("render_diagram").input_schema["properties"]["diagram"]["type"],
        "object"
    );
    for name in ["undo", "redo"] {
        let annotations = find(name).annotations.clone().unwrap();
        assert_eq!(annotations.read_only_hint, Some(false));
        assert_eq!(annotations.destructive_hint, Some(false));
    }
}

#[tokio::test]
async fn preview_batch_reports_changes_without_mutating() {
    let manager = manager();
    let mut client = McpClient::connect(manager.clone(), "token-preview").await;
    create_class_with(&mut client, &["alpha"]).await;
    let (_, before) = client.call_tool("get_document", json!({})).await;
    let depth_before = manager.history_depths();

    let (error, preview) = client
        .call_tool(
            "preview_batch",
            json!({"operations": [
                {"op": "add_element", "kind": "class", "id": "beta", "name": "Beta"},
                {"op": "add_relationship", "kind": "association", "from": "alpha", "to": "beta"},
                {"op": "update_element", "id": "alpha", "name": "Alpha"},
            ]}),
        )
        .await;
    assert!(!error, "{preview}");
    assert_eq!(preview["preview"], true);
    assert_eq!(preview["committed"], false);
    assert_eq!(preview["applied"]["elementsAdded"], 1);
    assert_eq!(preview["changes"]["elements"]["added"], json!(["beta"]));
    assert_eq!(preview["changes"]["summary"]["relationshipsAdded"], 1);
    assert_eq!(preview["changes"]["elements"]["updated"][0]["id"], "alpha");
    assert!(preview["validation"]["semanticValid"].as_bool().unwrap());

    let (_, after) = client.call_tool("get_document", json!({})).await;
    assert_eq!(element_ids(&after), element_ids(&before));
    assert_eq!(after["markdown"], before["markdown"]);
    assert_eq!(manager.history_depths(), depth_before);

    let (error, failed) = client
        .call_tool(
            "preview_batch",
            json!({"operations": [{"op": "remove_element", "id": "missing"}]}),
        )
        .await;
    assert!(error);
    assert!(failed.as_str().unwrap().contains("operation 0"));
    client.server.stop().await;
}

#[tokio::test]
async fn undo_and_redo_round_trip_through_the_commit_path() {
    let manager = manager();
    let mut client = McpClient::connect(manager.clone(), "token-undo").await;
    create_class_with(&mut client, &["alpha"]).await;
    // create_diagram resets the history; the batch above is the first entry.
    assert_eq!(manager.history_depths(), (1, 0));

    let (error, added) = client
        .call_tool(
            "add_element",
            json!({"kind": "class", "id": "beta", "name": "Beta", "includeDocument": true}),
        )
        .await;
    assert!(!error, "{added}");
    assert_eq!(manager.history_depths(), (2, 0));
    assert_eq!(element_ids(&added), ["alpha", "beta"]);

    let (error, undone) = client
        .call_tool("undo", json!({"includeDocument": true}))
        .await;
    assert!(!error, "{undone}");
    assert_eq!(undone["undone"], "add_element");
    assert_eq!(element_ids(&undone), ["alpha"]);
    assert_eq!(undone["redoDepth"], 1);
    let (_, current) = client.call_tool("get_document", json!({})).await;
    assert_eq!(element_ids(&current), ["alpha"]);

    let (error, redone) = client
        .call_tool("redo", json!({"includeDocument": true}))
        .await;
    assert!(!error, "{redone}");
    assert_eq!(redone["redone"], "add_element");
    assert_eq!(element_ids(&redone), ["alpha", "beta"]);
    assert_eq!(redone["redoDepth"], 0);

    // Undo, then a new mutation drops the redo branch.
    client.call_tool("undo", json!({})).await;
    let (error, _) = client
        .call_tool(
            "add_element",
            json!({"kind": "class", "id": "gamma", "name": "Gamma"}),
        )
        .await;
    assert!(!error);
    let (error, message) = client.call_tool("redo", json!({})).await;
    assert!(error);
    assert!(message.as_str().unwrap().contains("nothing to redo"));

    // Walk back to the start, then there is nothing left to undo.
    for _ in 0..2 {
        let (error, result) = client.call_tool("undo", json!({})).await;
        assert!(!error, "{result}");
    }
    let (error, message) = client.call_tool("undo", json!({})).await;
    assert!(error);
    assert!(message.as_str().unwrap().contains("nothing to undo"));
    client.server.stop().await;
}

#[tokio::test]
async fn scratch_edits_and_new_documents_do_not_pollute_history() {
    let manager = manager();
    let mut client = McpClient::connect(manager.clone(), "token-scratch").await;
    create_class_with(&mut client, &["alpha"]).await;
    let (_, document) = client.call_tool("get_document", json!({})).await;
    let (error, _) = client
        .call_tool(
            "add_element",
            json!({"kind": "class", "id": "scratch", "diagram": document["diagram"]}),
        )
        .await;
    assert!(!error);
    assert_eq!(manager.history_depths(), (1, 0));
    client
        .call_tool("create_diagram", json!({"kind": "class"}))
        .await;
    assert_eq!(manager.history_depths(), (0, 0));
    client.server.stop().await;
}

#[tokio::test]
async fn diff_document_compares_with_snapshots_and_disk() {
    let manager = manager();
    let mut client = McpClient::connect(manager.clone(), "token-diff").await;
    create_class_with(&mut client, &["alpha"]).await;
    let dir = std::env::temp_dir().join(format!("flexuml-mcp-diff-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("diff.md");
    let (error, saved) = client
        .call_tool("save_document", json!({"path": path.to_string_lossy()}))
        .await;
    assert!(!error, "{saved}");
    let (error, _) = client
        .call_tool(
            "add_element",
            json!({"kind": "class", "id": "beta", "name": "Beta"}),
        )
        .await;
    assert!(!error);

    let (error, diff) = client.call_tool("diff_document", json!({})).await;
    assert!(!error, "{diff}");
    assert_eq!(diff["baseline"]["type"], "disk");
    assert_eq!(diff["changed"], true);
    assert_eq!(diff["elements"]["added"], json!(["beta"]));

    let snapshot = diff["availableSnapshots"][0]["id"].as_u64().unwrap();
    let (error, from_snapshot) = client
        .call_tool("diff_document", json!({"snapshotId": snapshot}))
        .await;
    assert!(!error, "{from_snapshot}");
    assert_eq!(from_snapshot["baseline"]["type"], "snapshot");
    assert_eq!(from_snapshot["elements"]["added"], json!(["beta"]));

    let (error, message) = client
        .call_tool("diff_document", json!({"snapshotId": 9999}))
        .await;
    assert!(error);
    assert!(message.as_str().unwrap().contains("unknown snapshot"));
    let _ = std::fs::remove_dir_all(&dir);
    client.server.stop().await;
}

#[tokio::test]
async fn render_diagram_returns_png_image_content_and_svg_text() {
    use base64::Engine as _;
    let manager = manager();
    let mut client = McpClient::connect(manager.clone(), "token-render").await;
    create_class_with(&mut client, &["alpha", "beta"]).await;

    let result = client
        .rpc(
            "tools/call",
            json!({"name": "render_diagram", "arguments": {}}),
        )
        .await;
    assert_ne!(result["isError"], json!(true), "{result}");
    let blocks = tool_result_blocks(&result);
    assert_eq!(blocks[0]["type"], "image");
    assert_eq!(blocks[0]["mimeType"], "image/png");
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(blocks[0]["data"].as_str().unwrap())
        .unwrap();
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    let meta: Value = serde_json::from_str(blocks[1]["text"].as_str().unwrap()).unwrap();
    assert_eq!(meta["byteLength"], bytes.len());

    // The dimension bound lowers the scale instead of producing a huge image.
    let bounded = client
        .rpc(
            "tools/call",
            json!({"name": "render_diagram", "arguments": {"scale": 4, "maxDimension": 128}}),
        )
        .await;
    let meta: Value =
        serde_json::from_str(tool_result_blocks(&bounded)[1]["text"].as_str().unwrap()).unwrap();
    assert!(meta["width"].as_f64().unwrap() <= 129.0);
    assert!(meta["height"].as_f64().unwrap() <= 129.0);

    let svg = client
        .rpc(
            "tools/call",
            json!({"name": "render_diagram", "arguments": {"format": "svg"}}),
        )
        .await;
    let blocks = tool_result_blocks(&svg);
    assert!(blocks[0]["text"].as_str().unwrap().contains("<svg"));

    let bad = client
        .rpc(
            "tools/call",
            json!({"name": "render_diagram", "arguments": {"format": "gif"}}),
        )
        .await;
    assert_eq!(bad["isError"], json!(true));
    client.server.stop().await;
}

#[tokio::test]
async fn prompts_are_listed_and_rendered() {
    let manager = manager();
    let mut client = McpClient::connect(manager, "token-prompts").await;
    let listed = client.rpc("prompts/list", json!({})).await;
    let names: Vec<&str> = listed["prompts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|prompt| prompt["name"].as_str().unwrap())
        .collect();
    for expected in super::prompts::PROMPT_NAMES {
        assert!(names.contains(expected), "missing prompt {expected}");
    }
    assert!(names.contains(&"model_codebase_c4"));
    assert!(names.contains(&"fix_validation_issues"));
    assert!(names.contains(&"import_mermaid_docs"));

    let c4 = client
        .rpc(
            "prompts/get",
            json!({"name": "model_codebase_c4", "arguments": {"scope": "the billing service"}}),
        )
        .await;
    let text = c4["messages"][0]["content"]["text"].as_str().unwrap();
    assert!(text.contains("the billing service"));
    assert!(text.contains("preview_batch"));

    let fix = client
        .rpc("prompts/get", json!({"name": "fix_validation_issues"}))
        .await;
    assert!(fix["messages"][0]["content"]["text"]
        .as_str()
        .unwrap()
        .contains("validate_diagram"));

    let missing = client
        .post_raw(
            &json!({"jsonrpc":"2.0","id":501,"method":"prompts/get","params":{"name":"model_codebase_c4"}}),
            None,
            None,
        )
        .await;
    assert!(missing.body.contains("error"), "{}", missing.body);
    let initialize_capabilities = manager_capabilities();
    assert!(initialize_capabilities.prompts.is_some());
    client.server.stop().await;
}

fn manager_capabilities() -> rmcp::model::ServerCapabilities {
    use rmcp::ServerHandler;
    super::server::FlexUmlServer::new(manager())
        .get_info()
        .capabilities
}

fn relationship_waypoints(document: &Value, id: &str) -> Value {
    document["diagram"]["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .find(|rel| rel["id"] == id)
        .unwrap()["waypoints"]
        .clone()
}

fn kinds(document: &Value) -> Vec<String> {
    document["validation"]["layoutIssues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|issue| issue["kind"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn batch_move_reroutes_attached_relationships_even_with_override() {
    let manager = manager();
    let mut client = McpClient::connect(manager.clone(), "token-reroute").await;
    let (error, created) = client
        .call_tool("create_diagram", json!({"kind": "class", "sync": false}))
        .await;
    assert!(!error, "{created}");
    let setup = json!([
        {"op": "add_element", "kind": "class", "id": "a", "name": "A", "x": 0, "y": 0},
        {"op": "add_element", "kind": "class", "id": "b", "name": "B", "x": 600, "y": 0},
        {"op": "add_element", "kind": "class", "id": "m", "name": "M", "x": 280, "y": 400},
        {"op": "add_relationship", "kind": "association", "id": "r1", "from": "a", "to": "b"},
    ]);
    let (error, result) = client
        .call_tool(
            "apply_batch",
            json!({"operations": setup, "includeDocument": true}),
        )
        .await;
    assert!(!error, "{result}");
    let before = relationship_waypoints(&result, "r1");

    let moves = json!([
        {"op": "update_element", "id": "b", "x": 600, "y": 420, "override": true},
    ]);
    let (error, moved) = client
        .call_tool(
            "apply_batch",
            json!({"operations": moves, "includeDocument": true}),
        )
        .await;
    assert!(!error, "{moved}");
    let after = relationship_waypoints(&moved, "r1");
    assert_ne!(before, after, "route must follow the moved element");
    assert!(
        !kinds(&moved).iter().any(|kind| kind == "edge_through_node"),
        "{:?}",
        kinds(&moved)
    );

    // Explicit waypoints given in the same batch are kept.
    let pinned = json!([
        {"op": "update_relationship", "id": "r1", "waypoints": [{"x": 80, "y": 200}]},
        {"op": "update_element", "id": "b", "x": 600, "y": 0, "override": true},
    ]);
    let (error, result) = client
        .call_tool(
            "apply_batch",
            json!({"operations": pinned, "includeDocument": true, "override": true}),
        )
        .await;
    assert!(!error, "{result}");
    assert_eq!(
        relationship_waypoints(&result, "r1"),
        json!([{"x": 80.0, "y": 200.0}])
    );

    // A single update_element re-routes as well, override or not.
    let (error, single) = client
        .call_tool(
            "update_element",
            json!({"id": "b", "x": 600, "y": 420, "override": true, "includeDocument": true}),
        )
        .await;
    assert!(!error, "{single}");
    assert_ne!(
        relationship_waypoints(&single, "r1"),
        json!([{"x": 80.0, "y": 200.0}])
    );
    client.server.stop().await;
}

#[tokio::test]
async fn mutating_tools_return_compact_results_unless_the_document_is_requested() {
    let manager = manager();
    let mut client = McpClient::connect(manager.clone(), "token-compact").await;
    create_class_with(&mut client, &["alpha", "beta"]).await;

    let (error, compact) = client
        .call_tool(
            "apply_batch",
            json!({"operations": [
                {"op": "add_relationship", "kind": "association", "id": "r1", "from": "alpha", "to": "beta"},
            ]}),
        )
        .await;
    assert!(!error, "{compact}");
    assert_eq!(compact["ok"], true);
    assert_eq!(compact["changed"], true);
    assert_eq!(compact["documentIncluded"], false);
    assert!(compact.get("diagram").is_none() && compact.get("markdown").is_none());
    assert_eq!(
        compact["counts"],
        json!({"elements": 2, "relationships": 1})
    );
    assert_eq!(compact["createdIds"]["relationships"], json!(["r1"]));
    assert_eq!(compact["validation"]["semanticValid"], true);
    assert_eq!(compact["validation"]["errorCount"], 0);
    assert!(compact["validation"]["byKind"].is_object());
    // No editor is attached in this test: the canvas was not updated.
    assert_eq!(compact["synced"], false);
    assert!(compact["syncReason"].is_string());

    let (error, full) = client
        .call_tool(
            "layout_diagram",
            json!({"includeDocument": true, "sync": false}),
        )
        .await;
    assert!(!error, "{full}");
    assert!(full["diagram"]["elements"].is_array());
    assert!(full["markdown"].is_string());
    assert_eq!(full["synced"], false);

    let (_, summary) = client
        .call_tool("get_document", json!({"summary": true}))
        .await;
    assert!(summary.get("diagram").is_none());
    assert_eq!(summary["counts"]["elements"], 2);
    let (_, whole) = client.call_tool("get_document", json!({})).await;
    assert!(whole["diagram"]["elements"].is_array());

    let (_, single) = client
        .call_tool("add_element", json!({"kind": "class", "id": "gamma"}))
        .await;
    assert!(single.get("diagram").is_none());
    assert_eq!(single["elementId"], "gamma");
    client.server.stop().await;
}

#[tokio::test]
async fn validate_diagram_lists_each_issue_once_with_counts() {
    let manager = manager();
    let mut client = McpClient::connect(manager.clone(), "token-validate").await;
    create_class_with(&mut client, &["alpha", "beta"]).await;
    let (error, report) = client.call_tool("validate_diagram", json!({})).await;
    assert!(!error, "{report}");
    assert!(report.get("warnings").is_none());
    assert_eq!(report["counts"]["isolated"], 2);
    assert_eq!(report["counts"]["byKind"]["isolated_element"], 2);
    assert_eq!(report["counts"]["warnings"], 0);
    client.server.stop().await;
}

#[test]
fn colour_fields_and_apply_palette_schemas_are_typed() {
    let tools = super::server::FlexUmlServer::sanitized_tool_router().list_all();
    let find = |name: &str| tools.iter().find(|tool| tool.name == name).unwrap();
    assert_eq!(
        find("apply_palette").input_schema["required"],
        json!(["palette"])
    );
    for name in ["add_relationship", "update_relationship", "apply_batch"] {
        let text = Value::Object(find(name).input_schema.as_ref().clone()).to_string();
        assert!(text.contains("\"color\""), "{name} lacks color");
        assert!(
            !text.contains("anyOf") && !text.contains("\"null\""),
            "{name}"
        );
    }
    let annotations = find("apply_palette").annotations.as_ref().unwrap();
    assert_eq!(annotations.read_only_hint, Some(false));
    assert_eq!(annotations.destructive_hint, Some(false));
    assert_eq!(annotations.idempotent_hint, Some(true));
}

#[tokio::test]
async fn catalog_lists_palettes() {
    let manager = manager();
    let mut client = McpClient::connect(manager, "token-pal-cat").await;
    let (error, catalog) = client.call_tool("get_catalog", json!({})).await;
    assert!(!error);
    let palettes = catalog["palettes"].as_array().unwrap();
    assert!(palettes.iter().any(|p| p["id"] == "colorblind"));
    assert!(palettes[0]["colors"].as_array().unwrap().len() >= 8);
    client.server.stop().await;
}

#[tokio::test]
async fn apply_palette_colours_containers_and_undoes() {
    let manager = manager();
    let mut client = McpClient::connect(manager.clone(), "token-palette").await;
    let (error, created) = client
        .call_tool(
            "create_diagram",
            json!({"kind": "component", "title": "Pal"}),
        )
        .await;
    assert!(!error, "{created}");
    let (error, result) = client
        .call_tool(
            "apply_batch",
            json!({"operations": [
                {"op": "add_element", "kind": "package", "id": "p1", "name": "P1"},
                {"op": "add_element", "kind": "package", "id": "p2", "name": "P2", "color": "#111111"},
                {"op": "add_element", "kind": "component", "id": "c1", "name": "C1", "parent": "p1"},
                {"op": "add_element", "kind": "component", "id": "c2", "name": "C2", "parent": "p2"},
                {"op": "add_relationship", "kind": "dependency", "from": "c1", "to": "c2", "id": "d1"}
            ]}),
        )
        .await;
    assert!(!error, "{result}");
    let depth = manager.history_depths();

    let (error, applied) = client
        .call_tool(
            "apply_palette",
            json!({"palette": "vivid", "includeDocument": true}),
        )
        .await;
    assert!(!error, "{applied}");
    assert_eq!(applied["assignments"], json!({"p1": "#2563eb"}));
    assert_eq!(manager.history_depths().0, depth.0 + 1);
    let colour_of = |doc: &Value, id: &str| -> Value {
        doc["diagram"]["elements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"] == id)
            .unwrap()["color"]
            .clone()
    };
    assert_eq!(colour_of(&applied, "p1"), "#2563eb");
    assert_eq!(colour_of(&applied, "p2"), "#111111");
    assert!(colour_of(&applied, "c1").is_null());

    let (error, bad) = client
        .call_tool("apply_palette", json!({"palette": "nope"}))
        .await;
    assert!(error);
    assert!(bad.as_str().unwrap().contains("unknown palette"));

    let (error, undone) = client
        .call_tool("undo", json!({"includeDocument": true}))
        .await;
    assert!(!error, "{undone}");
    assert_eq!(undone["undone"], "apply_palette");
    assert!(colour_of(&undone, "p1").is_null());
    client.server.stop().await;
}

#[tokio::test]
async fn relationship_colour_can_be_set_validated_and_cleared() {
    let manager = manager();
    let mut client = McpClient::connect(manager, "token-rel-colour").await;
    create_class_with(&mut client, &["a", "b"]).await;
    let (error, added) = client
        .call_tool(
            "add_relationship",
            json!({"kind": "association", "from": "a", "to": "b", "id": "r1",
                   "color": "#d97706", "includeDocument": true}),
        )
        .await;
    assert!(!error, "{added}");
    let rel_colour = |doc: &Value| doc["diagram"]["relationships"][0]["color"].clone();
    assert_eq!(rel_colour(&added), "#d97706");
    assert!(added["markdown"].as_str().unwrap().contains("#d97706"));

    let (error, bad) = client
        .call_tool(
            "update_relationship",
            json!({"id": "r1", "color": "orange"}),
        )
        .await;
    assert!(error);
    assert!(bad.as_str().unwrap().contains("invalid color"));

    let (error, cleared) = client
        .call_tool(
            "update_relationship",
            json!({"id": "r1", "color": "", "includeDocument": true}),
        )
        .await;
    assert!(!error, "{cleared}");
    assert!(rel_colour(&cleared).is_null());

    let (error, batched) = client
        .call_tool(
            "apply_batch",
            json!({"operations": [{"op": "update_relationship", "id": "r1", "color": "#0891b2"}],
                   "includeDocument": true}),
        )
        .await;
    assert!(!error, "{batched}");
    assert_eq!(rel_colour(&batched), "#0891b2");
    client.server.stop().await;
}

#[tokio::test]
async fn update_document_sets_meta_and_description_partially_and_undoes() {
    let manager = manager();
    let mut client = McpClient::connect(manager.clone(), "token-meta").await;
    let (error, created) = client
        .call_tool(
            "create_diagram",
            json!({"kind": "class", "title": "Meta", "author": "Ada Example", "includeDocument": true}),
        )
        .await;
    assert!(!error, "{created}");
    assert_eq!(created["diagram"]["meta"]["author"], "Ada Example");

    let depth = manager.history_depths();
    let (error, updated) = client
        .call_tool(
            "update_document",
            json!({"subtitle": "Sub", "project": "Atlas", "version": "1.2", "showTitle": false,
                   "description": "Free text.", "includeDocument": true}),
        )
        .await;
    assert!(!error, "{updated}");
    assert_eq!(updated["diagram"]["meta"]["subtitle"], "Sub");
    assert_eq!(
        updated["diagram"]["meta"]["author"], "Ada Example",
        "untouched"
    );
    assert_eq!(updated["diagram"]["meta"]["showTitle"], false);
    assert_eq!(updated["diagram"]["meta"]["titleBlock"], true);
    assert_eq!(updated["diagram"]["description"], "Free text.");
    assert!(updated["markdown"].as_str().unwrap().contains("Atlas"));
    assert_eq!(manager.history_depths().0, depth.0 + 1);

    let (error, compact) = client
        .call_tool("update_document", json!({"author": ""}))
        .await;
    assert!(!error, "{compact}");
    assert_eq!(compact["documentIncluded"], false);
    let (_, doc) = client.call_tool("get_document", json!({})).await;
    assert_eq!(doc["diagram"]["meta"]["author"], "");
    assert_eq!(doc["diagram"]["meta"]["project"], "Atlas");

    let (error, undone) = client
        .call_tool("undo", json!({"includeDocument": true}))
        .await;
    assert!(!error, "{undone}");
    assert_eq!(undone["diagram"]["meta"]["author"], "Ada Example");
    client.server.stop().await;
}

#[tokio::test]
async fn export_with_path_is_compact_and_large_inline_exports_are_refused() {
    let manager = manager();
    let mut client = McpClient::connect(manager, "token-export-compact").await;
    let (error, _) = client
        .call_tool("create_diagram", json!({"kind": "class", "title": "Big"}))
        .await;
    assert!(!error);
    let operations: Vec<Value> = (0..120)
        .map(|i| json!({"op": "add_element", "kind": "class", "id": format!("c{i}"), "name": format!("Class{i}")}))
        .collect();
    let (error, result) = client
        .call_tool("apply_batch", json!({"operations": operations}))
        .await;
    assert!(!error, "{result}");

    let (error, refused) = client
        .call_tool("export_diagram", json!({"format": "svg"}))
        .await;
    assert!(error, "inline SVG over the limit must be refused");
    assert!(refused.as_str().unwrap().contains("path"));

    let dir = std::env::temp_dir().join(format!("flexuml-mcp-export-{}", std::process::id()));
    let path = dir.join("big.svg");
    let (error, saved) = client
        .call_tool(
            "export_diagram",
            json!({"format": "svg", "path": path.to_string_lossy()}),
        )
        .await;
    assert!(!error, "{saved}");
    assert!(saved.get("text").is_none());
    assert!(saved["savedTo"].is_string());
    assert!(saved["byteLength"].as_u64().unwrap() > 32 * 1024);
    assert!(saved["width"].as_u64().unwrap() > 0 && saved["height"].as_u64().unwrap() > 0);
    assert!(saved.to_string().len() < 1024);
    let _ = std::fs::remove_dir_all(&dir);
    client.server.stop().await;
}

#[tokio::test]
async fn relationship_line_weight_is_strict_settable_and_clearable() {
    let tools = super::server::FlexUmlServer::sanitized_tool_router().list_all();
    for name in ["add_relationship", "update_relationship"] {
        let tool = tools.iter().find(|tool| tool.name == name).unwrap();
        let schema = Value::Object(tool.input_schema.as_ref().clone());
        assert_eq!(
            schema["properties"]["lineWeight"]["type"], "string",
            "{name}"
        );
        let text = schema.to_string();
        for forbidden in ["$ref", "anyOf", "oneOf", "\"null\""] {
            assert!(!text.contains(forbidden), "{name} contains {forbidden}");
        }
    }
    let manager = manager();
    let mut client = McpClient::connect(manager, "token-line-weight").await;
    let (error, _) = client
        .call_tool("create_diagram", json!({"kind": "class", "title": "LW"}))
        .await;
    assert!(!error);
    let (error, result) = client
        .call_tool(
            "apply_batch",
            json!({"operations": [
                {"op": "add_element", "kind": "class", "id": "a", "name": "A"},
                {"op": "add_element", "kind": "class", "id": "b", "name": "B"},
                {"op": "add_relationship", "kind": "association", "id": "r1", "from": "a", "to": "b", "lineWeight": "bold"}
            ], "includeDocument": true}),
        )
        .await;
    assert!(!error, "{result}");
    let weight = |doc: &Value| doc["diagram"]["relationships"][0]["lineWeight"].clone();
    assert_eq!(weight(&result), "bold");
    let (error, updated) = client
        .call_tool(
            "update_relationship",
            json!({"id": "r1", "lineWeight": "thin", "includeDocument": true}),
        )
        .await;
    assert!(!error, "{updated}");
    assert_eq!(weight(&updated), "thin");
    let (error, bad) = client
        .call_tool(
            "update_relationship",
            json!({"id": "r1", "lineWeight": "huge"}),
        )
        .await;
    assert!(error);
    assert!(bad.as_str().unwrap().contains("lineWeight"));
    let (error, cleared) = client
        .call_tool(
            "update_relationship",
            json!({"id": "r1", "lineWeight": "", "includeDocument": true}),
        )
        .await;
    assert!(!error, "{cleared}");
    assert!(weight(&cleared).is_null());
    client.server.stop().await;
}

#[tokio::test]
async fn route_lock_and_sides_are_strict_and_guarded_by_override() {
    let tools = super::server::FlexUmlServer::sanitized_tool_router().list_all();
    for name in ["add_relationship", "update_relationship"] {
        let tool = tools.iter().find(|tool| tool.name == name).unwrap();
        let schema = Value::Object(tool.input_schema.as_ref().clone());
        assert_eq!(schema["properties"]["locked"]["type"], "boolean", "{name}");
        for field in ["sourceSide", "targetSide"] {
            assert_eq!(schema["properties"][field]["type"], "string", "{name}");
        }
        let text = schema.to_string();
        for forbidden in ["$ref", "anyOf", "oneOf", "\"null\""] {
            assert!(!text.contains(forbidden), "{name} contains {forbidden}");
        }
    }
    let manager = manager();
    let mut client = McpClient::connect(manager, "token-route-lock").await;
    let (error, _) = client
        .call_tool("create_diagram", json!({"kind": "class", "title": "Lock"}))
        .await;
    assert!(!error);
    let (error, result) = client
        .call_tool(
            "apply_batch",
            json!({"operations": [
                {"op": "add_element", "kind": "class", "id": "a", "name": "A", "x": 0, "y": 0},
                {"op": "add_element", "kind": "class", "id": "b", "name": "B", "x": 500, "y": 0},
                {"op": "add_relationship", "kind": "association", "id": "r1", "from": "a", "to": "b",
                 "sourceSide": "bottom", "targetSide": "bottom"}
            ], "includeDocument": true}),
        )
        .await;
    assert!(!error, "{result}");
    let rel = |doc: &Value| doc["diagram"]["relationships"][0].clone();
    assert_eq!(rel(&result)["sourceSide"], "bottom");
    assert_eq!(rel(&result)["targetSide"], "bottom");
    // A batch cannot lock an unrouted relationship.
    let (error, _) = client
        .call_tool(
            "apply_batch",
            json!({"operations": [{"op": "update_relationship", "id": "r1", "locked": true}]}),
        )
        .await;
    assert!(!error, "r1 already has a route, the lock is accepted");
    let (error, got) = client
        .call_tool(
            "update_relationship",
            json!({"id": "r1", "includeDocument": true}),
        )
        .await;
    assert!(!error, "{got}");
    assert_eq!(rel(&got)["locked"], true);
    let waypoints = rel(&got)["waypoints"].clone();
    assert!(!waypoints.as_array().unwrap().is_empty());
    // Changing the route of a locked relationship needs override.
    for change in [
        json!({"id": "r1", "waypoints": [{"x": 250.0, "y": 200.0}]}),
        json!({"id": "r1", "sourceSide": "top"}),
    ] {
        let (error, text) = client.call_tool("update_relationship", change).await;
        assert!(error, "{text}");
        assert!(text.to_string().contains("locked"), "{text}");
    }
    let (error, bad) = client
        .call_tool(
            "update_relationship",
            json!({"id": "r1", "sourceSide": "middle", "override": true}),
        )
        .await;
    assert!(error);
    assert!(bad.to_string().contains("sourceSide"));
    let (error, forced) = client
        .call_tool(
            "update_relationship",
            json!({"id": "r1", "sourceSide": "", "override": true, "includeDocument": true}),
        )
        .await;
    assert!(!error, "{forced}");
    assert!(rel(&forced)["sourceSide"].is_null());
    assert_eq!(rel(&forced)["locked"], true);
    // Moving an element never re-routes the locked relationship.
    let (error, moved) = client
        .call_tool(
            "update_element",
            json!({"id": "a", "y": 0, "x": 20, "includeDocument": true}),
        )
        .await;
    assert!(!error, "{moved}");
    assert_eq!(rel(&moved)["waypoints"], waypoints);
    // layout_diagram keeps it too.
    let (error, laid) = client
        .call_tool(
            "layout_diagram",
            json!({"sync": false, "includeDocument": true}),
        )
        .await;
    assert!(!error, "{laid}");
    assert_eq!(rel(&laid)["waypoints"], waypoints);
    let (error, unlocked) = client
        .call_tool(
            "update_relationship",
            json!({"id": "r1", "locked": false, "includeDocument": true}),
        )
        .await;
    assert!(!error, "{unlocked}");
    assert!(rel(&unlocked)["locked"].is_null() || rel(&unlocked)["locked"] == false);
    client.server.stop().await;
}

#[tokio::test]
async fn route_diagram_reroutes_without_moving_and_keeps_locked_routes() {
    let tools = super::server::FlexUmlServer::sanitized_tool_router().list_all();
    let tool = tools
        .iter()
        .find(|tool| tool.name == "route_diagram")
        .unwrap();
    let schema = Value::Object(tool.input_schema.as_ref().clone());
    assert_eq!(schema["properties"]["ids"]["type"], "array");
    let text = schema.to_string();
    for forbidden in ["$ref", "anyOf", "oneOf", "\"null\""] {
        assert!(
            !text.contains(forbidden),
            "route_diagram contains {forbidden}"
        );
    }
    let mut client = McpClient::connect(manager(), "token-route-diagram").await;
    let (error, _) = client
        .call_tool("create_diagram", json!({"kind": "class", "title": "Route"}))
        .await;
    assert!(!error);
    let bogus = json!([{"x": 250, "y": -400}]);
    let (error, built) = client
        .call_tool(
            "apply_batch",
            json!({"operations": [
                {"op": "add_element", "kind": "class", "id": "a", "name": "A", "x": 0, "y": 0},
                {"op": "add_element", "kind": "class", "id": "b", "name": "B", "x": 500, "y": 0},
                {"op": "add_relationship", "kind": "association", "id": "r1", "from": "a", "to": "b", "waypoints": bogus},
                {"op": "add_relationship", "kind": "association", "id": "r2", "from": "a", "to": "b", "waypoints": bogus}
            ], "override": true, "includeDocument": true}),
        )
        .await;
    assert!(!error, "{built}");
    let (error, locked) = client
        .call_tool(
            "update_relationship",
            json!({"id": "r2", "locked": true, "includeDocument": true}),
        )
        .await;
    assert!(!error, "{locked}");
    let positions = |doc: &Value| -> Vec<(Value, Value)> {
        doc["diagram"]["elements"]
            .as_array()
            .unwrap()
            .iter()
            .map(|el| (el["x"].clone(), el["y"].clone()))
            .collect()
    };
    let wp = |doc: &Value, i: usize| doc["diagram"]["relationships"][i]["waypoints"].clone();
    let before = positions(&locked);
    let (error, routed) = client
        .call_tool("route_diagram", json!({"includeDocument": true}))
        .await;
    assert!(!error, "{routed}");
    assert_eq!(positions(&routed), before);
    assert_ne!(wp(&routed, 0), wp(&locked, 0), "r1 was re-routed");
    assert_eq!(wp(&routed, 1), wp(&locked, 1), "locked r2 is kept");
    assert_eq!(routed["lockedKept"], 1);
    let (error, missing) = client
        .call_tool("route_diagram", json!({"ids": ["nope"]}))
        .await;
    assert!(error, "{missing}");
    let (error, undone) = client
        .call_tool("undo", json!({"includeDocument": true}))
        .await;
    assert!(!error, "{undone}");
    assert_eq!(wp(&undone, 0), wp(&locked, 0));
    client.server.stop().await;
}

#[tokio::test]
async fn fit_to_content_and_geometry_lists() {
    let mut client = McpClient::connect(manager(), "token-fit").await;
    let (error, _) = client
        .call_tool("create_diagram", json!({"kind": "graph", "title": "Fit"}))
        .await;
    assert!(!error);
    let (error, built) = client
        .call_tool(
            "apply_batch",
            json!({"operations": [
                {"op": "add_element", "kind": "graph_group", "id": "cloud", "name": "Cloud", "x": 0, "y": 0, "width": 900, "height": 700},
                {"op": "add_element", "kind": "graph_node", "id": "api", "name": "api", "x": 300, "y": 250, "parent": "cloud"},
                {"op": "add_element", "kind": "graph_node", "id": "db", "name": "db", "x": 520, "y": 260, "parent": "cloud"},
                {"op": "add_relationship", "kind": "graph_edge", "id": "r1", "from": "api", "to": "db"}
            ], "override": true}),
        )
        .await;
    assert!(!error, "{built}");
    let (error, leaf) = client
        .call_tool("update_element", json!({"id": "api", "fitToContent": true}))
        .await;
    assert!(error, "{leaf}");
    let (error, fitted) = client
        .call_tool(
            "update_element",
            json!({"id": "cloud", "fitToContent": true, "includeDocument": true}),
        )
        .await;
    assert!(!error, "{fitted}");
    let find = |doc: &Value, id: &str| {
        doc["diagram"]["elements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|el| el["id"] == id)
            .unwrap()
            .clone()
    };
    let cloud = find(&fitted, "cloud");
    assert!(cloud["width"].as_f64().unwrap() < 900.0);
    assert!(cloud["height"].as_f64().unwrap() < 700.0);
    assert_eq!(find(&fitted, "api")["x"], 300.0);
    // A locked container needs override.
    client
        .call_tool("update_element", json!({"id": "cloud", "locked": true}))
        .await;
    let (error, refused) = client
        .call_tool(
            "update_element",
            json!({"id": "cloud", "fitToContent": true}),
        )
        .await;
    assert!(error, "{refused}");
    // Geometry rows.
    let (error, plain) = client.call_tool("list_elements", json!({})).await;
    assert!(!error);
    assert!(plain["elements"][0]["width"].is_null());
    let (error, rows) = client
        .call_tool("list_elements", json!({"geometry": true}))
        .await;
    assert!(!error, "{rows}");
    let cloud_row = rows["elements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == "cloud")
        .unwrap();
    assert_eq!(cloud_row["locked"], true);
    assert_eq!(cloud_row["width"], cloud["width"]);
    let (error, rels) = client
        .call_tool("list_relationships", json!({"geometry": true}))
        .await;
    assert!(!error, "{rels}");
    let points = rels["relationships"][0]["points"].as_array().unwrap();
    assert!(points.len() >= 2, "{rels}");
    assert_eq!(rels["relationships"][0]["locked"], false);
    client.server.stop().await;
}

mod items;
mod pictures;

#[test]
fn corrupt_mcp_settings_are_moved_aside_and_replaced() {
    use super::McpSettings;
    let dir = std::env::temp_dir().join(format!("flexuml-mcp-corrupt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("mcp.json");
    let corrupt = dir.join("mcp.json.corrupt");
    std::fs::write(&path, "{ not json").unwrap();
    std::fs::write(&corrupt, "older junk").unwrap();

    let manager = manager();
    manager.configure_settings_path(path.clone());

    assert_eq!(std::fs::read_to_string(&corrupt).unwrap(), "{ not json");
    let loaded = McpSettings::load(&path).expect("a new valid settings file is written");
    assert_eq!(loaded.token, manager.settings().token);
    assert_ne!(loaded.token, "");
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[test]
fn owner_only_write_replaces_a_stale_temp_file() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("flexuml-mcp-stale-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("mcp.json");
    let temp = dir.join(format!(".mcp.json.{}.tmp", std::process::id()));
    std::fs::write(&temp, "stale").unwrap();
    std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o644)).unwrap();

    super::write_owner_only(&path, b"{}").unwrap();

    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}");
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    assert!(!temp.exists());
    let _ = std::fs::remove_dir_all(dir);
}

mod legacy_documents {
    use flexuml_domain::{check_layout, Diagram, LayoutOptions};
    use flexuml_markdown::FlexMarkdownCodec;
    use serde_json::json;

    use crate::mcp::server::{plan_batch, BatchOperation};

    const COMPONENT: &str = include_str!("testdata/legacy-component.md");
    const STATE: &str = include_str!("testdata/legacy-state.md");

    fn decode(text: &str) -> Diagram {
        FlexMarkdownCodec::new().decode_diagram(text).unwrap()
    }

    fn operations(value: serde_json::Value) -> Vec<BatchOperation> {
        serde_json::from_value(value).unwrap()
    }

    fn blocking_on(diagram: &Diagram, relationship: &str) -> Vec<String> {
        let options = LayoutOptions::for_diagram(diagram);
        check_layout(diagram, &options)
            .into_iter()
            .filter(|issue| issue.kind.is_blocking(&options))
            .filter(|issue| issue.relationships.iter().any(|id| id == relationship))
            .map(|issue| issue.kind.id().to_owned())
            .collect()
    }

    #[test]
    fn label_edit_of_a_legacy_arrow_is_not_rejected_for_old_issues() {
        for (text, id) in [(COMPONENT, "r5"), (STATE, "t7")] {
            let diagram = decode(text);
            assert!(
                !blocking_on(&diagram, id).is_empty(),
                "the fixture must carry a blocking legacy issue on {id}"
            );
            let before = diagram.relationship(id).unwrap().waypoints.clone();
            let plan = plan_batch(
                diagram,
                operations(json!([
                    {"op": "update_relationship", "id": id, "label": "renamed"}
                ])),
                false,
            )
            .unwrap_or_else(|error| panic!("{id}: {error}"));
            let rel = plan.diagram.relationship(id).unwrap();
            assert_eq!(rel.label.as_deref(), Some("renamed"));
            assert_eq!(rel.waypoints, before, "{id} keeps its stored route");
        }
    }

    #[test]
    fn a_new_blocking_issue_on_a_legacy_document_is_still_rejected() {
        let mut diagram = decode(COMPONENT);
        let target = diagram
            .elements
            .iter()
            .find(|element| element.parent.is_none() && element.kind.as_str() == "component")
            .unwrap()
            .clone();
        for element in &mut diagram.elements {
            element.locked = true;
        }
        // A locked element dropped on top of another locked one cannot be
        // fixed by the automatic layout: a genuinely new blocking issue,
        // even though the document already had old ones.
        let result = plan_batch(
            diagram,
            operations(json!([{
                "op": "add_element",
                "kind": "component",
                "id": "intruder",
                "name": "Intruder",
                "locked": true,
                "x": target.x + 5.0,
                "y": target.y + 5.0
            }])),
            false,
        );
        let error = result
            .err()
            .expect("new blocking geometry must be rejected");
        assert!(error.contains("node_overlap"), "{error}");
    }
}

#[tokio::test]
async fn document_margins_are_range_checked_and_defaults_are_not_stored() {
    let manager = manager();
    let mut client = McpClient::connect(manager.clone(), "token-margins").await;
    let (error, created) = client
        .call_tool(
            "create_diagram",
            json!({"kind": "class", "nodeSpacing": 24, "nodeClearance": 24,
                   "edgeClearance": 16, "includeDocument": true}),
        )
        .await;
    assert!(!error, "{created}");
    assert!(created["diagram"]["layout"].is_null(), "{created}");
    assert!(!created["markdown"].as_str().unwrap().contains("layout:"));

    let (error, huge) = client
        .call_tool(
            "create_diagram",
            json!({"kind": "class", "nodeSpacing": 1e9}),
        )
        .await;
    assert!(error, "{huge}");
    assert!(huge.to_string().contains("between 4 and 200"), "{huge}");

    let (error, updated) = client
        .call_tool(
            "update_document",
            json!({"edgeClearance": 40, "includeDocument": true}),
        )
        .await;
    assert!(!error, "{updated}");
    assert_eq!(updated["diagram"]["layout"]["edgeEdge"], 40.0);
    for bad in [json!({"edgeClearance": 1e9}), json!({"nodeClearance": 2})] {
        let (error, rejected) = client.call_tool("update_document", bad).await;
        assert!(error, "{rejected}");
        assert!(rejected.to_string().contains("between 4 and 200"));
    }
    let (error, back) = client
        .call_tool(
            "update_document",
            json!({"edgeClearance": 16, "includeDocument": true}),
        )
        .await;
    assert!(!error, "{back}");
    assert!(back["diagram"]["layout"].is_null(), "{back}");
    let (error, rejected) = client
        .call_tool("validate_diagram", json!({"options": {"nodeNode": 1e9}}))
        .await;
    assert!(error, "{rejected}");
    client.server.stop().await;
}

#[tokio::test]
async fn an_ai_architecture_is_created_edited_and_validated() {
    let manager = manager();
    let mut client = McpClient::connect(manager.clone(), "token-ai").await;
    let (error, created) = client
        .call_tool(
            "create_diagram",
            json!({"kind": "ai-architecture", "title": "Assistant", "sync": false, "includeDocument": true}),
        )
        .await;
    assert!(!error, "{created}");
    assert_eq!(created["diagram"]["kind"], "ai-architecture");

    let mut ids = Vec::new();
    for (kind, name) in [("ai_agent", "Planner"), ("ai_tool", "Search")] {
        let (error, added) = client
            .call_tool("add_element", json!({"kind": kind, "name": name}))
            .await;
        assert!(!error, "{added}");
        ids.push(added["elementId"].as_str().unwrap().to_owned());
    }
    let (error, added) = client
        .call_tool(
            "add_relationship",
            json!({"kind": "ai_invokes", "from": ids[0], "to": ids[1]}),
        )
        .await;
    assert!(!error, "{added}");

    let (error, report) = client.call_tool("validate_diagram", json!({})).await;
    assert!(!error, "{report}");
    assert_eq!(report["semanticValid"], true, "{report}");
    assert!(
        report["designWarnings"][0]
            .as_str()
            .unwrap()
            .contains("no model"),
        "{report}"
    );
    client.server.stop().await;
}

#[tokio::test]
async fn a_neural_architecture_with_style_keys_is_validated_and_exported_to_pdf() {
    let manager = manager();
    let mut client = McpClient::connect(manager, "token-neural").await;
    let (error, created) = client
        .call_tool(
            "create_diagram",
            json!({"kind": "neural-architecture", "title": "Residual block", "sync": false, "includeDocument": true}),
        )
        .await;
    assert!(!error, "{created}");
    assert_eq!(created["diagram"]["kind"], "neural-architecture");

    let (error, input) = client
        .call_tool(
            "add_element",
            json!({"kind": "nn_data", "name": "Input", "props": {"fill": "#e0f2fe", "shadow": "strong"}}),
        )
        .await;
    assert!(!error, "{input}");
    let input_id = input["elementId"].as_str().unwrap().to_owned();

    let (error, conv) = client
        .call_tool(
            "add_element",
            json!({
                "kind": "nn_conv",
                "name": "Conv",
                "props": {
                    "params": "3×3, s=2",
                    "dims": "64×112×112",
                    "shape": "pill",
                    "fill": "#dbeafe",
                    "stroke_width": "2",
                    "radius": "12",
                    "text_color": "#1e3a8a"
                }
            }),
        )
        .await;
    assert!(!error, "{conv}");
    let conv_id = conv["elementId"].as_str().unwrap().to_owned();

    let (error, tensor) = client
        .call_tool(
            "add_element",
            json!({"kind": "nn_tensor", "name": "Feature map", "props": {"look": "sheets", "count": "3", "dims": "64×56×56"}}),
        )
        .await;
    assert!(!error, "{tensor}");

    let (error, skip) = client
        .call_tool(
            "add_relationship",
            json!({
                "kind": "nn_skip",
                "from": input_id,
                "to": conv_id,
                "props": {"stroke_style": "dotted", "stroke_width": "1.5", "arrow_end": "diamond", "radius": "20"}
            }),
        )
        .await;
    assert!(!error, "{skip}");

    let (error, report) = client.call_tool("validate_diagram", json!({})).await;
    assert!(!error, "{report}");
    assert_eq!(report["semanticValid"], true, "{report}");
    assert!(report["designWarnings"].is_null(), "{report}");

    // An invalid style value is a warning, never an error.
    let (error, broken) = client
        .call_tool(
            "add_element",
            json!({"kind": "nn_activation", "name": "ReLU", "props": {"fill": "red"}}),
        )
        .await;
    assert!(!error, "{broken}");
    let (error, report) = client.call_tool("validate_diagram", json!({})).await;
    assert!(!error, "{report}");
    assert_eq!(report["semanticValid"], true, "{report}");
    assert!(
        report["designWarnings"][0]
            .as_str()
            .unwrap()
            .contains("`fill` has an invalid value `red`"),
        "{report}"
    );

    let dir = std::env::temp_dir().join(format!("flexuml-mcp-neural-{}", std::process::id()));
    let path = dir.join("residual.pdf");
    let (error, saved) = client
        .call_tool(
            "export_diagram",
            json!({"format": "pdf", "path": path.to_string_lossy()}),
        )
        .await;
    assert!(!error, "{saved}");
    assert_eq!(saved["format"], "pdf");
    assert_eq!(saved["mimeType"], "application/pdf");
    let bytes = std::fs::read(&path).unwrap();
    assert!(bytes.starts_with(b"%PDF-"));
    assert!(bytes.windows(5).any(|window| window == b"%%EOF"));
    assert_eq!(saved["byteLength"].as_u64().unwrap(), bytes.len() as u64);
    let _ = std::fs::remove_dir_all(&dir);
    client.server.stop().await;
}

fn batch_base_graph() -> Value {
    json!([
        {"op": "add_element", "kind": "graph_group", "id": "cloud", "name": "Cloud", "x": 0, "y": 0, "width": 900, "height": 700},
        {"op": "add_element", "kind": "graph_node", "id": "api", "name": "api", "x": 300, "y": 250, "parent": "cloud"},
        {"op": "add_element", "kind": "graph_node", "id": "db", "name": "db", "x": 520, "y": 260, "parent": "cloud"},
        {"op": "add_element", "kind": "graph_node", "id": "ext", "name": "ext", "x": 1100, "y": 300},
        {"op": "add_relationship", "kind": "graph_edge", "id": "r1", "from": "db", "to": "ext"}
    ])
}

#[tokio::test]
async fn batch_side_change_is_routed_like_the_single_tool() {
    let mut client = McpClient::connect(manager(), "token-batch-sides").await;
    let base = json!([
        {"op": "add_element", "kind": "class", "id": "a", "name": "A", "x": 0, "y": 0},
        {"op": "add_element", "kind": "class", "id": "b", "name": "B", "x": 500, "y": 0},
        {"op": "add_relationship", "kind": "association", "id": "r1", "from": "a", "to": "b"}
    ]);
    let rel = |doc: &Value| doc["diagram"]["relationships"][0].clone();
    let (error, _) = client
        .call_tool("create_diagram", json!({"kind": "class", "title": "Sides"}))
        .await;
    assert!(!error);
    let (error, built) = client
        .call_tool(
            "apply_batch",
            json!({"operations": base.clone(), "includeDocument": true}),
        )
        .await;
    assert!(!error, "{built}");
    let before = rel(&built)["waypoints"].clone();
    // Oracle: the single tool routes the existing relationship to the new sides.
    let (error, single) = client
        .call_tool(
            "update_relationship",
            json!({"id": "r1", "sourceSide": "top", "targetSide": "top", "includeDocument": true}),
        )
        .await;
    assert!(!error, "{single}");
    let expected = rel(&single)["waypoints"].clone();
    assert_ne!(expected, before, "the sides must change the route");

    let (error, _) = client
        .call_tool("create_diagram", json!({"kind": "class", "title": "Sides"}))
        .await;
    assert!(!error);
    let (error, _) = client
        .call_tool("apply_batch", json!({"operations": base}))
        .await;
    assert!(!error);
    let (error, batch) = client
        .call_tool(
            "apply_batch",
            json!({"operations": [
                {"op": "update_relationship", "id": "r1", "sourceSide": "top", "targetSide": "top"}
            ], "includeDocument": true}),
        )
        .await;
    assert!(!error, "{batch}");
    assert_eq!(rel(&batch)["sourceSide"], "top");
    assert_eq!(rel(&batch)["waypoints"], expected);
    client.server.stop().await;
}

#[tokio::test]
async fn batch_fit_to_content_matches_single_tool_and_moves_edges() {
    let mut client = McpClient::connect(manager(), "token-batch-fit").await;
    let (error, _) = client
        .call_tool("create_diagram", json!({"kind": "graph", "title": "Fit"}))
        .await;
    assert!(!error);
    let (error, _) = client
        .call_tool(
            "apply_batch",
            json!({"operations": batch_base_graph(), "override": true}),
        )
        .await;
    assert!(!error);
    let (error, single) = client
        .call_tool(
            "update_element",
            json!({"id": "cloud", "fitToContent": true, "includeDocument": true}),
        )
        .await;
    assert!(!error, "{single}");

    let (error, _) = client
        .call_tool("create_diagram", json!({"kind": "graph", "title": "Fit"}))
        .await;
    assert!(!error);
    let mut operations = batch_base_graph().as_array().unwrap().clone();
    operations.push(json!({"op": "update_element", "id": "cloud", "fitToContent": true}));
    let (error, batch) = client
        .call_tool(
            "apply_batch",
            json!({"operations": operations, "override": true, "includeDocument": true}),
        )
        .await;
    assert!(!error, "{batch}");
    let cloud = |doc: &Value| {
        doc["diagram"]["elements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|el| el["id"] == "cloud")
            .unwrap()
            .clone()
    };
    assert_ne!(cloud(&batch)["width"], json!(900.0), "{batch}");
    assert_eq!(cloud(&batch)["width"], cloud(&single)["width"]);
    assert_eq!(cloud(&batch)["height"], cloud(&single)["height"]);
    assert_eq!(
        batch["diagram"]["relationships"], single["diagram"]["relationships"],
        "edges must move with the fitted container"
    );
    client.server.stop().await;
}

#[tokio::test]
async fn batch_rejects_unknown_operation_fields() {
    let mut client = McpClient::connect(manager(), "token-batch-unknown").await;
    let (error, _) = client
        .call_tool(
            "create_diagram",
            json!({"kind": "graph", "title": "Unknown"}),
        )
        .await;
    assert!(!error);
    let (error, _) = client
        .call_tool("apply_batch", json!({"operations": batch_base_graph()}))
        .await;
    assert!(!error);
    let (error, text) = client
        .call_tool(
            "apply_batch",
            json!({"operations": [{"op": "update_element", "id": "api", "fitToCntent": true}]}),
        )
        .await;
    assert!(error, "{text}");
    assert!(text.to_string().contains("fitToCntent"), "{text}");
    client.server.stop().await;
}

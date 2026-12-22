//! Pictures over MCP: replies are shortened, shortened values keep the stored
//! picture, and hostile values never become more than text.

use serde_json::{json, Value};

use super::{manager, McpClient};

/// A 1x1 PNG.
const PAYLOAD: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

fn png() -> String {
    format!("data:image/png;base64,{PAYLOAD}")
}

fn picture(image: &str) -> Value {
    json!({"kind": "image", "props": {"image": image}, "includeDocument": true})
}

#[tokio::test]
async fn pictures_are_shortened_in_replies_and_restored_on_the_way_back() {
    let manager = manager();
    let mut client = McpClient::connect(manager.clone(), "t").await;
    let (error, created) = client
        .call_tool("create_diagram", json!({"kind": "class"}))
        .await;
    assert!(!error, "{created}");
    let (error, added) = client.call_tool("add_element", picture(&png())).await;
    assert!(!error, "{added}");
    assert!(!added.to_string().contains(PAYLOAD), "{added}");

    let stored = || manager.cached_document().unwrap().diagram.images;
    assert_eq!(stored()["img1"], png());

    let (_, shown) = client.call_tool("get_document", json!({})).await;
    let short = "data:image/png;base64,... (1 KB)";
    assert_eq!(shown["diagram"]["images"]["img1"], short, "{shown}");
    let markdown = shown["markdown"].as_str().unwrap();
    assert!(markdown.contains(short) && !markdown.contains(PAYLOAD));
    let resource = client
        .rpc("resources/read", json!({"uri": "flexuml://document"}))
        .await;
    assert!(!resource.to_string().contains(PAYLOAD), "{resource}");

    // The shortened document comes back.
    let (error, applied) = client
        .call_tool("apply_markdown", json!({"markdown": markdown}))
        .await;
    assert!(!error, "{applied}");
    assert_eq!(stored()["img1"], png());
    let (error, report) = client
        .call_tool("validate_diagram", json!({"diagram": shown["diagram"]}))
        .await;
    assert!(!error, "{report}");
    assert_eq!(report["semanticValid"], true, "{report}");

    // The same picture is stored once, an unused one is dropped.
    let (error, second) = client.call_tool("add_element", picture(&png())).await;
    assert!(!error, "{second}");
    assert_eq!(stored().len(), 1);
    for element in manager.cached_document().unwrap().diagram.elements {
        let (error, removed) = client
            .call_tool("remove_element", json!({"id": element.id}))
            .await;
        assert!(!error, "{removed}");
    }
    assert!(stored().is_empty());
    client.server.stop().await;
}

#[tokio::test]
async fn hostile_picture_values_are_never_read_or_accepted() {
    let manager = manager();
    let mut client = McpClient::connect(manager.clone(), "t").await;
    let (error, created) = client
        .call_tool("create_diagram", json!({"kind": "class"}))
        .await;
    assert!(!error, "{created}");
    let huge = format!("data:image/png;base64,iVBORw0KGgo{}", "A".repeat(6_000_001));
    for bad in [
        "data:text/html;base64,PGh0bWw+",
        "data:image/png;base64,@@@@",
        huge.as_str(),
    ] {
        let (error, reply) = client.call_tool("add_element", picture(bad)).await;
        assert!(error, "{reply}");
    }
    // A path or a URL is only the id of a picture that does not exist.
    for text in ["/etc/passwd", "https://example.org/a.png"] {
        let (error, reply) = client.call_tool("add_element", picture(text)).await;
        assert!(!error, "{reply}");
    }
    assert!(manager.cached_document().unwrap().diagram.images.is_empty());
    client.server.stop().await;
}

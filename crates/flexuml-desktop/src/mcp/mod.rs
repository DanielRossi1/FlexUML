//! Embedded MCP server (Model Context Protocol over Streamable HTTP).
//!
//! The server lives inside the desktop backend and exposes the same
//! application use cases as the UI, so external AI agents can inspect and
//! edit the diagram currently open in FlexUML. Edits are bridged to the
//! frontend through Tauri events; when no frontend is attached (for example in
//! tests or CLI-like usage) the server falls back to its own document cache.

pub mod ops;
pub mod schema;
pub mod server;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use flexuml_application::DiagramUseCases;
use flexuml_domain::Diagram;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use crate::dto::{DiagramDto, LayoutOptionsDto, LayoutReportDto, ValidationReportDto};
use ops::validation_report;

pub const DEFAULT_PORT: u16 = 3927;
pub const HOST: &str = "127.0.0.1";
pub const MCP_PATH: &str = "/mcp";

/// Settings of the embedded MCP server, persisted as JSON.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpSettings {
    pub enabled: bool,
    pub port: u16,
    pub token: String,
}

impl McpSettings {
    pub fn fresh() -> Self {
        Self {
            enabled: true,
            port: DEFAULT_PORT,
            token: generate_token(),
        }
    }

    pub fn load(path: &Path) -> Option<Self> {
        let raw = std::fs::read_to_string(path).ok()?;
        #[cfg(unix)]
        restrict_existing_permissions(path);
        let mut settings: Self = serde_json::from_str(&raw).ok()?;
        if settings.port == 0 {
            settings.port = DEFAULT_PORT;
        }
        if settings.token.trim().is_empty() {
            settings.token = generate_token();
        }
        Some(settings)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|error| {
                    format!(
                        "cannot create settings directory `{}`: {error}",
                        parent.display()
                    )
                })?;
            }
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|error| format!("cannot serialize MCP settings: {error}"))?;
        #[cfg(unix)]
        {
            write_owner_only(path, json.as_bytes())
                .map_err(|error| format!("cannot write `{}`: {error}", path.display()))
        }
        #[cfg(not(unix))]
        {
            std::fs::write(path, json)
                .map_err(|error| format!("cannot write `{}`: {error}", path.display()))
        }
    }
}

/// Settings files written by older builds may be world-readable. Tightens
/// them to owner-only; failures are non-fatal and only logged.
#[cfg(unix)]
fn restrict_existing_permissions(path: &Path) {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    let mode = match std::fs::metadata(path) {
        Ok(metadata) => metadata.mode() & 0o777,
        Err(error) => {
            eprintln!("FlexUML MCP cannot stat `{}`: {error}", path.display());
            return;
        }
    };
    if mode != 0o600 {
        if let Err(error) = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)) {
            eprintln!(
                "FlexUML MCP cannot restrict `{}` to owner-only: {error}",
                path.display()
            );
        }
    }
}

/// Writes the file through a temporary sibling and renames it into place, so
/// the token is never readable by other users, not even briefly.
#[cfg(unix)]
fn write_owner_only(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    let dir = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let file_name = path
        .file_name()
        .ok_or_else(|| std::io::Error::other("settings path has no file name"))?;
    let temp = dir.join(format!(
        ".{}.{}.tmp",
        file_name.to_string_lossy(),
        std::process::id()
    ));
    let result = (|| {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&temp)?;
        file.write_all(contents)?;
        file.sync_all()?;
        drop(file);
        // The creation mode is filtered by the umask and ignored for a
        // pre-existing temp file, so set the permissions explicitly.
        std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o600))?;
        std::fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

/// Binds the loopback port. A server that was just cancelled releases its
/// listener asynchronously, so `AddrInUse` is retried for up to one second.
fn bind_loopback(port: u16) -> Result<std::net::TcpListener, String> {
    const RETRY_WINDOW: Duration = Duration::from_secs(1);
    const RETRY_STEP: Duration = Duration::from_millis(50);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let deadline = std::time::Instant::now() + RETRY_WINDOW;
    loop {
        match std::net::TcpListener::bind(addr) {
            Ok(listener) => return Ok(listener),
            Err(error)
                if error.kind() == std::io::ErrorKind::AddrInUse
                    && std::time::Instant::now() < deadline =>
            {
                std::thread::sleep(RETRY_STEP);
            }
            Err(error) => return Err(format!("cannot bind {HOST}:{port}: {error}")),
        }
    }
}

pub fn generate_token() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Document snapshot exchanged with the frontend and stored in the server cache.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveDocument {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub markdown: String,
    pub diagram: DiagramDto,
}

impl LiveDocument {
    pub fn domain(&self) -> Result<Diagram, String> {
        self.diagram.clone().into_domain()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeRequest {
    pub id: u64,
    pub action: String,
    pub payload: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeResponse {
    pub id: u64,
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub result: Option<Value>,
    #[serde(default)]
    pub error: Option<String>,
}

type Emitter = Arc<dyn Fn(BridgeRequest) + Send + Sync>;

/// Request/response bridge between MCP tools (async tasks) and the Tauri
/// frontend (which owns the live editor state).
pub struct LiveBridge {
    pending: Mutex<HashMap<u64, oneshot::Sender<BridgeResponse>>>,
    counter: AtomicU64,
    attached: AtomicBool,
    emitter: Mutex<Option<Emitter>>,
}

impl LiveBridge {
    fn new() -> Self {
        Self {
            pending: Mutex::new(HashMap::new()),
            counter: AtomicU64::new(1),
            attached: AtomicBool::new(false),
            emitter: Mutex::new(None),
        }
    }

    pub fn set_emitter(&self, emitter: Emitter) {
        *self.emitter.lock().unwrap() = Some(emitter);
    }

    pub fn attach(&self) {
        self.attached.store(true, Ordering::SeqCst);
    }

    pub fn detach(&self) {
        self.attached.store(false, Ordering::SeqCst);
    }

    pub fn is_attached(&self) -> bool {
        self.attached.load(Ordering::SeqCst) && self.emitter.lock().unwrap().is_some()
    }

    /// Sends a request to the frontend. `None` means the frontend is not
    /// attached or did not answer in time; callers fall back to server state.
    pub async fn request(
        &self,
        action: &str,
        payload: Value,
        timeout: Duration,
    ) -> Option<Result<Value, String>> {
        if !self.is_attached() {
            return None;
        }
        let emitter = self.emitter.lock().unwrap().clone()?;
        let id = self.counter.fetch_add(1, Ordering::SeqCst);
        let (sender, receiver) = oneshot::channel();
        self.pending.lock().unwrap().insert(id, sender);
        emitter(BridgeRequest {
            id,
            action: action.to_owned(),
            payload,
        });
        match tokio::time::timeout(timeout, receiver).await {
            Ok(Ok(response)) => {
                if response.ok {
                    Some(Ok(response.result.unwrap_or(Value::Null)))
                } else {
                    Some(Err(response.error.unwrap_or_else(|| {
                        "frontend rejected the request".to_owned()
                    })))
                }
            }
            Ok(Err(_)) => None,
            Err(_) => {
                self.pending.lock().unwrap().remove(&id);
                None
            }
        }
    }

    pub fn resolve(&self, response: BridgeResponse) {
        if let Some(sender) = self.pending.lock().unwrap().remove(&response.id) {
            let _ = sender.send(response);
        }
    }
}

struct RunningServer {
    port: u16,
    shutdown: CancellationToken,
}

/// Status reported to the AI/MCP panel in the UI.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpStatusDto {
    pub enabled: bool,
    pub running: bool,
    pub host: &'static str,
    pub port: u16,
    pub endpoint: String,
    pub token: String,
    pub attached: bool,
    pub error: Option<String>,
    pub tools: Vec<&'static str>,
    pub resources: Vec<&'static str>,
}

/// Owner of the embedded MCP server lifecycle and shared state.
pub struct McpManager {
    service: Arc<dyn DiagramUseCases>,
    settings: Mutex<McpSettings>,
    settings_path: Mutex<Option<PathBuf>>,
    runtime: Mutex<Option<RunningServer>>,
    bridge: Arc<LiveBridge>,
    document: Mutex<Option<LiveDocument>>,
    last_error: Mutex<Option<String>>,
}

impl McpManager {
    pub fn new(service: Arc<dyn DiagramUseCases>) -> Self {
        Self {
            service,
            settings: Mutex::new(McpSettings::fresh()),
            settings_path: Mutex::new(None),
            runtime: Mutex::new(None),
            bridge: Arc::new(LiveBridge::new()),
            document: Mutex::new(None),
            last_error: Mutex::new(None),
        }
    }

    pub fn service(&self) -> &Arc<dyn DiagramUseCases> {
        &self.service
    }

    pub fn bridge(&self) -> &Arc<LiveBridge> {
        &self.bridge
    }

    pub fn set_emitter(&self, emitter: Emitter) {
        self.bridge.set_emitter(emitter);
    }

    pub fn attach(&self) {
        self.bridge.attach();
    }

    pub fn detach(&self) {
        self.bridge.detach();
    }

    pub fn resolve_bridge_response(&self, response: BridgeResponse) {
        self.bridge.resolve(response);
    }

    /// Loads persisted settings (if any) and prepares autostart.
    pub fn configure_settings_path(&self, path: PathBuf) {
        let loaded = McpSettings::load(&path);
        let mut settings = self.settings.lock().unwrap();
        if let Some(loaded) = loaded {
            *settings = loaded;
        } else {
            let _ = settings.save(&path);
        }
        *self.settings_path.lock().unwrap() = Some(path);
    }

    pub fn settings(&self) -> McpSettings {
        self.settings.lock().unwrap().clone()
    }

    fn persist_settings(&self, settings: &McpSettings) -> Result<(), String> {
        let path = self.settings_path.lock().unwrap().clone();
        if let Some(path) = path {
            settings.save(&path)?;
        }
        Ok(())
    }

    pub fn status(&self) -> McpStatusDto {
        let settings = self.settings();
        let running = self.runtime.lock().unwrap().is_some();
        let error = self.last_error.lock().unwrap().clone();
        McpStatusDto {
            enabled: settings.enabled,
            running,
            host: HOST,
            port: settings.port,
            endpoint: format!("http://{HOST}:{}{MCP_PATH}", settings.port),
            token: settings.token,
            attached: self.bridge.is_attached(),
            error,
            tools: server::TOOL_NAMES.to_vec(),
            resources: server::RESOURCE_NAMES.to_vec(),
        }
    }

    fn is_running(&self) -> bool {
        self.runtime.lock().unwrap().is_some()
    }

    /// Starts the HTTP server if enabled. Any previous instance is stopped.
    pub fn start(self: &Arc<Self>) -> Result<(), String> {
        self.stop();
        let settings = self.settings();
        if !settings.enabled {
            *self.last_error.lock().unwrap() = None;
            return Ok(());
        }
        match bind_loopback(settings.port) {
            Ok(listener) => self.serve(listener, settings.port, settings.token),
            Err(message) => {
                *self.last_error.lock().unwrap() = Some(message.clone());
                Err(message)
            }
        }
    }

    /// Runs the router on an already bound listener.
    fn serve(
        self: &Arc<Self>,
        std_listener: std::net::TcpListener,
        port: u16,
        token: String,
    ) -> Result<(), String> {
        if let Err(error) = std_listener.set_nonblocking(true) {
            let message = format!("cannot configure listener: {error}");
            *self.last_error.lock().unwrap() = Some(message.clone());
            return Err(message);
        }

        let shutdown = CancellationToken::new();
        let router = server::build_router(self.clone(), port, token);
        let cancellation = shutdown.clone();
        tauri::async_runtime::spawn(async move {
            let listener = match tokio::net::TcpListener::from_std(std_listener) {
                Ok(listener) => listener,
                Err(error) => {
                    eprintln!("FlexUML MCP listener error: {error}");
                    return;
                }
            };
            let _ = axum::serve(listener, router)
                .with_graceful_shutdown(async move { cancellation.cancelled_owned().await })
                .await;
        });
        *self.runtime.lock().unwrap() = Some(RunningServer { port, shutdown });
        *self.last_error.lock().unwrap() = None;
        Ok(())
    }

    pub fn stop(&self) {
        if let Some(running) = self.runtime.lock().unwrap().take() {
            let _ = running.port;
            running.shutdown.cancel();
        }
    }

    pub fn set_enabled(self: &Arc<Self>, enabled: bool) -> Result<McpStatusDto, String> {
        {
            let mut settings = self.settings.lock().unwrap();
            settings.enabled = enabled;
            let snapshot = settings.clone();
            drop(settings);
            self.persist_settings(&snapshot)?;
        }
        if enabled {
            self.start()?;
        } else {
            self.stop();
            *self.last_error.lock().unwrap() = None;
        }
        Ok(self.status())
    }

    pub fn set_port(self: &Arc<Self>, port: u16) -> Result<McpStatusDto, String> {
        if port == 0 {
            return Err("port must be between 1 and 65535".to_owned());
        }
        let previous = self.settings();
        if port == previous.port && (!previous.enabled || self.is_running()) {
            return Ok(self.status());
        }
        // Bind the new port while the old server is still running, so a
        // conflict leaves the current server untouched.
        let listener = if previous.enabled && port != previous.port {
            Some(bind_loopback(port)?)
        } else {
            None
        };
        self.stop();
        let persisted = {
            let mut settings = self.settings.lock().unwrap();
            settings.port = port;
            let snapshot = settings.clone();
            drop(settings);
            self.persist_settings(&snapshot)
        };
        let served = match listener {
            Some(listener) => {
                let token = self.settings().token;
                self.serve(listener, port, token)
            }
            None if previous.enabled => self.start(),
            None => Ok(()),
        };
        persisted?;
        served?;
        Ok(self.status())
    }

    pub fn regenerate_token(self: &Arc<Self>) -> Result<McpStatusDto, String> {
        {
            let mut settings = self.settings.lock().unwrap();
            settings.token = generate_token();
            let snapshot = settings.clone();
            drop(settings);
            self.persist_settings(&snapshot)?;
        }
        if self.settings().enabled {
            self.start()?;
        }
        Ok(self.status())
    }

    /// Updates the doc cache from desktop commands (open/save) so headless MCP
    /// calls always see the latest document.
    pub fn record_document(&self, path: Option<String>, markdown: String, diagram: DiagramDto) {
        *self.document.lock().unwrap() = Some(LiveDocument {
            path,
            markdown,
            diagram,
        });
    }

    pub fn cached_document(&self) -> Option<LiveDocument> {
        self.document.lock().unwrap().clone()
    }

    pub fn forget_document(&self) {
        *self.document.lock().unwrap() = None;
    }

    /// Fetches the live document from the frontend, falling back to the cache.
    pub async fn load_document(
        &self,
        provided: Option<DiagramDto>,
    ) -> Result<LiveDocument, String> {
        if let Some(diagram) = provided {
            let markdown = self
                .service
                .encode_markdown(&diagram.clone().into_domain()?)
                .unwrap_or_default();
            return Ok(LiveDocument {
                path: None,
                markdown,
                diagram,
            });
        }
        if let Some(result) = self
            .bridge
            .request("get_document", Value::Null, Duration::from_millis(1200))
            .await
        {
            match result {
                Ok(value) => {
                    if let Ok(document) = serde_json::from_value::<LiveDocument>(value) {
                        *self.document.lock().unwrap() = Some(document.clone());
                        return Ok(document);
                    }
                }
                Err(error) => return Err(format!("live document error: {error}")),
            }
        }
        self.cached_document().ok_or_else(|| {
            "No diagram is open. Call create_diagram or open_document first.".to_owned()
        })
    }

    /// Validates and encodes the document, mirrors it to the live frontend,
    /// and refreshes the server cache. Returns a warning when an attached
    /// editor did not confirm the update in time; the cache is updated anyway.
    pub async fn commit_document(
        &self,
        document: &mut LiveDocument,
        sync: bool,
        dirty: bool,
    ) -> Result<Option<String>, String> {
        let domain = document.domain()?;
        self.service
            .validate(&domain)
            .map_err(|error| error.to_string())?;
        document.markdown = self
            .service
            .encode_markdown(&domain)
            .map_err(|error| error.to_string())?;
        let mut sync_warning = None;
        if sync {
            let payload = serde_json::json!({
                "path": document.path,
                "markdown": document.markdown,
                "diagram": document.diagram,
                "dirty": dirty,
            });
            match self
                .bridge
                .request("apply_document", payload, Duration::from_millis(1500))
                .await
            {
                Some(Err(error)) => {
                    return Err(format!("frontend could not apply the document: {error}"));
                }
                Some(Ok(_)) => {}
                None if self.bridge.is_attached() => {
                    sync_warning = Some(
                        "the open editor did not confirm the update in time; it may show a stale diagram"
                            .to_owned(),
                    );
                }
                None => {}
            }
        }
        *self.document.lock().unwrap() = Some(document.clone());
        Ok(sync_warning)
    }

    /// Computes a validation + layout report for a domain diagram.
    pub fn report(&self, diagram: &Diagram, options: &LayoutOptionsDto) -> ValidationReportDto {
        validation_report(diagram, &options.into())
    }

    pub fn layout_report(&self, diagram: &Diagram, options: &LayoutOptionsDto) -> LayoutReportDto {
        ops::layout_report(diagram, &options.into())
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn generates_unique_tokens() {
        let first = generate_token();
        let second = generate_token();
        assert_eq!(first.len(), 64);
        assert_ne!(first, second);
    }

    #[test]
    fn settings_roundtrip() {
        let dir = std::env::temp_dir().join(format!("flexuml-mcp-settings-{}", std::process::id()));
        let path = dir.join("mcp.json");
        let mut settings = McpSettings::fresh();
        settings.port = 4123;
        settings.save(&path).unwrap();
        let loaded = McpSettings::load(&path).unwrap();
        assert_eq!(loaded.port, 4123);
        assert_eq!(loaded.token, settings.token);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    fn unique_test_dir(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, AtomicOrdering::Relaxed);
        std::env::temp_dir().join(format!("flexuml-mcp-{name}-{}-{id}", std::process::id()))
    }

    #[cfg(unix)]
    fn mode_of(path: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[cfg(unix)]
    #[test]
    fn loading_world_readable_settings_tightens_to_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = unique_test_dir("load-mode");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("mcp.json");
        McpSettings::fresh().save(&path).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(mode_of(&path), 0o644);

        let loaded = McpSettings::load(&path);
        assert!(loaded.is_some());
        assert_eq!(mode_of(&path), 0o600);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn newly_written_settings_are_owner_only() {
        let dir = unique_test_dir("write-mode");
        let path = dir.join("mcp.json");
        McpSettings::fresh().save(&path).unwrap();
        assert_eq!(mode_of(&path), 0o600);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

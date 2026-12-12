//! Local API bridge — the CLI/agent loopback server (OpenWhispr `cliBridge.js`
//! port, Rust edition).
//!
//! A tiny token-authenticated HTTP server bound to `127.0.0.1` on an
//! OS-assigned port, exposing Yap's notes, folders, and transcription history
//! as a stable `/v1` REST surface so terminals, scripts, and coding agents can
//! operate on Yap data while the app runs. Discovery matches OpenWhispr: on
//! start the app writes `{version, port, token}` to `~/.yap/cli-bridge.json`
//! (0600 on Unix) and removes it on stop — external tools read that file, then
//! send `Authorization: Bearer <token>`.
//!
//! Differences from the OpenWhispr original, all deliberate:
//! - OS-assigned port (`127.0.0.1:0`) instead of scanning 8200-8219 — the
//!   bridge file is the discovery mechanism, so a fixed range only adds
//!   collision risk (e.g. with an OpenWhispr install on the same machine).
//! - No `/audio` delete route (Yap doesn't retain dictation audio).
//! - Transcription ids are the history entry's unix-seconds `ts` (Yap's
//!   history has no row ids).
//! - Note mutations emit `yap-notes-changed` so the NotesView refreshes live
//!   (OpenWhispr broadcasts `note-added`/`note-updated` over IPC).
//!
//! Toggled by `config.bridge_enabled` (Integrations view); `sync()` is called
//! at setup and on every config save.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};
use tiny_http::{Method, Response, Server};

const BRIDGE_FILE_VERSION: u32 = 1;
/// What an AI app hears while talking to Code chats is switched off.
pub const CODE_CHATS_OFF: &str = "Talking to Code chats from AI apps is switched off in Yap. The user can switch it on in Yap: Settings → MCP → \"Let AI apps talk to your Code chats\".";
const MAX_BODY_BYTES: usize = 1024 * 1024;

struct Running {
    server: Arc<Server>,
    port: u16,
    token: String,
    thread: Option<std::thread::JoinHandle<()>>,
}

static STATE: Mutex<Option<Running>> = Mutex::new(None);

/// `~/.yap/cli-bridge.json` — a fixed, well-known path (NOT the data dir, and
/// portable mode doesn't move it) so external tools can find the bridge
/// without knowing how Yap was installed. Same contract as OpenWhispr's
/// `~/.openwhispr/cli-bridge.json`.
pub fn bridge_file_path() -> PathBuf {
    // Debug builds only (the e2e suite, tests): a test instance, and the
    // `yap.exe mcp` it's driven through, use their own discovery file, so a
    // run never touches the one the person's own Yap writes.
    #[cfg(debug_assertions)]
    if let Some(file) = std::env::var_os("YAP_BRIDGE_FILE").filter(|f| !f.is_empty()) {
        return PathBuf::from(file);
    }
    dirs::home_dir()
        .unwrap_or_else(crate::config::data_dir)
        .join(".yap")
        .join("cli-bridge.json")
}

/// Start/stop the bridge to match the config toggle. Idempotent.
pub fn sync(app: &AppHandle, enabled: bool) {
    if enabled {
        start(app);
    } else {
        stop();
    }
}

/// Status for the Integrations view: `{ running, port, bridgeFile }`.
pub fn status() -> Value {
    let guard = lock_state();
    json!({
        "running": guard.is_some(),
        "port": guard.as_ref().map(|r| r.port),
        "bridgeFile": bridge_file_path().to_string_lossy(),
    })
}

/// Local API bridge status for the Integrations view:
/// `{ running, port, bridgeFile }`.
#[tauri::command]
pub fn bridge_status() -> serde_json::Value {
    crate::integrations::bridge::status()
}

fn lock_state() -> std::sync::MutexGuard<'static, Option<Running>> {
    match STATE.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    }
}

pub fn start(app: &AppHandle) {
    let mut guard = lock_state();
    if guard.is_some() {
        return;
    }
    // Another Yap (say the installed app while a dev build runs) already
    // serves the API: keep its discovery file rather than hijacking it.
    if let Some((port, token)) = read_bridge_file() {
        if bridge_answers(port, &token) {
            tracing::debug!("bridge: another Yap already serves the local API on port {}", port);
            return;
        }
    }

    let mut raw = [0u8; 32];
    if let Err(e) = getrandom::fill(&mut raw) {
        tracing::error!("bridge: token generation failed: {}", e);
        return;
    }
    let token: String = raw.iter().map(|b| format!("{:02x}", b)).collect();

    let server = match Server::http("127.0.0.1:0") {
        Ok(s) => Arc::new(s),
        Err(e) => {
            tracing::error!("bridge: failed to bind loopback server: {}", e);
            return;
        }
    };
    let port = match server.server_addr().to_ip() {
        Some(addr) => addr.port(),
        None => {
            tracing::error!("bridge: no IP listen address");
            return;
        }
    };

    if let Err(e) = write_bridge_file(port, &token) {
        tracing::error!("bridge: failed to write bridge file: {}", e);
        return;
    }

    let srv = server.clone();
    let app = app.clone();
    let thread_token = token.clone();
    let thread = std::thread::Builder::new()
        .name("yap-bridge".into())
        .spawn(move || {
            for request in srv.incoming_requests() {
                handle_request(request, &thread_token, &app);
            }
        })
        .ok();

    *guard = Some(Running {
        server,
        port,
        token,
        thread,
    });
    tracing::info!("bridge: local API listening on 127.0.0.1:{}", port);
}

pub fn stop() {
    let running = lock_state().take();
    if let Some(mut running) = running {
        running.server.unblock();
        if let Some(t) = running.thread.take() {
            let _ = t.join();
        }
        // Only remove the discovery file while it's still ours.
        if read_bridge_file().is_some_and(|(_, token)| token == running.token) {
            remove_bridge_file();
        }
        tracing::info!("bridge: stopped");
    }
}

fn write_bridge_file(port: u16, token: &str) -> std::io::Result<()> {
    let path = bridge_file_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let payload = serde_json::to_string(&json!({
        "version": BRIDGE_FILE_VERSION,
        "port": port,
        "token": token,
    }))
    .expect("bridge file payload serializes");
    std::fs::write(&path, payload)?;
    // Owner-only on Unix; Windows home-dir ACLs already restrict to the user.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// `(port, token)` from the discovery file, if there is a readable one.
fn read_bridge_file() -> Option<(u16, String)> {
    let raw = std::fs::read_to_string(bridge_file_path()).ok()?;
    let v: Value = serde_json::from_str(&raw).ok()?;
    let port = u16::try_from(v.get("port")?.as_u64()?).ok()?;
    let token = v.get("token")?.as_str()?.to_string();
    Some((port, token))
}

/// Whether a live bridge answers on `port` with this token (a stale file from
/// a crashed instance points at a closed port).
fn bridge_answers(port: u16, token: &str) -> bool {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    // The network receipts (net.rs): Yap asking a Local API on this PC.
    let receipt = crate::privacy::net::begin(crate::privacy::net::Purpose::LocalApi, &format!("http://127.0.0.1:{port}/"));
    let Ok(mut stream) = std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(300)) else {
        receipt.failed(0, 0);
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let request = format!(
        "GET /v1/health HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {}\r\nConnection: close\r\n\r\n",
        token
    );
    if stream.write_all(request.as_bytes()).is_err() {
        receipt.failed(0, 0);
        return false;
    }
    let mut head = [0u8; 16];
    let n = stream.read(&mut head).unwrap_or(0);
    let ok = head[..n].starts_with(b"HTTP/1.1 200") || head[..n].starts_with(b"HTTP/1.0 200");
    receipt.answered(if ok { 200 } else { 0 }, request.len() as u64, n as u64);
    ok
}

fn remove_bridge_file() {
    if let Err(e) = std::fs::remove_file(bridge_file_path()) {
        if e.kind() != std::io::ErrorKind::NotFound {
            tracing::debug!("bridge: file removal failed: {}", e);
        }
    }
}

// ---- request handling ----

fn respond_json(request: tiny_http::Request, status: u16, body: &Value) {
    let body = body.to_string();
    // The network receipts (net.rs): an app on this PC asked, Yap answered.
    crate::privacy::net::local_api(status, request.body_length().unwrap_or(0) as u64, body.len() as u64);
    let response = Response::from_string(body)
        .with_status_code(status)
        .with_header(
            tiny_http::Header::from_bytes(
                &b"Content-Type"[..],
                &b"application/json; charset=utf-8"[..],
            )
            .expect("static header"),
        );
    let _ = request.respond(response);
}

fn respond_error(request: tiny_http::Request, status: u16, code: &str, message: &str) {
    respond_json(
        request,
        status,
        &json!({ "error": { "code": code, "message": message } }),
    );
}

fn respond_no_content(request: tiny_http::Request) {
    crate::privacy::net::local_api(204, request.body_length().unwrap_or(0) as u64, 0);
    let _ = request.respond(Response::empty(204));
}

/// A change's answer once its store has been saved: `ok` (the success
/// answer), or a 500 `save_failed` with the person's words when the save
/// failed (`saving.rs`: the change is kept in memory and saved with the
/// next one), so an AI app never says it saved what didn't reach the disk.
fn respond_saved(request: tiny_http::Request, saved: Result<(), crate::shell::saving::SaveError>, ok: impl FnOnce(tiny_http::Request)) {
    match saved {
        Ok(()) => ok(request),
        Err(e) => respond_error(request, 500, "save_failed", &e.to_string()),
    }
}

/// Compare secrets without leaking length/prefix timing: hash both sides.
fn token_matches(supplied: &str, expected: &str) -> bool {
    Sha256::digest(supplied.as_bytes()) == Sha256::digest(expected.as_bytes())
}

/// Percent-decode a query value ('+' = space).
fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' => {
                if let (Some(h), Some(l)) = (
                    bytes.get(i + 1).and_then(|b| (*b as char).to_digit(16)),
                    bytes.get(i + 2).and_then(|b| (*b as char).to_digit(16)),
                ) {
                    out.push((h * 16 + l) as u8);
                    i += 2;
                } else {
                    out.push(b'%');
                }
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_query(query: &str) -> Vec<(String, String)> {
    query
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|p| match p.split_once('=') {
            Some((k, v)) => (url_decode(k), url_decode(v)),
            None => (url_decode(p), String::new()),
        })
        .collect()
}

fn query_get<'a>(params: &'a [(String, String)], key: &str) -> Option<&'a str> {
    params
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn handle_request(mut request: tiny_http::Request, token: &str, app: &AppHandle) {
    // Belt-and-braces: the socket is bound to 127.0.0.1, but verify anyway
    // (mirrors the OpenWhispr loopback check).
    let is_loopback = request
        .remote_addr()
        .map(|a| a.ip().is_loopback())
        .unwrap_or(false);
    if !is_loopback {
        respond_error(request, 403, "forbidden", "Forbidden");
        return;
    }

    let auth = request
        .headers()
        .iter()
        .find(|h| h.field.equiv("Authorization"))
        .map(|h| h.value.as_str().to_string())
        .unwrap_or_default();
    let expected = format!("Bearer {}", token);
    if !token_matches(&auth, &expected) {
        respond_error(request, 401, "unauthorized", "Unauthorized");
        return;
    }

    let url = request.url().to_string();
    let (path, query) = match url.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (url, String::new()),
    };
    let params = parse_query(&query);
    let method = request.method().clone();

    // Read + parse the JSON body for mutating verbs (capped).
    let mut body = Value::Object(Default::default());
    if !matches!(method, Method::Get | Method::Delete) {
        let mut raw = String::new();
        let mut limited = request.as_reader().take((MAX_BODY_BYTES + 1) as u64);
        if limited.read_to_string(&mut raw).is_err() {
            respond_error(request, 400, "validation_error", "Unreadable request body");
            return;
        }
        if raw.len() > MAX_BODY_BYTES {
            respond_error(request, 400, "validation_error", "Request body too large");
            return;
        }
        if !raw.trim().is_empty() {
            match serde_json::from_str(&raw) {
                Ok(v) => body = v,
                Err(_) => {
                    respond_error(request, 400, "validation_error", "Invalid JSON payload");
                    return;
                }
            }
        }
    }

    let segments: Vec<String> = path
        .trim_matches('/')
        .split('/')
        .map(|s| s.to_string())
        .collect();
    let segs: Vec<&str> = segments.iter().map(|s| s.as_str()).collect();

    route(request, &method, &segs, &params, &body, app);
}

/// Envelope helpers matching OpenWhispr's v1 API shape.
fn list_envelope(data: Value) -> Value {
    json!({ "data": data, "has_more": false, "next_cursor": null })
}

fn str_field<'a>(body: &'a Value, key: &str) -> Option<&'a str> {
    body.get(key).and_then(|v| v.as_str())
}

fn route(
    request: tiny_http::Request,
    method: &Method,
    segs: &[&str],
    params: &[(String, String)],
    body: &Value,
    app: &AppHandle,
) {
    let limit = |default: usize| {
        query_get(params, "limit")
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(default)
    };

    // The reads Claude Code runs share (`read_path`): meetings, notes,
    // tasks, folders.
    if *method == Method::Get {
        if let Some(answer) = read_route(segs, params) {
            match answer {
                Ok(body) => respond_json(request, 200, &body),
                Err((status, code, message)) => respond_error(request, status, code, &message),
            }
            return;
        }
    }

    match (method, segs) {
        (Method::Get, ["v1", "health"]) => {
            respond_json(
                request,
                200,
                &json!({ "data": { "ok": true, "version": BRIDGE_FILE_VERSION, "app": "yap" } }),
            );
        }

        // ---- notes (their reads in `read_route`) ----
        (Method::Post, ["v1", "notes", "create"]) => {
            // Notes an AI app saves through `yap.exe mcp` say so.
            let source = match str_field(body, "source") {
                Some("mcp") => "mcp",
                _ => "api",
            };
            let note = crate::notes::create(
                str_field(body, "title").unwrap_or("Untitled Note"),
                str_field(body, "content").unwrap_or(""),
                source,
                str_field(body, "folder").unwrap_or(""),
            );
            let _ = app.emit("yap-notes-changed", ());
            respond_saved(request, crate::notes::SAVER.status(), |r| respond_json(r, 201, &json!({ "data": note })));
        }
        (Method::Patch, ["v1", "notes", id]) => {
            let Some(id) = parse_id(id) else {
                respond_error(request, 404, "not_found", "Invalid note id");
                return;
            };
            let participants = body.get("participants").and_then(|v| v.as_array()).map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect::<Vec<_>>()
            });
            match crate::notes::update(
                id,
                str_field(body, "title").map(|s| s.to_string()),
                str_field(body, "content").map(|s| s.to_string()),
                str_field(body, "folder").map(|s| s.to_string()),
                participants,
            ) {
                Ok(()) => {
                    let _ = app.emit("yap-notes-changed", ());
                    let note = crate::notes::get(id);
                    respond_saved(request, crate::notes::SAVER.status(), |r| respond_json(r, 200, &json!({ "data": note })));
                }
                Err(e) => respond_error(request, 404, "not_found", &e),
            }
        }
        (Method::Delete, ["v1", "notes", id]) => {
            match delete_note(id) {
                Ok(note_id) => {
                    let _ = app.emit("yap-notes-changed", ());
                    let _ = app.emit(crate::meetings::end::EVENT_DELETED, json!({ "id": note_id }));
                    respond_saved(request, crate::notes::SAVER.status(), respond_no_content);
                }
                Err((status, code, message)) => respond_error(request, status, code, &message),
            }
        }

        // ---- folders (the list in `read_route`) ----
        (Method::Post, ["v1", "folders", "create"]) => {
            let name = str_field(body, "name").unwrap_or("").trim().to_string();
            if name.is_empty() {
                respond_error(request, 400, "validation_error", "Folder name is required");
                return;
            }
            let folders = crate::notes::folder_create(&name);
            let _ = app.emit("yap-notes-changed", ());
            let body = json!({ "data": { "name": name, "folders": folders } });
            respond_saved(request, crate::notes::SAVER.status(), |r| respond_json(r, 201, &body));
        }

        // ---- meetings and tasks: in `read_route` ----
        (Method::Get, ["v1", "mcp", "config"]) => {
            let cfg = crate::config::load();
            respond_json(request, 200, &json!({ "data": { "allowWrites": cfg.mcp_allow_writes, "allowCodeChats": cfg.mcp_code_chats } }));
        }

        // ---- Code chats, for AI apps (Yap's MCP server; agents/linked.rs `outside_*`) ----
        (_, ["v1", "code-chats", ..]) if !crate::config::load().mcp_code_chats => {
            respond_error(request, 403, "forbidden", CODE_CHATS_OFF);
        }
        (Method::Get, ["v1", "code-chats"]) => {
            let listed = crate::agents::linked::outside_list(query_get(params, "query").unwrap_or(""));
            let data: Value = serde_json::from_str(&listed).unwrap_or(Value::Null);
            respond_json(request, 200, &json!({ "data": data }));
        }
        (Method::Get, ["v1", "code-chats", id]) => {
            let mut args = serde_json::Map::new();
            args.insert("chat".into(), json!(parse_id(id).unwrap_or(0)));
            if let Some(b) = query_get(params, "before").and_then(|v| v.parse::<u64>().ok()) {
                args.insert("before".into(), json!(b));
            }
            match crate::agents::linked::outside_read(&args) {
                Ok(text) => respond_json(request, 200, &json!({ "data": { "text": text } })),
                Err(e) => respond_error(request, 404, "not_found", &e),
            }
        }
        (Method::Get, ["v1", "code-chats", id, "since"]) => {
            let after = query_get(params, "after").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
            match crate::agents::linked::outside_since(parse_id(id).unwrap_or(0), after) {
                Ok(v) => respond_json(request, 200, &json!({ "data": v })),
                Err(e) => respond_error(request, 404, "not_found", &e),
            }
        }
        (Method::Post, ["v1", "code-chats", id, "messages"]) => {
            let text = str_field(body, "text").unwrap_or("");
            let from = str_field(body, "from").unwrap_or("");
            match crate::agents::linked::outside_message(parse_id(id).unwrap_or(0), from, text) {
                Ok(v) => respond_json(request, 201, &json!({ "data": v })),
                Err(e) => respond_error(request, 400, "validation_error", &e),
            }
        }

        // ---- transcriptions (dictation history; id = unix-seconds ts) ----
        (Method::Get, ["v1", "transcriptions", "list"]) => {
            respond_json(request, 200, &list_envelope(crate::dictation::history::list(limit(50))));
        }
        (Method::Get, ["v1", "transcriptions", id]) => {
            match parse_id(id).and_then(crate::dictation::history::get_by_ts) {
                Some(e) => respond_json(request, 200, &json!({ "data": e })),
                None => respond_error(
                    request,
                    404,
                    "not_found",
                    &format!("Transcription {} not found", id),
                ),
            }
        }
        (Method::Delete, ["v1", "transcriptions", id]) => {
            match parse_id(id).map(crate::dictation::history::delete_by_ts) {
                Some(true) => {
                    let _ = app.emit("yap-history-changed", ());
                    respond_saved(request, crate::dictation::history::SAVER.status(), respond_no_content)
                }
                _ => respond_error(
                    request,
                    404,
                    "not_found",
                    &format!("Transcription {} not found", id),
                ),
            }
        }

        _ => respond_error(request, 404, "not_found", "Not found"),
    }
}

/// A read route's failure: status, code, message.
type ReadError = (u16, &'static str, String);

/// **The reads**: the routes `yap.exe mcp`'s tools read meetings, notes,
/// tasks and folders through — `GET /v1/notes/list|search|<id>`,
/// `/v1/folders/list`, `/v1/meetings/list|search`, `/v1/tasks/list` — as the
/// response's JSON body. `None` for every other route (the dictation
/// history's among them: never read here). Shared with the Claude Code runs'
/// endpoint ([`read_path`]), so both serve the same views.
fn read_route(segs: &[&str], params: &[(String, String)]) -> Option<Result<Value, ReadError>> {
    let limit = |default: usize| {
        query_get(params, "limit")
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(default)
    };
    let found = match segs {
        ["v1", "notes", "list"] => {
            let folder = query_get(params, "folder");
            let note_type = query_get(params, "note_type");
            let mut items: Vec<Value> = match crate::notes::list() {
                Value::Array(a) => a,
                _ => Vec::new(),
            };
            if let Some(f) = folder {
                items.retain(|n| {
                    n.get("folder").and_then(|v| v.as_str()).map(|v| v.eq_ignore_ascii_case(f))
                        == Some(true)
                });
            }
            if let Some(t) = note_type {
                items.retain(|n| n.get("noteType").and_then(|v| v.as_str()) == Some(t));
            }
            items.truncate(limit(100));
            Ok(list_envelope(Value::Array(items)))
        }
        ["v1", "notes", "search"] => {
            let q = query_get(params, "q").unwrap_or("");
            if q.trim().is_empty() {
                return Some(Err((400, "validation_error", "Search query is required".into())));
            }
            let results: Vec<Value> = crate::chat::tools::search_notes(q, limit(20))
                .into_iter()
                .map(|(score, n)| {
                    let preview: String = n.content.chars().take(200).collect();
                    json!({
                        "id": n.id,
                        "title": n.title,
                        "folder": n.folder,
                        "noteType": n.note_type,
                        "score": score,
                        "preview": preview,
                        "createdTs": n.created_ts,
                        "updatedTs": n.updated_ts,
                    })
                })
                .collect();
            Ok(list_envelope(json!(results)))
        }
        ["v1", "notes", id] => match parse_id(id).and_then(crate::notes::get) {
            Some(note) => Ok(json!({ "data": note })),
            None => Err((404, "not_found", format!("Note {} not found", id))),
        },
        ["v1", "folders", "list"] => Ok(list_envelope(json!(crate::notes::folders()))),
        // ---- meetings (what `yap.exe mcp` reads; views in mcp.rs) ----
        ["v1", "meetings", "list"] => {
            let notes = crate::notes::all();
            let items = crate::integrations::mcp::list_meetings(&notes, query_get(params, "folder"), limit(50));
            Ok(list_envelope(json!(items)))
        }
        ["v1", "meetings", "search"] => {
            let q = query_get(params, "q").unwrap_or("");
            if crate::integrations::mcp::query_words(q).is_empty() {
                return Some(Err((
                    400,
                    "validation_error",
                    "Search with at least one word of three or more letters".into(),
                )));
            }
            let notes = crate::notes::all();
            let items = crate::integrations::mcp::search_meetings(&notes, q, limit(10));
            Ok(list_envelope(json!(items)))
        }
        // ---- tasks (the checkboxes in notes' summaries, tasks.rs): read only ----
        ["v1", "tasks", "list"] => {
            let status = query_get(params, "status").unwrap_or("open");
            if !matches!(status, "open" | "done" | "all") {
                return Some(Err((400, "validation_error", "status is open, done or all".into())));
            }
            let notes = crate::notes::all();
            let items = crate::integrations::mcp::list_tasks(&notes, status, limit(200));
            Ok(list_envelope(json!(items)))
        }
        _ => return None,
    };
    Some(found)
}

/// [`read_route`] for a path with its query (`/v1/meetings/search?q=…`), as
/// `mcp.rs`'s tools ask for it: the Claude Code runs' endpoint reads
/// meetings and notes in process this way (`claude_live/reads.rs`), with
/// no Local API needed. `None`: not one of the reads.
pub(crate) fn read_path(path: &str) -> Option<Result<Value, (u16, String)>> {
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let params = parse_query(query);
    let segs: Vec<&str> = path.trim_matches('/').split('/').collect();
    read_route(&segs, &params).map(|r| r.map_err(|(status, _, message)| (status, message)))
}

/// `DELETE /v1/notes/{id}`: the note deleted (its id), or the answer —
/// 404, or 409 for the note a meeting is recording into (the shared delete
/// path refuses it: `meetings::recorder::delete_note`).
fn delete_note(id: &str) -> Result<u64, (u16, &'static str, String)> {
    let note = parse_id(id)
        .and_then(crate::notes::get)
        .ok_or_else(|| (404, "not_found", format!("Note {id} not found")))?;
    crate::meetings::recorder::delete_note(note.id).map_err(|e| (409, "conflict", e))?;
    Ok(note.id)
}

fn parse_id(s: &str) -> Option<u64> {
    let id = s.parse::<u64>().ok()?;
    (id > 0).then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_decode_handles_percent_and_plus() {
        assert_eq!(url_decode("hello+world"), "hello world");
        assert_eq!(url_decode("a%20b%2Fc"), "a b/c");
        assert_eq!(url_decode("caf%C3%A9"), "café");
        // Malformed escapes pass through instead of panicking.
        assert_eq!(url_decode("100%"), "100%");
        assert_eq!(url_decode("%zz"), "%zz");
    }

    #[test]
    fn parse_query_splits_pairs() {
        let p = parse_query("q=hello+world&limit=5&flag");
        assert_eq!(query_get(&p, "q"), Some("hello world"));
        assert_eq!(query_get(&p, "limit"), Some("5"));
        assert_eq!(query_get(&p, "flag"), Some(""));
        assert_eq!(query_get(&p, "missing"), None);
    }

    #[test]
    fn token_compare_matches_only_exact() {
        assert!(token_matches("Bearer abc", "Bearer abc"));
        assert!(!token_matches("Bearer abd", "Bearer abc"));
        assert!(!token_matches("", "Bearer abc"));
    }

    #[test]
    fn bridge_probe_tells_live_from_stale() {
        // A listener answering 200 counts as a live bridge...
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut conn, _) = listener.accept().unwrap();
            let mut buf = [0u8; 512];
            let _ = conn.read(&mut buf);
            let _ = conn.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
        });
        assert!(bridge_answers(port, "token"));
        server.join().unwrap();
        // ...a closed port (a crashed instance's leftover file) doesn't.
        assert!(!bridge_answers(port, "token"));
    }

    /// The reads Claude Code runs share are meetings, notes, tasks and
    /// folders: never the dictation history, the health check or a write.
    #[test]
    fn the_shared_reads_never_include_the_dictation_history() {
        for path in ["/v1/transcriptions/list", "/v1/transcriptions/1759000000", "/v1/health", "/v1/mcp/config", "/v1/notes/create/extra", "/v1/folders/create"] {
            assert!(read_path(path).is_none(), "{path}");
        }
        let refused = read_path("/v1/meetings/search?q=a").unwrap().unwrap_err();
        assert_eq!(refused.0, 400, "a search needs a word of three letters");
        assert_eq!(read_path("/v1/tasks/list?status=later").unwrap().unwrap_err().0, 400);
        assert_eq!(read_path("/v1/notes/0").unwrap().unwrap_err().0, 404);
    }

    #[test]
    fn parse_id_rejects_junk() {
        assert_eq!(parse_id("42"), Some(42));
        assert_eq!(parse_id("0"), None);
        assert_eq!(parse_id("abc"), None);
        assert_eq!(parse_id("-1"), None);
    }

    /// `DELETE /v1/notes/{id}` on the note a meeting is recording into:
    /// refused (409), the note kept. Until 2026-10-24 the local API deleted
    /// it, and the recorder went on into a note that wasn't there.
    #[test]
    fn the_local_api_never_deletes_the_note_being_recorded() {
        let _turn = crate::meetings::recorder::SLOT_TESTS.lock().unwrap_or_else(|p| p.into_inner());
        let note = crate::notes::create("Client call", "", "meeting", "Meetings");
        let recording = crate::meetings::recorder::claim_for_test(note.id);
        let refused = delete_note(&note.id.to_string()).unwrap_err();
        assert_eq!((refused.0, refused.1), (409, "conflict"));
        assert!(crate::notes::get(note.id).is_some(), "the note is kept");
        drop(recording);
        assert_eq!(delete_note(&note.id.to_string()), Ok(note.id));
        assert!(crate::notes::get(note.id).is_none());
        assert_eq!(delete_note(&note.id.to_string()).unwrap_err().0, 404);
    }
}

//! **The Agents UI's commands**: the agents and their logs, Stop, Continue, a
//! message, Undo, Open in terminal, the folders, each chat's Mode and
//! workspace (Code chats), and the one-time Bypass OK. (Starting an agent is
//! Chat's: `start_agent`.)

use serde::Serialize;
use serde_json::Value;

use super::workspaces::{self, Folder};
use super::modes::{self, Mode};
use super::store::{self, Agent};
use super::{code_chat, consent, runner};

/// An agent with its log (the tab replays it).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentWithLog {
    pub agent: Agent,
    /// Its `yap-agent` events, oldest first (empty once swept).
    pub log: Vec<Value>,
}

/// An agent as the page reads it: `active` when the runner has it now (so a
/// row whose record says it's at work, but that nothing runs, can be moved
/// to Finished), the background work its turn waits for (`waiting`), and
/// every turn's words whole (17 Nov 2026, `words::whole`: a long report's
/// Open shows all of it).
fn as_read(agent: Agent) -> Agent {
    let mut agent = super::words::whole(agent);
    agent.active = runner::active(&agent.id);
    agent.waiting = runner::waiting(&agent.id);
    agent
}

/// Every agent, newest first.
#[tauri::command]
pub async fn agent_list() -> Vec<Agent> {
    // (Off the async runtime: a long report's words are read from its file.)
    tauri::async_runtime::spawn_blocking(|| store::list().into_iter().map(as_read).collect()).await.unwrap_or_default()
}

/// An agent and its log.
#[tauri::command]
pub async fn agent_get(id: String) -> Result<AgentWithLog, String> {
    let agent = as_read(store::get(&id).ok_or("There's no such agent.")?);
    let log = tauri::async_runtime::spawn_blocking(move || store::log_read(&id)).await.unwrap_or_default();
    Ok(AgentWithLog { agent, log })
}

/// **What a message for this chat's own session does now** (the message
/// box's queue): `"taking"` sends it (a tool call is out), `"writing"`
/// queues it, `"idle"` sends it as ever (`runner::queue_state`).
#[tauri::command]
pub fn agent_queue(conversation: u64) -> &'static str {
    runner::queue_state(conversation)
}

/// **Rewind** a Code chat to before its message `index` (14 Nov 2026,
/// `agents/rewind.rs`): that message's turn and every later one go, from
/// the chat and from Claude's session; `files`: the files they changed are
/// put back too.
#[tauri::command]
pub async fn agent_rewind(conversation: u64, index: usize, files: bool) -> Result<super::rewind::Rewound, String> {
    // (Off the main thread: it may ask Claude Code first, and puts files back.)
    tauri::async_runtime::spawn_blocking(move || super::rewind::rewind(conversation, index, files)).await.map_err(|e| e.to_string())?
}

/// **Fork from here** (14 Nov 2026, `agents/rewind.rs`): a new Code chat
/// with a Code chat up to and including its message `index`'s turn. The new
/// chat's id.
#[tauri::command]
pub async fn agent_fork(conversation: u64, index: usize) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || super::rewind::fork(conversation, index)).await.map_err(|e| e.to_string())?
}

/// Stop an agent (a queued one comes off the queue).
#[tauri::command]
pub async fn agent_stop(id: String) -> Result<Agent, String> {
    runner::stop(&id).map(as_read)
}

/// **Keep waiting** for the background work an agent's turn waits for (16
/// Nov 2026): asked once it had waited `runner::BACKGROUND_ASK`, the person
/// said keep waiting — asked again after as long again. Stop is
/// [`agent_stop`].
#[tauri::command]
pub async fn agent_keep_waiting(id: String) -> Result<Agent, String> {
    runner::keep_waiting(&id).map(as_read)
}

/// Continue a stopped, interrupted or failed agent.
#[tauri::command]
pub async fn agent_continue(id: String) -> Result<Agent, String> {
    runner::continue_agent(&id).map(as_read)
}

/// A message for an agent, typed in its tab: to it at once while it works,
/// else its next turn. "Go ahead" after a plan carries it out.
#[tauri::command]
pub async fn agent_message(id: String, text: String) -> Result<Agent, String> {
    let go = consent::go_ahead(&text);
    runner::message(&id, &text, go).map(as_read)
}

/// **Go ahead with an agent's plan**: the report card's button, the Agent
/// panel's row (the person's click is their consent): its next turn now,
/// Yap's own go-ahead at the chat's Mode. `turn`: an earlier turn's plan (a
/// Plan not used row's Go ahead); none, its latest turn's. Once: refused
/// once that plan went ahead.
#[tauri::command]
pub async fn agent_go_ahead(id: String, turn: Option<u32>) -> Result<Agent, String> {
    runner::go_ahead_turn(&id, turn, None).map(as_read)
}

/// **Move to finished** (an Agent panel row's menu): a row whose record says
/// it's at work but that nothing runs, or a plan still waiting, moved to
/// Finished. Never stops or changes an agent's work: refused while it runs.
#[tauri::command]
pub async fn agent_move_to_finished(id: String, turn: u32) -> Result<Agent, String> {
    runner::move_to_finished(&id, turn).map(as_read)
}

/// **Dismiss** an Agent panel row (`dismissed`: true, the default), or show
/// it again (false): hidden there, kept in the log and History.
#[tauri::command]
pub async fn agent_dismiss(id: String, turn: u32, dismissed: Option<bool>) -> Result<Agent, String> {
    runner::dismiss(&id, turn, dismissed.unwrap_or(true)).map(as_read)
}

/// The agent's session in Windows Terminal, in its folder (`claude
/// --resume`), once it isn't running.
#[tauri::command]
pub async fn agent_open_terminal(id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || runner::open_terminal(&id)).await.map_err(|e| e.to_string())?
}

/// The folders agents may work in.
#[tauri::command]
pub async fn workspaces_list() -> Vec<Folder> {
    workspaces::list()
}

/// Add a folder (Settings → Yap Code' Add folder…): its path, an optional name
/// and cap.
#[tauri::command]
pub async fn workspaces_add(path: String, name: Option<String>, cap: Option<String>) -> Result<Folder, String> {
    let added = workspaces::add(&path, name.as_deref(), cap.as_deref())?;
    workspaces::saved().map_err(|e| e.to_string())?;
    code_chat::workspaces_changed();
    Ok(added)
}

/// **Add folder…** (Settings → Yap Code): Windows' folder picker, opened here
/// (as the Dictionary's files are: the page never names the folder), and
/// the folder picked added. `None` when the person cancelled. A test run
/// never opens a dialog: `e2e_workspace` names the folder the next pick
/// takes.
#[tauri::command]
pub async fn workspaces_pick(app: tauri::AppHandle, window: tauri::WebviewWindow) -> Result<Option<Folder>, String> {
    let Some(path) = pick_folder(&app, window, &format!("Choose a folder for {}", super::FEATURE)).await? else { return Ok(None) };
    let path = path.to_string_lossy().into_owned();
    let added = workspaces::add(&path, None, None)?;
    workspaces::saved().map_err(|e| e.to_string())?;
    tracing::info!("Agents: a folder picked and added");
    code_chat::workspaces_changed();
    Ok(Some(added))
}

/// The folder the person picked (a test run: the one it named), the dialog
/// titled `title` (a Code chat's Add folder too: `menu.rs`).
pub(crate) async fn pick_folder(app: &tauri::AppHandle, window: tauri::WebviewWindow, title: &str) -> Result<Option<std::path::PathBuf>, String> {
    #[cfg(debug_assertions)]
    if crate::shell::e2e::active() {
        let _ = (app, window);
        return E2E_FOLDER
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take()
            .map(Some)
            .ok_or_else(|| "A test run names the folder first (e2e_workspace).".to_string());
    }
    use tauri_plugin_dialog::DialogExt;
    let dialog = app.dialog().file().set_parent(&window).set_title(title);
    let picked = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_folder()).await.map_err(|e| e.to_string())?;
    Ok(picked.and_then(|p| p.into_path().ok()))
}

/// Test mode: the folder the next Add folder… takes, in place of the dialog.
#[cfg(debug_assertions)]
static E2E_FOLDER: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

/// Test mode: name the folder the next Add folder… picks.
#[cfg(debug_assertions)]
#[tauri::command]
pub fn e2e_workspace(path: String) -> Result<(), String> {
    if !crate::shell::e2e::active() {
        return Err("test mode only".into());
    }
    *E2E_FOLDER.lock().unwrap_or_else(|p| p.into_inner()) = Some(std::path::PathBuf::from(path));
    Ok(())
}

/// Remove a folder (by its name or path): whether one went. Its agents stay;
/// its Code chats are plain chats again, said once (`yap-code-chat`).
#[tauri::command]
pub async fn workspaces_remove(name: String) -> bool {
    let folder = code_chat::find(&name);
    let gone = workspaces::remove(&name);
    if let (true, Some(f)) = (gone, folder) {
        code_chat::removed(&f);
    }
    gone
}

/// Cap a folder's mode (`None`: no cap).
#[tauri::command]
pub async fn workspaces_set_cap(name: String, cap: Option<String>) -> Result<Folder, String> {
    let capped = workspaces::set_cap(&name, cap.as_deref())?;
    code_chat::workspaces_changed();
    Ok(capped)
}

/// The Mode chip, as the page shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeView {
    /// `auto` | `manual` | `acceptEdits` | `plan` | `bypassPermissions`.
    pub mode: String,
    /// "Auto".
    pub label: String,
    pub bypass_confirmed: bool,
    /// Every mode, in the menu's order: `{mode, label, says}`.
    pub modes: Vec<Value>,
}

fn mode_view(mode: Mode) -> ModeView {
    ModeView {
        mode: mode.as_str().to_string(),
        label: mode.label().to_string(),
        bypass_confirmed: store::bypass_confirmed(),
        modes: Mode::MENU.iter().map(|m| serde_json::json!({ "mode": m.as_str(), "label": m.label(), "says": m.says() })).collect(),
    }
}

/// A chat's Mode (`None`: a new chat's, Settings' default).
#[tauri::command]
pub async fn agent_mode_get(conversation: Option<u64>) -> ModeView {
    let default = crate::config::load().agents_mode;
    mode_view(modes::or_auto(&store::mode_of(conversation, &default)))
}

/// Set a chat's Mode: from the chip, the person's own choice (Bypass only
/// once its warning was confirmed).
#[tauri::command]
pub async fn agent_mode_set(conversation: u64, mode: String) -> Result<ModeView, String> {
    let m = Mode::parse(&mode).ok_or("That isn't one of the modes.")?;
    if m == Mode::Bypass && !store::bypass_confirmed() {
        return Err("Confirm Bypass permissions first.".into());
    }
    store::set_mode(conversation, m.as_str());
    tracing::info!(mode = m.as_str(), "Agents: a chat's Mode set");
    // The phones following this chat (Remote Control) hear it.
    if let Some(app) = super::runner::app() {
        use tauri::Emitter;
        let _ = app.emit(crate::link::code::MODE_EVENT, serde_json::json!({ "conversation": conversation, "mode": m.as_str() }));
    }
    Ok(mode_view(m))
}

/// The person confirmed Bypass permissions' warning, once.
#[tauri::command]
pub async fn agent_bypass_confirmed() {
    store::confirm_bypass();
    tracing::info!("Agents: Bypass permissions confirmed");
}

/// A chat's workspace: the workspace it's a Code chat in (`None`: a plain
/// chat).
#[tauri::command]
pub async fn code_chat_workspace_get(conversation: u64) -> Option<Folder> {
    code_chat::folder_of(Some(conversation))
}

/// Make a chat a Code chat in `folder` (a workspace's name or path), or a
/// plain chat again (`None`): the workspace chip's pick. Every window hears
/// (`yap-code-chat`).
#[tauri::command]
pub async fn code_chat_workspace_set(conversation: u64, folder: Option<String>) -> Result<Option<Folder>, String> {
    let found = match folder.as_deref().map(str::trim).filter(|f| !f.is_empty()) {
        Some(f) => Some(code_chat::find(f).ok_or("That isn't one of your workspaces.")?),
        None => None,
    };
    code_chat::set(conversation, found.as_ref());
    store::saved().map_err(|e| e.to_string())?;
    Ok(found)
}

/// Chat's Code side: every Code chat with its folder, and the workspaces,
/// most recently used first.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeChats {
    /// Conversation id → its folder.
    pub chats: std::collections::BTreeMap<u64, Folder>,
    pub workspaces: Vec<code_chat::Workspace>,
    /// A side chat → the chat that started it (`agents/linked.rs`): nested under it in the list.
    pub started_by: std::collections::BTreeMap<u64, u64>,
    /// The side chats chats' Claude proposed: cards in their chats.
    pub proposals: Vec<crate::agents::linked::Proposal>,
    /// The side chats on an engine of their own (`agents/linked.rs` `Engine`): their chip shows it.
    pub engines: std::collections::BTreeMap<u64, crate::agents::linked::Engine>,
}

#[tauri::command]
pub async fn code_chats_list() -> CodeChats {
    let (chats, workspaces) = code_chat::listing();
    let (started_by, proposals) = crate::agents::linked::listing();
    CodeChats { chats, workspaces, started_by, proposals, engines: crate::agents::linked::engines() }
}

/// **A side chat given back to Chat's model** (a model picked in its chip):
/// whether it had an engine of its own.
#[tauri::command]
pub fn code_chat_unpin(conversation: u64) -> bool {
    crate::agents::linked::unpin(conversation)
}

/// **Chat `conversation`'s threads** (the Threads panel, `threads.rs`), the newest first.
#[tauri::command]
pub async fn code_threads_list(conversation: u64) -> Result<Vec<crate::agents::threads::Thread>, String> {
    tauri::async_runtime::spawn_blocking(move || crate::agents::threads::of(conversation)).await.map_err(|e| e.to_string())
}

/// **A thread marked done, or opened again** (the Threads panel): whether that changed anything.
#[tauri::command]
pub fn code_thread_resolve(conversation: u64, done: bool) -> bool {
    crate::agents::linked::set_resolved(conversation, done)
}

/// **A proposed side chat's Start** (its card): the new chat's id.
#[tauri::command]
pub async fn code_chat_proposal_start(id: String) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || crate::agents::linked::proposal_start(&id)).await.map_err(|e| e.to_string())?
}

/// **A proposed side chat's Dismiss** (its card): whether it was still proposed.
#[tauri::command]
pub fn code_chat_proposal_dismiss(id: String) -> bool {
    crate::agents::linked::proposal_dismiss(&id)
}

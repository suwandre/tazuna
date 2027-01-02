//! ACP v1 (Agent Client Protocol) server over newline-delimited JSON-RPC 2.0 on stdio.
//!
//! `tazuna acp [FLAGS]` exposes tazuna as an ACP-compatible coding agent for editors and IDEs
//! (Zed, JetBrains, Neovim, etc.) without changing tazuna's terminal UI or protocol.

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use anyhow::{Context, Result};
use serde_json::{Value, json};

use crate::{labels, live, models, platform, route, session, trust, ui, verify};

/// ACP protocol version implemented by this server.
pub const PROTOCOL_VERSION: u64 = 1;

// Standard JSON-RPC 2.0 error codes + ACP session-not-found code.
const ERR_PARSE: i64 = -32700;
const ERR_INVALID_REQUEST: i64 = -32600;
const ERR_METHOD_NOT_FOUND: i64 = -32601;
const ERR_INVALID_PARAMS: i64 = -32602;
const ERR_INTERNAL: i64 = -32603;
const ERR_SESSION_NOT_FOUND: i64 = -32002;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// CLI configuration passed from `tazuna acp [FLAGS]` into each created ACP session.
#[derive(Clone)]
pub struct Config {
    pub model: Option<String>,
    pub effort: Option<String>,
    pub provider: Option<(String, String)>,
    pub price: Option<String>,
    pub mode: String,
    pub profile: Option<route::Profile>,
    pub trust: bool,
    pub user_settings: bool,
    pub connectors: bool,
    pub data_any: bool,
    pub verify: verify::Mode,
    pub diagnostics: bool,
    pub test_scope: bool,
    pub project_instructions: bool,
    pub explorer: Option<String>,
    pub explorer_key_env: String,
    pub bash_cap: usize,
}

/// Runs the ACP v1 server on process stdin/stdout.
pub fn serve(cfg: Config) -> Result<()> {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let factory = LiveFactory { cfg };
    serve_io(stdin, &mut out, &factory)
}

/// Abstract session backend so every ACP method, streaming update, permission roundtrip,
/// cancellation, and error path is unit-testable without spawning `claude`.
trait AcpSession {
    fn mode(&self) -> String;
    fn set_mode(&mut self, live_mode: &str) -> Result<String>;
    fn send(&mut self, prompt: &str) -> Result<()>;
    fn poll(&mut self) -> Vec<Value>;
    fn idle(&self) -> bool;
    fn stop(&mut self);
    fn asks_now(&self) -> Option<Value>;
    fn answer(&mut self, allow: bool, always: bool);
    fn context_window(&self) -> u64;
}

trait SessionFactory {
    fn create(
        &self,
        cwd: PathBuf,
        add_dirs: Vec<PathBuf>,
        extra_mcp: Option<PathBuf>,
    ) -> Result<Box<dyn AcpSession>>;
}

struct LiveFactory {
    cfg: Config,
}

impl SessionFactory for LiveFactory {
    fn create(
        &self,
        cwd: PathBuf,
        add_dirs: Vec<PathBuf>,
        extra_mcp: Option<PathBuf>,
    ) -> Result<Box<dyn AcpSession>> {
        let cfg = &self.cfg;
        let mut live = live::Live::in_cwd(cwd.clone(), "", "")?;
        let folder = labels::dir().map_or(trust::Start::New, |b| trust::enter(&b, &cwd, cfg.trust));
        live.checks_ok = folder == trust::Start::Known;
        live.user_settings = cfg.user_settings;
        live.connectors = cfg.connectors || labels::dir().is_ok_and(|d| d.join("connectors").exists());

        let start = models::start_model();
        let mut lane = match (&cfg.model, &cfg.effort) {
            (None, None) => route::choose(&cwd, start),
            (m, e) => {
                let m = m.as_deref().unwrap_or(start);
                route::manual(&cwd, m, e.as_deref().unwrap_or_else(|| models::claude_start(m)))
            }
        };
        if let Some(p) = cfg.profile {
            lane.profile = p;
        }
        let repo_cfg = route::RepoConfig::read(&cwd);
        if matches!(lane.profile, route::Profile::Repo | route::Profile::RepoLean) && repo_cfg.runs_code() {
            let trusted = cfg.trust || labels::dir().is_ok_and(|b| trust::is_trusted(&b, &cwd));
            if trusted {
                if let Ok(base) = labels::dir() {
                    let _ = trust::trust(&base, &cwd);
                }
            } else {
                lane.profile = route::Profile::Lean;
            }
        }
        live.set_lane(lane);
        live.verify = cfg.verify.clone();
        live.diagnostics = cfg.diagnostics;
        live.test_scope = cfg.test_scope;
        live.provider = cfg.provider.clone();
        live.price = cfg.price.clone();
        live.project_instructions = cfg.project_instructions;
        live.data_any = cfg.data_any;
        live.bash_cap = cfg.bash_cap;
        live.add_dirs = add_dirs;
        live.extra_mcp = extra_mcp;
        match cfg.explorer.as_deref().and_then(|e| e.split_once('@')) {
            Some((model, url)) => {
                live.explorer = None;
                live.explorer_provider = Some((
                    url.trim_end_matches('/').to_string(),
                    cfg.explorer_key_env.clone(),
                    model.to_string(),
                ));
            }
            None => live.explorer = cfg.explorer.clone(),
        }
        let in_git = platform::repo(&cwd).is_some();
        let mode = if matches!(cfg.mode.as_str(), "auto" | "bypassPermissions")
            && !in_git
            && live.profile != route::Profile::Chat
        {
            "default"
        } else {
            cfg.mode.as_str()
        };
        live.set_mode(mode);
        Ok(Box::new(LiveSession { live }))
    }
}

struct LiveSession {
    live: live::Live,
}

impl AcpSession for LiveSession {
    fn mode(&self) -> String {
        self.live.mode_shown().to_string()
    }

    fn set_mode(&mut self, live_mode: &str) -> Result<String> {
        self.live.set_mode(live_mode);
        let _ = self.live.answer_for_mode();
        Ok(self.live.mode_shown().to_string())
    }

    fn send(&mut self, prompt: &str) -> Result<()> {
        self.live.send(prompt)?;
        Ok(())
    }

    fn poll(&mut self) -> Vec<Value> {
        self.live.poll().into_iter().map(|(_, e)| e).collect()
    }

    fn idle(&self) -> bool {
        self.live.idle()
    }

    fn stop(&mut self) {
        let _ = self.live.stop();
    }

    fn asks_now(&self) -> Option<Value> {
        self.live.asks_now().cloned()
    }

    fn answer(&mut self, allow: bool, always: bool) {
        let _ = self.live.answer(allow, always);
    }

    fn context_window(&self) -> u64 {
        if let Some((url, _)) = &self.live.provider
            && let Some((w, _)) = models::context_window(url, &self.live.model)
        {
            return w;
        }
        200_000
    }
}

struct SessionEntry {
    cwd: PathBuf,
    backend: Box<dyn AcpSession>,
}

enum InMsg {
    Line(String),
    Eof,
}

/// Core ACP loop operating over an arbitrary reader/writer pair.
fn serve_io<R, W, F>(reader: R, out: &mut W, factory: &F) -> Result<()>
where
    R: std::io::Read + Send + 'static,
    W: Write,
    F: SessionFactory,
{
    let (tx, rx) = mpsc::channel::<InMsg>();
    std::thread::spawn(move || {
        let buf = std::io::BufReader::new(reader);
        for line in buf.lines() {
            match line {
                Ok(l) => {
                    if tx.send(InMsg::Line(l)).is_err() {
                        return;
                    }
                }
                Err(_) => break,
            }
        }
        let _ = tx.send(InMsg::Eof);
    });

    let mut server = Server {
        sessions: HashMap::new(),
        next_req_id: 1,
    };

    while let Ok(msg) = rx.recv() {
        match msg {
            InMsg::Eof => break,
            InMsg::Line(line) => {
                if line.trim().is_empty() {
                    continue;
                }
                server.handle_line(&line, &rx, out, factory)?;
            }
        }
    }
    Ok(())
}

struct Server {
    sessions: HashMap<String, SessionEntry>,
    next_req_id: u64,
}

impl Server {
    fn handle_line<W: Write, F: SessionFactory>(
        &mut self,
        line: &str,
        rx: &mpsc::Receiver<InMsg>,
        out: &mut W,
        factory: &F,
    ) -> Result<()> {
        let v: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(e) => {
                write_err(out, Value::Null, ERR_PARSE, &format!("parse error: {e}"))?;
                return Ok(());
            }
        };
        let Some(obj) = v.as_object() else {
            write_err(out, Value::Null, ERR_INVALID_REQUEST, "request must be a JSON object")?;
            return Ok(());
        };
        let id = obj.get("id").cloned();
        if obj.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            if let Some(id) = id {
                write_err(out, id, ERR_INVALID_REQUEST, "jsonrpc must be \"2.0\"")?;
            }
            return Ok(());
        }
        // Ignore stray responses arriving outside an active permission wait.
        if obj.get("method").is_none() && (obj.contains_key("result") || obj.contains_key("error")) {
            return Ok(());
        }
        let Some(method) = obj.get("method").and_then(Value::as_str) else {
            if let Some(id) = id {
                write_err(out, id, ERR_INVALID_REQUEST, "missing method")?;
            }
            return Ok(());
        };
        let params = obj.get("params").cloned().unwrap_or_else(|| json!({}));

        match method {
            "initialize" => {
                let Some(id) = id else { return Ok(()) };
                match handle_initialize(&params) {
                    Ok(res) => write_ok(out, id, res)?,
                    Err((code, msg)) => write_err(out, id, code, &msg)?,
                }
            }
            "authenticate" => {
                let Some(id) = id else { return Ok(()) };
                write_ok(out, id, json!({}))?;
            }
            "session/new" => {
                let Some(id) = id else { return Ok(()) };
                match self.handle_session_new(&params, factory) {
                    Ok(res) => write_ok(out, id, res)?,
                    Err((code, msg)) => write_err(out, id, code, &msg)?,
                }
            }
            "session/set_mode" => {
                let Some(id) = id else { return Ok(()) };
                match self.handle_set_mode(&params, out) {
                    Ok(res) => write_ok(out, id, res)?,
                    Err((code, msg)) => write_err(out, id, code, &msg)?,
                }
            }
            "session/prompt" => {
                let Some(id) = id else { return Ok(()) };
                match self.handle_prompt(id.clone(), &params, rx, out, factory) {
                    Ok(res) => write_ok(out, id, res)?,
                    Err((code, msg)) => write_err(out, id, code, &msg)?,
                }
            }
            "session/cancel" => {
                if let Some(sid) = params.get("sessionId").and_then(Value::as_str)
                    && let Some(entry) = self.sessions.get_mut(sid)
                {
                    entry.backend.stop();
                }
            }
            "session/close" => {
                let Some(id) = id else { return Ok(()) };
                match self.handle_session_close(&params) {
                    Ok(res) => write_ok(out, id, res)?,
                    Err((code, msg)) => write_err(out, id, code, &msg)?,
                }
            }
            _ => {
                if let Some(id) = id {
                    write_err(out, id, ERR_METHOD_NOT_FOUND, &format!("method not found: {method}"))?;
                }
            }
        }
        Ok(())
    }

    fn handle_session_new<F: SessionFactory>(
        &mut self,
        params: &Value,
        factory: &F,
    ) -> std::result::Result<Value, (i64, String)> {
        let cwd_str = params
            .get("cwd")
            .and_then(Value::as_str)
            .ok_or_else(|| (ERR_INVALID_PARAMS, "cwd must be an absolute path string".into()))?;
        let cwd = PathBuf::from(cwd_str);
        if !cwd.is_absolute() {
            return Err((ERR_INVALID_PARAMS, "cwd must be an absolute path".into()));
        }
        if !cwd.is_dir() {
            return Err((ERR_INVALID_PARAMS, format!("cwd is not an existing directory: {cwd_str}")));
        }

        let mut add_dirs = Vec::new();
        if let Some(dirs) = params.get("additionalDirectories") {
            let arr = dirs
                .as_array()
                .ok_or_else(|| (ERR_INVALID_PARAMS, "additionalDirectories must be an array".into()))?;
            for d in arr {
                let s = d
                    .as_str()
                    .ok_or_else(|| (ERR_INVALID_PARAMS, "additionalDirectories entries must be strings".into()))?;
                let p = Path::new(s);
                if !p.is_absolute() {
                    return Err((ERR_INVALID_PARAMS, "additionalDirectories entries must be absolute paths".into()));
                }
                let checked = live::checked_dir(s, &cwd)
                    .map_err(|e| (ERR_INVALID_PARAMS, format!("invalid additional directory: {e}")))?;
                if !add_dirs.contains(&checked) {
                    add_dirs.push(checked);
                }
            }
        }

        let mcp_map = parse_mcp_servers(params.get("mcpServers"))?;
        let extra_mcp = if mcp_map.is_empty() {
            None
        } else {
            Some(write_extra_mcp(&mcp_map).map_err(|e| (ERR_INTERNAL, format!("failed to prepare mcp config: {e}")))?)
        };

        let backend = match factory.create(cwd.clone(), add_dirs, extra_mcp.clone()) {
            Ok(b) => b,
            Err(e) => {
                if let Some(p) = extra_mcp {
                    let _ = std::fs::remove_file(p);
                }
                return Err((ERR_INTERNAL, format!("failed to create session: {e}")));
            }
        };
        let current_mode = backend.mode();
        let sid = format!("sess-{}-{}", std::process::id(), NEXT_ID.fetch_add(1, Ordering::Relaxed));
        self.sessions.insert(sid.clone(), SessionEntry { cwd, backend });
        Ok(json!({
            "sessionId": sid,
            "modes": {
                "currentModeId": current_mode,
                "availableModes": available_modes(),
            }
        }))
    }

    fn handle_set_mode<W: Write>(
        &mut self,
        params: &Value,
        out: &mut W,
    ) -> std::result::Result<Value, (i64, String)> {
        let sid = params
            .get("sessionId")
            .and_then(Value::as_str)
            .ok_or_else(|| (ERR_INVALID_PARAMS, "missing sessionId".into()))?;
        let mode_id = params
            .get("modeId")
            .and_then(Value::as_str)
            .ok_or_else(|| (ERR_INVALID_PARAMS, "missing modeId".into()))?;
        let live_mode = session::mode_from(mode_id)
            .filter(|_| matches!(mode_id, "auto" | "ask" | "edits" | "plan" | "full"))
            .ok_or_else(|| (ERR_INVALID_PARAMS, format!("unknown modeId: {mode_id}")))?;
        let entry = self
            .sessions
            .get_mut(sid)
            .ok_or_else(|| (ERR_SESSION_NOT_FOUND, format!("unknown session: {sid}")))?;
        let actual = entry
            .backend
            .set_mode(live_mode)
            .map_err(|e| (ERR_INTERNAL, format!("failed to set mode: {e}")))?;
        let _ = write_update(
            out,
            sid,
            json!({
                "sessionUpdate": "current_mode_update",
                "currentModeId": actual,
            }),
        );
        Ok(json!({}))
    }

    fn handle_session_close(&mut self, params: &Value) -> std::result::Result<Value, (i64, String)> {
        let sid = params
            .get("sessionId")
            .and_then(Value::as_str)
            .ok_or_else(|| (ERR_INVALID_PARAMS, "missing sessionId".into()))?;
        if let Some(mut entry) = self.sessions.remove(sid) {
            entry.backend.stop();
        }
        Ok(json!({}))
    }

    fn handle_prompt<W: Write, F: SessionFactory>(
        &mut self,
        _req_id: Value,
        params: &Value,
        rx: &mpsc::Receiver<InMsg>,
        out: &mut W,
        factory: &F,
    ) -> std::result::Result<Value, (i64, String)> {
        let sid = params
            .get("sessionId")
            .and_then(Value::as_str)
            .ok_or_else(|| (ERR_INVALID_PARAMS, "missing sessionId".into()))?
            .to_string();
        let prompt_text = extract_prompt(params.get("prompt"))?;

        let (cwd, ctx_window) = {
            let entry = self
                .sessions
                .get_mut(&sid)
                .ok_or_else(|| (ERR_SESSION_NOT_FOUND, format!("unknown session: {sid}")))?;
            entry
                .backend
                .send(&prompt_text)
                .map_err(|e| (ERR_INTERNAL, format!("failed to send prompt: {e}")))?;
            (entry.cwd.clone(), entry.backend.context_window())
        };

        let mut turn = TurnState::new(cwd, ctx_window);
        // Active permission request we sent to the client: (rpc_id, backend_request_id, can_always).
        let mut pending_perm: Option<(u64, String, bool)> = None;

        loop {
            // 1. Drain any incoming messages from the client without blocking the agent.
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    InMsg::Eof => {
                        if let Some(entry) = self.sessions.get_mut(&sid) {
                            entry.backend.stop();
                        }
                        return Ok(json!({ "stopReason": "cancelled" }));
                    }
                    InMsg::Line(line) => {
                        if line.trim().is_empty() {
                            continue;
                        }
                        self.handle_in_flight_line(&sid, &line, &mut turn, &mut pending_perm, out, factory)
                            .map_err(|e| (ERR_INTERNAL, format!("io error: {e}")))?;
                    }
                }
            }

            // If the session was closed mid-turn by `session/close`, finish cleanly as cancelled.
            let Some(entry) = self.sessions.get_mut(&sid) else {
                return Ok(json!({ "stopReason": "cancelled" }));
            };

            // 2. Poll backend events and emit ACP session/update notifications.
            let events = entry.backend.poll();
            for ev in events {
                turn.process_event(&ev, &sid, out)
                    .map_err(|e| (ERR_INTERNAL, format!("io error: {e}")))?;
            }

            // 3. Check if the backend is waiting on a permission decision.
            if let Some(req) = entry.backend.asks_now() {
                let req_id = req["request_id"].as_str().unwrap_or_default().to_string();
                let already_asked = pending_perm.as_ref().is_some_and(|(_, rid, _)| *rid == req_id);
                if !already_asked {
                    if turn.cancelled {
                        entry.backend.answer(false, false);
                    } else {
                        let rpc_id = self.next_req_id;
                        self.next_req_id += 1;
                        let (payload, can_always) = build_permission_request(&sid, &req, &turn.cwd);
                        write_request(out, rpc_id, "session/request_permission", payload)
                            .map_err(|e| (ERR_INTERNAL, format!("io error: {e}")))?;
                        pending_perm = Some((rpc_id, req_id, can_always));
                    }
                }
            } else {
                pending_perm = None;
            }

            // 4. The agent's process ended without a result (no price for a model, not signed in, killed): the editor is told
            // why. Waiting for the result would leave its prompt open for good.
            if let Some(why) = turn.ended.take()
                && !turn.saw_result
            {
                turn.close_open_tools(&sid, out)
                    .map_err(|e| (ERR_INTERNAL, format!("io error: {e}")))?;
                if turn.cancelled {
                    return Ok(json!({ "stopReason": "cancelled" }));
                }
                return Err((ERR_INTERNAL, why));
            }

            // 5. Exit once the turn has produced its result (or backend went idle after cancel).
            if turn.saw_result || (turn.cancelled && entry.backend.idle()) {
                turn.close_open_tools(&sid, out)
                    .map_err(|e| (ERR_INTERNAL, format!("io error: {e}")))?;
                if let Some(why) = turn.failed.take()
                    && !turn.cancelled
                {
                    return Err((ERR_INTERNAL, why));
                }
                let reason = if turn.cancelled {
                    "cancelled"
                } else {
                    turn.stop_reason.unwrap_or("end_turn")
                };
                return Ok(json!({ "stopReason": reason }));
            }

            // 6. Wait briefly for either another client message or more backend events.
            match rx.recv_timeout(Duration::from_millis(15)) {
                Ok(InMsg::Eof) => {
                    if let Some(entry) = self.sessions.get_mut(&sid) {
                        entry.backend.stop();
                    }
                    return Ok(json!({ "stopReason": "cancelled" }));
                }
                Ok(InMsg::Line(line)) => {
                    if !line.trim().is_empty() {
                        self.handle_in_flight_line(&sid, &line, &mut turn, &mut pending_perm, out, factory)
                            .map_err(|e| (ERR_INTERNAL, format!("io error: {e}")))?;
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    if let Some(entry) = self.sessions.get_mut(&sid) {
                        entry.backend.stop();
                    }
                    return Ok(json!({ "stopReason": "cancelled" }));
                }
            }
        }
    }

    fn handle_in_flight_line<W: Write, F: SessionFactory>(
        &mut self,
        active_sid: &str,
        line: &str,
        turn: &mut TurnState,
        pending_perm: &mut Option<(u64, String, bool)>,
        out: &mut W,
        factory: &F,
    ) -> Result<()> {
        let v: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(e) => {
                write_err(out, Value::Null, ERR_PARSE, &format!("parse error: {e}"))?;
                return Ok(());
            }
        };
        let Some(obj) = v.as_object() else {
            return Ok(());
        };

        // Response to an outstanding `session/request_permission` request.
        if obj.get("method").is_none()
            && let Some(resp_id) = obj.get("id").and_then(Value::as_u64)
            && let Some((want_id, can_always)) = pending_perm.as_ref().map(|(id, _, ca)| (*id, *ca))
            && resp_id == want_id
        {
            *pending_perm = None;
            let outcome = obj.get("result").and_then(|r| r.get("outcome"));
            let (allow, always, cancel_turn) = parse_permission_outcome(outcome, can_always);
            if let Some(entry) = self.sessions.get_mut(active_sid) {
                entry.backend.answer(allow, always);
                if cancel_turn {
                    turn.cancelled = true;
                    entry.backend.stop();
                }
            }
            return Ok(());
        }

        let Some(method) = obj.get("method").and_then(Value::as_str) else {
            return Ok(());
        };
        let id = obj.get("id").cloned();
        let params = obj.get("params").cloned().unwrap_or_else(|| json!({}));

        match method {
            "session/cancel" => {
                if let Some(sid) = params.get("sessionId").and_then(Value::as_str) {
                    if sid == active_sid {
                        turn.cancelled = true;
                        if pending_perm.take().is_some()
                            && let Some(entry) = self.sessions.get_mut(active_sid)
                        {
                            entry.backend.answer(false, false);
                        }
                    }
                    if let Some(entry) = self.sessions.get_mut(sid) {
                        entry.backend.stop();
                    }
                }
            }
            "session/prompt" => {
                if let Some(id) = id {
                    write_err(
                        out,
                        id,
                        ERR_INVALID_REQUEST,
                        "a prompt is already in progress on this connection",
                    )?;
                }
            }
            "session/set_mode" => {
                if let Some(id) = id {
                    match self.handle_set_mode(&params, out) {
                        Ok(res) => write_ok(out, id, res)?,
                        Err((code, msg)) => write_err(out, id, code, &msg)?,
                    }
                }
            }
            "session/close" => {
                if let Some(id) = id {
                    if params.get("sessionId").and_then(Value::as_str) == Some(active_sid) {
                        turn.cancelled = true;
                    }
                    match self.handle_session_close(&params) {
                        Ok(res) => write_ok(out, id, res)?,
                        Err((code, msg)) => write_err(out, id, code, &msg)?,
                    }
                }
            }
            "session/new" => {
                if let Some(id) = id {
                    match self.handle_session_new(&params, factory) {
                        Ok(res) => write_ok(out, id, res)?,
                        Err((code, msg)) => write_err(out, id, code, &msg)?,
                    }
                }
            }
            "initialize" => {
                if let Some(id) = id {
                    match handle_initialize(&params) {
                        Ok(res) => write_ok(out, id, res)?,
                        Err((code, msg)) => write_err(out, id, code, &msg)?,
                    }
                }
            }
            "authenticate" => {
                if let Some(id) = id {
                    write_ok(out, id, json!({}))?;
                }
            }
            _ => {
                if let Some(id) = id {
                    write_err(out, id, ERR_METHOD_NOT_FOUND, &format!("method not found: {method}"))?;
                }
            }
        }
        Ok(())
    }
}

fn handle_initialize(params: &Value) -> std::result::Result<Value, (i64, String)> {
    if let Some(v) = params.get("protocolVersion")
        && !v.is_u64()
    {
        return Err((ERR_INVALID_PARAMS, "protocolVersion must be an integer".into()));
    }
    Ok(json!({
        "protocolVersion": PROTOCOL_VERSION,
        "agentCapabilities": {
            "loadSession": false,
            "promptCapabilities": {
                "image": false,
                "audio": false,
                "embeddedContext": true,
            },
            "mcpCapabilities": {
                "http": true,
                "sse": false,
            },
            "sessionCapabilities": {
                "additionalDirectories": {},
                "close": {},
            }
        },
        "agentInfo": {
            "name": "tazuna",
            "title": "tazuna",
            "version": env!("CARGO_PKG_VERSION"),
        },
        "authMethods": []
    }))
}

fn available_modes() -> Value {
    json!([
        { "id": "auto", "name": "Auto", "description": "Edits run automatically; risky or external commands ask" },
        { "id": "ask", "name": "Ask", "description": "Ask permission before edits and commands" },
        { "id": "edits", "name": "Accept Edits", "description": "Edits run automatically; commands ask" },
        { "id": "plan", "name": "Plan", "description": "Read-only planning until the plan is approved" },
        { "id": "full", "name": "Full Access", "description": "Run edits and commands without prompting" }
    ])
}

/// Converts ACP `mcpServers` array into tazuna/Claude `mcpServers` JSON object map.
/// Never echoes env/header secret values in error messages.
fn parse_mcp_servers(
    raw: Option<&Value>,
) -> std::result::Result<serde_json::Map<String, Value>, (i64, String)> {
    let mut out = serde_json::Map::new();
    let Some(val) = raw else {
        return Ok(out);
    };
    if val.is_null() {
        return Ok(out);
    }
    let arr = val
        .as_array()
        .ok_or_else(|| (ERR_INVALID_PARAMS, "mcpServers must be an array".into()))?;
    for item in arr {
        let obj = item
            .as_object()
            .ok_or_else(|| (ERR_INVALID_PARAMS, "each mcpServers entry must be an object".into()))?;
        let name = obj
            .get("name")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| (ERR_INVALID_PARAMS, "mcpServers entry missing non-empty name".into()))?;
        let kind = obj.get("type").and_then(Value::as_str).unwrap_or("stdio");
        match kind {
            "stdio" => {
                let command = obj
                    .get("command")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| {
                        (ERR_INVALID_PARAMS, format!("stdio MCP server '{name}' missing command"))
                    })?;
                let mut args = Vec::new();
                if let Some(a) = obj.get("args") {
                    let arr = a.as_array().ok_or_else(|| {
                        (ERR_INVALID_PARAMS, format!("stdio MCP server '{name}' args must be an array"))
                    })?;
                    for x in arr {
                        args.push(
                            x.as_str()
                                .ok_or_else(|| {
                                    (ERR_INVALID_PARAMS, format!("stdio MCP server '{name}' args must be strings"))
                                })?
                                .to_string(),
                        );
                    }
                }
                let env = parse_nv_pairs(obj.get("env"), "env", name)?;
                let mut cfg = json!({ "command": command, "args": args });
                if !env.is_empty() {
                    cfg["env"] = Value::Object(env);
                }
                out.insert(name.to_string(), cfg);
            }
            "http" => {
                let url = obj
                    .get("url")
                    .and_then(Value::as_str)
                    .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
                    .ok_or_else(|| {
                        (ERR_INVALID_PARAMS, format!("http MCP server '{name}' requires an http(s) url"))
                    })?;
                let headers = parse_nv_pairs(obj.get("headers"), "headers", name)?;
                let mut cfg = json!({ "type": "http", "url": url });
                if !headers.is_empty() {
                    cfg["headers"] = Value::Object(headers);
                }
                out.insert(name.to_string(), cfg);
            }
            other => {
                return Err((
                    ERR_INVALID_PARAMS,
                    format!("unsupported MCP transport '{other}' for server '{name}' (supported: stdio, http)"),
                ));
            }
        }
    }
    Ok(out)
}

fn parse_nv_pairs(
    raw: Option<&Value>,
    field: &str,
    server: &str,
) -> std::result::Result<serde_json::Map<String, Value>, (i64, String)> {
    let mut map = serde_json::Map::new();
    let Some(val) = raw else {
        return Ok(map);
    };
    if val.is_null() {
        return Ok(map);
    }
    let arr = val.as_array().ok_or_else(|| {
        (ERR_INVALID_PARAMS, format!("MCP server '{server}' {field} must be an array"))
    })?;
    for pair in arr {
        let k = pair
            .get("name")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                (ERR_INVALID_PARAMS, format!("MCP server '{server}' {field} entry missing name"))
            })?;
        let v = pair
            .get("value")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                (ERR_INVALID_PARAMS, format!("MCP server '{server}' {field} entry missing value"))
            })?;
        map.insert(k.to_string(), json!(v));
    }
    Ok(map)
}

/// Writes per-session MCP servers to a private (0600) temp file. `Live::drop` removes it.
fn write_extra_mcp(servers: &serde_json::Map<String, Value>) -> Result<PathBuf> {
    let seq = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("tazuna-acp-mcp-{}-{seq}.json", std::process::id()));
    let mut f = platform::private_file(&path, true)
        .with_context(|| format!("create {}", path.display()))?;
    let body = serde_json::to_vec(&json!({ "mcpServers": servers }))?;
    f.write_all(&body)?;
    f.flush()?;
    Ok(path)
}

/// Extracts plain prompt text from an ACP `ContentBlock[]` array.
fn extract_prompt(raw: Option<&Value>) -> std::result::Result<String, (i64, String)> {
    let arr = raw
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| (ERR_INVALID_PARAMS, "prompt must be a non-empty array of content blocks".into()))?;
    let mut parts = Vec::new();
    for block in arr {
        let kind = block
            .get("type")
            .and_then(Value::as_str)
            .ok_or_else(|| (ERR_INVALID_PARAMS, "content block missing type".into()))?;
        match kind {
            "text" => {
                let t = block
                    .get("text")
                    .and_then(Value::as_str)
                    .ok_or_else(|| (ERR_INVALID_PARAMS, "text block missing text".into()))?;
                parts.push(t.to_string());
            }
            "resource" => {
                let res = block
                    .get("resource")
                    .and_then(Value::as_object)
                    .ok_or_else(|| (ERR_INVALID_PARAMS, "resource block missing resource object".into()))?;
                let uri = res.get("uri").and_then(Value::as_str).unwrap_or("");
                let Some(text) = res.get("text").and_then(Value::as_str) else {
                    return Err((
                        ERR_INVALID_PARAMS,
                        "binary embedded resources (blob) are not supported".into(),
                    ));
                };
                if uri.is_empty() {
                    parts.push(text.to_string());
                } else {
                    parts.push(format!("[resource: {uri}]\n{text}"));
                }
            }
            "resource_link" => {
                let uri = block
                    .get("uri")
                    .and_then(Value::as_str)
                    .ok_or_else(|| (ERR_INVALID_PARAMS, "resource_link missing uri".into()))?;
                let label = block
                    .get("title")
                    .or_else(|| block.get("name"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if label.is_empty() {
                    parts.push(format!("[resource: {uri}]"));
                } else {
                    parts.push(format!("[resource: {label} ({uri})]"));
                }
            }
            other => {
                return Err((
                    ERR_INVALID_PARAMS,
                    format!("unsupported prompt content block type: {other}"),
                ));
            }
        }
    }
    let joined = parts.join("\n\n");
    if joined.trim().is_empty() {
        return Err((ERR_INVALID_PARAMS, "prompt content is empty".into()));
    }
    Ok(joined)
}

struct TurnState {
    cwd: PathBuf,
    context_window: u64,
    streamed_text: bool,
    /// Tool calls seen during this turn: id -> (name, closed).
    tools: HashMap<String, (String, bool)>,
    last_context: u64,
    stop_reason: Option<&'static str>,
    saw_result: bool,
    cancelled: bool,
    /// Why the agent's process ended, once it has.
    ended: Option<String>,
    /// What went wrong, where the turn ended with an error (a refused key): "refusal" alone told nobody anything.
    failed: Option<String>,
}

impl TurnState {
    fn new(cwd: PathBuf, context_window: u64) -> Self {
        Self {
            cwd,
            context_window,
            streamed_text: false,
            tools: HashMap::new(),
            last_context: 0,
            stop_reason: None,
            saw_result: false,
            cancelled: false,
            ended: None,
            failed: None,
        }
    }

    fn process_event<W: Write>(&mut self, e: &Value, sid: &str, out: &mut W) -> Result<()> {
        match e["type"].as_str() {
            Some("stream_event") => self.process_stream(&e["event"], sid, out)?,
            Some("assistant") => {
                for c in e["message"]["content"].as_array().into_iter().flatten() {
                    match c["type"].as_str() {
                        Some("text") => {
                            if !self.streamed_text
                                && let Some(t) = c["text"].as_str()
                                && !t.is_empty()
                            {
                                write_update(
                                    out,
                                    sid,
                                    json!({
                                        "sessionUpdate": "agent_message_chunk",
                                        "content": { "type": "text", "text": t }
                                    }),
                                )?;
                            }
                        }
                        Some("tool_use") => {
                            let id = c["id"].as_str().unwrap_or_default().to_string();
                            let name = c["name"].as_str().unwrap_or_default().to_string();
                            let input = &c["input"];
                            if name == "TodoWrite" {
                                emit_plan(input, sid, out)?;
                            }
                            let locs = tool_locations(&name, input, &self.cwd);
                            let title = tool_title(&name, input);
                            let kind = tool_kind(&name);
                            if !self.tools.contains_key(&id) {
                                self.tools.insert(id.clone(), (name.clone(), false));
                                let mut upd = json!({
                                    "sessionUpdate": "tool_call",
                                    "toolCallId": id,
                                    "title": title,
                                    "name": ui::short_name(&name),
                                    "kind": kind,
                                    "status": "in_progress",
                                    "rawInput": input,
                                });
                                if !locs.is_empty() {
                                    upd["locations"] = json!(locs);
                                }
                                write_update(out, sid, upd)?;
                            } else {
                                let mut upd = json!({
                                    "sessionUpdate": "tool_call_update",
                                    "toolCallId": id,
                                    "title": title,
                                    "status": "in_progress",
                                    "rawInput": input,
                                });
                                if !locs.is_empty() {
                                    upd["locations"] = json!(locs);
                                }
                                write_update(out, sid, upd)?;
                            }
                        }
                        _ => {}
                    }
                }
                // Reset streamed_text between assistant turns in a multi-tool loop.
                self.streamed_text = false;
            }
            Some("user") => {
                for c in e["message"]["content"].as_array().into_iter().flatten() {
                    if c["type"] != "tool_result" {
                        continue;
                    }
                    let id = c["tool_use_id"].as_str().unwrap_or_default();
                    let is_err = c["is_error"].as_bool().unwrap_or(false);
                    let text = match &c["content"] {
                        Value::String(s) => s.clone(),
                        Value::Array(parts) => parts
                            .iter()
                            .filter_map(|p| p["text"].as_str())
                            .collect::<Vec<_>>()
                            .join("\n"),
                        _ => String::new(),
                    };
                    if let Some((_, closed)) = self.tools.get_mut(id) {
                        *closed = true;
                    }
                    let mut upd = json!({
                        "sessionUpdate": "tool_call_update",
                        "toolCallId": id,
                        "status": if is_err { "failed" } else { "completed" },
                    });
                    if !text.is_empty() {
                        upd["content"] = json!([{
                            "type": "content",
                            "content": { "type": "text", "text": text }
                        }]);
                    }
                    write_update(out, sid, upd)?;
                }
            }
            Some("harness_mode") => {
                if let Some(m) = e["mode"].as_str() {
                    write_update(
                        out,
                        sid,
                        json!({
                            "sessionUpdate": "current_mode_update",
                            "currentModeId": session::mode_name(m),
                        }),
                    )?;
                }
            }
            // a provider that is not there is tried for minutes: what it waits for shows meanwhile
            Some("system") if e["subtype"] == "call_retry" => {
                if let Some(m) = e["message"].as_str() {
                    write_update(
                        out,
                        sid,
                        json!({ "sessionUpdate": "agent_thought_chunk", "content": { "type": "text", "text": format!("{m}\n") } }),
                    )?;
                }
            }
            Some("harness_notice") if e["exited"] == true => {
                self.ended = Some(e["text"].as_str().unwrap_or("the agent's process ended").to_string());
            }
            Some("result") => {
                self.close_open_tools(sid, out)?;
                if self.last_context > 0 || e["total_cost_usd"].as_f64().is_some() {
                    let mut upd = json!({
                        "sessionUpdate": "usage_update",
                        "used": self.last_context,
                        "size": self.context_window,
                    });
                    if let Some(cost) = e["total_cost_usd"].as_f64() {
                        upd["cost"] = json!({ "amount": cost, "currency": "USD" });
                    }
                    write_update(out, sid, upd)?;
                }
                self.stop_reason = Some(if self.cancelled {
                    "cancelled"
                } else if e["subtype"].as_str() == Some("error_max_turns") {
                    "max_turn_requests"
                } else if e["stop_reason"].as_str() == Some("max_tokens") {
                    "max_tokens"
                } else if e["is_error"].as_bool() == Some(true) {
                    let why = e["result"].as_str().unwrap_or_default().trim();
                    let why = why.strip_prefix('[').and_then(|w| w.strip_suffix(']')).unwrap_or(why);
                    self.failed = Some(why.to_string()).filter(|w| !w.is_empty());
                    "refusal"
                } else {
                    "end_turn"
                });
                self.saw_result = true;
            }
            _ => {}
        }
        Ok(())
    }

    fn process_stream<W: Write>(&mut self, ev: &Value, sid: &str, out: &mut W) -> Result<()> {
        match ev["type"].as_str() {
            Some("message_start") => {
                let u = &ev["message"]["usage"];
                let total = u["input_tokens"].as_u64().unwrap_or(0)
                    + u["cache_read_input_tokens"].as_u64().unwrap_or(0)
                    + u["cache_creation_input_tokens"].as_u64().unwrap_or(0);
                if total > 0 {
                    self.last_context = total;
                }
            }
            Some("message_delta") => {
                let u = &ev["usage"];
                let total = u["input_tokens"].as_u64().unwrap_or(0)
                    + u["cache_read_input_tokens"].as_u64().unwrap_or(0)
                    + u["cache_creation_input_tokens"].as_u64().unwrap_or(0);
                if total > 0 {
                    self.last_context = total;
                }
            }
            Some("content_block_start") => {
                let cb = &ev["content_block"];
                if cb["type"] == "tool_use" {
                    let id = cb["id"].as_str().unwrap_or_default().to_string();
                    let name = cb["name"].as_str().unwrap_or_default().to_string();
                    if !id.is_empty() && !self.tools.contains_key(&id) {
                        self.tools.insert(id.clone(), (name.clone(), false));
                        write_update(
                            out,
                            sid,
                            json!({
                                "sessionUpdate": "tool_call",
                                "toolCallId": id,
                                "title": ui::short_name(&name),
                                "name": ui::short_name(&name),
                                "kind": tool_kind(&name),
                                "status": "pending",
                            }),
                        )?;
                    }
                }
            }
            Some("content_block_delta") => {
                let delta = &ev["delta"];
                match delta["type"].as_str() {
                    Some("text_delta") => {
                        if let Some(t) = delta["text"].as_str()
                            && !t.is_empty()
                        {
                            self.streamed_text = true;
                            write_update(
                                out,
                                sid,
                                json!({
                                    "sessionUpdate": "agent_message_chunk",
                                    "content": { "type": "text", "text": t }
                                }),
                            )?;
                        }
                    }
                    Some("thinking_delta") => {
                        if let Some(t) = delta["thinking"].as_str()
                            && !t.is_empty()
                        {
                            write_update(
                                out,
                                sid,
                                json!({
                                    "sessionUpdate": "agent_thought_chunk",
                                    "content": { "type": "text", "text": t }
                                }),
                            )?;
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn close_open_tools<W: Write>(&mut self, sid: &str, out: &mut W) -> Result<()> {
        for (id, (_, closed)) in &mut self.tools {
            if !*closed {
                *closed = true;
                write_update(
                    out,
                    sid,
                    json!({
                        "sessionUpdate": "tool_call_update",
                        "toolCallId": id,
                        "status": "failed",
                    }),
                )?;
            }
        }
        Ok(())
    }
}

fn emit_plan<W: Write>(input: &Value, sid: &str, out: &mut W) -> Result<()> {
    let Some(todos) = input["todos"].as_array() else {
        return Ok(());
    };
    let entries: Vec<Value> = todos
        .iter()
        .filter_map(|t| {
            let content = t["content"].as_str()?;
            let status = match t["status"].as_str().unwrap_or("pending") {
                "in_progress" => "in_progress",
                "completed" => "completed",
                _ => "pending",
            };
            Some(json!({
                "content": content,
                "priority": "medium",
                "status": status,
            }))
        })
        .collect();
    if !entries.is_empty() {
        write_update(
            out,
            sid,
            json!({
                "sessionUpdate": "plan",
                "entries": entries,
            }),
        )?;
    }
    Ok(())
}

/// Builds a `session/request_permission` payload from a `Live::asks_now()` pending control request.
/// Returns `(params, can_always)` where `can_always` mirrors `Live::answer`'s safety rules.
fn build_permission_request(sid: &str, req: &Value, cwd: &Path) -> (Value, bool) {
    let r = &req["request"];
    let tool = r["tool_name"].as_str().unwrap_or("tool");
    let input = &r["input"];
    let tool_call_id = req["request_id"].as_str().unwrap_or("perm");

    let notice = r["notice"].is_string();
    let can_always = !notice
        && r["page"].is_null()
        && r["from_text"] != true
        && r["outside"] != true
        && r["handoff"] != true
        && r["risky"].is_null();

    let mut options = vec![json!({
        "optionId": "allow_once",
        "name": "Allow once",
        "kind": "allow_once",
    })];
    if can_always {
        options.push(json!({
            "optionId": "allow_always",
            "name": "Always allow",
            "kind": "allow_always",
        }));
    }
    options.push(json!({
        "optionId": "reject_once",
        "name": "Reject",
        "kind": "reject_once",
    }));

    let locs = tool_locations(tool, input, cwd);
    let mut tool_call = json!({
        "toolCallId": tool_call_id,
        "title": tool_title(tool, input),
        "kind": tool_kind(tool),
        "status": "pending",
        "rawInput": input,
    });
    if !locs.is_empty() {
        tool_call["locations"] = json!(locs);
    }
    (
        json!({
            "sessionId": sid,
            "toolCall": tool_call,
            "options": options,
        }),
        can_always,
    )
}

/// Parses a client's `session/request_permission` response `outcome`.
/// Returns `(allow, always, cancel_turn)`.
fn parse_permission_outcome(outcome: Option<&Value>, can_always: bool) -> (bool, bool, bool) {
    let Some(o) = outcome else {
        return (false, false, false);
    };
    match o["outcome"].as_str() {
        Some("selected") => match o["optionId"].as_str() {
            Some("allow_once") => (true, false, false),
            Some("allow_always") => (true, can_always, false),
            _ => (false, false, false),
        },
        Some("cancelled") => (false, false, true),
        _ => (false, false, false),
    }
}

fn tool_kind(name: &str) -> &'static str {
    match ui::short_name(name) {
        "read" => "read",
        "edit" | "write" | "notebookedit" => "edit",
        "grep" | "glob" | "websearch" => "search",
        "bash" => "execute",
        "webfetch" => "fetch",
        "exitplanmode" | "enterplanmode" => "switch_mode",
        "todowrite" | "think" => "think",
        _ => "other",
    }
}

fn tool_title(name: &str, input: &Value) -> String {
    let short = ui::short_name(name);
    match short {
        "bash" => input["command"]
            .as_str()
            .map(|c| {
                let line = c.lines().next().unwrap_or(c).trim();
                if line.len() > 80 { format!("{}…", &line[..line.floor_char_boundary(80)]) } else { line.to_string() }
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "bash".into()),
        "read" | "edit" | "write" => input["file_path"]
            .as_str()
            .or_else(|| input["path"].as_str())
            .map(|p| format!("{short} {p}"))
            .unwrap_or_else(|| short.to_string()),
        "grep" | "glob" => input["pattern"]
            .as_str()
            .map(|p| format!("{short} {p}"))
            .unwrap_or_else(|| short.to_string()),
        _ => short.to_string(),
    }
}

/// Extracts absolute ACP `ToolCallLocation` entries from a tool's input.
fn tool_locations(name: &str, input: &Value, cwd: &Path) -> Vec<Value> {
    let raw = match ui::short_name(name) {
        "read" | "edit" | "write" => input["file_path"].as_str().or_else(|| input["path"].as_str()),
        "grep" | "glob" => input["path"].as_str(),
        _ => None,
    };
    let Some(p) = raw.filter(|s| !s.trim().is_empty()) else {
        return Vec::new();
    };
    let abs = if Path::new(p).is_absolute() {
        PathBuf::from(p)
    } else {
        cwd.join(p)
    };
    let mut loc = json!({ "path": abs.to_string_lossy() });
    if let Some(line) = input["offset"].as_u64().or_else(|| input["line"].as_u64())
        && line >= 1
    {
        loc["line"] = json!(line);
    }
    vec![loc]
}

fn write_json<W: Write>(out: &mut W, v: &Value) -> Result<()> {
    serde_json::to_writer(&mut *out, v)?;
    out.write_all(b"\n")?;
    out.flush()?;
    Ok(())
}

fn write_ok<W: Write>(out: &mut W, id: Value, result: Value) -> Result<()> {
    write_json(out, &json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn write_err<W: Write>(out: &mut W, id: Value, code: i64, message: &str) -> Result<()> {
    write_json(
        out,
        &json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": code, "message": message }
        }),
    )
}

fn write_request<W: Write>(out: &mut W, id: u64, method: &str, params: Value) -> Result<()> {
    write_json(
        out,
        &json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }),
    )
}

fn write_update<W: Write>(out: &mut W, sid: &str, update: Value) -> Result<()> {
    write_json(
        out,
        &json!({
            "jsonrpc": "2.0",
            "method": "session/update",
            "params": { "sessionId": sid, "update": update }
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    struct FakeState {
        mode: String,
        prompts: Vec<String>,
        events: VecDeque<Value>,
        pending_ask: Option<Value>,
        answers: Vec<(bool, bool)>,
        stopped: bool,
        extra_mcp: Option<PathBuf>,
        add_dirs: Vec<PathBuf>,
        finish_on_stop: bool,
    }

    struct FakeSession {
        state: Arc<Mutex<FakeState>>,
    }

    impl Drop for FakeSession {
        fn drop(&mut self) {
            if let Some(p) = self.state.lock().unwrap().extra_mcp.take() {
                let _ = std::fs::remove_file(p);
            }
        }
    }

    impl AcpSession for FakeSession {
        fn mode(&self) -> String {
            self.state.lock().unwrap().mode.clone()
        }
        fn set_mode(&mut self, live_mode: &str) -> Result<String> {
            let mut st = self.state.lock().unwrap();
            st.mode = session::mode_name(live_mode).to_string();
            Ok(st.mode.clone())
        }
        fn send(&mut self, prompt: &str) -> Result<()> {
            self.state.lock().unwrap().prompts.push(prompt.to_string());
            Ok(())
        }
        fn poll(&mut self) -> Vec<Value> {
            let mut st = self.state.lock().unwrap();
            // If waiting for a permission answer, hold events after the ask until answered.
            if st.pending_ask.is_some() {
                return Vec::new();
            }
            st.events.drain(..).collect()
        }
        fn idle(&self) -> bool {
            let st = self.state.lock().unwrap();
            st.stopped && st.finish_on_stop
        }
        fn stop(&mut self) {
            self.state.lock().unwrap().stopped = true;
        }
        fn asks_now(&self) -> Option<Value> {
            self.state.lock().unwrap().pending_ask.clone()
        }
        fn answer(&mut self, allow: bool, always: bool) {
            let mut st = self.state.lock().unwrap();
            st.answers.push((allow, always));
            st.pending_ask = None;
        }
        fn context_window(&self) -> u64 {
            200_000
        }
    }

    struct FakeFactory {
        created: Mutex<Vec<Arc<Mutex<FakeState>>>>,
        script: Mutex<VecDeque<FakeState>>,
    }

    impl FakeFactory {
        fn with(states: Vec<FakeState>) -> Self {
            Self {
                created: Mutex::new(Vec::new()),
                script: Mutex::new(states.into()),
            }
        }
    }

    impl SessionFactory for FakeFactory {
        fn create(
            &self,
            _cwd: PathBuf,
            add_dirs: Vec<PathBuf>,
            extra_mcp: Option<PathBuf>,
        ) -> Result<Box<dyn AcpSession>> {
            let mut st = self.script.lock().unwrap().pop_front().unwrap_or(FakeState {
                mode: "auto".into(),
                prompts: Vec::new(),
                events: VecDeque::new(),
                pending_ask: None,
                answers: Vec::new(),
                stopped: false,
                extra_mcp: None,
                add_dirs: Vec::new(),
                finish_on_stop: true,
            });
            st.extra_mcp = extra_mcp;
            st.add_dirs = add_dirs;
            let arc = Arc::new(Mutex::new(st));
            self.created.lock().unwrap().push(arc.clone());
            Ok(Box::new(FakeSession { state: arc }))
        }
    }

    fn run_script(lines: &[Value], factory: &FakeFactory) -> Vec<Value> {
        let input = lines
            .iter()
            .map(|v| serde_json::to_string(v).unwrap())
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        let mut out = Vec::new();
        serve_io(std::io::Cursor::new(input.into_bytes()), &mut out, factory).unwrap();
        String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    #[test]
    fn initialize_authenticate_and_error_codes() {
        let factory = FakeFactory::with(vec![]);
        let raw = concat!(
            "not valid json\n",
            "{\"jsonrpc\":\"1.0\",\"id\":1,\"method\":\"initialize\"}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"initialize\",\"params\":{\"protocolVersion\":1}}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"authenticate\",\"params\":{}}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"unknown/method\"}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"session/set_mode\",\"params\":{\"sessionId\":\"nope\",\"modeId\":\"plan\"}}\n"
        );
        let mut out = Vec::new();
        serve_io(std::io::Cursor::new(raw.as_bytes().to_vec()), &mut out, &factory).unwrap();
        let msgs: Vec<Value> = String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(msgs.len(), 6);
        assert_eq!(msgs[0]["error"]["code"], ERR_PARSE);
        assert_eq!(msgs[1]["error"]["code"], ERR_INVALID_REQUEST);
        assert_eq!(msgs[2]["result"]["protocolVersion"], 1);
        assert_eq!(msgs[2]["result"]["agentInfo"]["name"], "tazuna");
        assert_eq!(msgs[2]["result"]["agentCapabilities"]["mcpCapabilities"]["http"], true);
        assert_eq!(msgs[2]["result"]["agentCapabilities"]["mcpCapabilities"]["sse"], false);
        assert_eq!(msgs[2]["result"]["agentCapabilities"]["promptCapabilities"]["embeddedContext"], true);
        assert_eq!(msgs[3]["result"], json!({}));
        assert_eq!(msgs[4]["error"]["code"], ERR_METHOD_NOT_FOUND);
        assert_eq!(msgs[5]["error"]["code"], ERR_SESSION_NOT_FOUND);
    }

    #[test]
    fn session_new_validates_cwd_dirs_and_mcp_servers() {
        let tmp = std::env::temp_dir().join(format!("tazuna-acp-test-{}", std::process::id()));
        let project_dir = tmp.join("project");
        let extra_dir = tmp.join("extra");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&project_dir).unwrap();
        std::fs::create_dir_all(&extra_dir).unwrap();

        let factory = FakeFactory::with(vec![]);
        let msgs = run_script(
            &[
                // Relative cwd rejected
                json!({"jsonrpc":"2.0","id":1,"method":"session/new","params":{"cwd":"relative/path"}}),
                // Unsupported SSE MCP rejected without leaking headers
                json!({
                    "jsonrpc":"2.0","id":2,"method":"session/new",
                    "params":{
                        "cwd": project_dir.to_string_lossy(),
                        "mcpServers":[{"type":"sse","name":"old","url":"https://example.com","headers":[{"name":"Authorization","value":"SECRET_TOKEN"}]}]
                    }
                }),
                // Valid stdio + http MCP + additionalDirectories
                json!({
                    "jsonrpc":"2.0","id":3,"method":"session/new",
                    "params":{
                        "cwd": project_dir.to_string_lossy(),
                        "additionalDirectories": [extra_dir.to_string_lossy()],
                        "mcpServers":[
                            {"name":"local","command":"echo","args":["hi"],"env":[{"name":"API_KEY","value":"k123"}]},
                            {"type":"http","name":"remote","url":"https://mcp.example.com","headers":[{"name":"X-Auth","value":"tok"}]}
                        ]
                    }
                }),
            ],
            &factory,
        );

        assert_eq!(msgs[0]["error"]["code"], ERR_INVALID_PARAMS);
        assert_eq!(msgs[1]["error"]["code"], ERR_INVALID_PARAMS);
        assert!(!msgs[1]["error"]["message"].as_str().unwrap().contains("SECRET_TOKEN"));

        let sid = msgs[2]["result"]["sessionId"].as_str().unwrap();
        assert!(sid.starts_with("sess-"));
        assert_eq!(msgs[2]["result"]["modes"]["currentModeId"], "auto");
        assert_eq!(msgs[2]["result"]["modes"]["availableModes"].as_array().unwrap().len(), 5);

        let created = factory.created.lock().unwrap();
        assert_eq!(created.len(), 1);
        let st = created[0].lock().unwrap();
        assert_eq!(st.add_dirs.len(), 1);
        // `serve_io` ended, dropping Server -> FakeSession -> removing the extra_mcp file.
        assert!(st.extra_mcp.is_none());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn prompt_streams_chunks_tools_plan_usage_and_mode_switch() {
        let tmp = std::env::temp_dir().join(format!("tazuna-acp-prompt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let script = FakeState {
            mode: "auto".into(),
            prompts: Vec::new(),
            events: VecDeque::from(vec![
                json!({"type":"stream_event","event":{"type":"message_start","message":{"usage":{"input_tokens":100,"cache_read_input_tokens":50}}}}),
                json!({"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"thinking_delta","thinking":"checking..."}}}),
                json!({"type":"stream_event","event":{"type":"content_block_start","content_block":{"type":"tool_use","id":"t1","name":"mcp__lean__read"}}}),
                json!({"type":"assistant","message":{"content":[
                    {"type":"tool_use","id":"t1","name":"mcp__lean__read","input":{"file_path":"src/lib.rs","offset":10}},
                    {"type":"tool_use","id":"t2","name":"TodoWrite","input":{"todos":[{"content":"Read file","status":"completed"},{"content":"Fix bug","status":"in_progress"}]}}
                ]}}),
                json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":"fn main() {}","is_error":false}]}}),
                json!({"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"All done."}}}),
                json!({"type":"result","subtype":"success","is_error":false,"total_cost_usd":0.012}),
            ]),
            pending_ask: None,
            answers: Vec::new(),
            stopped: false,
            extra_mcp: None,
            add_dirs: Vec::new(),
            finish_on_stop: true,
        };

        let factory = FakeFactory::with(vec![script]);
        // Use a pipe-like two-step test via `Server` directly so we know the sessionId.
        let mut server = Server { sessions: HashMap::new(), next_req_id: 1 };
        let (tx, rx) = mpsc::channel();
        let mut out = Vec::new();

        let new_line = serde_json::to_string(&json!({
            "jsonrpc":"2.0","id":1,"method":"session/new","params":{"cwd":tmp.to_string_lossy()}
        })).unwrap();
        server.handle_line(&new_line, &rx, &mut out, &factory).unwrap();
        let created_resp: Value = serde_json::from_slice(&out).unwrap();
        let sid = created_resp["result"]["sessionId"].as_str().unwrap().to_string();
        out.clear();

        // Switch mode to edits
        let mode_line = serde_json::to_string(&json!({
            "jsonrpc":"2.0","id":2,"method":"session/set_mode","params":{"sessionId":sid,"modeId":"edits"}
        })).unwrap();
        server.handle_line(&mode_line, &rx, &mut out, &factory).unwrap();
        let mode_msgs: Vec<Value> = String::from_utf8(out.clone()).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(mode_msgs[0]["params"]["update"]["sessionUpdate"], "current_mode_update");
        assert_eq!(mode_msgs[0]["params"]["update"]["currentModeId"], "edits");
        assert_eq!(mode_msgs[1]["id"], 2);
        out.clear();

        // Send prompt with text + embedded resource + resource_link
        let prompt_line = serde_json::to_string(&json!({
            "jsonrpc":"2.0","id":3,"method":"session/prompt",
            "params":{
                "sessionId": sid,
                "prompt":[
                    {"type":"text","text":"Fix it"},
                    {"type":"resource","resource":{"uri":"file:///a.rs","text":"let x = 1;"}},
                    {"type":"resource_link","uri":"file:///b.rs","title":"b.rs"}
                ]
            }
        })).unwrap();
        server.handle_line(&prompt_line, &rx, &mut out, &factory).unwrap();
        drop(tx);

        let msgs: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        let updates: Vec<&Value> = msgs.iter().filter(|m| m["method"] == "session/update").map(|m| &m["params"]["update"]).collect();
        assert!(updates.iter().any(|u| u["sessionUpdate"] == "agent_thought_chunk"));
        assert!(updates.iter().any(|u| u["sessionUpdate"] == "tool_call" && u["kind"] == "read"));
        assert!(updates.iter().any(|u| u["sessionUpdate"] == "tool_call_update" && u["status"] == "completed"));
        assert!(updates.iter().any(|u| u["sessionUpdate"] == "plan" && u["entries"].as_array().unwrap().len() == 2));
        assert!(updates.iter().any(|u| u["sessionUpdate"] == "agent_message_chunk" && u["content"]["text"] == "All done."));
        assert!(updates.iter().any(|u| u["sessionUpdate"] == "usage_update" && u["used"] == 150));
        let final_resp = msgs.last().unwrap();
        assert_eq!(final_resp["id"], 3);
        assert_eq!(final_resp["result"]["stopReason"], "end_turn");

        let prompt_seen = factory.created.lock().unwrap()[0].lock().unwrap().prompts[0].clone();
        assert!(prompt_seen.contains("Fix it"));
        assert!(prompt_seen.contains("[resource: file:///a.rs]"));
        assert!(prompt_seen.contains("[resource: b.rs (file:///b.rs)]"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn permission_request_roundtrip_and_risky_hides_always() {
        let tmp = std::env::temp_dir().join(format!("tazuna-acp-perm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        // Risky command must not offer allow_always.
        let risky_req = json!({
            "request_id": "perm-risky",
            "request": { "tool_name": "Bash", "input": { "command": "git push --force" }, "risky": "force push" }
        });
        let (payload, can_always) = build_permission_request("s1", &risky_req, &tmp);
        assert!(!can_always);
        let opts = payload["options"].as_array().unwrap();
        assert!(!opts.iter().any(|o| o["kind"] == "allow_always"));

        // Safe command offers allow_always, and client selecting it answers (true, true).
        let script = FakeState {
            mode: "ask".into(),
            prompts: Vec::new(),
            events: VecDeque::from(vec![
                json!({"type":"result","subtype":"success","is_error":false}),
            ]),
            pending_ask: Some(json!({
                "request_id": "perm-1",
                "request": { "tool_name": "Bash", "input": { "command": "cargo test" } }
            })),
            answers: Vec::new(),
            stopped: false,
            extra_mcp: None,
            add_dirs: Vec::new(),
            finish_on_stop: true,
        };
        let factory = FakeFactory::with(vec![script]);
        let mut server = Server { sessions: HashMap::new(), next_req_id: 1 };
        let (tx, rx) = mpsc::channel();
        let mut out = Vec::new();

        let new_line = serde_json::to_string(&json!({
            "jsonrpc":"2.0","id":1,"method":"session/new","params":{"cwd":tmp.to_string_lossy()}
        })).unwrap();
        server.handle_line(&new_line, &rx, &mut out, &factory).unwrap();
        let sid = serde_json::from_slice::<Value>(&out).unwrap()["result"]["sessionId"]
            .as_str()
            .unwrap()
            .to_string();
        out.clear();

        // Respond automatically once `session/request_permission` is written to stdout.
        struct AutoReplyWriter {
            buf: Vec<u8>,
            tx: mpsc::Sender<InMsg>,
            replied: bool,
        }
        impl Write for AutoReplyWriter {
            fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
                self.buf.extend_from_slice(data);
                if !self.replied
                    && let Ok(s) = std::str::from_utf8(&self.buf)
                    && let Some(line) = s.lines().find(|l| l.contains("session/request_permission"))
                    && let Ok(v) = serde_json::from_str::<Value>(line)
                    && let Some(id) = v["id"].as_u64()
                {
                    self.replied = true;
                    let _ = self.tx.send(InMsg::Line(
                        serde_json::to_string(&json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "result": { "outcome": { "outcome": "selected", "optionId": "allow_always" } }
                        }))
                        .unwrap(),
                    ));
                }
                Ok(data.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut auto_out = AutoReplyWriter { buf: Vec::new(), tx, replied: false };

        let prompt_line = serde_json::to_string(&json!({
            "jsonrpc":"2.0","id":2,"method":"session/prompt",
            "params":{"sessionId":sid,"prompt":[{"type":"text","text":"run tests"}]}
        })).unwrap();
        server.handle_line(&prompt_line, &rx, &mut auto_out, &factory).unwrap();

        let msgs: Vec<Value> = String::from_utf8(auto_out.buf).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert!(msgs.iter().any(|m| m["method"] == "session/request_permission" && m["id"] == 1));
        assert_eq!(msgs.last().unwrap()["result"]["stopReason"], "end_turn");
        assert_eq!(factory.created.lock().unwrap()[0].lock().unwrap().answers, vec![(true, true)]);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn cancel_mid_turn_returns_cancelled_stop_reason() {
        let tmp = std::env::temp_dir().join(format!("tazuna-acp-cancel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let script = FakeState {
            mode: "auto".into(),
            prompts: Vec::new(),
            events: VecDeque::new(),
            pending_ask: None,
            answers: Vec::new(),
            stopped: false,
            extra_mcp: None,
            add_dirs: Vec::new(),
            finish_on_stop: true,
        };
        let factory = FakeFactory::with(vec![script]);
        let mut server = Server { sessions: HashMap::new(), next_req_id: 1 };
        let (tx, rx) = mpsc::channel();
        let mut out = Vec::new();

        let new_line = serde_json::to_string(&json!({
            "jsonrpc":"2.0","id":1,"method":"session/new","params":{"cwd":tmp.to_string_lossy()}
        })).unwrap();
        server.handle_line(&new_line, &rx, &mut out, &factory).unwrap();
        let sid = serde_json::from_slice::<Value>(&out).unwrap()["result"]["sessionId"]
            .as_str()
            .unwrap()
            .to_string();
        out.clear();

        // Send session/cancel while prompt is active.
        tx.send(InMsg::Line(
            serde_json::to_string(&json!({
                "jsonrpc": "2.0",
                "method": "session/cancel",
                "params": { "sessionId": sid }
            }))
            .unwrap(),
        ))
        .unwrap();

        let prompt_line = serde_json::to_string(&json!({
            "jsonrpc":"2.0","id":2,"method":"session/prompt",
            "params":{"sessionId":sid,"prompt":[{"type":"text","text":"long task"}]}
        })).unwrap();
        server.handle_line(&prompt_line, &rx, &mut out, &factory).unwrap();

        let resp: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(resp["id"], 2);
        assert_eq!(resp["result"]["stopReason"], "cancelled");
        assert!(factory.created.lock().unwrap()[0].lock().unwrap().stopped);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// A process that ended without a result left the prompt open for good (found before 0.41.0 went out).
    #[test]
    fn a_process_that_ends_ends_the_prompt_and_says_why() {
        let tmp = std::env::temp_dir().join(format!("tazuna-acp-exit-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let state = FakeState {
            mode: "auto".into(),
            prompts: Vec::new(),
            events: VecDeque::from(vec![
                json!({"type": "harness_notice", "text": "one that ends nothing", "error": true}),
                json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "ls"}}]}}),
                json!({"type": "harness_notice", "text": "x lists y without a price", "error": true, "exited": true}),
            ]),
            pending_ask: None,
            answers: Vec::new(),
            stopped: false,
            extra_mcp: None,
            add_dirs: Vec::new(),
            finish_on_stop: true,
        };
        let factory = FakeFactory::with(vec![state]);
        let (tx, rx) = mpsc::channel::<String>();
        struct Pipe(mpsc::Receiver<String>, Vec<u8>);
        impl std::io::Read for Pipe {
            fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
                while self.1.is_empty() {
                    let Ok(l) = self.0.recv() else { return Ok(0) };
                    self.1 = l.into_bytes();
                }
                let n = b.len().min(self.1.len());
                b[..n].copy_from_slice(&self.1[..n]);
                self.1.drain(..n);
                Ok(n)
            }
        }
        // (the editor's side stays open, as it does; a closed one would end the prompt by itself)
        struct Out(Vec<u8>, mpsc::Sender<String>, Option<String>);
        impl Write for Out {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                self.0.extend_from_slice(b);
                Ok(b.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                let said = String::from_utf8_lossy(&self.0).to_string();
                if self.2.is_none()
                    && let Some(v) = said.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find(|v| v["id"] == 1)
                {
                    let sid = v["result"]["sessionId"].as_str().unwrap().to_string();
                    let ask = json!({"jsonrpc":"2.0","id":2,"method":"session/prompt","params":{"sessionId":sid,"prompt":[{"type":"text","text":"hi"}]}});
                    self.1.send(format!("{ask}\n")).unwrap();
                    self.2 = Some(sid);
                }
                if said.contains("\"id\":2") {
                    self.1 = mpsc::channel().0; // answered: the editor leaves
                }
                Ok(())
            }
        }
        let new = json!({"jsonrpc":"2.0","id":1,"method":"session/new","params":{"cwd":tmp.to_string_lossy()}});
        tx.send(format!("{new}\n")).unwrap();
        let (done_tx, done) = mpsc::channel();
        std::thread::spawn(move || {
            let mut out = Out(Vec::new(), tx, None);
            serve_io(Pipe(rx, Vec::new()), &mut out, &factory).unwrap();
            let _ = done_tx.send(out.0);
        });
        let out = done.recv_timeout(Duration::from_secs(10)).expect("the prompt is never answered");
        let all: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        let answer = all.iter().find(|v| v["id"] == 2).unwrap();
        assert_eq!(answer["error"]["message"], "x lists y without a price", "{answer}");
        // the step it was at is not left running
        assert!(all.iter().any(|v| v["params"]["update"]["toolCallId"] == "t1" && v["params"]["update"]["status"] == "failed"), "{all:?}");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn a_turn_that_failed_says_why_and_a_retry_shows() {
        let mut out = Vec::new();
        let mut turn = TurnState::new(std::env::temp_dir(), 200_000);
        turn.process_event(&json!({"type": "system", "subtype": "call_retry", "message": "HTTP 503, trying again in 8s"}), "s", &mut out).unwrap();
        turn.process_event(&json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "result": "[provider error: HTTP 401: Incorrect API key provided]"}), "s", &mut out).unwrap();
        assert_eq!(turn.failed.as_deref(), Some("provider error: HTTP 401: Incorrect API key provided"));
        let said = String::from_utf8(out).unwrap();
        assert!(said.contains("agent_thought_chunk") && said.contains("trying again in 8s"), "{said}");
        // one that only ran out of steps is no error
        let mut turn = TurnState::new(std::env::temp_dir(), 200_000);
        turn.process_event(&json!({"type": "result", "subtype": "error_max_turns", "is_error": true, "result": "x"}), "s", &mut Vec::new()).unwrap();
        assert!(turn.failed.is_none() && turn.stop_reason == Some("max_turn_requests"));
    }

    #[test]
    fn extra_mcp_file_is_written_and_removed_on_live_drop() {
        let tmp = std::env::temp_dir().join(format!("tazuna-acp-live-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let servers = parse_mcp_servers(Some(&json!([
            {"name":"demo","command":"echo","args":["ok"],"env":[{"name":"K","value":"V"}]}
        ])))
        .unwrap();
        let path = write_extra_mcp(&servers).unwrap();
        assert!(path.exists());
        let parsed: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(parsed["mcpServers"]["demo"]["command"], "echo");
        assert_eq!(parsed["mcpServers"]["demo"]["env"]["K"], "V");

        {
            let mut live = live::Live::in_cwd(tmp.clone(), "", "").unwrap();
            assert_eq!(live.cwd(), tmp.as_path());
            live.extra_mcp = Some(path.clone());
        }
        assert!(!path.exists(), "Live::drop must remove the private extra_mcp file");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuiElement {
    pub id: String,
    pub role: String,
    pub label: String,
    pub visible: bool,
    pub value: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GuiSnapshot {
    pub status: String,
    pub workflow: String,
    pub source_path: Option<String>,
    pub fit: String,
    pub rotate_portrait: bool,
    pub left_view: String,
    pub dirty: bool,
    pub has_preview: bool,
    pub left_title: String,
    pub right_title: String,
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub gamma: f32,
    pub sharpen: f32,
    pub dither_method: String,
    pub serpentine: bool,
    pub shadows: f32,
    pub error_strength: f32,
    pub light_view: String,
    pub ink_source: String,
    pub colour_distance: Option<f32>,
    pub detail_kept: Option<f32>,
    pub window: [f32; 2],
    pub pixels_per_point: f32,
    pub frame: u64,
    pub elements: Vec<GuiElement>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenshotPng {
    pub width: usize,
    pub height: usize,
    pub png_base64: String,
}

#[derive(Debug, Clone)]
pub enum GuiCommand {
    Activate {
        id: String,
        value: Option<Value>,
    },
    OpenPath {
        path: PathBuf,
    },
    ExportPpm {
        ppm: PathBuf,
        preview: Option<PathBuf>,
    },
    LoadPalette {
        path: PathBuf,
    },
    SavePalette {
        path: PathBuf,
    },
}

struct PendingCommand {
    id: u64,
    command: GuiCommand,
    result: Option<Result<Value, String>>,
    /// Number of snapshots published when the command was applied. The reply waits
    /// for a later one, so that the next query sees the change.
    applied_at: u64,
}

#[derive(Default)]
struct HubState {
    running: bool,
    snapshot: GuiSnapshot,
    published: u64,
    next_id: u64,
    screenshot: Option<ScreenshotPng>,
    screenshot_error: Option<String>,
    screenshot_requested: bool,
    commands: VecDeque<PendingCommand>,
    waker: Option<Box<dyn Fn() + Send>>,
}

#[derive(Clone, Default)]
pub struct DebugHub {
    inner: Arc<Mutex<HubState>>,
    screenshot_ready: Arc<AtomicBool>,
}

impl DebugHub {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_running(&self, running: bool) {
        self.inner.lock().expect("debug hub").running = running;
    }

    pub fn set_waker(&self, waker: impl Fn() + Send + 'static) {
        self.inner.lock().expect("debug hub").waker = Some(Box::new(waker));
    }

    pub fn wake(&self) {
        if let Some(waker) = self.inner.lock().expect("debug hub").waker.as_ref() {
            waker();
        }
    }

    pub fn publish_snapshot(&self, snapshot: GuiSnapshot) {
        let mut state = self.inner.lock().expect("debug hub");
        state.snapshot = snapshot;
        state.published += 1;
    }

    pub fn snapshot(&self) -> GuiSnapshot {
        self.inner.lock().expect("debug hub").snapshot.clone()
    }

    pub fn take_screenshot_request(&self) -> bool {
        let mut state = self.inner.lock().expect("debug hub");
        let requested = state.screenshot_requested;
        state.screenshot_requested = false;
        requested
    }

    pub fn store_screenshot(&self, screenshot: ScreenshotPng) {
        let mut state = self.inner.lock().expect("debug hub");
        state.screenshot = Some(screenshot);
        state.screenshot_error = None;
        self.screenshot_ready.store(true, Ordering::SeqCst);
    }

    pub fn store_screenshot_error(&self, error: String) {
        let mut state = self.inner.lock().expect("debug hub");
        state.screenshot_error = Some(error);
        self.screenshot_ready.store(true, Ordering::SeqCst);
    }

    pub fn take_next_command(&self) -> Option<(u64, GuiCommand)> {
        let state = self.inner.lock().expect("debug hub");
        state
            .commands
            .iter()
            .find(|pending| pending.result.is_none())
            .map(|pending| (pending.id, pending.command.clone()))
    }

    pub fn finish_command(&self, id: u64, result: Result<Value, String>) {
        let mut state = self.inner.lock().expect("debug hub");
        let published = state.published;
        // The caller may have given up and removed the command.
        if let Some(pending) = state.commands.iter_mut().find(|p| p.id == id) {
            pending.result = Some(result);
            pending.applied_at = published;
        }
    }

    fn request_screenshot(&self) {
        let mut state = self.inner.lock().expect("debug hub");
        state.screenshot_requested = true;
        state.screenshot = None;
        state.screenshot_error = None;
        self.screenshot_ready.store(false, Ordering::SeqCst);
    }

    fn wait_screenshot(&self, timeout: Duration) -> Result<ScreenshotPng, String> {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if self.screenshot_ready.load(Ordering::SeqCst) {
                let state = self.inner.lock().expect("debug hub");
                if let Some(error) = &state.screenshot_error {
                    return Err(error.clone());
                }
                if let Some(shot) = &state.screenshot {
                    return Ok(shot.clone());
                }
            }
            thread::sleep(Duration::from_millis(16));
        }
        Err("timed out waiting for a GUI screenshot; is the window visible?".into())
    }

    fn queue_command(&self, command: GuiCommand) -> u64 {
        let mut state = self.inner.lock().expect("debug hub");
        state.next_id += 1;
        let id = state.next_id;
        state.commands.push_back(PendingCommand {
            id,
            command,
            result: None,
            applied_at: 0,
        });
        id
    }

    fn wait_command(&self, id: u64, timeout: Duration) -> Result<Value, String> {
        let start = Instant::now();
        while start.elapsed() < timeout {
            {
                let mut state = self.inner.lock().expect("debug hub");
                let published = state.published;
                if let Some(at) = state.commands.iter().position(|p| p.id == id) {
                    let ready = state.commands[at].result.is_some()
                        && published > state.commands[at].applied_at;
                    if ready {
                        let done = state.commands.remove(at).and_then(|p| p.result);
                        return done.unwrap_or_else(|| Err("command lost".into()));
                    }
                }
            }
            self.wake();
            thread::sleep(Duration::from_millis(16));
        }
        let mut state = self.inner.lock().expect("debug hub");
        state.commands.retain(|p| p.id != id);
        Err("timed out waiting for the GUI to apply the command".into())
    }
}

pub fn socket_path() -> PathBuf {
    if let Ok(path) = std::env::var("EPD_STUDIO_DEBUG_SOCK") {
        return PathBuf::from(path);
    }
    if let Ok(runtime) = std::env::var("XDG_RUNTIME_DIR") {
        return PathBuf::from(runtime).join("epd-studio-gui.sock");
    }
    std::env::temp_dir().join("epd-studio-gui.sock")
}

pub fn start_server(hub: DebugHub) -> Result<PathBuf, String> {
    let path = socket_path();
    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
    let listener = UnixListener::bind(&path)
        .map_err(|err| format!("debug socket {}: {err}", path.display()))?;
    hub.set_running(true);
    thread::Builder::new()
        .name("epd-studio-debug".into())
        .spawn(move || {
            for stream in listener.incoming() {
                match stream {
                    Ok(stream) => {
                        let hub = hub.clone();
                        thread::spawn(move || {
                            let _ = handle_client(stream, hub);
                        });
                    }
                    Err(_) => break,
                }
            }
        })
        .map_err(|err| format!("debug thread: {err}"))?;
    Ok(path)
}

pub fn request(method: &str, params: Value) -> Result<Value, String> {
    let path = socket_path();
    let mut stream = UnixStream::connect(&path).map_err(|err| {
        format!(
            "GUI debug socket {} is not available ({err}). Start the studio first.",
            path.display()
        )
    })?;
    let payload = json!({ "method": method, "params": params });
    writeln!(stream, "{payload}").map_err(|err| err.to_string())?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).map_err(|err| err.to_string())?;
    let value: Value = serde_json::from_str(line.trim()).map_err(|err| err.to_string())?;
    if let Some(error) = value.get("error").and_then(Value::as_str) {
        return Err(error.to_string());
    }
    Ok(value.get("result").cloned().unwrap_or(Value::Null))
}

fn handle_client(stream: UnixStream, hub: DebugHub) -> Result<(), String> {
    let mut reader = BufReader::new(stream.try_clone().map_err(|err| err.to_string())?);
    let mut line = String::new();
    reader.read_line(&mut line).map_err(|err| err.to_string())?;
    let request: Value = serde_json::from_str(line.trim()).map_err(|err| err.to_string())?;
    let method = request
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let params = request.get("params").cloned().unwrap_or(Value::Null);
    let result = dispatch(&hub, method, params);
    let mut stream = stream;
    match result {
        Ok(value) => writeln!(stream, "{}", json!({ "result": value })),
        Err(err) => writeln!(stream, "{}", json!({ "error": err })),
    }
    .map_err(|err| err.to_string())?;
    Ok(())
}

fn dispatch(hub: &DebugHub, method: &str, params: Value) -> Result<Value, String> {
    match method {
        "status" => {
            wait_for_frame(hub);
            Ok(json!({
                "running": hub.inner.lock().expect("debug hub").running,
                "socket": socket_path(),
                "snapshot": hub.snapshot(),
            }))
        }
        "inspect" => {
            wait_for_frame(hub);
            serde_json::to_value(hub.snapshot()).map_err(|err| err.to_string())
        }
        "elements" => {
            wait_for_frame(hub);
            Ok(json!({ "elements": hub.snapshot().elements }))
        }
        "screenshot" => {
            hub.request_screenshot();
            hub.wake();
            let shot = hub.wait_screenshot(Duration::from_secs(3))?;
            serde_json::to_value(shot).map_err(|err| err.to_string())
        }
        "activate" => {
            let id = required_string(&params, "id")?;
            let value = params.get("value").cloned();
            run_command(hub, GuiCommand::Activate { id, value })
        }
        "open" => {
            let path = PathBuf::from(required_string(&params, "path")?);
            run_command(hub, GuiCommand::OpenPath { path })
        }
        "export" => {
            let ppm = PathBuf::from(required_string(&params, "ppm")?);
            let preview = params
                .get("preview")
                .and_then(Value::as_str)
                .map(PathBuf::from);
            run_command(hub, GuiCommand::ExportPpm { ppm, preview })
        }
        "load_palette" => {
            let path = PathBuf::from(required_string(&params, "path")?);
            run_command(hub, GuiCommand::LoadPalette { path })
        }
        "save_palette" => {
            let path = PathBuf::from(required_string(&params, "path")?);
            run_command(hub, GuiCommand::SavePalette { path })
        }
        other => Err(format!("unknown debug method {other}")),
    }
}

fn wait_for_frame(hub: &DebugHub) {
    hub.wake();
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(2) {
        if hub.snapshot().frame > 0 {
            return;
        }
        thread::sleep(Duration::from_millis(16));
        hub.wake();
    }
}

fn run_command(hub: &DebugHub, command: GuiCommand) -> Result<Value, String> {
    let id = hub.queue_command(command);
    hub.wake();
    hub.wait_command(id, Duration::from_secs(20))
}

fn required_string(params: &Value, key: &str) -> Result<String, String> {
    let value = params.get(key).and_then(Value::as_str).unwrap_or("").trim();
    if value.is_empty() {
        Err(format!("{key} is required"))
    } else {
        Ok(value.to_string())
    }
}

pub fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let a = chunk[0] as u32;
        let b = chunk.get(1).copied().unwrap_or(0) as u32;
        let c = chunk.get(2).copied().unwrap_or(0) as u32;
        let triple = (a << 16) | (b << 8) | c;
        out.push(TABLE[((triple >> 18) & 63) as usize] as char);
        out.push(TABLE[((triple >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_base64() {
        assert_eq!(encode_base64(b"GUI"), "R1VJ");
    }

    #[test]
    fn reply_waits_for_a_snapshot_taken_after_the_change() {
        let hub = DebugHub::new();
        let id = hub.queue_command(GuiCommand::Activate {
            id: "x".into(),
            value: None,
        });
        // A frame already under way publishes the old state after queuing.
        hub.publish_snapshot(GuiSnapshot::default());
        let (taken, _) = hub.take_next_command().unwrap();
        hub.finish_command(taken, Ok(json!("done")));
        let early = hub.wait_command(id, Duration::from_millis(50));
        assert!(early.is_err(), "answered before the new snapshot");

        // The abandoned command must not answer the next caller.
        let id = hub.queue_command(GuiCommand::Activate {
            id: "y".into(),
            value: None,
        });
        let (taken, _) = hub.take_next_command().unwrap();
        assert_eq!(taken, id);
        hub.finish_command(taken, Ok(json!("second")));
        hub.publish_snapshot(GuiSnapshot::default());
        assert_eq!(
            hub.wait_command(id, Duration::from_millis(50)),
            Ok(json!("second"))
        );
    }

    #[test]
    fn socket_status_round_trip() {
        let hub = DebugHub::new();
        hub.publish_snapshot(GuiSnapshot {
            status: "ready".into(),
            workflow: "designed".into(),
            ..GuiSnapshot::default()
        });
        let path =
            std::env::temp_dir().join(format!("epd-studio-gui-test-{}.sock", std::process::id()));
        std::env::set_var("EPD_STUDIO_DEBUG_SOCK", &path);
        start_server(hub).expect("debug server");
        let status = request("status", json!({})).expect("status");
        assert_eq!(status["running"], true);
        assert_eq!(status["snapshot"]["status"], "ready");
        let _ = std::fs::remove_file(path);
    }
}

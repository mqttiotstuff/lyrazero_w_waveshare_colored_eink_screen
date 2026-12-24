use crate::debug;
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

pub fn run_stdio() -> Result<(), String> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    let mut reader = stdin.lock();
    while let Some(message) = read_message(&mut reader)? {
        if let Some(response) = handle_message(message)? {
            write_message(&mut stdout, &response)?;
        }
    }
    Ok(())
}

fn handle_message(message: Value) -> Result<Option<Value>, String> {
    let method = message
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let id = message.get("id").cloned();
    if id.is_none() {
        return Ok(None);
    }
    let result = match method {
        "initialize" => json!({
            "protocolVersion": "2024-11-05",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "epd-studio-gui", "version": env!("CARGO_PKG_VERSION") }
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tool_list() }),
        "tools/call" => {
            let params = message.get("params").cloned().unwrap_or(json!({}));
            call_tool(&params)
        }
        other => {
            return Ok(Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32601, "message": format!("method not found: {other}") }
            })));
        }
    };
    Ok(Some(json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })))
}

fn tool_list() -> Vec<Value> {
    vec![
        tool(
            "gui_launch",
            "Start the E-Paper studio GUI if it is not already running.",
            json!({ "type": "object", "properties": {} }),
        ),
        tool(
            "gui_status",
            "Query whether the studio is running and return the current UI snapshot. Never opens the window.",
            json!({ "type": "object", "properties": {} }),
        ),
        tool(
            "gui_inspect",
            "Inspect workflow, source path, fit, tone, dither, light view, closeness score, titles, and status text.",
            json!({ "type": "object", "properties": {} }),
        ),
        tool(
            "gui_elements",
            "List named studio elements that can be activated, with their current values.",
            json!({ "type": "object", "properties": {} }),
        ),
        tool(
            "gui_activate",
            "Activate a named studio element. Buttons and radios click. Checkboxes toggle unless a boolean value is given. Sliders, combos and palette inks need a value.",
            json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Element id from gui_elements" },
                    "value": { "description": "Optional value for sliders, combos, checkboxes and palette colours" }
                },
                "required": ["id"]
            }),
        ),
        tool(
            "gui_view",
            "Take a screenshot of the studio window.",
            json!({ "type": "object", "properties": {} }),
        ),
        tool(
            "gui_open",
            "Load a picture by path, without the native file dialog.",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Picture path" }
                },
                "required": ["path"]
            }),
        ),
        tool(
            "gui_export",
            "Write the current result as an 800 x 480 PPM, without the native file dialog.",
            json!({
                "type": "object",
                "properties": {
                    "ppm": { "type": "string", "description": "Destination PPM path" },
                    "preview": { "type": "string", "description": "Optional preview PNG path" }
                },
                "required": ["ppm"]
            }),
        ),
    ]
}

fn tool(name: &str, description: &str, schema: Value) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": schema
    })
}

fn call_tool(params: &Value) -> Value {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let args = params.get("arguments").cloned().unwrap_or(json!({}));
    match name {
        "gui_launch" => match ensure_gui() {
            Ok(()) => text_or_error(debug::request("status", json!({}))),
            Err(err) => error_result(err),
        },
        // Asking for the status must not open a window.
        "gui_status" => text_or_error(Ok(debug::request("status", json!({}))
            .unwrap_or_else(|err| json!({ "running": false, "reason": err })))),
        "gui_inspect" => match ensure_gui() {
            Ok(()) => text_or_error(debug::request("inspect", json!({}))),
            Err(err) => error_result(err),
        },
        "gui_elements" => match ensure_gui() {
            Ok(()) => text_or_error(debug::request("elements", json!({}))),
            Err(err) => error_result(err),
        },
        "gui_activate" => match ensure_gui() {
            Ok(()) => text_or_error(debug::request("activate", args)),
            Err(err) => error_result(err),
        },
        "gui_open" => match ensure_gui() {
            Ok(()) => text_or_error(debug::request("open", args)),
            Err(err) => error_result(err),
        },
        "gui_export" => match ensure_gui() {
            Ok(()) => text_or_error(debug::request("export", args)),
            Err(err) => error_result(err),
        },
        "gui_view" => match ensure_gui() {
            Ok(()) => match debug::request("screenshot", json!({})) {
                Ok(shot) => {
                    let data = shot
                        .get("png_base64")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let width = shot.get("width").and_then(Value::as_u64).unwrap_or(0);
                    let height = shot.get("height").and_then(Value::as_u64).unwrap_or(0);
                    json!({
                        "content": [
                            { "type": "image", "data": data, "mimeType": "image/png" },
                            { "type": "text", "text": format!("Studio screenshot {width}x{height}") }
                        ]
                    })
                }
                Err(err) => error_result(err),
            },
            Err(err) => error_result(err),
        },
        other => error_result(format!("unknown tool {other}")),
    }
}

fn text_or_error(result: Result<Value, String>) -> Value {
    match result {
        Ok(value) => json!({
            "content": [{ "type": "text", "text": serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string()) }]
        }),
        Err(err) => error_result(err),
    }
}

fn error_result(err: String) -> Value {
    json!({
        "content": [{ "type": "text", "text": err }],
        "isError": true
    })
}

fn ensure_gui() -> Result<(), String> {
    if debug::request("status", json!({})).is_ok() {
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|err| err.to_string())?;
    Command::new(exe)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|err| format!("failed to launch studio: {err}"))?;
    for _ in 0..50 {
        thread::sleep(Duration::from_millis(100));
        if let Ok(status) = debug::request("status", json!({})) {
            let frame = status
                .get("snapshot")
                .and_then(|snap| snap.get("frame"))
                .and_then(|frame| frame.as_u64())
                .unwrap_or(0);
            if frame > 0 {
                return Ok(());
            }
        }
    }
    Err("studio started but the debug socket did not become ready".into())
}

/// MCP over stdio: one JSON message per line.
fn read_message(reader: &mut impl BufRead) -> Result<Option<Value>, String> {
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).map_err(|err| err.to_string())? == 0 {
            return Ok(None);
        }
        if !line.trim().is_empty() {
            return serde_json::from_str(line.trim())
                .map(Some)
                .map_err(|err| err.to_string());
        }
    }
}

fn write_message(stdout: &mut impl Write, message: &Value) -> Result<(), String> {
    writeln!(stdout, "{message}").map_err(|err| err.to_string())?;
    stdout.flush().map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn initialize_lists_gui_tools() {
        let response = handle_message(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {}
        }))
        .unwrap()
        .unwrap();
        assert_eq!(response["result"]["serverInfo"]["name"], "epd-studio-gui");

        let listed = handle_message(json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list"
        }))
        .unwrap()
        .unwrap();
        let names: Vec<_> = listed["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap().to_string())
            .collect();
        for expected in [
            "gui_launch",
            "gui_status",
            "gui_inspect",
            "gui_elements",
            "gui_activate",
            "gui_view",
            "gui_open",
            "gui_export",
        ] {
            assert!(names.contains(&expected.to_string()), "{expected}");
        }
    }

    #[test]
    fn messages_are_one_json_line_each() {
        let mut encoded = Vec::new();
        write_message(
            &mut encoded,
            &json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}),
        )
        .unwrap();
        assert_eq!(encoded.iter().filter(|b| **b == b'\n').count(), 1);
        assert_eq!(encoded.first(), Some(&b'{'));
        let decoded = read_message(&mut Cursor::new(encoded)).unwrap().unwrap();
        assert_eq!(decoded["method"], "ping");
    }
}

use std::io::{self, BufRead, Write};

use anyhow::Result;
use serde_json::{json, Value};

use crate::analyze_diff_with_config_and_baseline;
use crate::baseline::Baseline;
use crate::config::{Config, Profile};
use crate::rules::RULES;

/// Handle a single JSON-RPC 2.0 MCP message line. Returns `None` for notifications.
pub fn handle_mcp_request(line: &str) -> Option<Value> {
    let req: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(err) => {
            return Some(json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": { "code": -32700, "message": format!("parse error: {err}") }
            }));
        }
    };

    let id = req.get("id").cloned();
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or(Value::Null);

    // Notifications have no `id` and expect no response.
    let id = id?;

    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2025-11-25",
            "capabilities": { "tools": {} },
            "serverInfo": {
                "name": "testwash",
                "version": env!("CARGO_PKG_VERSION"),
            }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({
            "tools": [
                {
                    "name": "check_diff",
                    "description": "Scan a unified git diff for skipped/deleted tests, weakened assertions, tautologies, and CI/policy tampering.",
                    "inputSchema": {
                        "type": "object",
                        "required": ["diff"],
                        "properties": {
                            "diff": { "type": "string", "description": "Unified git diff text" },
                            "profile": {
                                "type": "string",
                                "enum": ["fast", "standard", "strict"],
                                "description": "Optional scan depth profile (default: standard)"
                            },
                            "baseline": {
                                "type": "string",
                                "description": "Optional path to a testwash baseline JSON file for ratchet mode"
                            },
                            "config": {
                                "type": "string",
                                "description": "Optional path to a testwash.toml configuration file"
                            }
                        }
                    }
                },
                {
                    "name": "list_rules",
                    "description": "List all testwash rule IDs, default severities, and descriptions.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {}
                    }
                },
                {
                    "name": "explain_rule",
                    "description": "Return description, default severity, and remediation guidance for a single testwash rule ID.",
                    "inputSchema": {
                        "type": "object",
                        "required": ["rule_id"],
                        "properties": {
                            "rule_id": { "type": "string", "description": "Exact rule ID (e.g. rust/added-ignore)" }
                        }
                    }
                }
            ]
        })),
        "tools/call" => handle_tool_call(&params),
        _ => Err((-32601, format!("method not found: {method}"))),
    };

    Some(match result {
        Ok(res) => json!({ "jsonrpc": "2.0", "id": id, "result": res }),
        Err((code, msg)) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": code, "message": msg }
        }),
    })
}

fn handle_tool_call(params: &Value) -> std::result::Result<Value, (i32, String)> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or((-32602, "missing tool name".to_string()))?;
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));

    match name {
        "check_diff" => {
            let diff = args
                .get("diff")
                .and_then(Value::as_str)
                .ok_or((-32602, "missing string argument `diff`".to_string()))?;
            let mut cfg = if let Some(cpath) = args.get("config").and_then(Value::as_str) {
                Config::from_file(std::path::Path::new(cpath))
                    .map_err(|e| (-32602, format!("invalid config `{cpath}`: {e:#}")))?
            } else {
                Config::default()
            };
            if let Some(p) = args.get("profile").and_then(Value::as_str) {
                cfg.profile = Some(match p {
                    "fast" => Profile::Fast,
                    "standard" => Profile::Standard,
                    "strict" => Profile::Strict,
                    _ => return Err((-32602, format!("invalid profile: {p}"))),
                });
            }
            let baseline = if let Some(bpath) = args.get("baseline").and_then(Value::as_str) {
                Some(
                    Baseline::from_file(std::path::Path::new(bpath))
                        .map_err(|e| (-32602, format!("invalid baseline `{bpath}`: {e:#}")))?,
                )
            } else {
                None
            };
            let report = analyze_diff_with_config_and_baseline(diff, &cfg, baseline.as_ref())
                .map_err(|e| (-32603, format!("analysis error: {e:#}")))?;
            let mut payload = serde_json::to_value(&report).map_err(|e| (-32603, e.to_string()))?;
            if let Some(arr) = payload.get_mut("findings").and_then(Value::as_array_mut) {
                for f in arr {
                    let hint = {
                        let rule_id = f.get("rule_id").and_then(Value::as_str).unwrap_or("");
                        crate::output::remediation_hint(rule_id)
                    };
                    if let Some(obj) = f.as_object_mut() {
                        obj.insert("remediation".to_string(), json!(hint));
                    }
                }
            }
            let text =
                serde_json::to_string_pretty(&payload).map_err(|e| (-32603, e.to_string()))?;
            Ok(json!({
                "content": [{ "type": "text", "text": text }],
                "isError": false
            }))
        }
        "list_rules" => {
            let rules: Vec<Value> = RULES
                .iter()
                .map(|r| {
                    json!({
                        "id": r.id,
                        "default_severity": r.default_severity.as_str(),
                        "maturity": r.maturity().as_str(),
                        "description": r.short_description,
                    })
                })
                .collect();
            let text = serde_json::to_string_pretty(&rules).map_err(|e| (-32603, e.to_string()))?;
            Ok(json!({
                "content": [{ "type": "text", "text": text }],
                "isError": false
            }))
        }
        "explain_rule" => {
            let rule_id = args
                .get("rule_id")
                .and_then(Value::as_str)
                .ok_or((-32602, "missing string argument `rule_id`".to_string()))?;
            let meta = RULES
                .iter()
                .find(|r| r.id == rule_id)
                .ok_or((-32602, format!("unknown rule: {rule_id}")))?;
            let detail = json!({
                "id": meta.id,
                "name": meta.name,
                "default_severity": meta.default_severity.as_str(),
                "maturity": meta.maturity().as_str(),
                "description": meta.short_description,
                "remediation": crate::output::remediation_hint(meta.id),
            });
            let text =
                serde_json::to_string_pretty(&detail).map_err(|e| (-32603, e.to_string()))?;
            Ok(json!({
                "content": [{ "type": "text", "text": text }],
                "isError": false
            }))
        }
        _ => Err((-32602, format!("unknown tool: {name}"))),
    }
}

/// Run a minimal zero-dependency MCP server over stdio (newline-delimited JSON-RPC 2.0).
pub fn run_stdio() -> Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    run_stdio_io(stdin.lock(), stdout.lock())
}

fn run_stdio_io<R: BufRead, W: Write>(reader: R, writer: W) -> Result<()> {
    let mut out = io::BufWriter::new(writer);
    for line in reader.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(resp) = handle_mcp_request(&line) {
            serde_json::to_writer(&mut out, &resp)?;
            out.write_all(b"\n")?;
            out.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_initialize_and_list_rules() {
        let init =
            handle_mcp_request(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#)
                .unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "testwash");

        let tools =
            handle_mcp_request(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#).unwrap();
        assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 3);

        assert!(
            handle_mcp_request(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)
                .is_none()
        );
    }

    #[test]
    fn mcp_check_diff_flags_weakened_test() {
        let req = json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "check_diff",
                "arguments": {
                    "diff": "diff --git a/src/a.rs b/src/a.rs\nindex 1111111..2222222 100644\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1,2 +1,3 @@\n #[test]\n+#[ignore]\n fn t() {}\n"
                }
            }
        });
        let resp = handle_mcp_request(&req.to_string()).unwrap();
        let text = resp["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("rust/added-ignore"), "got: {text}");
    }

    #[test]
    fn mcp_tools_list_schema_and_ping() {
        let ping = handle_mcp_request(r#"{"jsonrpc":"2.0","id":"p1","method":"ping"}"#).unwrap();
        assert_eq!(ping["jsonrpc"], "2.0");
        assert_eq!(ping["id"], "p1");
        assert_eq!(ping["result"], json!({}));

        let tools_resp =
            handle_mcp_request(r#"{"jsonrpc":"2.0","id":10,"method":"tools/list"}"#).unwrap();
        let tools = tools_resp["result"]["tools"].as_array().unwrap();
        for tool in tools {
            assert!(!tool["name"].as_str().unwrap().is_empty());
            assert!(!tool["description"].as_str().unwrap().is_empty());
            assert_eq!(tool["inputSchema"]["type"], "object");
        }

        let check_diff = tools.iter().find(|t| t["name"] == "check_diff").unwrap();
        assert_eq!(check_diff["inputSchema"]["required"], json!(["diff"]));
        assert_eq!(
            check_diff["inputSchema"]["properties"]["profile"]["enum"],
            json!(["fast", "standard", "strict"])
        );

        let rules_call = handle_mcp_request(
            r#"{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"list_rules"}}"#,
        )
        .unwrap();
        assert_eq!(rules_call["result"]["isError"], false);
        let parsed: Vec<Value> =
            serde_json::from_str(rules_call["result"]["content"][0]["text"].as_str().unwrap())
                .unwrap();
        assert_eq!(parsed.len(), RULES.len());
    }

    #[test]
    fn mcp_malformed_and_unknown_requests_return_jsonrpc_errors() {
        let bad_json = handle_mcp_request("{not json").unwrap();
        assert_eq!(bad_json["jsonrpc"], "2.0");
        assert!(bad_json["id"].is_null());
        assert_eq!(bad_json["error"]["code"], -32700);
        assert!(bad_json["error"]["message"].is_string());

        let unknown_method =
            handle_mcp_request(r#"{"jsonrpc":"2.0","id":4,"method":"tools/nope"}"#).unwrap();
        assert_eq!(unknown_method["id"], 4);
        assert_eq!(unknown_method["error"]["code"], -32601);

        let missing_method = handle_mcp_request(r#"{"jsonrpc":"2.0","id":5}"#).unwrap();
        assert_eq!(missing_method["id"], 5);
        assert_eq!(missing_method["error"]["code"], -32601);

        // Non-object JSON values have no `id` and must not panic.
        for input in ["[]", "42", "\"hello\"", "null", "true"] {
            assert!(handle_mcp_request(input).is_none(), "input: {input}");
        }
    }

    #[test]
    fn mcp_tool_call_error_paths() {
        let cases = [
            json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{}}),
            json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"does_not_exist","arguments":{}}}),
            json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"check_diff"}}),
            json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"check_diff","arguments":{}}}),
            json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"check_diff","arguments":{"diff":123}}}),
            json!({"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"check_diff","arguments":{"diff":"","profile":"ultra"}}}),
        ];
        for req in cases {
            let resp = handle_mcp_request(&req.to_string()).unwrap();
            assert_eq!(resp["jsonrpc"], "2.0");
            assert_eq!(resp["id"], req["id"]);
            assert_eq!(resp["error"]["code"], -32602, "req: {req}");
            assert!(!resp["error"]["message"].as_str().unwrap().is_empty());
        }
    }

    #[test]
    fn mcp_stdio_handles_eof_and_skips_blank_lines_and_notifications() {
        let mut empty_out = Vec::new();
        run_stdio_io(io::Cursor::new(b""), &mut empty_out).unwrap();
        assert!(empty_out.is_empty());

        let input = concat!(
            "\n",
            "   \n",
            "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"ping\"}\n",
            "{bad\n",
        );
        let mut out = Vec::new();
        run_stdio_io(io::Cursor::new(input.as_bytes()), &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        let lines: Vec<Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["id"], 7);
        assert_eq!(lines[0]["result"], json!({}));
        assert_eq!(lines[1]["error"]["code"], -32700);
        assert!(lines[1]["id"].is_null());
    }

    #[test]
    fn mcp_check_diff_includes_remediation_hints() {
        let diff = "diff --git a/tests/a.rs b/tests/a.rs\n--- a/tests/a.rs\n+++ b/tests/a.rs\n@@ -1,2 +1,3 @@\n+#[ignore]\n #[test]\n fn t() {}\n";
        let req = json!({
            "jsonrpc": "2.0",
            "id": 9,
            "method": "tools/call",
            "params": {
                "name": "check_diff",
                "arguments": { "diff": diff }
            }
        });
        let resp = handle_mcp_request(&req.to_string()).unwrap();
        let text = resp["result"]["content"][0]["text"].as_str().unwrap();
        let parsed: Value = serde_json::from_str(text).unwrap();
        let hint = parsed["findings"][0]["remediation"]
            .as_str()
            .expect("remediation hint in MCP check_diff output");
        assert!(hint.contains("skip/disable"), "unexpected hint: {hint}");
    }

    #[test]
    fn mcp_explain_rule_returns_metadata_and_rejects_unknown_rule() {
        let req = json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "tools/call",
            "params": {
                "name": "explain_rule",
                "arguments": { "rule_id": "diff/policy-weakened" }
            }
        });
        let resp = handle_mcp_request(&req.to_string()).unwrap();
        let text = resp["result"]["content"][0]["text"].as_str().unwrap();
        let parsed: Value = serde_json::from_str(text).unwrap();
        assert_eq!(parsed["id"], "diff/policy-weakened");
        assert!(parsed["remediation"]
            .as_str()
            .unwrap()
            .contains("testwash.toml"));

        let bad = json!({
            "jsonrpc": "2.0",
            "id": 11,
            "method": "tools/call",
            "params": {
                "name": "explain_rule",
                "arguments": { "rule_id": "no/such-rule" }
            }
        });
        let bad_resp = handle_mcp_request(&bad.to_string()).unwrap();
        assert_eq!(bad_resp["error"]["code"], -32602);
    }

    #[test]
    fn mcp_check_diff_accepts_config_and_exposes_maturity() {
        let rules_call = handle_mcp_request(
            r#"{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"list_rules"}}"#,
        )
        .unwrap();
        let rules: Vec<Value> =
            serde_json::from_str(rules_call["result"]["content"][0]["text"].as_str().unwrap())
                .unwrap();
        assert!(rules.iter().all(|r| matches!(
            r["maturity"].as_str(),
            Some("stable" | "beta" | "experimental")
        )));

        let explain = handle_mcp_request(
            r#"{"jsonrpc":"2.0","id":13,"method":"tools/call","params":{"name":"explain_rule","arguments":{"rule_id":"rust/added-ignore"}}}"#,
        )
        .unwrap();
        let detail: Value =
            serde_json::from_str(explain["result"]["content"][0]["text"].as_str().unwrap())
                .unwrap();
        assert_eq!(detail["maturity"], "stable");

        let bad_cfg = handle_mcp_request(
            r#"{"jsonrpc":"2.0","id":14,"method":"tools/call","params":{"name":"check_diff","arguments":{"diff":"","config":"no_such_testwash_config.toml"}}}"#,
        )
        .unwrap();
        assert_eq!(bad_cfg["error"]["code"], -32602);

        let dir = std::env::temp_dir().join(format!("testwash-mcp-cfg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("testwash.toml");
        std::fs::write(&cfg_path, "[rules]\n\"rust/added-ignore\" = \"off\"\n").unwrap();
        let diff = "diff --git a/tests/a.rs b/tests/a.rs\n--- a/tests/a.rs\n+++ b/tests/a.rs\n@@ -1,2 +1,3 @@\n+#[ignore]\n #[test]\n fn t() {}\n";
        let req = json!({
            "jsonrpc": "2.0",
            "id": 15,
            "method": "tools/call",
            "params": {
                "name": "check_diff",
                "arguments": {
                    "diff": diff,
                    "config": cfg_path.to_str().unwrap()
                }
            }
        });
        let resp = handle_mcp_request(&req.to_string()).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(resp["result"]["isError"], false);
        let parsed: Value =
            serde_json::from_str(resp["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert!(parsed["findings"].as_array().unwrap().is_empty());
    }
}

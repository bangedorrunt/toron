// governed-by: ADR-0039

//! bd-events-stock-client-wi82w: end-to-end test using the real stock client
//! library (`/Users/bangedorrunt/workspace/agy-mcp-events/src/core/`) against
//! a real `toron_mcp::serve_http` process on a spare port.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use rmcp::ClientServiceExt;
use rmcp::model::{
    CallToolRequestParams, ClientCapabilities, ClientConfig, Implementation, ProtocolVersion,
};
use rmcp::transport::streamable_http_client::{
    StreamableHttpClientTransport, StreamableHttpClientTransportConfig,
};
use serde_json::{Value, json};
use toron_core::events::principal::{FileTokenStore, Principal, Scope, mint};

struct ChildGuard(Option<Child>);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

struct DirGuard(PathBuf);

impl Drop for DirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn free_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    listener.local_addr().expect("local_addr").port()
}

fn write_deny_shim(dir: &Path, name: &str) {
    let path = dir.join(name);
    std::fs::write(&path, "#!/bin/sh\nexit 1\n").expect("write deny-shim");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&path).expect("metadata").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms).expect("chmod");
    }
}

/// Child-process entrypoint for running a real `toron_mcp::serve_http` inside
/// an isolated sandbox environment. No-op during normal test runs.
#[tokio::test]
async fn stock_client_serve_http_child() {
    let Ok(bind_addr) = std::env::var("TORON_STOCK_CLIENT_SERVE_ADDR") else {
        return;
    };
    toron_mcp::serve_http(&bind_addr, &[])
        .await
        .expect("serve_http");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_stock_client_lib_works_against_real_serve_http() {
    // A live test: it needs the stock client checkout and its node_modules.
    // TORON_STOCK_CLIENT_DIR names the checkout; without one (CI, Linux
    // boxes) the test says so and passes vacuously instead of failing on a
    // path that exists only on the operator's machine.
    let agy_core_dir = std::env::var_os("TORON_STOCK_CLIENT_DIR").map_or_else(
        || Path::new("/Users/bangedorrunt/workspace/agy-mcp-events").to_path_buf(),
        std::path::PathBuf::from,
    );
    let agy_core_dir = agy_core_dir.as_path();
    if !agy_core_dir.join("src/core/client.ts").is_file() {
        eprintln!(
            "SKIP: stock client repo missing at {} (set TORON_STOCK_CLIENT_DIR)",
            agy_core_dir.display()
        );
        return;
    }
    let esbuild_bin = agy_core_dir.join("node_modules/.bin/esbuild");
    assert!(
        esbuild_bin.is_file(),
        "esbuild missing at {}",
        esbuild_bin.display()
    );

    let root = std::env::temp_dir().join(format!("toron-stock-client-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("create sandbox root");
    let _dir_guard = DirGuard(root.clone());

    let bin_dir = root.join("bin");
    let home_dir = root.join("home");
    let xdg_data = root.join("xdg_data");
    let xdg_cfg = root.join("xdg_cfg");
    let xdg_state = root.join("xdg_state");
    let data_dir = root.join("toron_data");
    let project_dir = root.join("project_repo");
    for d in [
        &bin_dir,
        &home_dir,
        &xdg_data,
        &xdg_cfg,
        &xdg_state,
        &data_dir,
        &project_dir,
    ] {
        std::fs::create_dir_all(d).expect("mkdir sandbox");
    }
    write_deny_shim(&bin_dir, "launchctl");
    write_deny_shim(&bin_dir, "systemctl");

    let op_keys = toron_core::keys::generate();
    let op_key_path = root.join("operator_nsec");
    toron_core::keys::write_encrypted_key(
        &op_key_path,
        &op_keys,
        "test-pass",
        toron_core::keys::TEST_LOG_N,
    )
    .expect("write operator key");

    let port = free_port();
    let bind_addr = format!("127.0.0.1:{port}");
    let wake_sock = root.join("wake.sock");
    let base_path = std::env::var("PATH").unwrap_or_default();
    let sandbox_path = format!("{}:{base_path}", bin_dir.display());

    let exe = std::env::current_exe().expect("current_exe");
    let mut cmd = Command::new(exe);
    cmd.args(["--exact", "stock_client_serve_http_child", "--nocapture"])
        .env("TORON_STOCK_CLIENT_SERVE_ADDR", &bind_addr)
        .env("HOME", &home_dir)
        .env("XDG_DATA_HOME", &xdg_data)
        .env("XDG_CONFIG_HOME", &xdg_cfg)
        .env("XDG_STATE_HOME", &xdg_state)
        .env("TORON_DATA_DIR", &data_dir)
        .env("TORON_WAKE_SOCK", &wake_sock)
        .env("TORON_OPERATOR_KEY", &op_key_path)
        .env("TORON_KEY_PASSPHRASE", "test-pass")
        .env("PATH", &sandbox_path)
        .env_remove("TORON_DEMO")
        .env_remove("TORON_MCP_DATA_DIR")
        .env_remove("TORON_MCP_URL")
        .env_remove("AGENT_NAME")
        .env_remove("HC_SOCKET_PATH")
        .env_remove("REX_SERVER")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let _server = ChildGuard(Some(cmd.spawn().expect("spawn serve_http child")));

    // Wait for serve_http to listen and connect an rmcp client for setup/sending.
    let endpoint = format!("http://{bind_addr}/mcp");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    let mut mcp_client = None;
    while tokio::time::Instant::now() < deadline {
        let transport = StreamableHttpClientTransport::from_config(
            StreamableHttpClientTransportConfig::with_uri(endpoint.clone()),
        );
        let client_info = ClientConfig::new(
            ClientCapabilities::default(),
            Implementation::from_build_env(),
        );
        match client_info
            .serve_with_lifecycle(
                transport,
                rmcp::ClientLifecycleMode::Discover {
                    preferred_versions: vec![
                        ProtocolVersion::V_2026_07_28,
                        ProtocolVersion::V_2025_11_25,
                    ],
                },
            )
            .await
        {
            Ok(c) => {
                mcp_client = Some(c);
                break;
            }
            Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
        }
    }
    let mut mcp_client = mcp_client.expect("serve_http did not become ready within 15s");

    let call_args = |name: &str, args: Value| {
        CallToolRequestParams::new(name.to_string())
            .with_arguments(args.as_object().unwrap().clone())
    };
    let proj_res = mcp_client
        .call_tool(call_args(
            "ensure_project",
            json!({"human_key": project_dir.to_string_lossy()}),
        ))
        .await
        .expect("ensure_project");
    let proj_text = proj_res.content[0]
        .as_text()
        .expect("ensure_project text")
        .text
        .clone();
    let proj_json: Value = serde_json::from_str(&proj_text).expect("ensure_project json");
    let project_slug = proj_json["slug"]
        .as_str()
        .expect("project slug")
        .to_string();

    for agent in ["Sender", "PinA"] {
        let res = mcp_client
            .call_tool(call_args(
                "register_agent",
                json!({
                    "project_key": project_dir.to_string_lossy(),
                    "name": agent,
                    "program": "agy",
                    "model": "test",
                }),
            ))
            .await
            .expect("register_agent");
        assert!(!res.is_error.unwrap_or(false), "register {agent}: {res:?}");
    }

    // Mint a real pin token in the sandbox TORON_DATA_DIR.
    let token_store = FileTokenStore::at_root(&data_dir);
    let pin_token = mint(
        Principal::Pin {
            pin: "PinA".into(),
            project: project_slug.clone(),
        },
        Scope::for_pin("PinA", &project_slug),
        1_000_000,
        &token_store,
    )
    .expect("mint pin token");

    // Bundle a real driver script against agy-mcp-events/src/core/*.ts.
    let driver_ts = root.join("driver.ts");
    let driver_mjs = root.join("driver.mjs");
    let driver_src = format!(
        r#"
import assert from 'node:assert/strict';
import readline from 'node:readline';
import {{EventsClient}} from '{agy}/src/core/client.ts';
import {{EventsWire, createHttpTransport}} from '{agy}/src/core/wire.ts';
import {{EventProtocolError, EventProtocolErrorCode}} from '{agy}/src/core/protocol.ts';
import {{streamEvents}} from '{agy}/src/core/stream.ts';
import {{EventsClientError, EventsClientErrorCode}} from '{agy}/src/core/errors.ts';

const url = new URL(process.env.TEST_MCP_URL!);
const token = process.env.TEST_PIN_TOKEN!;
const project = process.env.TEST_PROJECT!;

async function verifyBadToken() {{
  const rawStream = await fetch(url, {{
    method: 'POST',
    headers: {{
      'Content-Type': 'application/json',
      'Accept': 'application/json, text/event-stream',
      'Authorization': 'Bearer invalid-stock-token',
    }},
    body: JSON.stringify({{
      jsonrpc: '2.0',
      id: 'bad-tok-1',
      method: 'events/stream',
      params: {{name: 'mail.addressed', arguments: {{project}}}},
    }}),
  }});
  assert.equal(rawStream.status, 200, `events/stream bad token must never 401, got ${{rawStream.status}}`);
  const badBody = await rawStream.json() as any;
  assert.equal(badBody.error?.code, -32602);

  const badClient = new EventsClient(
    new EventsWire(() => createHttpTransport(url, {{
      requestInit: {{headers: {{Authorization: 'Bearer invalid-stock-token'}}}},
    }})),
  );
  let err: unknown;
  try {{
    await badClient.connect();
  }} catch (e) {{
    err = e;
  }} finally {{
    await badClient.close().catch(() => {{}});
  }}
  assert.ok(err instanceof EventProtocolError, `expected EventProtocolError, got ${{String(err)}}`);
  assert.equal(err.code, EventProtocolErrorCode.InvalidParams);
}}

await verifyBadToken();

const makeClient = (opts = {{}}) => new EventsClient(
  new EventsWire(() => createHttpTransport(url, {{
    requestInit: {{headers: {{Authorization: `Bearer ${{token}}`}}}},
  }})),
  {{heartbeatMs: 1000, pollFloorMs: 100, retryMs: 200, maxRetries: 2, ...opts}},
);

const pushClient = makeClient();
const pollClient = makeClient();
await pushClient.connect();
await pollClient.connect();

const pushEvents: any[] = [];
const pollEvents: any[] = [];

const pushWatch = pushClient.watch(
  {{name: 'mail.addressed', arguments: {{project}}, mode: 'push'}},
  async obs => {{
    if (obs.type === 'event') pushEvents.push(obs.event);
  }},
);
const pollWatch = pollClient.watch(
  {{name: 'mail.addressed', arguments: {{project}}, mode: 'poll'}},
  async obs => {{
    if (obs.type === 'event') pollEvents.push(obs.event);
  }},
);

await Promise.all([pushWatch.ready, pollWatch.ready]);
process.stdout.write('WATCHES_READY\n');

const rl = readline.createInterface({{input: process.stdin}});
const nextLine = () => new Promise<string>(resolve => rl.once('line', resolve));

const cmd1 = await nextLine();
assert.equal(cmd1.trim(), 'SEND_DONE');

const waitDeadline = Date.now() + 8000;
while ((pushEvents.length === 0 || pollEvents.length === 0) && Date.now() < waitDeadline) {{
  await new Promise(r => setTimeout(r, 50));
}}
assert.ok(pushEvents.length >= 1, 'push watch must receive mail.addressed');
assert.ok(pollEvents.length >= 1, 'poll watch must receive mail.addressed');
assert.equal(pushEvents[0].name, 'mail.addressed');
assert.equal(pushEvents[0].data.project, project);
assert.equal(pollEvents[0].name, 'mail.addressed');
assert.equal(pollEvents[0].data.project, project);

// Wait past heartbeatMs * 2 (2000ms): stream.ts aborts if heartbeat lacks {{cursor}}.
await new Promise(r => setTimeout(r, 2300));
assert.equal(pushWatch.status, 'active', 'push watch must stay active across heartbeats');
process.stdout.write('EVENTS_AND_HEARTBEAT_OK\n');

// Verify notifications/events/terminated parses error{{code,message}} cleanly via streamEvents.
const termWire = new EventsWire(() => createHttpTransport(url, {{
  requestInit: {{headers: {{Authorization: `Bearer ${{token}}`}}}},
}}));
await termWire.connect();
let termErr: unknown;
try {{
  await streamEvents(
    termWire,
    {{name: 'mail.addressed', arguments: {{project, importance: 'urgent'}}, cursor: '0', heartbeatMs: 1000}},
    AbortSignal.timeout(8000),
    1000,
    {{
      active: async () => {{
        process.stdout.write('TERM_SUB_ACTIVE\n');
      }},
      event: async () => {{}},
      heartbeat: async () => {{}},
      sourceError: async () => {{}},
    }},
  );
}} catch (e) {{
  termErr = e;
}}
assert.ok(termErr instanceof EventsClientError, `expected EventsClientError, got ${{String(termErr)}}`);
assert.equal(termErr.code, EventsClientErrorCode.SubscriptionTerminated);
assert.ok(termErr.cause instanceof EventProtocolError, 'terminated must carry EventProtocolError cause');
assert.equal(termErr.cause.code, EventProtocolErrorCode.NotFound);

await Promise.all([pushClient.close(), pollClient.close(), termWire.close()]);
rl.close();
process.stdout.write('ALL_STOCK_CLIENT_OK\n');
"#,
        agy = agy_core_dir.display()
    );
    std::fs::write(&driver_ts, driver_src).expect("write driver.ts");

    let build = Command::new(&esbuild_bin)
        .arg(&driver_ts)
        .arg("--bundle")
        .arg("--platform=node")
        .arg("--format=esm")
        .arg("--target=node22")
        .arg(format!("--outfile={}", driver_mjs.display()))
        .arg("--banner:js=import {createRequire as __createRequire} from 'node:module'; const require = __createRequire(import.meta.url);")
        .env("NODE_PATH", agy_core_dir.join("node_modules"))
        .output()
        .expect("run esbuild");
    assert!(
        build.status.success(),
        "esbuild failed: {}",
        String::from_utf8_lossy(&build.stderr)
    );

    let mut node_child = Command::new("node")
        .arg(&driver_mjs)
        .env("TEST_MCP_URL", &endpoint)
        .env("TEST_PIN_TOKEN", &pin_token)
        .env("TEST_PROJECT", &project_slug)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn node driver");
    let mut node_stdin = node_child.stdin.take().expect("node stdin");
    let node_stdout = node_child.stdout.take().expect("node stdout");
    let node_stderr = node_child.stderr.take().expect("node stderr");
    let stderr_handle = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = std::io::Read::read_to_string(&mut BufReader::new(node_stderr), &mut s);
        s
    });
    let mut reader = BufReader::new(node_stdout);
    let read_line_or_eof = |reader: &mut BufReader<std::process::ChildStdout>| -> Option<String> {
        let mut line = String::new();
        let n = reader.read_line(&mut line).expect("read node stdout");
        if n == 0 { None } else { Some(line) }
    };

    macro_rules! read_node_line {
        ($reader:expr, $secs:expr, $label:expr) => {{
            let mut r = $reader;
            let (next_r, maybe_line) = tokio::time::timeout(
                Duration::from_secs($secs),
                tokio::task::spawn_blocking(move || {
                    let line = read_line_or_eof(&mut r);
                    (r, line)
                }),
            )
            .await
            .expect($label)
            .expect("join");
            let Some(line) = maybe_line else {
                let status = node_child.wait().expect("wait node");
                let stderr = stderr_handle.join().expect("stderr join");
                panic!("node driver closed stdout unexpectedly ({status}) while waiting for {}:\n{stderr}", $label);
            };
            (next_r, line)
        }};
    }

    let (next_reader, line1) = read_node_line!(reader, 15, "WATCHES_READY");
    reader = next_reader;
    assert_eq!(line1.trim(), "WATCHES_READY");

    // Give serve_http's background bus subscription a brief beat, then send real mail.
    let send_res = mcp_client
        .call_tool(call_args(
            "send_message",
            json!({
                "project_key": project_dir.to_string_lossy(),
                "sender_name": "Sender",
                "to": ["PinA"],
                "subject": "wire test",
                "body_md": "secret body",
            }),
        ))
        .await
        .expect("send_message");
    assert!(
        !send_res.is_error.unwrap_or(false),
        "send_message failed: {send_res:?}"
    );
    writeln!(node_stdin, "SEND_DONE").expect("write SEND_DONE");
    node_stdin.flush().expect("flush");

    let (next_reader, line2) = read_node_line!(reader, 15, "EVENTS_AND_HEARTBEAT_OK");
    reader = next_reader;
    assert_eq!(line2.trim(), "EVENTS_AND_HEARTBEAT_OK");

    let (next_reader, line3) = read_node_line!(reader, 10, "TERM_SUB_ACTIVE");
    reader = next_reader;
    assert_eq!(line3.trim(), "TERM_SUB_ACTIVE");

    // Terminate the dedicated urgent subscription in the sandbox SQLite store.
    use toron_core::events::store::SubscriptionStore as _;
    let pool = toron_core::index::schema::connect(data_dir.join("index.sqlite").to_str().unwrap())
        .await
        .expect("connect sqlite");
    let sub_store = toron_core::events::store::SqliteSubscriptionStore::new(pool);
    let urgent_sub = sub_store
        .list_active()
        .await
        .expect("list_active")
        .into_iter()
        .find(|s| s.args.get("importance").and_then(Value::as_str) == Some("urgent"))
        .expect("urgent subscription");
    sub_store
        .terminate(&urgent_sub.id)
        .await
        .expect("terminate subscription");

    let (_next_reader, line4) = read_node_line!(reader, 10, "ALL_STOCK_CLIENT_OK");
    assert_eq!(line4.trim(), "ALL_STOCK_CLIENT_OK");

    let status = node_child.wait().expect("wait node");
    let stderr = stderr_handle.join().expect("stderr join");
    assert!(status.success(), "node driver failed ({status}): {stderr}");
    let _ = mcp_client.close().await;
}

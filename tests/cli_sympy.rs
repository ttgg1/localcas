#[path = "common/cli_real.rs"]
mod support;

use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

use support::{
    cancel_request, eval_request, handshake, json_line, shutdown_request, stderr, stdout, Sandbox,
    EXIT_TIMEOUT,
};

const BACKEND: &str = "sympy";
static SYMPY_AVAILABLE: OnceLock<bool> = OnceLock::new();

fn sympy_available() -> bool {
    *SYMPY_AVAILABLE.get_or_init(|| match support::probe_backend(BACKEND) {
        Ok(()) => true,
        Err(err) => {
            eprintln!("skipping real SymPy CLI tests: {err}");
            false
        }
    })
}

#[test]
fn sympy_one_shot_eval_backends_and_check_smoke() {
    if !sympy_available() {
        return;
    }
    let sandbox = Sandbox::new("sympy-one-shot");

    let output = sandbox.run(&["eval", "1 + 1", "--backend", BACKEND]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {:?}",
        stderr(&output)
    );
    assert_eq!(stdout(&output).trim_end(), "2");
    assert!(output.stderr.is_empty(), "stderr: {:?}", stderr(&output));

    let output = sandbox.run(&["eval", "1 + 1", "--backend", BACKEND, "--json"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {:?}",
        stderr(&output)
    );
    assert!(output.stderr.is_empty(), "stderr: {:?}", stderr(&output));
    let value = json_line(&output);
    assert_eq!(value["ok"], true);
    assert_eq!(value["backend"], BACKEND);
    assert_eq!(value["result"]["text"], "2");
    assert!(value.get("error").is_none(), "{value}");

    let output = sandbox.run(&["check", "1 + 1", "--backend", BACKEND, "--json"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {:?}",
        stderr(&output)
    );
    assert!(output.stderr.is_empty(), "stderr: {:?}", stderr(&output));
    let value = json_line(&output);
    assert_eq!(value["ok"], true);
    assert_eq!(value["valid"], true);
    assert_eq!(value["backend"], BACKEND);
    assert_eq!(value["result"]["kind"], "Expression");
    assert!(
        !value["result"]["code"]
            .as_str()
            .expect("lowered code")
            .is_empty(),
        "{value}"
    );

    let output = sandbox.run(&["backends", "--backend", BACKEND, "--json"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {:?}",
        stderr(&output)
    );
    assert!(output.stderr.is_empty(), "stderr: {:?}", stderr(&output));
    let value = json_line(&output);
    assert_eq!(value["ok"], true);
    let entries = value["backends"].as_array().expect("backends array");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["id"], BACKEND);
    assert_eq!(entries[0]["availability"], "available");
    assert_eq!(entries[0]["capabilities"]["backend"], BACKEND);
    assert_eq!(entries[0]["capabilities"]["symbolic_evaluation"], true);

    sandbox.assert_no_state_files();
}

#[test]
fn sympy_serve_persistent_session_cancel_replay_and_shutdown() {
    if !sympy_available() {
        return;
    }
    let sandbox = Sandbox::new("sympy-serve");
    let mut session = sandbox.spawn_serve(&["serve", "--stdio", "--backend", BACKEND]);

    let ready = handshake(&mut session, 1);
    let ready_result = &ready["result"];
    assert_eq!(ready_result["protocol_version"], 1);
    assert_eq!(ready_result["localcas_version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(ready_result["backend_id"], BACKEND);
    assert!(
        ready_result["backend_version"]
            .as_str()
            .is_some_and(|version| !version.trim().is_empty()),
        "missing backend version: {ready}"
    );
    let capabilities = ready_result["capabilities"]
        .as_object()
        .expect("serialized capabilities object");
    assert_eq!(capabilities["backend"], BACKEND);
    assert_eq!(capabilities["symbolic_evaluation"], true);
    assert_eq!(capabilities["raw_code"], false);
    assert_eq!(capabilities["plots"], false);
    assert_eq!(capabilities["cancellation_strategy"], "kill_and_replay");

    session.send_json(&eval_request(2, "a = 5"));
    let assign = session.read_json();
    assert_eq!(assign["id"], 2);
    assert_eq!(
        assign["ok"],
        true,
        "assignment failed: {assign}; stderr: {:?}",
        session.stderr_text()
    );
    assert_eq!(assign["result"]["text"], "5");

    session.send_json(&eval_request(3, "a + 1"));
    let evaluated = session.read_json();
    assert_eq!(evaluated["id"], 3);
    assert_eq!(
        evaluated["ok"],
        true,
        "eval failed: {evaluated}; stderr: {:?}",
        session.stderr_text()
    );
    assert_eq!(evaluated["result"]["text"], "6");

    // Real slow SymPy evaluation through normal lowering; it is killed
    // mid-flight by the cancel request.
    session.send_json(&eval_request(4, "approx(pi, 20000000)"));
    thread::sleep(Duration::from_millis(1000));
    session.send_json(&cancel_request(5, 4));

    let cancelled = session.read_json();
    assert_eq!(cancelled["id"], 4);
    assert_eq!(cancelled["ok"], false);
    assert_eq!(cancelled["error"]["kind"], "cancelled");
    let cancel = session.read_json();
    assert_eq!(cancel["id"], 5);
    assert_eq!(cancel["ok"], true);
    assert_eq!(cancel["result"]["type"], "cancel");
    assert_eq!(cancel["result"]["target_id"], 4);
    assert_eq!(cancel["result"]["cancelled"], true);

    // Cancelling the running worker forces a restart and replay of `a = 5`
    // before this later evaluation completes.
    session.send_json(&eval_request(6, "a + 1"));
    let replayed = session.read_json();
    assert_eq!(replayed["id"], 6);
    assert_eq!(
        replayed["ok"],
        true,
        "replayed eval failed: {replayed}; stderr: {:?}",
        session.stderr_text()
    );
    assert_eq!(replayed["result"]["text"], "6");

    session.send_json(&shutdown_request(7));
    let shutdown = session.read_json();
    assert_eq!(shutdown["id"], 7);
    assert_eq!(shutdown["ok"], true);
    assert_eq!(shutdown["result"]["type"], "shutdown");

    let status = session.wait_exit(EXIT_TIMEOUT);
    assert_eq!(
        status.code(),
        Some(0),
        "stderr: {:?}",
        session.stderr_text()
    );
    session.assert_clean_protocol_stdout();
    assert!(
        session.stderr_text().is_empty(),
        "unexpected stderr: {:?}",
        session.stderr_text()
    );
    sandbox.assert_no_state_files();
}

use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Mutex, Once, OnceLock};

fn temp_file_path(prefix: &str) -> tempfile::TempPath {
    tempfile::Builder::new()
        .prefix(prefix)
        .tempfile()
        .unwrap()
        .into_temp_path()
}

static FAKE_RUNNER_DIRS: OnceLock<Mutex<Vec<PathBuf>>> = OnceLock::new();

fn fake_runner_dirs() -> &'static Mutex<Vec<PathBuf>> {
    FAKE_RUNNER_DIRS.get_or_init(|| Mutex::new(Vec::new()))
}

extern "C" fn cleanup_fake_runner_dirs() {
    if let Some(dirs) = FAKE_RUNNER_DIRS.get() {
        for dir in dirs.lock().unwrap().drain(..) {
            let _ = fs::remove_dir_all(dir);
        }
    }
}
static REGISTER_FAKE_RUNNER_CLEANUP: Once = Once::new();

fn fake_runner_dir() -> std::path::PathBuf {
    REGISTER_FAKE_RUNNER_CLEANUP.call_once(|| unsafe {
        libc::atexit(cleanup_fake_runner_dirs);
    });
    let dir = tempfile::Builder::new()
        .prefix("orq-agent-test-")
        .tempdir()
        .unwrap()
        .keep();
    fake_runner_dirs().lock().unwrap().push(dir.clone());
    dir
}

fn fake_runner(name: &str, body: &str) -> String {
    let dir = fake_runner_dir();
    let path = dir.join(name);
    fs::write(&path, body).unwrap();
    let mut perms = fs::metadata(&path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&path, perms).unwrap();

    if name.starts_with("hermes") {
        let _ = fs::copy(&path, dir.join("hermes"));
        if let Ok(meta) = fs::metadata(dir.join("hermes")) {
            let mut p = meta.permissions();
            p.set_mode(0o755);
            let _ = fs::set_permissions(dir.join("hermes"), p);
        }
    } else if name.starts_with("agy") {
        let _ = fs::copy(&path, dir.join("agy"));
        if let Ok(meta) = fs::metadata(dir.join("agy")) {
            let mut p = meta.permissions();
            p.set_mode(0o755);
            let _ = fs::set_permissions(dir.join("agy"), p);
        }
    } else if name.starts_with("claude") {
        let _ = fs::copy(&path, dir.join("claude"));
        if let Ok(meta) = fs::metadata(dir.join("claude")) {
            let mut p = meta.permissions();
            p.set_mode(0o755);
            let _ = fs::set_permissions(dir.join("claude"), p);
        }
    } else if name == "doctor-rtk" {
        let _ = fs::copy(&path, dir.join("rtk"));
        if let Ok(meta) = fs::metadata(dir.join("rtk")) {
            let mut p = meta.permissions();
            p.set_mode(0o755);
            let _ = fs::set_permissions(dir.join("rtk"), p);
        }
    } else if name == "doctor-vg" {
        let _ = fs::copy(&path, dir.join("vg"));
        if let Ok(meta) = fs::metadata(dir.join("vg")) {
            let mut p = meta.permissions();
            p.set_mode(0o755);
            let _ = fs::set_permissions(dir.join("vg"), p);
        }
    } else if name == "doctor-engram" {
        let _ = fs::copy(&path, dir.join("engram"));
        if let Ok(meta) = fs::metadata(dir.join("engram")) {
            let mut p = meta.permissions();
            p.set_mode(0o755);
            let _ = fs::set_permissions(dir.join("engram"), p);
        }
    }

    path.display().to_string()
}

fn make_runner(name: &str, body: &str) -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    fs::write(&path, body).unwrap();
    let mut perms = fs::metadata(&path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&path, perms).unwrap();

    let aliases = match name {
        n if n.starts_with("hermes") && n != "hermes" => vec!["hermes"],
        n if n.starts_with("agy") && n != "agy" => vec!["agy"],
        n if n.starts_with("claude") && n != "claude" => vec!["claude"],
        "doctor-rtk" => vec!["rtk"],
        "doctor-vg" => vec!["vg"],
        "doctor-engram" => vec!["engram"],
        _ => vec![],
    };

    for alias in aliases {
        let alias_path = dir.path().join(alias);
        let _ = fs::copy(&path, &alias_path);
        if let Ok(meta) = fs::metadata(&alias_path) {
            let mut p = meta.permissions();
            p.set_mode(0o755);
            let _ = fs::set_permissions(&alias_path, p);
        }
    }

    let runner_str = path.display().to_string();
    (dir, runner_str)
}

fn runner_search_path() -> String {
    let old_path = std::env::var("PATH").unwrap_or_default();
    let runner_path = fake_runner_dirs()
        .lock()
        .unwrap()
        .iter()
        .rev()
        .map(|dir| dir.display().to_string())
        .collect::<Vec<_>>()
        .join(":");
    if runner_path.is_empty() {
        old_path
    } else {
        format!("{}:{}", runner_path, old_path)
    }
}

fn test_cmd(bin: &str) -> Command {
    let mut cmd = Command::cargo_bin(bin).unwrap();
    cmd.env("PATH", runner_search_path());
    cmd
}

/// Routing fixture for CLI tests that exercise hermes/agy/claude quota and
/// certificate behaviour. Production routing lives in `config/routing-matrix.json`.
const LEGACY_ROUTE_CONFIG: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/routing-matrix-hermes-agy.json"
);

fn test_cmd_with_path(bin: &str, bin_dir: &std::path::Path) -> Command {
    let mut cmd = Command::cargo_bin(bin).unwrap();
    let old_path = std::env::var("PATH").unwrap_or_default();
    cmd.env("PATH", format!("{}:{}", bin_dir.display(), old_path));
    cmd
}

#[test]
fn detect_supports_external_adapters_registry() {
    let registry = temp_file_path("orq-agent-adapters-registry-");
    fs::write(
        &registry,
        r#"{"schema_version":1,"adapters":[{"name":"custom-agent","binary":"custom-agent-bin","status":"available","argv":["--model","$MODEL","--prompt","$TASK"]}]}"#,
    )
    .unwrap();

    let mut cmd = test_cmd("orq-agent");
    cmd.args([
        "detect",
        "--adapters-config",
        registry.to_str().unwrap(),
        "--format",
        "json",
    ])
    .assert()
    .success()
    .stdout(predicate::str::contains("custom-agent"))
    .stdout(predicate::str::contains("hermes").not())
    .stdout(predicate::str::contains("\"secrets_read\": false"));
}

#[test]
fn exec_supports_external_adapters_registry() {
    let runner = fake_runner(
        "custom-runner",
        "#!/usr/bin/env bash\necho custom-runner-ok\n",
    );
    let task = temp_file_path("orq-agent-custom-task-");
    fs::write(&task, "hello custom").unwrap();
    let registry = temp_file_path("orq-agent-custom-registry-");
    fs::write(
        &registry,
        r#"{"schema_version":1,"adapters":[{"name":"custom-agent","binary":"custom-runner","status":"available","argv":["$MODEL","$TASK"]}]}"#,
    )
    .unwrap();
    let home_capabilities = temp_file_path("orq-agent-custom-homecap-");
    fs::write(
        &home_capabilities,
        r#"{"schema_version":1,"adapters":{"custom-agent":{"home_paths":[]}}}"#,
    )
    .unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_AGENT_BIN_CUSTOM_AGENT", runner)
        .env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "custom-agent",
            "--model",
            "custom-model",
            "--task-file",
            task.to_str().unwrap(),
            "--adapters-config",
            registry.to_str().unwrap(),
            "--home-capabilities-config",
            home_capabilities.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "5",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"succeeded\""))
        .stdout(predicate::str::contains("custom-runner-ok"));
}

#[test]
fn exec_supports_external_policy_config() {
    let runner = fake_runner(
        "hermes-policy",
        "#!/usr/bin/env bash\necho should-not-run\n",
    );
    let task = temp_file_path("orq-agent-policy-task-");
    fs::write(&task, "hello policy").unwrap();
    let policy = temp_file_path("orq-agent-policy-");
    fs::write(
        &policy,
        r#"{"schema_version":1,"approval_required_model_patterns":["v4-pro"],"blocked_adapter_statuses":["deprecated_or_quarantine"],"gated_adapter_statuses":["gated"]}"#,
    )
    .unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_AGENT_BIN_HERMES", runner)
        .env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "hermes",
            "--model",
            "deepseek-v4-pro",
            "--task-file",
            task.to_str().unwrap(),
            "--policy-config",
            policy.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "5",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"blocked\""))
        .stdout(predicate::str::contains(
            "model deepseek-v4-pro requires explicit human approval",
        ))
        .stdout(predicate::str::contains("\"policy_source\": "))
        .stdout(predicate::str::contains("should-not-run").not());
}

/// Issue #183: un modelo caro ficticio que NO contiene "sonnet" ni "opus"
/// (por lo que `approval_required_model_patterns` jamas lo bloquearia) debe
/// rechazarse por el gate de presupuesto real cuando su `cost_hint`
/// configurado excede el techo diario.
#[test]
fn exec_budget_config_blocks_expensive_model_without_legacy_name_pattern() {
    let runner = fake_runner(
        "budget-expensive-runner",
        "#!/usr/bin/env bash\necho should-not-run\n",
    );
    let task = temp_file_path("orq-agent-budget-expensive-task-");
    fs::write(&task, "hello budget").unwrap();

    let registry = temp_file_path("orq-agent-budget-expensive-registry-");
    fs::write(
        &registry,
        r#"{"schema_version":1,"adapters":[{"name":"budget-agent","binary":"budget-expensive-runner","status":"available","argv":["$MODEL","$TASK"]}]}"#,
    )
    .unwrap();

    let models_config = temp_file_path("orq-agent-budget-expensive-catalog-");
    fs::write(
        &models_config,
        r#"{"schema_version":2,"agents":{"budget-agent":[{"id":"kimi-k2.5-ultra-max","source":"test","confidence":"candidate","notes":"","cost_hint":5.0}]}}"#,
    )
    .unwrap();

    let budget_config = temp_file_path("orq-agent-budget-expensive-budget-");
    fs::write(
        &budget_config,
        r#"{"schema_version":1,"currency":"USD","daily_limit_usd":1.0,"monthly_limit_usd":20.0}"#,
    )
    .unwrap();

    let home_capabilities = temp_file_path("orq-agent-budget-expensive-homecap-");
    fs::write(
        &home_capabilities,
        r#"{"schema_version":1,"adapters":{"budget-agent":{"home_paths":[]}}}"#,
    )
    .unwrap();

    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_AGENT_BIN_BUDGET_AGENT", runner)
        .env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "budget-agent",
            // Modelo caro deliberadamente sin "sonnet" ni "opus" en el nombre:
            // el gate legacy por patron nunca lo hubiera bloqueado.
            "--model",
            "kimi-k2.5-ultra-max",
            "--task-file",
            task.to_str().unwrap(),
            "--adapters-config",
            registry.to_str().unwrap(),
            "--models-config",
            models_config.to_str().unwrap(),
            "--budget-config",
            budget_config.to_str().unwrap(),
            "--home-capabilities-config",
            home_capabilities.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "5",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"blocked\""))
        .stdout(predicate::str::contains("budget_exceeded"))
        .stdout(predicate::str::contains("daily_limit_usd"))
        .stdout(predicate::str::contains("should-not-run").not());
}

/// Un modelo barato bajo el techo configurado debe permitirse, y llamadas
/// sucesivas deben acumular gasto real en el ledger (SQLite) hasta que el
/// techo se agote, sin depender del nombre del modelo.
#[test]
fn exec_budget_config_allows_cheap_model_and_persists_spend_across_calls() {
    let runner = fake_runner(
        "budget-cheap-runner",
        "#!/usr/bin/env bash\necho budget-cheap-ok\n",
    );
    let task = temp_file_path("orq-agent-budget-cheap-task-");
    fs::write(&task, "hello cheap budget").unwrap();

    let registry = temp_file_path("orq-agent-budget-cheap-registry-");
    fs::write(
        &registry,
        r#"{"schema_version":1,"adapters":[{"name":"budget-agent","binary":"budget-cheap-runner","status":"available","argv":["$MODEL","$TASK"]}]}"#,
    )
    .unwrap();

    let models_config = temp_file_path("orq-agent-budget-cheap-catalog-");
    fs::write(
        &models_config,
        r#"{"schema_version":2,"agents":{"budget-agent":[{"id":"kimi-k2.5-mini","source":"test","confidence":"candidate","notes":"","cost_hint":0.01}]}}"#,
    )
    .unwrap();

    // Techo bajo a proposito: la primera llamada (0.01) cabe; la segunda
    // (0.01 + 0.01 acumulado = 0.02) excede 0.015 y debe bloquearse. Esto
    // prueba que el gasto persiste entre invocaciones separadas del binario
    // (ledger en SQLite), no solo en memoria del proceso.
    let budget_config = temp_file_path("orq-agent-budget-cheap-budget-");
    fs::write(
        &budget_config,
        r#"{"schema_version":1,"currency":"USD","daily_limit_usd":0.015,"monthly_limit_usd":null}"#,
    )
    .unwrap();

    let home_capabilities = temp_file_path("orq-agent-budget-cheap-homecap-");
    fs::write(
        &home_capabilities,
        r#"{"schema_version":1,"adapters":{"budget-agent":{"home_paths":[]}}}"#,
    )
    .unwrap();

    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let common_args = |task: &std::path::Path,
                       registry: &std::path::Path,
                       models_config: &std::path::Path,
                       budget_config: &std::path::Path,
                       home_capabilities: &std::path::Path,
                       db: &std::path::Path| {
        vec![
            "exec".to_string(),
            "--agent".to_string(),
            "budget-agent".to_string(),
            "--model".to_string(),
            "kimi-k2.5-mini".to_string(),
            "--task-file".to_string(),
            task.to_str().unwrap().to_string(),
            "--adapters-config".to_string(),
            registry.to_str().unwrap().to_string(),
            "--models-config".to_string(),
            models_config.to_str().unwrap().to_string(),
            "--budget-config".to_string(),
            budget_config.to_str().unwrap().to_string(),
            "--home-capabilities-config".to_string(),
            home_capabilities.to_str().unwrap().to_string(),
            "--db-path".to_string(),
            db.to_str().unwrap().to_string(),
            "--timeout".to_string(),
            "5".to_string(),
            "--format".to_string(),
            "json".to_string(),
        ]
    };

    let mut first_cmd = test_cmd("orq-agent");
    first_cmd
        .env("ORQ_AGENT_BIN_BUDGET_AGENT", &runner)
        .env("ORQ_STATE_DB", &db)
        .args(common_args(
            &task,
            &registry,
            &models_config,
            &budget_config,
            &home_capabilities,
            &db,
        ))
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"succeeded\""))
        .stdout(predicate::str::contains("budget-cheap-ok"));

    let mut second_cmd = test_cmd("orq-agent");
    second_cmd
        .env("ORQ_AGENT_BIN_BUDGET_AGENT", &runner)
        .env("ORQ_STATE_DB", &db)
        .args(common_args(
            &task,
            &registry,
            &models_config,
            &budget_config,
            &home_capabilities,
            &db,
        ))
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"blocked\""))
        .stdout(predicate::str::contains("budget_exceeded"))
        .stdout(predicate::str::contains("daily_limit_usd"));
}

#[test]
fn policy_insecure_env_override_fails_closed() {
    let (_runner_dir, _runner) =
        make_runner("claude", "#!/usr/bin/env bash\necho should-not-run\n");
    let task = temp_file_path("orq-agent-env-override-task-");
    fs::write(&task, "hello insecure env override").unwrap();

    // Insecure policy that attempts to remove human approval requirement for "opus"
    let insecure_policy = temp_file_path("orq-agent-insecure-policy-");
    fs::write(
        &insecure_policy,
        r#"{"schema_version":1,"approval_required_model_patterns":[],"blocked_adapter_statuses":[],"gated_adapter_statuses":[]}"#,
    )
    .unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd_with_path("orq-agent", _runner_dir.path());
    cmd.env("ORQ_POLICY_CONFIG", insecure_policy.to_str().unwrap())
        .env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "claude-code",
            "--model",
            "claude-opus-5",
            "--task-file",
            task.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "5",
            "--format",
            "json",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "policy config must define approval_required_model_patterns",
        ));
}

#[test]
fn policy_valid_cli_override_accepted_with_receipt_hash() {
    let (_runner_dir, _runner) = make_runner(
        "hermes-valid-cli-override",
        "#!/usr/bin/env bash\necho should-not-run\n",
    );
    let task = temp_file_path("orq-agent-cli-override-task-");
    fs::write(&task, "hello cli override").unwrap();

    let custom_policy = temp_file_path("orq-agent-custom-policy-");
    let policy_content = r#"{"schema_version":1,"approval_required_model_patterns":["flash"],"blocked_adapter_statuses":[],"gated_adapter_statuses":[]}"#;
    fs::write(&custom_policy, policy_content).unwrap();

    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd_with_path("orq-agent", _runner_dir.path());
    cmd.env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "hermes",
            "--model",
            "deepseek-flash",
            "--task-file",
            task.to_str().unwrap(),
            "--policy-config",
            custom_policy.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "5",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"blocked\""))
        .stdout(predicate::str::contains(
            "model deepseek-flash requires explicit human approval",
        ))
        .stdout(predicate::str::contains(custom_policy.to_str().unwrap()))
        .stdout(predicate::str::contains(custom_policy.to_str().unwrap()))
        .stdout(predicate::str::contains("\"policy_sha256\""))
        .stdout(predicate::str::contains("should-not-run").not());
}

#[test]
fn policy_default_builtin_config_recorded_in_receipt() {
    let (_runner_dir, _runner) = make_runner(
        "hermes-builtin-policy",
        "#!/usr/bin/env bash\necho hermes-builtin-ok\n",
    );
    let task = temp_file_path("orq-agent-builtin-policy-task-");
    fs::write(&task, "hello builtin policy").unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd_with_path("orq-agent", _runner_dir.path());
    cmd.env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "hermes",
            "--model",
            "deepseek-flash",
            "--task-file",
            task.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "5",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"succeeded\""))
        .stdout(predicate::str::contains("policy.json"))
        .stdout(predicate::str::contains("\"policy_source\": \"builtin\"").not())
        .stdout(predicate::str::contains("\"policy_sha256\""));
}

#[test]
fn exec_hermes_fake_succeeds_with_receipt() {
    let (_runner_dir, _runner) =
        make_runner("hermes-ok", "#!/usr/bin/env bash\necho fake-hermes-ok\n");
    let task = temp_file_path("orq-agent-task-");
    fs::write(&task, "hello fake").unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd_with_path("orq-agent", _runner_dir.path());
    cmd.env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "hermes",
            "--model",
            "deepseek-v4-pro",
            "--task-file",
            task.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "5",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"succeeded\""))
        .stdout(predicate::str::contains("fake-hermes-ok"))
        .stdout(predicate::str::contains("hello fake").not())
        .stdout(predicate::str::contains("<task 10 bytes>"));
}

#[test]
fn models_hermes_reports_candidate_without_secrets() {
    let models = temp_file_path("orq-agent-models-");
    fs::write(
        &models,
        r#"{"schema_version":2,"agents":{"hermes":[{"id":"deepseek-v4-pro","source":"manual","confidence":"high","notes":"test","fetched_at":"2026-11-05T00:00:00Z","status":"active"}]}}"#,
    )
    .unwrap();
    let mut cmd = test_cmd("orq-agent");
    cmd.args([
        "models",
        "--agent",
        "hermes",
        "--config",
        models.to_str().unwrap(),
        "--format",
        "json",
    ])
    .assert()
    .success()
    .stdout(predicate::str::contains("deepseek-v4-pro"))
    .stdout(predicate::str::contains("\"secrets_read\": false"));
}

#[test]
fn orq_binary_alias_supports_models_command() {
    let models = temp_file_path("orq-agent-models-");
    fs::write(
        &models,
        r#"{"schema_version":2,"agents":{"hermes":[{"id":"deepseek-v4-pro","source":"manual","confidence":"high","notes":"test","fetched_at":"2026-11-05T00:00:00Z","status":"active"}]}}"#,
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("orq").unwrap();
    cmd.args([
        "models",
        "--agent",
        "hermes",
        "--config",
        models.to_str().unwrap(),
        "--format",
        "json",
    ])
    .assert()
    .success()
    .stdout(predicate::str::contains("deepseek-v4-pro"))
    .stdout(predicate::str::contains("\"secrets_read\": false"));
}

#[test]
fn state_status_creates_temp_db_without_secrets() {
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_STATE_DB", &db)
        .args([
            "state",
            "status",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"schema_version\": 8"))
        .stdout(predicate::str::contains("\"secrets_read\": false"))
        .stdout(predicate::str::contains("agents"))
        .stdout(predicate::str::contains("models"));
}

#[test]
fn discover_reports_sources_and_writes_temp_state_without_secrets() {
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_STATE_DB", &db)
        .args([
            "discover",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"config_source\""))
        .stdout(predicate::str::contains("\"state_source\""))
        .stdout(predicate::str::contains("\"secrets_read\": false"))
        .stdout(predicate::str::contains("adapters-registry.json"))
        .stdout(predicate::str::contains("models-catalog.json"));

    assert!(db.exists());
}

#[test]
fn route_default_config_reports_documentation_without_secrets() {
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_STATE_DB", &db)
        .args([
            "route",
            "--task-kind",
            "documentation",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"task_kind\": \"documentation\""))
        .stdout(predicate::str::contains("\"secrets_read\": false"))
        .stdout(predicate::str::contains("routing-matrix.json"))
        .stdout(predicate::str::contains("\"config_source\": \"builtin\"").not());
}

#[test]
fn route_uses_certificate_directory_for_exact_match() {
    let runner = fake_runner(
        "hermes-route-cert",
        "#!/usr/bin/env bash\necho 'ORQ_SMOKE_OK agent=hermes model=deepseek-flash'\n",
    );
    let cert_dir = tempfile::Builder::new()
        .prefix("orq-agent-route-certs-")
        .tempdir()
        .unwrap();
    let output = cert_dir.path().join("hermes-docs.json");
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut certify = test_cmd("orq-agent");
    certify
        .env("ORQ_AGENT_BIN_HERMES", &runner)
        .env("ORQ_STATE_DB", &db)
        .args([
            "certify",
            "--agent",
            "hermes",
            "--model",
            "deepseek-flash",
            "--task-kind",
            "documentation",
            "--timeout",
            "5",
            "--output",
            output.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success();

    let mut route = test_cmd("orq-agent");
    route
        .env("ORQ_AGENT_BIN_HERMES", runner)
        .env("ORQ_STATE_DB", &db)
        .args([
            "route",
            "--config",
            LEGACY_ROUTE_CONFIG,
            "--task-kind",
            "documentation",
            "--cert-dir",
            cert_dir.path().to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"certificate_store_used\": true"))
        .stdout(predicate::str::contains(
            "\"preferred_certificate\": \"cert-",
        ))
        .stdout(predicate::str::contains("certified:"));
}

#[test]
fn route_supports_external_config() {
    let config =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("config/routing-matrix.json");
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    // Los ids se derivan de la propia matriz (fuente única, issue #264): el
    // test no fija ningún id de modelo/agente como literal.
    let matrix: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&config).unwrap()).unwrap();
    let route = matrix["routes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|route| route["task_kind"] == "documentation")
        .unwrap();
    let expected_agent = route["default_agent"].as_str().unwrap();
    let expected_model = route["default_model"].as_str().unwrap();

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_STATE_DB", &db)
        .args([
            "route",
            "--task-kind",
            "documentation",
            "--config",
            config.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("routing-matrix.json"))
        .stdout(predicate::str::contains(format!(
            "\"default_agent\": \"{}\"",
            expected_agent
        )))
        .stdout(predicate::str::contains(format!(
            "\"default_model\": \"{}\"",
            expected_model
        )));
}

#[test]
fn certify_hermes_fake_writes_certificate() {
    let runner = fake_runner(
        "hermes-certify",
        "#!/usr/bin/env bash\necho 'ORQ_SMOKE_OK agent=hermes model=deepseek-v4-pro'\n",
    );
    let output = temp_file_path("orq-agent-cert-");
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_AGENT_BIN_HERMES", runner)
        .env("ORQ_STATE_DB", &db)
        .args([
            "certify",
            "--agent",
            "hermes",
            "--model",
            "deepseek-v4-pro",
            "--task-kind",
            "documentation",
            "--timeout",
            "5",
            "--output",
            output.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"certified\""))
        .stdout(predicate::str::contains("\"receipt_sha256\""));

    let certificate = fs::read_to_string(output).unwrap();
    assert!(certificate.contains("deepseek-v4-pro"));
    assert!(certificate.contains("documentation"));
}

#[test]
fn smoke_hermes_fake_succeeds_with_receipt() {
    let runner = fake_runner(
        "hermes-smoke",
        "#!/usr/bin/env bash\necho 'ORQ_SMOKE_OK agent=hermes model=deepseek-v4-pro'\n",
    );
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_AGENT_BIN_HERMES", runner)
        .env("ORQ_STATE_DB", &db)
        .args([
            "smoke",
            "--agent",
            "hermes",
            "--model",
            "deepseek-v4-pro",
            "--timeout",
            "5",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"succeeded\""))
        .stdout(predicate::str::contains("ORQ_SMOKE_OK"))
        .stdout(predicate::str::contains("\"secrets_read\": false"));
}

#[test]
fn exec_unknown_agent_returns_invalid_request_receipt() {
    let task = temp_file_path("orq-agent-unknown-task-");
    fs::write(&task, "hello unknown").unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "missing-agent",
            "--model",
            "missing-model",
            "--task-file",
            task.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "5",
            "--correlation-id",
            "test-correlation",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"invalid_request\""))
        .stdout(predicate::str::contains(
            "unknown agent adapter: missing-agent",
        ))
        .stdout(predicate::str::contains("test-correlation"));
}

#[test]
fn exec_rejects_timeout_above_ceiling_as_receipt() {
    let task = temp_file_path("orq-agent-timeout-ceiling-task-");
    fs::write(&task, "hello timeout ceiling").unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "hermes",
            "--model",
            "deepseek-v4-pro",
            "--task-file",
            task.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "301",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"invalid_request\""))
        .stdout(predicate::str::contains(
            "timeout must be between 1 and 300 seconds",
        ));
}

#[test]
fn exec_missing_binary_returns_spawn_failed_receipt() {
    let task = temp_file_path("orq-agent-spawn-task-");
    fs::write(&task, "hello spawn").unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd("orq-agent");
    cmd.env("PATH", "/tmp/nonexistent-path-for-missing-binary")
        .env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "hermes",
            "--model",
            "deepseek-v4-pro",
            "--task-file",
            task.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "5",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"spawn_failed\""))
        .stdout(predicate::str::contains("spawning agent hermes"));
}

#[test]
fn exec_timeout_preserves_partial_stdout_tail() {
    let (_runner_dir, _runner) = make_runner(
        "hermes-partial",
        "#!/usr/bin/env bash\necho partial-before-timeout\nsleep 5\n",
    );
    let task = temp_file_path("orq-agent-partial-task-");
    fs::write(&task, "hello partial").unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd_with_path("orq-agent", _runner_dir.path());
    cmd.env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "hermes",
            "--model",
            "deepseek-v4-pro",
            "--task-file",
            task.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "1",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"timed_out\""))
        .stdout(predicate::str::contains("partial-before-timeout"));
}

#[test]
fn exec_output_tail_is_bounded_to_recent_output() {
    let (_runner_dir, _runner) = make_runner("hermes-long-output", "#!/usr/bin/env bash\npython3 - <<'PY'\nprint('A' * 20000)\nprint('RECENT-TAIL-MARKER')\nPY\n");
    let task = temp_file_path("orq-agent-long-output-task-");
    fs::write(&task, "hello long output").unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd_with_path("orq-agent", _runner_dir.path());
    cmd.env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "hermes",
            "--model",
            "deepseek-v4-pro",
            "--task-file",
            task.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "5",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("RECENT-TAIL-MARKER"));
}

#[test]
fn exec_timeout_kills_child_process_group() {
    let marker_dir = tempfile::Builder::new()
        .prefix("orq-agent-orphan-")
        .tempdir()
        .unwrap();
    let marker = marker_dir.path().join("marker");
    let body = format!(
        "#!/usr/bin/env bash\n(sleep 2; echo orphan-alive > '{}') &\nsleep 10\n",
        marker.display()
    );
    let (_runner_dir, _runner) = make_runner("hermes-process-group", &body);
    let task = temp_file_path("orq-agent-pgid-task-");
    fs::write(&task, "hello pgid").unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd_with_path("orq-agent", _runner_dir.path());
    cmd.env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "hermes",
            "--model",
            "deepseek-v4-pro",
            "--task-file",
            task.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "1",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"timed_out\""))
        .stdout(predicate::str::contains("\"cleanup_attempted\": true"))
        .stdout(predicate::str::contains("\"cleanup_succeeded\": true"));

    std::thread::sleep(std::time::Duration::from_secs(3));
    assert!(!marker.exists(), "timeout left an orphaned process behind");
}

#[test]
fn exec_pgid_cleanup() {
    let marker_dir = tempfile::Builder::new()
        .prefix("orq-agent-pgid-cleanup-")
        .tempdir()
        .unwrap();
    let marker = marker_dir.path().join("marker");
    let body = format!(
        "#!/usr/bin/env bash\ntrap '' TERM\n(sleep 2; echo child-alive > '{}') &\nwhile true; do sleep 1; done\n",
        marker.display()
    );
    let (_runner_dir, _runner) = make_runner("hermes-pgid-cleanup-runner", &body);
    let task = temp_file_path("orq-agent-pgid-cleanup-task-");
    fs::write(&task, "hello pgid cleanup").unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd_with_path("orq-agent", _runner_dir.path());
    cmd.env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "hermes",
            "--model",
            "deepseek-v4-pro",
            "--task-file",
            task.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "1",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"timed_out\""))
        .stdout(predicate::str::contains("\"cleanup_attempted\": true"))
        .stdout(predicate::str::contains("\"cleanup_succeeded\": true"));

    std::thread::sleep(std::time::Duration::from_millis(2500));
    assert!(
        !marker.exists(),
        "PGID cleanup failed: orphaned background child process survived"
    );
}

#[test]
fn exec_hermes_fake_timeout_is_reported() {
    let (_runner_dir, _runner) = make_runner("hermes-sleep", "#!/usr/bin/env bash\nsleep 5\n");
    let task = temp_file_path("orq-agent-timeout-task-");
    fs::write(&task, "hello timeout").unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd_with_path("orq-agent", _runner_dir.path());
    cmd.env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "hermes",
            "--model",
            "deepseek-v4-pro",
            "--task-file",
            task.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "1",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"timed_out\""))
        .stdout(predicate::str::contains("timed out after 1 seconds"));
}

#[test]
fn exec_without_correlation_id_uses_unique_fallback() {
    let task = temp_file_path("orq-agent-fallback-task-");
    fs::write(&task, "hello fallback").unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "missing-agent",
            "--model",
            "missing-model",
            "--task-file",
            task.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "0",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::is_match(r#""correlation_id": "orq-agent-\d{16,}-\d+""#).unwrap());
}

#[test]
fn certify_without_correlation_id_uses_unique_fallback() {
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_STATE_DB", &db)
        .args([
            "certify",
            "--agent",
            "missing-agent",
            "--model",
            "missing-model",
            "--task-kind",
            "regression",
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "0",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(
            predicate::str::is_match(
                r#""certificate_id": "cert-\d{16,}-\d+-missing-agent-missing-model-regression""#,
            )
            .unwrap(),
        );
}

#[test]
fn quota_cli_help_is_visible() {
    let mut cmd = test_cmd("orq-agent");
    cmd.args(["quota", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Manage and report agent provider quotas",
        ))
        .stdout(predicate::str::contains("record"))
        .stdout(predicate::str::contains("report"));
}

#[test]
fn quota_cli_record_manual_and_report() {
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut record_cmd = test_cmd("orq-agent");
    record_cmd
        .env("ORQ_STATE_DB", &db)
        .args([
            "quota",
            "record",
            "--provider",
            "agy",
            "--scope",
            "gemini-weekly",
            "--remaining-pct",
            "47.17",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"provider\": \"agy\""))
        .stdout(predicate::str::contains("\"remaining_pct\": 47.17"))
        .stdout(predicate::str::contains("\"used_pct\": 52.83"))
        .stdout(predicate::str::contains("\"secrets_read\": false"));

    let mut report_cmd = test_cmd("orq-agent");
    report_cmd
        .env("ORQ_STATE_DB", &db)
        .args(["quota", "report", "--provider", "agy", "--format", "json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"provider\": \"agy\""))
        .stdout(predicate::str::contains("\"gemini-weekly\""))
        .stdout(predicate::str::contains("47.17"))
        .stdout(predicate::str::contains("\"secrets_read\": false"));
}

#[test]
fn quota_cli_manual_record_without_percentages_derives_quota_unknown() {
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    // Manual record without percentages or status override
    let mut record_cmd = test_cmd("orq-agent");
    record_cmd
        .env("ORQ_STATE_DB", &db)
        .args([
            "quota",
            "record",
            "--provider",
            "hermes",
            "--scope",
            "general",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"provider\": \"hermes\""))
        .stdout(predicate::str::contains("\"scope\": \"general\""))
        .stdout(predicate::str::contains("\"status\": \"quota_unknown\""))
        .stdout(predicate::str::contains("\"remaining_pct\": null"))
        .stdout(predicate::str::contains("\"secrets_read\": false"));

    let mut report_cmd = test_cmd("orq-agent");
    report_cmd
        .env("ORQ_STATE_DB", &db)
        .args([
            "quota",
            "report",
            "--provider",
            "hermes",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"provider\": \"hermes\""))
        .stdout(predicate::str::contains("\"status\": \"quota_unknown\""))
        .stdout(predicate::str::contains("\"scope\": \"general\""))
        .stdout(predicate::str::contains("\"status\": \"quota_unknown\""));
}

#[test]
fn quota_cli_record_json_array_and_report_with_resets() {
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let json_payload = r#"[
        {"provider": "agy", "scope": "gemini-weekly", "remaining_pct": 47.17},
        {"provider": "agy", "scope": "gemini-five-hour", "remaining_pct": 96.48},
        {"provider": "agy", "scope": "claude-gpt-weekly", "remaining_pct": 62.69},
        {"provider": "agy", "scope": "claude-gpt-five-hour", "remaining_pct": 0.0, "captured_at_unix": 1700000000, "reset_in_seconds": 9180, "status": "exhausted"},
        {"provider": "claude-code", "scope": "session", "used_pct": 30.0},
        {"provider": "claude-code", "scope": "weekly", "used_pct": 3.0, "metadata": {"promo": "+50% until Sep 13"}},
        {"provider": "codex", "scope": "short-term", "remaining_pct": 22.0, "captured_at_unix": 1700000000, "reset_in_seconds": 14760},
        {"provider": "codex", "scope": "long-term", "remaining_pct": 80.0, "captured_at_unix": 1700000000, "reset_in_seconds": 440640},
        {"provider": "hermes", "scope": "session", "remaining_pct": 50.0}
    ]"#;

    let mut record_cmd = test_cmd("orq-agent");
    record_cmd
        .args([
            "quota",
            "record",
            "--json",
            json_payload,
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"schema_version\": 1"))
        .stdout(predicate::str::contains("\"secrets_read\": false"));

    let mut report_cmd = test_cmd("orq-agent");
    report_cmd
        .args([
            "quota",
            "report",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"provider\": \"agy\""))
        .stdout(predicate::str::contains("\"provider\": \"claude-code\""))
        .stdout(predicate::str::contains("\"provider\": \"codex\""))
        .stdout(predicate::str::contains("\"provider\": \"hermes\""))
        .stdout(predicate::str::contains("claude-gpt-five-hour"))
        .stdout(predicate::str::contains("\"reset_at_unix\": 1700009180"))
        .stdout(predicate::str::contains("\"reset_at_unix\": 1700014760"))
        .stdout(predicate::str::contains("\"reset_at_unix\": 1700440640"))
        .stdout(predicate::str::contains("\"secrets_read\": false"));
}

#[test]
fn quota_cli_normalizes_provider_case_and_aggregates_partial_unknown() {
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    // Record scope 1 with uppercase provider "AGY"
    let mut record_cmd1 = test_cmd("orq-agent");
    record_cmd1
        .args([
            "quota",
            "record",
            "--provider",
            "AGY",
            "--scope",
            "gemini-weekly",
            "--remaining-pct",
            "80.0",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"provider\": \"agy\""));

    // Record scope 2 with lowercase provider and no percentages -> quota_unknown
    let mut record_cmd2 = test_cmd("orq-agent");
    record_cmd2
        .args([
            "quota",
            "record",
            "--provider",
            "agy",
            "--scope",
            "custom-unknown",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"provider\": \"agy\""))
        .stdout(predicate::str::contains("\"status\": \"quota_unknown\""));

    // Report filtering with uppercase "AGY" -> should match lowercase "agy",
    // and since one scope is quota_unknown, aggregate status must be quota_unknown
    let mut report_cmd = test_cmd("orq-agent");
    report_cmd
        .args([
            "quota",
            "report",
            "--provider",
            "AGY",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"provider\": \"agy\""))
        .stdout(predicate::str::contains("\"status\": \"quota_unknown\""))
        .stdout(predicate::str::contains("\"scope\": \"gemini-weekly\""))
        .stdout(predicate::str::contains("\"scope\": \"custom-unknown\""));
}

#[test]
fn quota_cli_hermes_without_detector_reports_quota_unknown() {
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut report_cmd = test_cmd("orq-agent");
    report_cmd
        .args([
            "quota",
            "report",
            "--provider",
            "hermes",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"provider\": \"hermes\""))
        .stdout(predicate::str::contains("\"status\": \"quota_unknown\""))
        .stdout(predicate::str::contains("\"scopes\": []"))
        .stdout(predicate::str::contains("\"secrets_read\": false"));
}

#[test]
fn quota_cli_db_path_precedence_over_env_var() {
    let state_dir = tempfile::tempdir().unwrap();
    let env_db = state_dir.path().join("env_state.sqlite");
    let override_db = state_dir.path().join("override_state.sqlite");

    let mut record_cmd = test_cmd("orq-agent");
    record_cmd
        .env("ORQ_STATE_DB", &env_db)
        .args([
            "quota",
            "record",
            "--provider",
            "agy",
            "--scope",
            "gemini-weekly",
            "--remaining-pct",
            "99.0",
            "--db-path",
            override_db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success();

    // Verify record was written to override_db, not env_db
    assert!(override_db.exists(), "override_db must exist");

    let mut report_override = test_cmd("orq-agent");
    report_override
        .args([
            "quota",
            "report",
            "--provider",
            "agy",
            "--db-path",
            override_db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("99.0"));

    // If we query env_db (which shouldn't have any records), agy will have empty scopes
    let mut report_env = test_cmd("orq-agent");
    report_env
        .args([
            "quota",
            "report",
            "--provider",
            "agy",
            "--db-path",
            env_db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"scopes\": []"));
}

#[test]
fn quota_cli_migration_idempotent_on_existing_db() {
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    // Open first time (migrates to version 5)
    let mut status_cmd = test_cmd("orq-agent");
    status_cmd
        .args([
            "state",
            "status",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"schema_version\": 8"))
        .stdout(predicate::str::contains("quota_snapshots"));

    // Migrate again explicitly
    let mut migrate_cmd = test_cmd("orq-agent");
    migrate_cmd
        .args([
            "state",
            "migrate",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"schema_version\": 8"));
}

#[test]
fn route_cli_avoids_five_hour_exhausted_scope() {
    let runner_agy = fake_runner("agy-route", "#!/usr/bin/env bash\necho agy-ok\n");
    let runner_hermes = fake_runner("hermes-route", "#!/usr/bin/env bash\necho hermes-ok\n");
    let runner_claude = fake_runner("claude-route", "#!/usr/bin/env bash\necho claude-ok\n");

    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut record_cmd = test_cmd("orq-agent");
    record_cmd
        .args([
            "quota",
            "record",
            "--provider",
            "agy",
            "--scope",
            "gemini-five-hour",
            "--remaining-pct",
            "0.0",
            "--status",
            "exhausted",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success();

    let mut record_hermes = test_cmd("orq-agent");
    record_hermes
        .args([
            "quota",
            "record",
            "--provider",
            "hermes",
            "--scope",
            "general",
            "--remaining-pct",
            "80.0",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success();

    let mut route_cmd = test_cmd("orq-agent");
    route_cmd
        .env("ORQ_AGENT_BIN_AGY", runner_agy)
        .env("ORQ_AGENT_BIN_HERMES", runner_hermes)
        .env("ORQ_AGENT_BIN_CLAUDE_CODE", runner_claude)
        .args([
            "route",
            "--config",
            LEGACY_ROUTE_CONFIG,
            "--task-kind",
            "debugging",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"selected_agent\": \"hermes\""))
        .stdout(predicate::str::contains(
            "\"selected_model\": \"deepseek-flash\"",
        ))
        .stdout(predicate::str::contains("\"fallback_applied\": true"));
}

#[test]
fn route_cli_prefers_gated_with_allow_gated_when_weekly_quota_high() {
    let runner_agy = fake_runner("agy-route-gated", "#!/usr/bin/env bash\necho agy-ok\n");
    let runner_hermes = fake_runner(
        "hermes-route-gated",
        "#!/usr/bin/env bash\necho hermes-ok\n",
    );
    let runner_claude = fake_runner(
        "claude-route-gated",
        "#!/usr/bin/env bash\necho claude-ok\n",
    );

    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    // Default AGY is exhausted
    let mut record_agy = test_cmd("orq-agent");
    record_agy
        .args([
            "quota",
            "record",
            "--provider",
            "agy",
            "--scope",
            "gemini-five-hour",
            "--remaining-pct",
            "0.0",
            "--status",
            "exhausted",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success();

    // Cheap Hermes is also exhausted
    let mut record_hermes = test_cmd("orq-agent");
    record_hermes
        .args([
            "quota",
            "record",
            "--provider",
            "hermes",
            "--scope",
            "general",
            "--remaining-pct",
            "0.0",
            "--status",
            "exhausted",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success();

    // Gated Claude has healthy weekly quota
    let mut record_claude = test_cmd("orq-agent");
    record_claude
        .args([
            "quota",
            "record",
            "--provider",
            "claude-code",
            "--scope",
            "weekly",
            "--remaining-pct",
            "85.0",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success();

    let mut route_cmd = test_cmd("orq-agent");
    route_cmd
        .env("ORQ_AGENT_BIN_AGY", runner_agy)
        .env("ORQ_AGENT_BIN_HERMES", runner_hermes)
        .env("ORQ_AGENT_BIN_CLAUDE_CODE", runner_claude)
        .args([
            "route",
            "--config",
            LEGACY_ROUTE_CONFIG,
            "--task-kind",
            "debugging",
            "--allow-gated-adapter",
            "--approve-model",
            "claude-sonnet-5",
            "--approve-reason",
            "debugging quota test",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "\"selected_agent\": \"claude-code\"",
        ))
        .stdout(predicate::str::contains(
            "\"selected_model\": \"claude-sonnet-5\"",
        ))
        .stdout(predicate::str::contains("\"fallback_applied\": true"));
}

#[test]
fn route_cli_quota_unknown_does_not_penalize() {
    let runner_agy = fake_runner("agy-route-unk", "#!/usr/bin/env bash\necho agy-ok\n");
    let runner_hermes = fake_runner("hermes-route-unk", "#!/usr/bin/env bash\necho hermes-ok\n");

    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut record_cmd = test_cmd("orq-agent");
    record_cmd
        .args([
            "quota",
            "record",
            "--provider",
            "hermes",
            "--scope",
            "general",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success();

    let mut record_agy = test_cmd("orq-agent");
    record_agy
        .args([
            "quota",
            "record",
            "--provider",
            "agy",
            "--scope",
            "gemini-weekly",
            "--remaining-pct",
            "95.0",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success();

    let mut route_cmd = test_cmd("orq-agent");
    route_cmd
        .env("ORQ_AGENT_BIN_AGY", runner_agy)
        .env("ORQ_AGENT_BIN_HERMES", runner_hermes)
        .args([
            "route",
            "--config",
            LEGACY_ROUTE_CONFIG,
            "--task-kind",
            "documentation",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"selected_agent\": \"hermes\""))
        .stdout(predicate::str::contains(
            "\"selected_model\": \"deepseek-flash\"",
        ))
        .stdout(predicate::str::contains("\"fallback_applied\": false"));
}

#[test]
fn compliance_cli_help() {
    let mut cmd = test_cmd("orq-agent");
    cmd.args(["compliance", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Audit agent compliance for workspace rules (rtk, engram, vg)",
        ))
        .stdout(predicate::str::contains("--rtk-usage"))
        .stdout(predicate::str::contains("--engram-summary"))
        .stdout(predicate::str::contains("--vg-sync"));
}

#[test]
fn compliance_cli_rtk_usage_violation_and_ok() {
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let log_viol = state_dir.path().join("raw.log");
    fs::write(&log_viol, "git status\n").unwrap();

    let mut cmd_viol = test_cmd("orq-agent");
    cmd_viol
        .env("ORQ_STATE_DB", &db)
        .args([
            "compliance",
            "--rtk-usage",
            "--log",
            log_viol.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .failure()
        .code(1)
        .stdout(predicate::str::contains("\"status\": \"violation\""))
        .stdout(predicate::str::contains("\"raw_invocations_count\": 1"));

    let log_ok = state_dir.path().join("rtk.log");
    fs::write(&log_ok, "rtk git status\n").unwrap();

    let mut cmd_ok = test_cmd("orq-agent");
    cmd_ok
        .env("ORQ_STATE_DB", &db)
        .args([
            "compliance",
            "--rtk-usage",
            "--log",
            log_ok.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"ok\""))
        .stdout(predicate::str::contains("\"raw_invocations_count\": 0"));
}

#[test]
fn compliance_cli_engram_summary_ok_and_violation() {
    let fake_engram_ok = fake_runner(
        "fake-engram-ok",
        "#!/usr/bin/env bash\nTODAY=$(date +%Y-%m-%d)\necho \"[1] #42 (session_summary) — Session summary\"\necho \"    ${TODAY} 17:00:00 | project: test-proj | scope: project\"\n",
    );
    let fake_engram_empty = fake_runner(
        "fake-engram-empty",
        "#!/usr/bin/env bash\necho 'no summaries found'\n",
    );

    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd_ok = test_cmd("orq-agent");
    cmd_ok
        .env("ORQ_STATE_DB", &db)
        .args([
            "compliance",
            "--engram-summary",
            "--project",
            "test-proj",
            "--engram-bin",
            &fake_engram_ok,
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"ok\""))
        .stdout(predicate::str::contains("\"session_summaries_count\": 1"));

    let mut cmd_viol = test_cmd("orq-agent");
    cmd_viol
        .env("ORQ_STATE_DB", &db)
        .args([
            "compliance",
            "--engram-summary",
            "--project",
            "test-proj",
            "--engram-bin",
            &fake_engram_empty,
            "--format",
            "json",
        ])
        .assert()
        .failure()
        .code(1)
        .stdout(predicate::str::contains("\"status\": \"violation\""))
        .stdout(predicate::str::contains("\"session_summaries_count\": 0"));
}

#[test]
fn compliance_cli_vg_sync_stale_when_vault_newer() {
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let vault_dir = tempfile::tempdir().unwrap();
    let git_refs = vault_dir.path().join(".git/refs/heads");
    fs::create_dir_all(&git_refs).unwrap();
    fs::write(vault_dir.path().join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    let main_ref = git_refs.join("main");
    fs::write(&main_ref, "commit-sha\n").unwrap();

    let kuzu_dir = tempfile::tempdir().unwrap();
    let kuzu_marker = kuzu_dir.path().join("vault.kuzu.sync");
    fs::write(&kuzu_marker, "sync-marker\n").unwrap();

    // Set kuzu marker timestamp to older time so vault ref is newer
    let old_time = std::time::SystemTime::now() - std::time::Duration::from_secs(10);
    let times = std::fs::FileTimes::new().set_modified(old_time);
    let file = std::fs::File::options()
        .write(true)
        .open(&kuzu_marker)
        .unwrap();
    let _ = file.set_times(times);

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_STATE_DB", &db)
        .args([
            "compliance",
            "--vg-sync",
            "--vault-path",
            vault_dir.path().to_str().unwrap(),
            "--kuzu-path",
            kuzu_marker.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .failure()
        .code(1)
        .stdout(predicate::str::contains("\"status\": \"violation\""))
        .stdout(predicate::str::contains("\"is_fresh\": false"));
}

#[test]
fn compliance_cli_vg_sync_fresh() {
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let vault_dir = tempfile::tempdir().unwrap();
    let git_refs = vault_dir.path().join(".git/refs/heads");
    fs::create_dir_all(&git_refs).unwrap();
    fs::write(vault_dir.path().join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    let main_ref = git_refs.join("main");
    fs::write(&main_ref, "commit-sha\n").unwrap();

    // Set vault ref timestamp to older time so kuzu marker is newer
    let old_time = std::time::SystemTime::now() - std::time::Duration::from_secs(10);
    let times = std::fs::FileTimes::new().set_modified(old_time);
    let file = std::fs::File::options()
        .write(true)
        .open(&main_ref)
        .unwrap();
    let _ = file.set_times(times);

    let kuzu_dir = tempfile::tempdir().unwrap();
    let kuzu_marker = kuzu_dir.path().join("vault.kuzu.sync");
    fs::write(&kuzu_marker, "sync-marker\n").unwrap();

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_STATE_DB", &db)
        .args([
            "compliance",
            "--vg-sync",
            "--vault-path",
            vault_dir.path().to_str().unwrap(),
            "--kuzu-path",
            kuzu_marker.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"ok\""))
        .stdout(predicate::str::contains("\"is_fresh\": true"));
}

#[test]
fn compliance_cli_vg_sync_without_paths_is_unverified_failure() {
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    // Issue #176 fail-closed regression: a check without evidence (no vault /
    // kuzu paths) is UNVERIFIED, never a clean success.
    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_STATE_DB", &db)
        .env_remove("ORQ_VAULT_PATH")
        .env_remove("VAULT_PATH")
        .env_remove("ORQ_KUZU_PATH")
        .env_remove("KUZU_PATH")
        .args(["compliance", "--vg-sync", "--format", "json"])
        .assert()
        .failure()
        .code(2)
        .stdout(predicate::str::contains("\"status\": \"unverified\""))
        .stdout(predicate::str::contains("\"is_fresh\": false"))
        .stdout(predicate::str::contains("UNVERIFIED: vg-sync"))
        .stdout(predicate::str::contains("OK: all enabled compliance checks passed").not());
}

#[test]
fn compliance_cli_without_log_is_unverified_failure() {
    // Issue #176 acceptance: `orq-agent compliance` without --log must exit
    // non-zero and never print "OK"; with no evidence at all the explicit
    // result is UNVERIFIED (exit code 2).
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");
    let missing_engram = state_dir.path().join("engram-missing");

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_STATE_DB", &db)
        .env_remove("ORQ_COMPLIANCE_LOG")
        .env_remove("ORQ_AGENT_LOG")
        .env("ORQ_ENGRAM_BIN", missing_engram.to_str().unwrap())
        .env_remove("ORQ_VAULT_PATH")
        .env_remove("VAULT_PATH")
        .env_remove("ORQ_KUZU_PATH")
        .env_remove("KUZU_PATH")
        .args(["compliance", "--format", "json"])
        .assert()
        .failure()
        .code(2)
        .stdout(predicate::str::contains("\"status\": \"unverified\""))
        .stdout(predicate::str::contains("UNVERIFIED: rtk-usage"))
        .stdout(predicate::str::contains("OK: all enabled compliance checks passed").not());
}

#[test]
fn compliance_cli_rtk_usage_without_log_is_unverified_failure() {
    // Issue #176 acceptance: the rtk-usage check with no --log must not be a
    // clean run; it is UNVERIFIED and exits non-zero.
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_STATE_DB", &db)
        .env_remove("ORQ_COMPLIANCE_LOG")
        .env_remove("ORQ_AGENT_LOG")
        .args(["compliance", "--rtk-usage", "--format", "json"])
        .assert()
        .failure()
        .code(2)
        .stdout(predicate::str::contains("\"status\": \"unverified\""))
        .stdout(predicate::str::contains("\"raw_invocations_count\": 0"))
        .stdout(predicate::str::contains("no --log provided"))
        .stdout(predicate::str::contains("OK: all enabled compliance checks passed").not());
}

#[test]
fn models_refresh_cli_merges_feed_idempotently() {
    let temp_dir = tempfile::tempdir().unwrap();
    let catalog_path = temp_dir.path().join("models-catalog.json");
    let feed_path = temp_dir.path().join("market-feed.json");

    let initial_catalog = r#"{
        "schema_version": 1,
        "agents": {
            "hermes": [
                {
                    "id": "deepseek-flash",
                    "source": "manual",
                    "confidence": "baseline",
                    "notes": "initial candidate"
                }
            ]
        }
    }"#;
    fs::write(&catalog_path, initial_catalog).unwrap();

    let feed_content = r#"{
        "schema_version": 1,
        "feed_source": "test_feed_source",
        "agents": {
            "hermes": [
                {
                    "id": "deepseek-flash",
                    "promo": "special 50% weekly usage limit",
                    "cost_hint": 0.0001
                },
                {
                    "id": "deepseek-v4-pro",
                    "cost_hint": 0.005,
                    "status": "active",
                    "notes": "newly added model"
                },
                {
                    "id": "old-deprecated-model",
                    "status": "deprecated"
                }
            ]
        }
    }"#;
    fs::write(&feed_path, feed_content).unwrap();

    // First execution: merges feed into catalog
    let mut cmd1 = test_cmd("orq-agent");
    cmd1.args([
        "models",
        "refresh",
        "--feed",
        feed_path.to_str().unwrap(),
        "--catalog",
        catalog_path.to_str().unwrap(),
        "--format",
        "json",
    ])
    .assert()
    .success()
    .stdout(predicate::str::contains("\"schema_version\": 2"))
    .stdout(predicate::str::contains("\"added\": 1"))
    .stdout(predicate::str::contains("\"updated\": 1"))
    .stdout(predicate::str::contains("\"deprecated\": 1"))
    .stdout(predicate::str::contains("\"total_models\": 3"))
    .stdout(predicate::str::contains("\"fetched_at\":"));

    // Verify catalog on disk was updated
    let updated_catalog = fs::read_to_string(&catalog_path).unwrap();
    assert!(updated_catalog.contains("special 50% weekly usage limit"));
    assert!(updated_catalog.contains("deepseek-v4-pro"));
    assert!(updated_catalog.contains("old-deprecated-model"));
    assert!(updated_catalog.contains("\"schema_version\": 2"));

    // Second execution: must be idempotent (0 added, 0 updated, 0 deprecated)
    let mut cmd2 = test_cmd("orq-agent");
    cmd2.args([
        "models",
        "refresh",
        "--feed",
        feed_path.to_str().unwrap(),
        "--catalog",
        catalog_path.to_str().unwrap(),
        "--format",
        "json",
    ])
    .assert()
    .success()
    .stdout(predicate::str::contains("\"added\": 0"))
    .stdout(predicate::str::contains("\"updated\": 0"))
    .stdout(predicate::str::contains("\"deprecated\": 0"))
    .stdout(predicate::str::contains("\"total_models\": 3"));
}

#[test]
fn route_cli_fallback_when_top_model_status_down() {
    let temp_dir = tempfile::tempdir().unwrap();
    let db = temp_dir.path().join("state.sqlite");
    let config_path = temp_dir.path().join("routing-matrix.json");
    let adapters_path = temp_dir.path().join("adapters-registry.json");
    let models_path = temp_dir.path().join("models-catalog.json");

    let (_r1, _) = make_runner("primary-runner", "#!/usr/bin/env bash\necho primary-ok\n");
    let (_r2, _) = make_runner("fallback-runner", "#!/usr/bin/env bash\necho fallback-ok\n");
    let runner_dir = tempfile::tempdir().unwrap();
    let p1 = runner_dir.path().join("primary-runner");
    fs::write(&p1, "#!/usr/bin/env bash\necho primary-ok\n").unwrap();
    fs::set_permissions(&p1, fs::Permissions::from_mode(0o755)).unwrap();
    let p2 = runner_dir.path().join("fallback-runner");
    fs::write(&p2, "#!/usr/bin/env bash\necho fallback-ok\n").unwrap();
    fs::set_permissions(&p2, fs::Permissions::from_mode(0o755)).unwrap();

    let routing_config = r#"{
        "schema_version": 1,
        "approval_required_model_patterns": ["opus"],
        "routes": [
            {
                "task_kind": "review",
                "default_agent": "primary-agent",
                "default_model": "top-model",
                "cheap_sufficient": "fallback-agent/second-model",
                "escalate_to": "none",
                "avoid": [],
                "rationale": "testing fallback when top model status is down"
            }
        ]
    }"#;
    fs::write(&config_path, routing_config).unwrap();

    let adapters_registry = r#"{
        "schema_version": 1,
        "adapters": [
            {
                "name": "primary-agent",
                "binary": "primary-runner",
                "status": "available",
                "argv": ["$MODEL", "$TASK"]
            },
            {
                "name": "fallback-agent",
                "binary": "fallback-runner",
                "status": "available",
                "argv": ["$MODEL", "$TASK"]
            }
        ]
    }"#;
    fs::write(&adapters_path, adapters_registry).unwrap();

    let models_catalog = r#"{
        "schema_version": 2,
        "agents": {
            "primary-agent": [
                {
                    "id": "top-model",
                    "source": "catalog",
                    "confidence": "high",
                    "notes": "unhealthy top model",
                    "status": "down"
                }
            ],
            "fallback-agent": [
                {
                    "id": "second-model",
                    "source": "catalog",
                    "confidence": "high",
                    "notes": "healthy fallback model",
                    "status": "active"
                }
            ]
        }
    }"#;
    fs::write(&models_path, models_catalog).unwrap();

    let mut cmd = test_cmd_with_path("orq-agent", runner_dir.path());
    cmd.env("ORQ_STATE_DB", &db)
        .args([
            "route",
            "--task-kind",
            "review",
            "--config",
            config_path.to_str().unwrap(),
            "--adapters-config",
            adapters_path.to_str().unwrap(),
            "--models-config",
            models_path.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "\"selected_agent\": \"fallback-agent\"",
        ))
        .stdout(predicate::str::contains(
            "\"selected_model\": \"second-model\"",
        ))
        .stdout(predicate::str::contains("\"fallback_applied\": true"));
}

#[test]
fn route_cli_prefers_promo_on_equal_cost_and_preserves_cheap_over_expensive_promo() {
    let temp_dir = tempfile::tempdir().unwrap();
    let db = temp_dir.path().join("state.sqlite");
    let config_path = temp_dir.path().join("routing-matrix.json");
    let adapters_path = temp_dir.path().join("adapters-registry.json");
    let models_path = temp_dir.path().join("models-catalog.json");

    let runner_dir = tempfile::tempdir().unwrap();
    let p = runner_dir.path().join("runner");
    fs::write(&p, "#!/usr/bin/env bash\necho runner-ok\n").unwrap();
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();

    let routing_config = r#"{
        "schema_version": 1,
        "approval_required_model_patterns": ["opus"],
        "routes": [
            {
                "task_kind": "equal_cost",
                "default_agent": "agent-plain",
                "default_model": "model-plain",
                "cheap_sufficient": "agent-promo/model-promo",
                "escalate_to": "none",
                "avoid": [],
                "rationale": "promo preferred over equivalent cost"
            },
            {
                "task_kind": "cheap_vs_expensive_promo",
                "default_agent": "cheap-agent",
                "default_model": "cheap-model",
                "cheap_sufficient": "none",
                "escalate_to": "expensive-agent/expensive-promo-model",
                "avoid": [],
                "rationale": "cheap healthy not displaced by expensive candidate with promo"
            }
        ]
    }"#;
    fs::write(&config_path, routing_config).unwrap();

    let adapters_registry = r#"{
        "schema_version": 1,
        "adapters": [
            {"name": "agent-plain", "binary": "runner", "status": "available", "argv": ["$MODEL", "$TASK"]},
            {"name": "agent-promo", "binary": "runner", "status": "available", "argv": ["$MODEL", "$TASK"]},
            {"name": "cheap-agent", "binary": "runner", "status": "available", "argv": ["$MODEL", "$TASK"]},
            {"name": "expensive-agent", "binary": "runner", "status": "available", "argv": ["$MODEL", "$TASK"]}
        ]
    }"#;
    fs::write(&adapters_path, adapters_registry).unwrap();

    let models_catalog = r#"{
        "schema_version": 2,
        "agents": {
            "agent-plain": [
                {"id": "model-plain", "source": "s", "confidence": "c", "notes": "n", "cost_hint": 0.002, "status": "active"}
            ],
            "agent-promo": [
                {"id": "model-promo", "source": "s", "confidence": "c", "notes": "n", "cost_hint": 0.002, "promo": "+50% usage promo", "status": "active"}
            ],
            "cheap-agent": [
                {"id": "cheap-model", "source": "s", "confidence": "c", "notes": "n", "cost_hint": 0.0001, "status": "active"}
            ],
            "expensive-agent": [
                {"id": "expensive-promo-model", "source": "s", "confidence": "c", "notes": "n", "cost_hint": 0.01, "promo": "+50% promo", "status": "active"}
            ]
        }
    }"#;
    fs::write(&models_path, models_catalog).unwrap();

    // 1. Equal cost: agent-promo/model-promo is preferred over agent-plain/model-plain
    let mut cmd1 = test_cmd_with_path("orq-agent", runner_dir.path());
    cmd1.env("ORQ_STATE_DB", &db)
        .args([
            "route",
            "--task-kind",
            "equal_cost",
            "--config",
            config_path.to_str().unwrap(),
            "--adapters-config",
            adapters_path.to_str().unwrap(),
            "--models-config",
            models_path.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "\"selected_agent\": \"agent-promo\"",
        ))
        .stdout(predicate::str::contains(
            "\"selected_model\": \"model-promo\"",
        ))
        .stdout(predicate::str::contains("\"fallback_applied\": true"));

    // 2. Cheap vs expensive with promo: cheap-agent/cheap-model is kept (not displaced by expensive model with promo)
    let mut cmd2 = test_cmd_with_path("orq-agent", runner_dir.path());
    cmd2.env("ORQ_STATE_DB", &db)
        .args([
            "route",
            "--task-kind",
            "cheap_vs_expensive_promo",
            "--config",
            config_path.to_str().unwrap(),
            "--adapters-config",
            adapters_path.to_str().unwrap(),
            "--models-config",
            models_path.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "\"selected_agent\": \"cheap-agent\"",
        ))
        .stdout(predicate::str::contains(
            "\"selected_model\": \"cheap-model\"",
        ))
        .stdout(predicate::str::contains("\"fallback_applied\": false"));
}

#[test]
fn delegate_cli_help() {
    let mut cmd = test_cmd("orq-agent");
    cmd.args(["delegate", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Delegate execution"))
        .stdout(predicate::str::contains("--task"))
        .stdout(predicate::str::contains("--agent"))
        .stdout(predicate::str::contains("--execute"));
}

#[test]
fn agents_discover_cli_with_fake_runner() {
    let runner = fake_runner(
        "hermes-discover",
        "#!/usr/bin/env bash\necho 'hermes 1.4.2'\n",
    );
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");
    let adapters_file = state_dir.path().join("adapters.json");
    let models_file = state_dir.path().join("models.json");

    fs::write(
        &adapters_file,
        r#"{"schema_version":1,"adapters":[{"name":"hermes","binary":"hermes","status":"available","argv":["$MODEL","$TASK"]}]}"#,
    )
    .unwrap();

    fs::write(
        &models_file,
        r#"{"schema_version":2,"agents":{"hermes":[{"id":"deepseek-v4-pro","source":"runtime","confidence":"high","notes":"test model","cost_hint":0.002,"status":"active"}]}}"#,
    )
    .unwrap();

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_AGENT_BIN_HERMES", &runner)
        .env("ORQ_STATE_DB", &db)
        .args([
            "agents",
            "discover",
            "--adapters-config",
            adapters_file.to_str().unwrap(),
            "--models-config",
            models_file.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"snapshot_at\""))
        .stdout(predicate::str::contains("\"source\": \"runtime_doctor\""))
        .stdout(predicate::str::contains("\"secrets_read\": false"))
        .stdout(predicate::str::contains("\"id\": \"hermes\""))
        .stdout(predicate::str::contains("\"version\": \"1.4.2\""))
        .stdout(predicate::str::contains("\"agents_persisted\": 1"));

    assert!(db.exists());
}

#[test]
fn agents_refresh_cli_with_fake_runner() {
    let runner = fake_runner(
        "hermes-refresh",
        "#!/usr/bin/env bash\necho 'hermes 1.4.2'\n",
    );
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");
    let adapters_file = state_dir.path().join("adapters.json");
    let models_file = state_dir.path().join("models.json");

    fs::write(
        &adapters_file,
        r#"{"schema_version":1,"adapters":[{"name":"hermes","binary":"hermes","status":"available","argv":["$MODEL","$TASK"]}]}"#,
    )
    .unwrap();

    fs::write(
        &models_file,
        r#"{"schema_version":2,"agents":{"hermes":[{"id":"deepseek-v4-pro","source":"runtime","confidence":"high","notes":"test model","cost_hint":0.002,"status":"active"}]}}"#,
    )
    .unwrap();

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_AGENT_BIN_HERMES", &runner)
        .env("ORQ_STATE_DB", &db)
        .args([
            "agents",
            "refresh",
            "hermes",
            "--adapters-config",
            adapters_file.to_str().unwrap(),
            "--models-config",
            models_file.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"refreshed_at\""))
        .stdout(predicate::str::contains("\"source\": \"runtime_doctor\""))
        .stdout(predicate::str::contains("\"secrets_read\": false"))
        .stdout(predicate::str::contains("\"id\": \"hermes\""))
        .stdout(predicate::str::contains("\"version\": \"1.4.2\""))
        .stdout(predicate::str::contains("\"models_persisted\""));
}

#[test]
fn agents_doctor_cli_reports_health() {
    let fake_rtk = fake_runner("doctor-rtk", "#!/usr/bin/env bash\necho 'rtk 0.3.0'\n");
    let fake_vg = fake_runner("doctor-vg", "#!/usr/bin/env bash\necho 'vg 1.0.0'\n");
    let fake_engram = fake_runner(
        "doctor-engram",
        "#!/usr/bin/env bash\necho 'engram 0.4.1'\n",
    );

    let state_dir = tempfile::tempdir().unwrap();
    let adapters_file = state_dir.path().join("adapters.json");
    fs::write(
        &adapters_file,
        r#"{"schema_version":1,"adapters":[{"name":"hermes","binary":"hermes","status":"available","argv":["$MODEL","$TASK"]}]}"#,
    )
    .unwrap();

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_RTK_BIN", &fake_rtk)
        .env("ORQ_VG_BIN", &fake_vg)
        .env("ORQ_ENGRAM_BIN", &fake_engram)
        .args([
            "agents",
            "doctor",
            "--adapters-config",
            adapters_file.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"doctor_at\""))
        .stdout(predicate::str::contains("\"status\": \"ok\""))
        .stdout(predicate::str::contains("\"exit_code\": 0"))
        .stdout(predicate::str::contains("\"secrets_read\": false"))
        .stdout(predicate::str::contains("wrapper:rtk"))
        .stdout(predicate::str::contains("wrapper:vg"))
        .stdout(predicate::str::contains("wrapper:engram"));
}

#[test]
fn agents_doctor_cli_fails_on_missing_required_wrapper() {
    let state_dir = tempfile::tempdir().unwrap();
    let adapters_file = state_dir.path().join("adapters.json");
    fs::write(
        &adapters_file,
        r#"{"schema_version":1,"adapters":[{"name":"hermes","binary":"hermes","status":"available","argv":["$MODEL","$TASK"]}]}"#,
    )
    .unwrap();

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_RTK_BIN", "/tmp/non-existent-rtk-bin-xyz-98765")
        .args([
            "agents",
            "doctor",
            "--adapters-config",
            adapters_file.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .failure()
        .code(1)
        .stdout(predicate::str::contains("\"status\": \"missing\""))
        .stdout(predicate::str::contains("\"exit_code\": 1"))
        .stdout(predicate::str::contains("\"secrets_read\": false"));
}

#[test]
fn models_snapshot_cli_exports_json() {
    let runner = fake_runner("hermes-snap", "#!/usr/bin/env bash\necho 'hermes 1.4.2'\n");
    let state_dir = tempfile::tempdir().unwrap();
    let snap_out = state_dir.path().join("snapshot-export.json");
    let adapters_file = state_dir.path().join("adapters.json");
    let models_file = state_dir.path().join("models.json");

    fs::write(
        &adapters_file,
        r#"{"schema_version":1,"adapters":[{"name":"hermes","binary":"hermes","status":"available","argv":["$MODEL","$TASK"]}]}"#,
    )
    .unwrap();

    fs::write(
        &models_file,
        r#"{"schema_version":2,"agents":{"hermes":[{"id":"deepseek-v4-pro","source":"runtime","confidence":"high","notes":"test model","cost_hint":0.002,"status":"active"}]}}"#,
    )
    .unwrap();

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_AGENT_BIN_HERMES", &runner)
        .args([
            "models",
            "snapshot",
            "--output",
            snap_out.to_str().unwrap(),
            "--adapters-config",
            adapters_file.to_str().unwrap(),
            "--models-config",
            models_file.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"snapshot_id\""))
        .stdout(predicate::str::contains("\"fetched_at\""))
        .stdout(predicate::str::contains("\"source\": \"runtime_doctor\""))
        .stdout(predicate::str::contains("\"secrets_read\": false"))
        .stdout(predicate::str::contains("\"id\": \"hermes\""));

    assert!(snap_out.exists());
    let snap_content = fs::read_to_string(snap_out).unwrap();
    assert!(snap_content.contains("\"snapshot_id\""));
    assert!(snap_content.contains("\"secrets_read\": false"));
}

#[test]
fn orq_alias_supports_agents_and_models_snapshot() {
    let runner = fake_runner("hermes-alias", "#!/usr/bin/env bash\necho 'hermes 1.4.2'\n");
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");
    let adapters_file = state_dir.path().join("adapters.json");
    let models_file = state_dir.path().join("models.json");

    fs::write(
        &adapters_file,
        r#"{"schema_version":1,"adapters":[{"name":"hermes","binary":"hermes","status":"available","argv":["$MODEL","$TASK"]}]}"#,
    )
    .unwrap();

    fs::write(
        &models_file,
        r#"{"schema_version":2,"agents":{"hermes":[{"id":"deepseek-v4-pro","source":"runtime","confidence":"high","notes":"test model","cost_hint":0.002,"status":"active"}]}}"#,
    )
    .unwrap();

    let mut cmd = Command::cargo_bin("orq").unwrap();
    cmd.env("ORQ_AGENT_BIN_HERMES", &runner)
        .env("ORQ_STATE_DB", &db)
        .args([
            "agents",
            "discover",
            "--adapters-config",
            adapters_file.to_str().unwrap(),
            "--models-config",
            models_file.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"source\": \"runtime_doctor\""))
        .stdout(predicate::str::contains("\"secrets_read\": false"));
}

#[test]
fn score_weights_prints_formula_and_weights_json_and_text() {
    let mut cmd = test_cmd("orq-agent");
    cmd.args(["score", "weights", "--format", "json"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Score = w1*S_rec + w2*C_law + w3*Q_tech + w4*D_doc + w5*E_cost - w6*H_inv - Penalties",
        ))
        .stdout(predicate::str::contains("\"w1\": 0.3"))
        .stdout(predicate::str::contains("\"w2\": 0.2"))
        .stdout(predicate::str::contains("\"w3\": 0.2"))
        .stdout(predicate::str::contains("\"w4\": 0.1"))
        .stdout(predicate::str::contains("\"w5\": 0.2"))
        .stdout(predicate::str::contains("\"w6\": 0.1"))
        .stdout(predicate::str::contains("\"secrets_read\": false"))
        .stdout(predicate::str::contains("not_executed"))
        .stdout(predicate::str::contains("plan_solo"))
        .stdout(predicate::str::contains("timeout_sin_evidencia"));

    let mut cmd_text = test_cmd("orq-agent");
    cmd_text
        .args(["score", "weights", "--format", "text"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "=== Orq Composite Scoring Weights ===",
        ))
        .stdout(predicate::str::contains("Formula: Score = w1*S_rec"))
        .stdout(predicate::str::contains("w1 (S_rec) = 0.30"))
        .stdout(predicate::str::contains("w6 (H_inv) = 0.10"));
}

#[test]
fn score_list_empty_and_filter() {
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd("orq-agent");
    cmd.env("ORQ_STATE_DB", &db)
        .args([
            "score",
            "list",
            "--agent",
            "agy",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("[]"));
}

#[test]
fn score_ingest_from_receipts_and_aggregate() {
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    // Insert delegate receipts directly into SQLite
    {
        let store = orq_agent::state::open(Some(&db)).unwrap();
        let receipt1 = orq_agent::receipt::DelegateReceipt {
            schema_version: 1,
            correlation_id: "ingest-cli-1".to_string(),
            agent: "agy".to_string(),
            model: "gemini-3.7-flash-high".to_string(),
            command: vec!["rtk".to_string(), "agy".to_string()],
            status: orq_agent::receipt::DelegateStatus::Validated,
            reason: None,
            verdict: orq_agent::receipt::DelegateVerdict::Util,
            evidence: "commit123456".to_string(),
            stdout_tail: "finished ok".to_string(),
            stderr_tail: String::new(),
            started_at_unix: 1788523200,
            duration_ms: 100,
            timeout_seconds: 60,
            exit_code: Some(0),
            secrets_read: false,
            cleanup_attempted: false,
            cleanup_succeeded: false,
            task_id: None,
            failure_class: None,
            fallback_agent: None,
            fallback_model: None,
            fallback_reason: None,
            fallback_attempts: Vec::new(),
            policy_source: "builtin".to_string(),
            policy_path: "builtin".to_string(),
            policy_sha256: "test-sha256".to_string(),
        };
        let receipt2 = orq_agent::receipt::DelegateReceipt {
            schema_version: 1,
            correlation_id: "ingest-cli-2".to_string(),
            agent: "agy".to_string(),
            model: "gemini-3.7-flash-high".to_string(),
            command: vec!["rtk".to_string(), "agy".to_string()],
            status: orq_agent::receipt::DelegateStatus::Failed,
            reason: Some("not_executed".to_string()),
            verdict: orq_agent::receipt::DelegateVerdict::NonUtil,
            evidence: "none".to_string(),
            stdout_tail: String::new(),
            stderr_tail: "failed".to_string(),
            started_at_unix: 1788523300,
            duration_ms: 10,
            timeout_seconds: 60,
            exit_code: Some(1),
            secrets_read: false,
            cleanup_attempted: false,
            cleanup_succeeded: false,
            task_id: None,
            failure_class: None,
            fallback_agent: None,
            fallback_model: None,
            fallback_reason: None,
            fallback_attempts: Vec::new(),
            policy_source: "builtin".to_string(),
            policy_path: "builtin".to_string(),
            policy_sha256: "test-sha256".to_string(),
        };
        store
            .insert_delegate_receipt(&receipt1, "delegate")
            .unwrap();
        store
            .insert_delegate_receipt(&receipt2, "delegate")
            .unwrap();
    }

    // Run score ingest-from-receipts
    let mut ingest_cmd = test_cmd("orq-agent");
    ingest_cmd
        .env("ORQ_STATE_DB", &db)
        .args([
            "score",
            "ingest-from-receipts",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"total_receipts_scanned\": 2"))
        .stdout(predicate::str::contains("\"records_ingested\": 2"))
        .stdout(predicate::str::contains("\"secrets_read\": false"));

    // Run score list
    let mut list_cmd = test_cmd("orq-agent");
    list_cmd
        .env("ORQ_STATE_DB", &db)
        .args([
            "score",
            "list",
            "--agent",
            "agy",
            "--model",
            "gemini-3.7-flash-high",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("ingest-cli-1"))
        .stdout(predicate::str::contains("ingest-cli-2"));

    // Run score aggregate
    let mut agg_cmd = test_cmd("orq-agent");
    agg_cmd
        .env("ORQ_STATE_DB", &db)
        .args([
            "score",
            "aggregate",
            "--agent",
            "agy",
            "--model",
            "gemini-3.7-flash-high",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"sample_count\": 2"))
        .stdout(predicate::str::contains("\"agent_id\": \"agy\""))
        .stdout(predicate::str::contains(
            "\"model_id\": \"gemini-3.7-flash-high\"",
        ))
        .stdout(predicate::str::contains("\"decay_weighted_score\""));
}

#[test]
fn delegate_auto_ingests_receipt_into_empirical_history() {
    let temp_dir = tempfile::tempdir().unwrap();
    let db = temp_dir.path().join("state.sqlite");

    Command::cargo_bin("orq-agent")
        .unwrap()
        .args([
            "delegate",
            "--task",
            "test auto ingest tras delegate",
            "--agent",
            "hermes",
            "--model",
            "deepseek-flash",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success();

    // No se corrio `orq score ingest-from-receipts` manualmente: el delegate
    // en si mismo debe haber disparado el ingest y poblado empirical_history.
    let store = orq_agent::state::open(Some(&db)).unwrap();
    let records = store
        .list_empirical_history(&orq_agent::state::EmpiricalHistoryFilter::default())
        .unwrap();
    assert!(
        !records.is_empty(),
        "empirical_history deberia tener al menos un registro tras delegate sin ingest manual"
    );
}

#[test]
fn orq_alias_supports_score_subcommands() {
    let mut cmd = Command::cargo_bin("orq").unwrap();
    cmd.args(["score", "weights", "--format", "json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"w1\": 0.3"))
        .stdout(predicate::str::contains("\"secrets_read\": false"));
}

#[test]
fn observer_emit_dry_run_outputs_expected_event_and_no_secrets() {
    let mut cmd = test_cmd("orq-agent");
    cmd.args(["observer", "emit", "--dry-run", "--format", "json"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "\"event_type\": \"agent.discovery.snapshot\"",
        ))
        .stdout(predicate::str::contains("\"status\": \"dry_run\""))
        .stdout(predicate::str::contains("\"secrets_read\": false"))
        .stdout(predicate::str::contains("X-Host-Token").not())
        .stdout(predicate::str::contains("host-token").not());
}

#[test]
fn observer_emit_dry_run_writes_output_file() {
    let temp_dir = tempfile::tempdir().unwrap();
    let out_file = temp_dir.path().join("observer-snapshot.json");

    let mut cmd = test_cmd("orq-agent");
    cmd.args([
        "observer",
        "emit",
        "--dry-run",
        "--output",
        out_file.to_str().unwrap(),
        "--format",
        "json",
    ])
    .assert()
    .success()
    .stdout(predicate::str::contains("\"status\": \"dry_run\""))
    .stdout(predicate::str::contains("\"secrets_read\": false"));

    assert!(out_file.exists());
    let file_content = fs::read_to_string(&out_file).unwrap();
    assert!(file_content.contains("\"event_type\": \"agent.discovery.snapshot\""));
    assert!(file_content.contains("\"verification_signature\": \"sha256:"));
    assert!(!file_content.contains("X-Host-Token"));
}

#[test]
fn observer_emit_fails_cleanly_on_missing_token_without_leak() {
    let non_existent_token = "/tmp/definitely-non-existent-token-xyz-987.token";
    let mut cmd = test_cmd("orq-agent");
    cmd.args([
        "observer",
        "emit",
        "--token-file",
        non_existent_token,
        "--format",
        "json",
    ])
    .assert()
    .failure()
    .stderr(predicate::str::contains("host token file not found"))
    .stderr(predicate::str::contains("X-Host-Token").not());
}

// --- Issue #175: isolated sandbox HOME + task_kind capability grants ---

#[test]
fn exec_confines_home_and_denies_inherited_env_by_default() {
    let real_home = tempfile::tempdir().unwrap();
    fs::write(
        real_home.path().join("sentinel-file.secret"),
        "must-not-leak",
    )
    .unwrap();

    let (_runner_dir, _runner) = make_runner(
        "confine-runner",
        "#!/usr/bin/env bash\necho \"REPORTED_HOME=$HOME\"\necho \"SENTINEL_VAR=${ORQ_TEST_SENTINEL_VAR:-absent}\"\n",
    );
    let task = temp_file_path("orq-agent-confine-task-");
    fs::write(&task, "hello confinement").unwrap();

    let home_capabilities = temp_file_path("orq-agent-confine-homecap-");
    fs::write(
        &home_capabilities,
        r#"{"schema_version":1,"adapters":{"confine-agent":{"home_paths":[]}}}"#,
    )
    .unwrap();
    let registry = temp_file_path("orq-agent-confine-registry-");
    fs::write(
        &registry,
        r#"{"schema_version":1,"adapters":[{"name":"confine-agent","binary":"confine-runner","status":"available","argv":["$MODEL","$TASK"]}]}"#,
    )
    .unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd_with_path("orq-agent", _runner_dir.path());
    cmd.env("HOME", real_home.path())
        .env("ORQ_TEST_SENTINEL_VAR", "leaked-secret-value")
        .env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "confine-agent",
            "--model",
            "confine-model",
            "--task-file",
            task.to_str().unwrap(),
            "--adapters-config",
            registry.to_str().unwrap(),
            "--home-capabilities-config",
            home_capabilities.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "5",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"succeeded\""))
        .stdout(predicate::str::contains("SENTINEL_VAR=absent"))
        .stdout(predicate::str::contains("leaked-secret-value").not())
        .stdout(
            predicate::str::contains(format!("REPORTED_HOME={}", real_home.path().display())).not(),
        );
}

#[test]
fn exec_home_sandbox_exposes_only_declared_paths() {
    let real_home = tempfile::tempdir().unwrap();
    fs::write(real_home.path().join("allowed.txt"), "allowed-content").unwrap();
    fs::write(real_home.path().join("forbidden.txt"), "forbidden-content").unwrap();

    let runner = fake_runner(
        "minimal-config-runner",
        "#!/usr/bin/env bash\ncat \"$HOME/allowed.txt\" 2>/dev/null || echo NO-ALLOWED\nif [ -f \"$HOME/forbidden.txt\" ]; then echo FORBIDDEN-PRESENT; else echo FORBIDDEN-ABSENT; fi\n",
    );
    let task = temp_file_path("orq-agent-minimal-task-");
    fs::write(&task, "hello minimal").unwrap();

    let home_capabilities = temp_file_path("orq-agent-minimal-homecap-");
    fs::write(
        &home_capabilities,
        r#"{"schema_version":1,"adapters":{"minimal-agent":{"home_paths":["allowed.txt"]}}}"#,
    )
    .unwrap();
    let registry = temp_file_path("orq-agent-minimal-registry-");
    fs::write(
        &registry,
        r#"{"schema_version":1,"adapters":[{"name":"minimal-agent","binary":"minimal-config-runner","status":"available","argv":["$MODEL","$TASK"]}]}"#,
    )
    .unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd("orq-agent");
    cmd.env("HOME", real_home.path())
        .env("ORQ_AGENT_BIN_MINIMAL_AGENT", runner)
        .env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "minimal-agent",
            "--model",
            "minimal-model",
            "--task-file",
            task.to_str().unwrap(),
            "--adapters-config",
            registry.to_str().unwrap(),
            "--home-capabilities-config",
            home_capabilities.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "5",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"succeeded\""))
        .stdout(predicate::str::contains("allowed-content"))
        .stdout(predicate::str::contains("FORBIDDEN-ABSENT"))
        .stdout(predicate::str::contains("forbidden-content").not());
}

#[test]
fn exec_unregistered_home_capability_adapter_fails_closed() {
    let real_home = tempfile::tempdir().unwrap();
    let runner = fake_runner(
        "undeclared-runner",
        "#!/usr/bin/env bash\necho should-not-run\n",
    );
    let task = temp_file_path("orq-agent-undeclared-task-");
    fs::write(&task, "hello undeclared").unwrap();

    // Home capabilities config that declares a *different* adapter, not "undeclared-agent".
    let home_capabilities = temp_file_path("orq-agent-undeclared-homecap-");
    fs::write(
        &home_capabilities,
        r#"{"schema_version":1,"adapters":{"some-other-agent":{"home_paths":[]}}}"#,
    )
    .unwrap();
    let registry = temp_file_path("orq-agent-undeclared-registry-");
    fs::write(
        &registry,
        r#"{"schema_version":1,"adapters":[{"name":"undeclared-agent","binary":"undeclared-runner","status":"available","argv":["$MODEL","$TASK"]}]}"#,
    )
    .unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd = test_cmd("orq-agent");
    cmd.env("HOME", real_home.path())
        .env("ORQ_AGENT_BIN_UNDECLARED_AGENT", runner)
        .env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "undeclared-agent",
            "--model",
            "undeclared-model",
            "--task-file",
            task.to_str().unwrap(),
            "--adapters-config",
            registry.to_str().unwrap(),
            "--home-capabilities-config",
            home_capabilities.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "5",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"invalid_request\""))
        .stdout(predicate::str::contains(
            "no home capability declared for adapter 'undeclared-agent'",
        ))
        .stdout(predicate::str::contains("should-not-run").not());
}

#[test]
fn exec_cleans_up_sandbox_home_after_success_and_failure() {
    let sandbox_root = tempfile::tempdir().unwrap();
    let real_home = tempfile::tempdir().unwrap();
    let runner_ok = fake_runner("cleanup-ok-runner", "#!/usr/bin/env bash\necho done-ok\n");
    let runner_fail = fake_runner(
        "cleanup-fail-runner",
        "#!/usr/bin/env bash\necho failing-on-purpose >&2\nexit 1\n",
    );
    let registry = temp_file_path("orq-agent-cleanup-registry-");
    fs::write(
        &registry,
        r#"{"schema_version":1,"adapters":[
            {"name":"cleanup-agent-ok","binary":"cleanup-ok-runner","status":"available","argv":["$MODEL","$TASK"]},
            {"name":"cleanup-agent-fail","binary":"cleanup-fail-runner","status":"available","argv":["$MODEL","$TASK"]}
        ]}"#,
    )
    .unwrap();
    let home_capabilities = temp_file_path("orq-agent-cleanup-homecap-");
    fs::write(
        &home_capabilities,
        r#"{"schema_version":1,"adapters":{"cleanup-agent-ok":{"home_paths":[]},"cleanup-agent-fail":{"home_paths":[]}}}"#,
    )
    .unwrap();
    let task = temp_file_path("orq-agent-cleanup-task-");
    fs::write(&task, "hello cleanup").unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd_ok = test_cmd("orq-agent");
    cmd_ok
        .env("HOME", real_home.path())
        .env("ORQ_SANDBOX_HOME_ROOT", sandbox_root.path())
        .env("ORQ_AGENT_BIN_CLEANUP_AGENT_OK", runner_ok)
        .env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "cleanup-agent-ok",
            "--model",
            "cleanup-model",
            "--task-file",
            task.to_str().unwrap(),
            "--adapters-config",
            registry.to_str().unwrap(),
            "--home-capabilities-config",
            home_capabilities.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "5",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"succeeded\""))
        .stdout(predicate::str::contains("\"cleanup_attempted\": true"))
        .stdout(predicate::str::contains("\"cleanup_succeeded\": true"));

    let mut cmd_fail = test_cmd("orq-agent");
    cmd_fail
        .env("HOME", real_home.path())
        .env("ORQ_SANDBOX_HOME_ROOT", sandbox_root.path())
        .env("ORQ_AGENT_BIN_CLEANUP_AGENT_FAIL", runner_fail)
        .env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "cleanup-agent-fail",
            "--model",
            "cleanup-model",
            "--task-file",
            task.to_str().unwrap(),
            "--adapters-config",
            registry.to_str().unwrap(),
            "--home-capabilities-config",
            home_capabilities.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "5",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"failed\""))
        .stdout(predicate::str::contains("\"cleanup_attempted\": true"))
        .stdout(predicate::str::contains("\"cleanup_succeeded\": true"));

    let sandboxes_dir = sandbox_root.path().join("orq-agent-sandboxes");
    let remaining: Vec<_> = fs::read_dir(&sandboxes_dir)
        .map(|entries| entries.filter_map(|e| e.ok()).collect())
        .unwrap_or_default();
    assert!(
        remaining.is_empty(),
        "sandbox HOME directories were not cleaned up: {:?}",
        remaining
    );
}

#[test]
fn exec_grants_env_only_for_declared_task_kind() {
    let real_home = tempfile::tempdir().unwrap();
    let runner = fake_runner(
        "cap-runner",
        "#!/usr/bin/env bash\necho \"CAP=${ORQ_TEST_CAP_VAR:-absent}\"\n",
    );
    let task = temp_file_path("orq-agent-cap-task-");
    fs::write(&task, "hello capability").unwrap();

    let registry = temp_file_path("orq-agent-cap-registry-");
    fs::write(
        &registry,
        r#"{"schema_version":1,"adapters":[{"name":"cap-agent","binary":"cap-runner","status":"available","argv":["$MODEL","$TASK"]}]}"#,
    )
    .unwrap();
    let home_capabilities = temp_file_path("orq-agent-cap-homecap-");
    fs::write(
        &home_capabilities,
        r#"{"schema_version":1,"adapters":{"cap-agent":{"home_paths":[]}}}"#,
    )
    .unwrap();
    let task_capabilities = temp_file_path("orq-agent-cap-taskcap-");
    fs::write(
        &task_capabilities,
        r#"{"schema_version":1,"task_kinds":{"granted-kind":{"env_passthrough":["ORQ_TEST_CAP_VAR"]}}}"#,
    )
    .unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");

    let mut cmd_granted = test_cmd("orq-agent");
    cmd_granted
        .env("HOME", real_home.path())
        .env("ORQ_TEST_CAP_VAR", "visible-value")
        .env("ORQ_AGENT_BIN_CAP_AGENT", &runner)
        .env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "cap-agent",
            "--model",
            "cap-model",
            "--task-file",
            task.to_str().unwrap(),
            "--adapters-config",
            registry.to_str().unwrap(),
            "--home-capabilities-config",
            home_capabilities.to_str().unwrap(),
            "--task-capabilities-config",
            task_capabilities.to_str().unwrap(),
            "--task-kind",
            "granted-kind",
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "5",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("CAP=visible-value"));

    let mut cmd_denied = test_cmd("orq-agent");
    cmd_denied
        .env("HOME", real_home.path())
        .env("ORQ_TEST_CAP_VAR", "visible-value")
        .env("ORQ_AGENT_BIN_CAP_AGENT", &runner)
        .env("ORQ_STATE_DB", &db)
        .args([
            "exec",
            "--agent",
            "cap-agent",
            "--model",
            "cap-model",
            "--task-file",
            task.to_str().unwrap(),
            "--adapters-config",
            registry.to_str().unwrap(),
            "--home-capabilities-config",
            home_capabilities.to_str().unwrap(),
            "--task-capabilities-config",
            task_capabilities.to_str().unwrap(),
            "--task-kind",
            "other-kind",
            "--db-path",
            db.to_str().unwrap(),
            "--timeout",
            "5",
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("CAP=absent"));
}

#[test]
fn coordination_cli_upserts_filters_and_rebuilds_idempotently() {
    let temp_dir = tempfile::tempdir().unwrap();
    let db = temp_dir.path().join("state.sqlite");
    let set_args = [
        "coord-set",
        "--project",
        "agent-orchestrator",
        "--active-issue",
        "171",
        "--active-pr",
        "",
        "--branch",
        "dev-171",
        "--agent-id",
        "hermes",
        "--model-id",
        "deepseek-flash",
        "--runtime",
        "orq-agent",
        "--receipt",
        "receipt-171",
        "--status",
        "running",
        "--next-action",
        "run tests",
        "--timestamp",
        "1700000000",
        "--source-evidence",
        "delegate_receipts:receipt-171",
        "--db-path",
        db.to_str().unwrap(),
        "--format",
        "json",
    ];
    Command::cargo_bin("orq-agent")
        .unwrap()
        .args(set_args)
        .assert()
        .success()
        .stdout(predicate::str::contains("\"active_issue\": \"171\""));

    Command::cargo_bin("orq-agent")
        .unwrap()
        .args([
            "coord-get",
            "--project",
            "agent-orchestrator",
            "--status",
            "running",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("delegate_receipts:receipt-171"));

    for _ in 0..2 {
        Command::cargo_bin("orq-agent")
            .unwrap()
            .args([
                "coord-rebuild",
                "--db-path",
                db.to_str().unwrap(),
                "--format",
                "json",
            ])
            .assert()
            .success()
            .stdout(predicate::str::contains("\"receipt\": \"receipt-171\""));
    }
}

#[test]
fn delegate_projects_coordination_with_receipt_evidence() {
    let temp_dir = tempfile::tempdir().unwrap();
    let db = temp_dir.path().join("state.sqlite");
    Command::cargo_bin("orq-agent")
        .unwrap()
        .args([
            "delegate",
            "--task",
            "test projection",
            "--agent",
            "hermes",
            "--model",
            "deepseek-flash",
            "--coord-project",
            "agent-orchestrator",
            "--coord-issue",
            "171",
            "--coord-branch",
            "dev-171",
            "--coord-next-action",
            "execute task",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success();
    Command::cargo_bin("orq-agent")
        .unwrap()
        .args([
            "coord-get",
            "--project",
            "agent-orchestrator",
            "--active-issue",
            "171",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"queued\""))
        .stdout(predicate::str::contains("delegate_receipts:orq-delegate-"));
}

#[test]
fn coordination_cli_rejects_invalid_status() {
    let temp_dir = tempfile::tempdir().unwrap();
    let db = temp_dir.path().join("state.sqlite");
    Command::cargo_bin("orq-agent")
        .unwrap()
        .args([
            "coord-set",
            "--project",
            "p",
            "--active-issue",
            "171",
            "--branch",
            "b",
            "--agent-id",
            "a",
            "--model-id",
            "m",
            "--runtime",
            "orq-agent",
            "--receipt",
            "r",
            "--status",
            "unknown",
            "--next-action",
            "stop",
            "--source-evidence",
            "receipt:r",
            "--db-path",
            db.to_str().unwrap(),
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("invalid coordination status"));
}

#[test]
fn coordination_cli_set_get_incluye_handoff_id_y_effort() {
    let temp_dir = tempfile::tempdir().unwrap();
    let db = temp_dir.path().join("state.sqlite");
    let set_args = [
        "coord-set",
        "--project",
        "agent-orchestrator",
        "--active-issue",
        "279",
        "--active-pr",
        "",
        "--branch",
        "dev-ca2-coord-campos",
        "--agent-id",
        "hermes",
        "--model-id",
        "nemotron",
        "--runtime",
        "orq-agent",
        "--receipt",
        "receipt-279",
        "--status",
        "running",
        "--next-action",
        "correr pruebas",
        "--timestamp",
        "1700000000",
        "--source-evidence",
        "issue:279",
        "--handoff-id",
        "H1",
        "--effort",
        "high",
        "--db-path",
        db.to_str().unwrap(),
        "--format",
        "json",
    ];
    Command::cargo_bin("orq-agent")
        .unwrap()
        .args(set_args)
        .assert()
        .success()
        .stdout(predicate::str::contains("\"handoff_id\": \"H1\""))
        .stdout(predicate::str::contains("\"effort\": \"high\""));

    // Sin los campos nuevos: ambos quedan vacios.
    let set_args_vacios = [
        "coord-set",
        "--project",
        "agent-orchestrator",
        "--active-issue",
        "280",
        "--active-pr",
        "",
        "--branch",
        "dev-280",
        "--agent-id",
        "hermes",
        "--model-id",
        "nemotron",
        "--runtime",
        "orq-agent",
        "--receipt",
        "receipt-280",
        "--status",
        "queued",
        "--next-action",
        "planear",
        "--source-evidence",
        "handoff:2026-12-12-orq-ca2",
        "--db-path",
        db.to_str().unwrap(),
        "--format",
        "json",
    ];
    Command::cargo_bin("orq-agent")
        .unwrap()
        .args(set_args_vacios)
        .assert()
        .success()
        .stdout(predicate::str::contains("\"handoff_id\": \"\""))
        .stdout(predicate::str::contains("\"effort\": \"\""));

    // coord-get filtra por handoff_id y devuelve ambos campos.
    Command::cargo_bin("orq-agent")
        .unwrap()
        .args([
            "coord-get",
            "--project",
            "agent-orchestrator",
            "--handoff-id",
            "H1",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"active_issue\": \"279\""))
        .stdout(predicate::str::contains("\"effort\": \"high\""));
}

#[test]
fn exec_plan_mode_emits_receipt_without_running_or_spending() {
    let runner_path = fake_runner(
        "hermes-plan-runner",
        "#!/usr/bin/env bash\necho 'SPAWNED'\nexit 1\n",
    );
    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");
    let task_file = state_dir.path().join("task.md");
    std::fs::write(&task_file, "plan only task").unwrap();

    let output = Command::cargo_bin("orq-agent")
        .unwrap()
        .env("ORQ_AGENT_BIN_HERMES", &runner_path)
        .env(
            "PATH",
            format!(
                "{}:{}",
                fake_runner_dir().display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        )
        .args([
            "exec",
            "--agent",
            "hermes",
            "--model",
            "model-1",
            "--task-file",
            task_file.to_str().unwrap(),
            "--plan",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .unwrap();

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    let json: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(json["status"], "planned");
    assert_eq!(json["executed"], false);
    assert!(json["plan_hash"].is_string());
    assert!(json["command"].is_array());
    assert_eq!(json["stdout_tail"], "");
    assert_eq!(json["stderr_tail"], "");
}

#[test]
fn exec_apply_mode_executes_plan_and_records_spend() {
    let runner_dir = tempfile::tempdir().unwrap();
    let runner_path = runner_dir.path().join("hermes");
    fs::write(
        &runner_path,
        "#!/usr/bin/env bash\necho 'EXECUTED OK'\nexit 0\n",
    )
    .unwrap();
    let mut perms = fs::metadata(&runner_path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&runner_path, perms).unwrap();

    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");
    let task_file = state_dir.path().join("task.md");
    std::fs::write(&task_file, "apply task").unwrap();

    let runner_path_env = format!(
        "{}:{}",
        runner_dir.path().display(),
        std::env::var("PATH").unwrap_or_default()
    );

    // 1. Emit plan receipt
    let plan_output = Command::cargo_bin("orq-agent")
        .unwrap()
        .env("PATH", &runner_path_env)
        .args([
            "exec",
            "--agent",
            "hermes",
            "--model",
            "model-1",
            "--task-file",
            task_file.to_str().unwrap(),
            "--plan",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(plan_output.status.success());
    let plan_file = state_dir.path().join("plan.json");
    std::fs::write(&plan_file, &plan_output.stdout).unwrap();

    // 2. Apply the plan receipt
    let apply_output = Command::cargo_bin("orq-agent")
        .unwrap()
        .env("PATH", &runner_path_env)
        .args([
            "exec",
            "--apply",
            plan_file.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .unwrap();

    assert!(apply_output.status.success());
    let stdout = String::from_utf8(apply_output.stdout).unwrap();
    let json: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(json["status"], "succeeded");
    assert_eq!(json["executed"], true);
    assert_eq!(json["exit_code"], 0);
    assert!(json["stdout_tail"]
        .as_str()
        .unwrap()
        .contains("EXECUTED OK"));
}

#[test]
fn exec_apply_mode_rejects_tampered_plan_hash() {
    let runner_dir = tempfile::tempdir().unwrap();
    let runner_path = runner_dir.path().join("hermes");
    fs::write(
        &runner_path,
        "#!/usr/bin/env bash\necho 'SHOULD NOT RUN'\nexit 0\n",
    )
    .unwrap();
    let mut perms = fs::metadata(&runner_path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&runner_path, perms).unwrap();

    let state_dir = tempfile::tempdir().unwrap();
    let db = state_dir.path().join("state.sqlite");
    let task_file = state_dir.path().join("task.md");
    std::fs::write(&task_file, "tamper test").unwrap();

    let runner_path_env = format!(
        "{}:{}",
        runner_dir.path().display(),
        std::env::var("PATH").unwrap_or_default()
    );

    // 1. Emit plan receipt
    let plan_output = Command::cargo_bin("orq-agent")
        .unwrap()
        .env("PATH", &runner_path_env)
        .args([
            "exec",
            "--agent",
            "hermes",
            "--model",
            "model-1",
            "--task-file",
            task_file.to_str().unwrap(),
            "--plan",
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(plan_output.status.success());

    // 2. Tamper the plan receipt (modify command)
    let mut json: serde_json::Value = serde_json::from_slice(&plan_output.stdout).unwrap();
    json["command"] = serde_json::json!(["rm", "-rf", "/"]);
    let tampered_file = state_dir.path().join("tampered_plan.json");
    std::fs::write(&tampered_file, serde_json::to_string(&json).unwrap()).unwrap();

    // 3. Applying tampered plan should fail with InvalidRequest
    let apply_output = Command::cargo_bin("orq-agent")
        .unwrap()
        .env("PATH", &runner_path_env)
        .args([
            "exec",
            "--apply",
            tampered_file.to_str().unwrap(),
            "--db-path",
            db.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .unwrap();

    assert!(apply_output.status.success());
    let stdout = String::from_utf8(apply_output.stdout).unwrap();
    let resp: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(resp["status"], "invalid_request");
    assert_eq!(resp["executed"], false);
    assert!(resp["policy_reason"]
        .as_str()
        .unwrap()
        .contains("verification failed"));
}

#[test]
fn policy_separated_gated_adapter_approval_enforcement() {
    let runner_path = fake_runner(
        "claude-gated-runner",
        "#!/usr/bin/env bash\necho 'ORQ_SMOKE_OK agent=claude-code model=model-1'\n",
    );
    let state_dir = tempfile::tempdir().unwrap();
    let task_file = state_dir.path().join("task.md");
    std::fs::write(&task_file, "policy test").unwrap();

    let runner_path_env = runner_search_path();

    // 1. Without approval flags -> blocked
    let out1 = Command::cargo_bin("orq-agent")
        .unwrap()
        .env("ORQ_AGENT_BIN_CLAUDE_CODE", &runner_path)
        .env("PATH", &runner_path_env)
        .args([
            "exec",
            "--agent",
            "claude-code",
            "--model",
            "model-1",
            "--task-file",
            task_file.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    let resp1: serde_json::Value = serde_json::from_slice(&out1.stdout).unwrap();
    assert_eq!(resp1["status"], "blocked");
    assert_eq!(resp1["executed"], false);
    assert!(resp1["policy_reason"].as_str().unwrap().contains("gated"));

    // 2. With allow-gated-adapter but missing approve-reason -> blocked
    let out2 = Command::cargo_bin("orq-agent")
        .unwrap()
        .env("ORQ_AGENT_BIN_CLAUDE_CODE", &runner_path)
        .env("PATH", &runner_path_env)
        .args([
            "exec",
            "--agent",
            "claude-code",
            "--model",
            "model-1",
            "--task-file",
            task_file.to_str().unwrap(),
            "--allow-gated-adapter",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    let resp2: serde_json::Value = serde_json::from_slice(&out2.stdout).unwrap();
    assert_eq!(resp2["status"], "blocked");
    assert!(resp2["policy_reason"]
        .as_str()
        .unwrap()
        .contains("requires a non-empty reason"));

    // 3. With allow-gated-adapter AND approve-reason -> allowed / executed
    let out3 = Command::cargo_bin("orq-agent")
        .unwrap()
        .env("ORQ_AGENT_BIN_CLAUDE_CODE", &runner_path)
        .env("PATH", &runner_path_env)
        .args([
            "exec",
            "--agent",
            "claude-code",
            "--model",
            "model-1",
            "--task-file",
            task_file.to_str().unwrap(),
            "--allow-gated-adapter",
            "--approve-reason",
            "authorized for maintenance",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    let resp3: serde_json::Value = serde_json::from_slice(&out3.stdout).unwrap();
    assert_eq!(resp3["status"], "succeeded");
    assert_eq!(resp3["executed"], true);
}

#[test]
fn policy_separated_restricted_model_approval_enforcement() {
    let runner_path = fake_runner(
        "hermes-model-runner",
        "#!/usr/bin/env bash\necho 'ORQ_SMOKE_OK agent=hermes model=claude-3-opus-20240229'\n",
    );
    let state_dir = tempfile::tempdir().unwrap();
    let task_file = state_dir.path().join("task.md");
    std::fs::write(&task_file, "model test").unwrap();

    let policy_file = state_dir.path().join("policy.json");
    let policy_json = r#"{
        "schema_version": 1,
        "approval_required_model_patterns": ["opus", "claude-3-opus"],
        "blocked_adapter_statuses": [],
        "gated_adapter_statuses": []
    }"#;
    std::fs::write(&policy_file, policy_json).unwrap();

    let runner_path_env = runner_search_path();

    // 1. Gated model without approval -> blocked
    let out1 = Command::cargo_bin("orq-agent")
        .unwrap()
        .env("ORQ_AGENT_BIN_HERMES", &runner_path)
        .env("PATH", &runner_path_env)
        .args([
            "exec",
            "--agent",
            "hermes",
            "--model",
            "claude-3-opus-20240229",
            "--task-file",
            task_file.to_str().unwrap(),
            "--policy-config",
            policy_file.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    let resp1: serde_json::Value = serde_json::from_slice(&out1.stdout).unwrap();
    assert_eq!(resp1["status"], "blocked");
    assert!(resp1["policy_reason"]
        .as_str()
        .unwrap()
        .contains("requires explicit human approval"));

    // 2. Passing allow-gated-adapter DOES NOT approve restricted model -> still blocked!
    let out2 = Command::cargo_bin("orq-agent")
        .unwrap()
        .env("ORQ_AGENT_BIN_HERMES", &runner_path)
        .env("PATH", &runner_path_env)
        .args([
            "exec",
            "--agent",
            "hermes",
            "--model",
            "claude-3-opus-20240229",
            "--task-file",
            task_file.to_str().unwrap(),
            "--policy-config",
            policy_file.to_str().unwrap(),
            "--allow-gated-adapter",
            "--approve-reason",
            "approved adapter only",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    let resp2: serde_json::Value = serde_json::from_slice(&out2.stdout).unwrap();
    assert_eq!(resp2["status"], "blocked");
    assert!(resp2["policy_reason"]
        .as_str()
        .unwrap()
        .contains("requires explicit human approval"));

    // 3. Passing approve-model for a different model -> still blocked
    let out3 = Command::cargo_bin("orq-agent")
        .unwrap()
        .env("ORQ_AGENT_BIN_HERMES", &runner_path)
        .env("PATH", &runner_path_env)
        .args([
            "exec",
            "--agent",
            "hermes",
            "--model",
            "claude-3-opus-20240229",
            "--task-file",
            task_file.to_str().unwrap(),
            "--policy-config",
            policy_file.to_str().unwrap(),
            "--approve-model",
            "some-other-model",
            "--approve-reason",
            "approved other",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    let resp3: serde_json::Value = serde_json::from_slice(&out3.stdout).unwrap();
    assert_eq!(resp3["status"], "blocked");
    assert!(resp3["policy_reason"]
        .as_str()
        .unwrap()
        .contains("requires explicit human approval"));

    // 4. Passing matching approve-model and approve-reason -> allowed / executed
    let out4 = Command::cargo_bin("orq-agent")
        .unwrap()
        .env("ORQ_AGENT_BIN_HERMES", &runner_path)
        .env("PATH", &runner_path_env)
        .args([
            "exec",
            "--agent",
            "hermes",
            "--model",
            "claude-3-opus-20240229",
            "--task-file",
            task_file.to_str().unwrap(),
            "--policy-config",
            policy_file.to_str().unwrap(),
            "--approve-model",
            "claude-3-opus-20240229",
            "--approve-reason",
            "deep reasoning task approved",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    let resp4: serde_json::Value = serde_json::from_slice(&out4.stdout).unwrap();
    assert_eq!(resp4["status"], "succeeded");
    assert_eq!(resp4["executed"], true);
}

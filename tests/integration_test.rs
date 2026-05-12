use std::fs;
use std::process::Command;
use tempfile::TempDir;

fn nanoconf_bin() -> &'static str {
    env!("CARGO_BIN_EXE_nanoconf")
}

fn run_nanoconf(
    subcommand: &str,
    args: &[&str],
    config_path: &std::path::Path,
) -> std::process::Output {
    let mut cmd = Command::new(nanoconf_bin());
    cmd.arg(subcommand);
    cmd.args(["-c", &config_path.to_string_lossy()]);
    cmd.args(args);
    cmd.output().expect("Failed to execute nanoconf")
}

fn run_nanoconf_raw(args: &[&str]) -> std::process::Output {
    let mut cmd = Command::new(nanoconf_bin());
    cmd.args(args);
    cmd.output().expect("Failed to execute nanoconf")
}

#[test]
fn test_get_existing_value() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{"name":"test","value":42}"#).unwrap();

    let output = run_nanoconf("get", &["name"], &config_path);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("test"));
}

#[test]
fn test_get_nested_value() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{"a":{"b":{"c":"deep"}}}"#).unwrap();

    let output = run_nanoconf("get", &["a.b.c"], &config_path);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("deep"));
}

#[test]
fn test_get_nonexistent_path() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{"name":"test"}"#).unwrap();

    let output = run_nanoconf("get", &["nonexistent"], &config_path);
    assert!(!output.status.success());
}

#[test]
fn test_set_new_value() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{"name":"original"}"#).unwrap();

    let output = run_nanoconf("set", &["name", "updated"], &config_path);
    assert!(output.status.success());

    let content = fs::read_to_string(&config_path).unwrap();
    assert!(content.contains("updated"));
}

#[test]
fn test_set_nested_value() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{"a":{"b":{"c":"old"}}}"#).unwrap();

    let output = run_nanoconf("set", &["a.b.c", "new"], &config_path);
    assert!(output.status.success());

    let content = fs::read_to_string(&config_path).unwrap();
    assert!(content.contains("new"));
    assert!(!content.contains("old"));
}

#[test]
fn test_set_creates_missing_path() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{}"#).unwrap();

    let output = run_nanoconf("set", &["a.b.c", "new"], &config_path);
    assert!(output.status.success());

    let content = fs::read_to_string(&config_path).unwrap();
    assert!(content.contains("new"));
}

#[test]
fn test_set_creates_missing_array_path() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{}"#).unwrap();

    let output = run_nanoconf(
        "set",
        &["channels.websocket.allowFrom[0]", "*"],
        &config_path,
    );
    assert!(output.status.success());

    let content = fs::read_to_string(&config_path).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();
    assert_eq!(
        parsed,
        serde_json::json!({"channels": {"websocket": {"allowFrom": ["*"]}}})
    );
}

#[test]
fn test_set_creates_object_inside_missing_array() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{}"#).unwrap();

    let output = run_nanoconf("set", &["users[0].name", "Alice"], &config_path);
    assert!(output.status.success());

    let content = fs::read_to_string(&config_path).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();
    assert_eq!(parsed, serde_json::json!({"users": [{"name": "Alice"}]}));
}

#[test]
fn test_set_boolean_value() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{}"#).unwrap();

    run_nanoconf("set", &["enabled", "true"], &config_path);
    let content = fs::read_to_string(&config_path).unwrap();
    assert!(content.contains("true"));

    run_nanoconf("set", &["disabled", "false"], &config_path);
    let content = fs::read_to_string(&config_path).unwrap();
    assert!(content.contains("false"));
}

#[test]
fn test_set_number_value() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{}"#).unwrap();

    run_nanoconf("set", &["count", "42"], &config_path);
    let content = fs::read_to_string(&config_path).unwrap();
    assert!(content.contains("42"));
}

#[test]
fn test_set_null_value() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{"key":"value"}"#).unwrap();

    run_nanoconf("set", &["key", "null"], &config_path);
    let content = fs::read_to_string(&config_path).unwrap();
    assert!(content.contains("null"));
}

#[test]
fn test_list_root() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{"a":{"x":1},"b":{"y":2}}"#).unwrap();

    let output = run_nanoconf("list", &[], &config_path);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("a"));
    assert!(stdout.contains("a.x"));
    assert!(stdout.contains("b"));
    assert!(stdout.contains("b.y"));
}

#[test]
fn test_list_nested() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{"a":{"b":{"c":1,"d":2}}}"#).unwrap();

    let output = run_nanoconf("list", &["a.b"], &config_path);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("c"));
    assert!(stdout.contains("d"));
    assert!(!stdout.contains("a"));
}

#[test]
fn test_dry_run() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{"name":"original"}"#).unwrap();

    let output = run_nanoconf("set", &["--dry-run", "name", "changed"], &config_path);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("Dry run"));

    let content = fs::read_to_string(&config_path).unwrap();
    assert!(content.contains("original"));
    assert!(!content.contains("changed"));
}

#[test]
fn test_path_traversal_blocked() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{"name":"test"}"#).unwrap();

    let output = run_nanoconf("get", &["../other"], &config_path);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("traversal"));
}

#[test]
fn test_path_traversal_blocked_dotdot() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{"name":"test"}"#).unwrap();

    let output = run_nanoconf("get", &["foo..bar"], &config_path);
    assert!(!output.status.success());
}

#[test]
fn test_array_index_access() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{"items":["first","second","third"]}"#).unwrap();

    let output = run_nanoconf("get", &["items[0]"], &config_path);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("first"));

    let output = run_nanoconf("get", &["items[2]"], &config_path);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("third"));
}

#[test]
fn test_array_index_out_of_bounds() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{"items":["first"]}"#).unwrap();

    let output = run_nanoconf("get", &["items[5]"], &config_path);
    assert!(!output.status.success());
}

#[test]
fn test_set_array_index() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{"items":["old","values"]}"#).unwrap();

    let output = run_nanoconf("set", &["items[0]", "new"], &config_path);
    assert!(output.status.success());

    let content = fs::read_to_string(&config_path).unwrap();
    assert!(content.contains("new"));
    assert!(!content.contains("old"));
}

#[test]
fn test_mixed_path_with_array() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(
        &config_path,
        r#"{"users":[{"name":"Alice"},{"name":"Bob"}]}"#,
    )
    .unwrap();

    let output = run_nanoconf("get", &["users[1].name"], &config_path);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Bob"));
}

#[test]
fn test_empty_config_created() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");

    let output = run_nanoconf("list", &[], &config_path);
    assert!(output.status.success());
}

#[test]
fn test_empty_string_filtered_in_get() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{"key":"","filled":"value"}"#).unwrap();

    let output = run_nanoconf("get", &[""], &config_path);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("\"key\""));
    assert!(stdout.contains("filled"));
}

#[test]
fn test_concurrent_lock_safety() {
    use std::sync::Arc;
    use std::thread;

    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{"counter":0}"#).unwrap();

    let config_path = Arc::new(config_path);
    let mut handles = vec![];

    for _ in 0..4 {
        let path = config_path.clone();
        let handle = thread::spawn(move || {
            run_nanoconf("set", &["counter", "1"], &path);
        });
        handles.push(handle);
    }

    for handle in handles {
        handle.join().unwrap();
    }

    let content = fs::read_to_string(config_path.as_ref()).unwrap();
    assert!(content.contains("1"));
}

#[test]
fn test_set_uses_stable_sidecar_lock() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{}"#).unwrap();

    let output = run_nanoconf("set", &["key", "value"], &config_path);
    assert!(output.status.success());

    assert!(temp.path().join("config.json.lock").exists());
}

#[test]
fn test_atomic_write_integrity() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{"initial":true}"#).unwrap();

    run_nanoconf("set", &["updated", "yes"], &config_path);

    let content = fs::read_to_string(&config_path).unwrap();
    assert!(content.contains("updated"));
    assert!(content.contains("yes"));

    let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();
    assert!(parsed.is_object());
}

#[test]
fn test_diff_missing_input_fails() {
    let temp = TempDir::new().unwrap();
    let missing_path = temp.path().join("missing.json");
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{"key":"value"}"#).unwrap();

    let output = run_nanoconf_raw(&[
        "diff",
        &missing_path.to_string_lossy(),
        &config_path.to_string_lossy(),
    ]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("does not exist"));
}

#[test]
fn test_migrate_missing_input_fails() {
    let temp = TempDir::new().unwrap();
    let missing_path = temp.path().join("missing.json");
    let config_path = temp.path().join("config.json");
    let out_path = temp.path().join("out.json");
    fs::write(&config_path, r#"{"key":"value"}"#).unwrap();

    let output = run_nanoconf_raw(&[
        "migrate",
        "--old",
        &missing_path.to_string_lossy(),
        "--new",
        &config_path.to_string_lossy(),
        "--out",
        &out_path.to_string_lossy(),
    ]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("does not exist"));
}

#[test]
fn test_list_array_returns_indices() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{"items":["a","b","c"]}"#).unwrap();

    let output = run_nanoconf("list", &["items"], &config_path);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("0"));
    assert!(stdout.contains("1"));
    assert!(stdout.contains("2"));
}

#[test]
fn test_set_nested_array_index() {
    let temp = TempDir::new().unwrap();
    let config_path = temp.path().join("config.json");
    fs::write(&config_path, r#"{"matrix":[[1,2],[3,4]]}"#).unwrap();

    let output = run_nanoconf("set", &["matrix[0][1]", "99"], &config_path);
    assert!(output.status.success());

    let output = run_nanoconf("get", &["matrix[0][1]"], &config_path);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("99"));
}

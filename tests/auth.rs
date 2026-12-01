mod support;
use support::*;
#[test]
fn missing_credentials() {
    let s = Server::new(vec![]);
    let o = s.run_input(&["issue", "list"], None, false);
    assert_eq!(o.status.code(), Some(3));
    assert_eq!(s.count(), 0);
}
#[cfg(unix)]
#[test]
fn explicit_workspace_uses_stored_credential_over_environment() {
    let d = tempfile::tempdir().unwrap();
    stored_workspaces(d.path(), &[("mondrio", "mondrio-test-key")]);
    let s = Server::new(vec![(
        200,
        serde_json::json!({"data":{"viewer":{"id":"u"},"organization":{"id":"o","name":"Mondrio","urlKey":"mondrio"}}}),
    )]);
    let o = run_in(
        &s,
        d.path(),
        &["--workspace", "mondrio", "auth", "status", "--check"],
        true,
        Some("file"),
    );
    assert!(o.status.success(), "{:?}", value(&o));
    assert_eq!(value(&o)["data"]["organization"]["url_key"], "mondrio");
    assert_eq!(*s.authorizations.lock().unwrap(), ["mondrio-test-key"]);
}
#[test]
fn import_requires_explicit_workspace() {
    let s = Server::new(vec![]);
    let o = s.run_input(&["auth", "import-linear"], None, false);
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(s.count(), 0);
}
#[test]
fn auth_status_uses_normalized_fields() {
    let s = Server::new(vec![(
        200,
        serde_json::json!({"data":{"viewer":{"id":"u"},"organization":{"id":"o","name":"Org","urlKey":"workspace"}}}),
    )]);
    let o = s.run(&["auth", "status", "--check"]);
    assert!(o.status.success());
    assert_eq!(value(&o)["data"]["organization"]["url_key"], "workspace");
}

#[test]
fn inventory_explains_environment_key_even_without_stored_workspaces() {
    let s = Server::new(vec![]);
    let o = s.run(&["auth", "status"]);
    assert!(o.status.success(), "{:?}", value(&o));
    let v = value(&o);
    assert_eq!(v["data"]["active_credential_source"], "LINEAR_API_KEY");
    assert!(
        v["data"]["workspace_hint"]
            .as_str()
            .unwrap()
            .contains("auth status --check")
    );
    assert!(
        v["data"]["workspace_hint"]
            .as_str()
            .unwrap()
            .contains("--workspace SLUG")
    );
    assert_eq!(s.count(), 0);
}

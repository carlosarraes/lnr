#![cfg(unix)]
mod support;
use serde_json::{Value, json};
use support::*;

const ENV: &str = "secret-test-key";
const MONDRIO: &str = "mondrio-test-key";

fn teams(url_key: &str, keys: &[&str]) -> Value {
    let nodes: Vec<_> = keys
        .iter()
        .map(|k| json!({"id":format!("t-{k}"),"key":k,"name":k}))
        .collect();
    json!({"data":{"organization":{"name":url_key,"urlKey":url_key},"teams":page(json!(nodes),false,None)}})
}
fn issue(identifier: &str) -> Value {
    json!({"data":{"issue":{
        "id":"i","identifier":identifier,"title":"Fix login","description":null,
        "state":{"id":"s","name":"Todo","type":"unstarted"},"assignee":null,
        "relations":page(json!([]),false,None),"inverseRelations":page(json!([]),false,None),
        "labels":{"nodes":[]},"comments":page(json!([]),false,None)
    }}})
}
fn auths(s: &Server) -> Vec<String> {
    s.authorizations.lock().unwrap().clone()
}
fn personal_and_mondrio() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    stored_workspaces(d.path(), &[("mondrio", MONDRIO)]);
    d
}
fn probes() -> Vec<(u16, Value)> {
    vec![
        (200, teams("carraes", &["CAR"])),
        (200, teams("mondrio", &["MON", "PROD"])),
    ]
}

#[test]
fn issue_key_prefix_selects_the_stored_workspace_that_owns_the_team() {
    let d = personal_and_mondrio();
    let mut replies = probes();
    replies.push((200, issue("MON-1")));
    let s = Server::new(replies);
    let o = run_in(
        &s,
        d.path(),
        &["issue", "view", "mon-1"],
        true,
        Some("file"),
    );
    assert!(o.status.success(), "{:?}", value(&o));
    assert_eq!(value(&o)["data"]["identifier"], "MON-1");
    assert_eq!(auths(&s), [ENV, MONDRIO, MONDRIO]);
    let cache = std::fs::read_to_string(d.path().join("cache/lnr/teams.json")).unwrap();
    assert!(!cache.contains(ENV) && !cache.contains(MONDRIO), "{cache}");

    let s = Server::new(vec![(200, issue("MON-2"))]);
    let o = run_in(
        &s,
        d.path(),
        &["issue", "view", "MON-2"],
        true,
        Some("file"),
    );
    assert!(o.status.success(), "{:?}", value(&o));
    assert_eq!(auths(&s), [MONDRIO], "cached team keys skip probing");
}

#[test]
fn issue_key_prefix_of_the_environment_workspace_keeps_the_environment_key() {
    let d = personal_and_mondrio();
    let mut replies = probes();
    replies.push((200, issue("CAR-1")));
    let s = Server::new(replies);
    let o = run_in(
        &s,
        d.path(),
        &["issue", "view", "CAR-1"],
        true,
        Some("file"),
    );
    assert!(o.status.success(), "{:?}", value(&o));
    assert_eq!(value(&o)["data"]["identifier"], "CAR-1");
    assert_eq!(auths(&s), [ENV, MONDRIO, ENV]);
}

#[test]
fn commands_without_issue_keys_keep_the_environment_key() {
    let d = personal_and_mondrio();
    let s = Server::new(vec![(
        200,
        json!({"data":{"issues":page(json!([]),false,None)}}),
    )]);
    let o = run_in(&s, d.path(), &["issue", "list"], true, Some("file"));
    assert!(o.status.success(), "{:?}", value(&o));
    assert_eq!(auths(&s), [ENV]);
}

#[test]
fn team_key_shared_by_two_workspaces_requires_explicit_workspace() {
    let d = tempfile::tempdir().unwrap();
    stored_workspaces(
        d.path(),
        &[("mondrio", MONDRIO), ("other", "other-test-key")],
    );
    let s = Server::new(vec![
        (200, teams("mondrio", &["MON"])),
        (200, teams("other", &["MON"])),
    ]);
    let o = run_in(
        &s,
        d.path(),
        &["issue", "view", "MON-1"],
        false,
        Some("file"),
    );
    assert_eq!(o.status.code(), Some(2), "{:?}", value(&o));
    let message = value(&o)["error"]["message"].as_str().unwrap().to_owned();
    assert!(
        message.contains("mondrio, other") && message.contains("--workspace"),
        "{message}"
    );
    assert_eq!(s.count(), 2);
}

#[test]
fn issue_keys_from_two_workspaces_require_explicit_workspace() {
    let d = personal_and_mondrio();
    let s = Server::new(probes());
    let o = run_in(
        &s,
        d.path(),
        &["issue", "relation", "add", "MON-1", "--related", "CAR-1"],
        true,
        Some("file"),
    );
    assert_eq!(o.status.code(), Some(2), "{:?}", value(&o));
    let message = value(&o)["error"]["message"].as_str().unwrap().to_owned();
    assert!(message.contains("carraes, mondrio"), "{message}");
    assert_eq!(s.count(), 2);
}

#[test]
fn explicit_workspace_wins_over_issue_key_prefix() {
    let d = personal_and_mondrio();
    let s = Server::new(vec![(200, issue("CAR-1"))]);
    let o = run_in(
        &s,
        d.path(),
        &["--workspace", "mondrio", "issue", "view", "CAR-1"],
        true,
        Some("file"),
    );
    assert!(o.status.success(), "{:?}", value(&o));
    assert_eq!(auths(&s), [MONDRIO]);
}

#[cfg(target_os = "linux")]
#[test]
fn existing_credentials_file_selects_the_file_store() {
    let d = personal_and_mondrio();
    let s = Server::new(vec![(200, issue("MON-1"))]);
    let o = run_in(&s, d.path(), &["issue", "view", "MON-1"], false, None);
    assert!(o.status.success(), "{:?}", value(&o));
    assert_eq!(auths(&s), [MONDRIO]);
}

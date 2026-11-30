mod support;
use serde_json::json;
use support::*;
#[test]
fn empty_update_rejected_without_network() {
    let s = Server::new(vec![]);
    let o = s.run(&["issue", "update", "ENG-1"]);
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(s.count(), 0);
}
#[test]
fn create_preserves_multiline_body() {
    let s = Server::new(vec![(
        200,
        json!({"data":{"issueCreate":{"success":true,"issue":{"id":"i","identifier":"ENG-1"}}}}),
    )]);
    let o = s.run_input(
        &[
            "issue",
            "create",
            "--team",
            "00000000-0000-0000-0000-000000000001",
            "--title",
            "Fix",
            "--description-file",
            "-",
        ],
        Some("Olá\n\nbody\n"),
        true,
    );
    assert!(o.status.success(), "{:?}", value(&o));
    let r = s.requests.lock().unwrap();
    assert_eq!(r[0]["variables"]["input"]["description"], "Olá\n\nbody\n");
    assert!(r[0]["variables"]["input"].get("assigneeId").is_none());
}
#[test]
fn clear_is_distinct_from_omission() {
    let s = Server::new(vec![(
        200,
        json!({"data":{"issueUpdate":{"success":true,"issue":{"id":"i"}}}}),
    )]);
    let o = s.run(&["issue", "update", "ENG-1", "--clear-project"]);
    assert!(o.status.success(), "{:?}", value(&o));
    let r = s.requests.lock().unwrap();
    let input = &r[0]["variables"]["input"];
    assert!(input.get("projectId").unwrap().is_null());
    assert!(input.get("parentId").is_none());
    drop(r);
    assert_eq!(s.count(), 1);
}
#[test]
fn unsuccessful_mutation_is_error() {
    let s = Server::new(vec![(
        200,
        json!({"data":{"issueUpdate":{"success":false,"issue":null}}}),
    )]);
    let o = s.run(&["issue", "update", "ENG-1", "--title", "Fix"]);
    assert_eq!(o.status.code(), Some(8));
    assert_eq!(s.count(), 1);
    assert_eq!(value(&o)["error"]["code"], "mutation_rejected");
}
#[test]
fn conflicting_clear_is_rejected() {
    let s = Server::new(vec![]);
    let o = s.run(&[
        "issue",
        "update",
        "ENG-1",
        "--clear-project",
        "--project",
        "A",
    ]);
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(s.count(), 0);
}
#[test]
fn create_returns_branch_name_and_creator() {
    let s = Server::new(vec![(
        200,
        json!({"data":{"issueCreate":{"success":true,"issue":{"id":"i","identifier":"ENG-1","branchName":"carlos/eng-1-fix","creator":{"id":"u","name":"Carlos"}}}}}),
    )]);
    let o = s.run(&[
        "issue",
        "create",
        "--team",
        "00000000-0000-0000-0000-000000000001",
        "--title",
        "Fix",
    ]);
    assert!(o.status.success(), "{:?}", value(&o));
    let data = &value(&o)["data"];
    assert_eq!(data["branch_name"], "carlos/eng-1-fix");
    assert_eq!(data["creator"]["name"], "Carlos");
    let r = s.requests.lock().unwrap();
    let query = r[0]["query"].as_str().unwrap();
    assert!(query.contains("branchName") && query.contains("creator"));
}

#[test]
fn inline_description_preserves_text_on_create_and_update() {
    for (command, mutation) in [("create", "issueCreate"), ("update", "issueUpdate")] {
        let s = Server::new(vec![(
            200,
            json!({"data":{mutation:{"success":true,"issue":{"id":"i","description":"Olá\n\nbody\n"}}}}),
        )]);
        let mut args = vec!["issue", command];
        if command == "create" {
            args.extend([
                "--team",
                "00000000-0000-0000-0000-000000000001",
                "--title",
                "Fix",
            ]);
        } else {
            args.push("ENG-1");
        }
        args.extend(["--description", "Olá\n\nbody\n"]);
        let o = s.run(&args);
        assert!(o.status.success(), "{:?}", value(&o));
        assert_eq!(value(&o)["data"]["description"], "Olá\n\nbody\n");
        assert_eq!(
            s.requests.lock().unwrap()[0]["variables"]["input"]["description"],
            "Olá\n\nbody\n"
        );
    }
}

#[test]
fn inline_description_conflicts_with_file_and_clear() {
    let s = Server::new(vec![]);
    for conflict in [vec!["--description-file", "-"], vec!["--clear-description"]] {
        let mut args = vec!["issue", "update", "ENG-1", "--description", "text"];
        args.extend(conflict);
        let o = s.run(&args);
        assert_eq!(o.status.code(), Some(2));
        assert_eq!(value(&o)["error"]["code"], "invalid_input");
    }
    assert_eq!(s.count(), 0);
}

const TEAM: &str = "00000000-0000-0000-0000-000000000001";

fn created() -> serde_json::Value {
    json!({"data":{"issueCreate":{"success":true,"issue":{"id":"i","identifier":"ENG-1","url":"https://linear.app/x/issue/ENG-1"}}}})
}

#[test]
fn create_field_prints_the_bare_identifier() {
    let s = Server::new(vec![(200, created())]);
    let o = s.run(&[
        "issue",
        "create",
        "--team",
        TEAM,
        "--title",
        "Fix",
        "--field",
        "identifier",
    ]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "ENG-1\n");
    assert_eq!(s.count(), 1);
}

#[test]
fn create_multiple_fields_print_key_value_lines() {
    let s = Server::new(vec![(200, created())]);
    let o = s.run(&[
        "issue",
        "create",
        "--team",
        TEAM,
        "--title",
        "Fix",
        "--field",
        "identifier,url",
    ]);
    assert!(o.status.success());
    assert_eq!(
        String::from_utf8_lossy(&o.stdout),
        "identifier: ENG-1\nurl: https://linear.app/x/issue/ENG-1\n"
    );
}

#[test]
fn create_field_with_explicit_json_returns_selected_values_in_the_envelope() {
    let s = Server::new(vec![(200, created())]);
    let o = s.run(&[
        "issue",
        "create",
        "--team",
        TEAM,
        "--title",
        "Fix",
        "--field",
        "identifier",
        "--json",
    ]);
    assert!(o.status.success());
    let v = value(&o);
    assert_eq!(v["schema_version"], 1);
    assert_eq!(v["data"], json!({"identifier":"ENG-1"}));
}

#[test]
fn create_unknown_field_fails_before_any_request() {
    let s = Server::new(vec![]);
    for field in ["nope", "comments"] {
        let o = s.run(&[
            "issue", "create", "--team", TEAM, "--title", "Fix", "--field", field,
        ]);
        assert_eq!(o.status.code(), Some(2));
        let stderr = String::from_utf8_lossy(&o.stderr);
        assert!(stderr.starts_with("invalid_input: "), "{stderr}");
        assert!(
            stderr.contains(&format!("Unknown field {field}")),
            "{stderr}"
        );
        assert!(stderr.contains("Valid fields:") && stderr.contains("identifier"));
        assert!(o.stdout.is_empty());
    }
    assert_eq!(s.count(), 0);
}

#[test]
fn update_field_prints_the_bare_identifier() {
    let s = Server::new(vec![(
        200,
        json!({"data":{"issueUpdate":{"success":true,"issue":{"id":"i","identifier":"ENG-1"}}}}),
    )]);
    let o = s.run(&[
        "issue",
        "update",
        "ENG-1",
        "--title",
        "Fix",
        "--field",
        "identifier",
    ]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "ENG-1\n");
    let o = Server::new(vec![]).run(&[
        "issue", "update", "ENG-1", "--title", "Fix", "--field", "nope",
    ]);
    assert_eq!(o.status.code(), Some(2));
}

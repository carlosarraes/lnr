mod support;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use support::*;

const TEAM: &str = "00000000-0000-0000-0000-000000000001";
const ISSUE_KEYS: [&str; 15] = [
    "assignee",
    "branch_name",
    "created_at",
    "creator",
    "description",
    "id",
    "identifier",
    "parent",
    "priority",
    "project",
    "state",
    "team",
    "title",
    "updated_at",
    "url",
];

/// A Linear `IssueFields` node as the API returns it (camelCase).
fn node(identifier: &str) -> Value {
    json!({"id":format!("id-{identifier}"),"identifier":identifier,"title":"Fix","url":format!("https://linear.app/x/issue/{identifier}"),
        "priority":2,"description":"Body","state":{"id":"s","name":"Todo","type":"unstarted"},
        "team":{"id":TEAM,"key":"ENG","name":"Engineering"},"assignee":null,"project":null,"parent":null,
        "branchName":"eng-1-fix","creator":{"id":"u","name":"Carlos"},
        "createdAt":"2026-12-01T12:00:00.000Z","updatedAt":"2026-12-02T12:00:00.000Z"})
}

fn keys(issue: &Value) -> BTreeSet<&str> {
    issue
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect()
}

fn check(name: &str, o: &std::process::Output, extra: &[&str]) -> Vec<Value> {
    assert!(o.status.success(), "{name}: {:?}", value(o));
    let v = value(o);
    assert_eq!(v["schema_version"], 1, "{name}");
    let issues = match &v["data"] {
        Value::Array(items) => items.clone(),
        issue => vec![issue.clone()],
    };
    let expected: BTreeSet<&str> = ISSUE_KEYS.iter().chain(extra).copied().collect();
    for issue in &issues {
        assert_eq!(keys(issue), expected, "{name}");
        assert!(issue["identifier"].is_string(), "{name}");
        assert!(issue["state"]["type"].is_string(), "{name}");
        assert!(issue["team"]["key"].is_string(), "{name}");
        assert!(issue["created_at"].is_string(), "{name}");
        assert!(issue["updated_at"].is_string(), "{name}");
    }
    let identifiers: Vec<&Value> = issues.iter().map(|i| &i["identifier"]).collect();
    assert_eq!(
        v["meta"]["identifiers"]
            .as_array()
            .unwrap()
            .iter()
            .collect::<Vec<_>>(),
        identifiers,
        "{name}"
    );
    issues
}

#[test]
fn every_issue_command_returns_the_same_issue_shape_and_identifiers() {
    let list =
        json!({"data":{"issues":page(json!([node("ENG-1"),node("ENG-2")]),true,Some("c1"))}});
    let mut ready = list.clone();
    for n in ready["data"]["issues"]["nodes"].as_array_mut().unwrap() {
        n["inverseRelations"] = page(json!([]), false, None);
    }
    let mut view = node("ENG-1");
    view["labels"] = json!({"nodes":[{"id":"l","name":"bug"}]});
    view["relations"] = page(json!([]), false, None);
    view["inverseRelations"] = page(json!([]), false, None);
    view["comments"] = page(json!([]), false, None);
    let cases: Vec<(&str, Vec<&str>, Value, &[&str])> = vec![
        (
            "create",
            vec!["issue", "create", "--team", TEAM, "--title", "Fix"],
            json!({"data":{"issueCreate":{"success":true,"issue":node("ENG-1")}}}),
            &[],
        ),
        (
            "update",
            vec!["issue", "update", "ENG-1", "--title", "Fix"],
            json!({"data":{"issueUpdate":{"success":true,"issue":node("ENG-1")}}}),
            &[],
        ),
        (
            "view",
            vec!["issue", "view", "ENG-1"],
            json!({"data":{"issue":view}}),
            &["labels", "comments", "relations"],
        ),
        ("list", vec!["issue", "list"], list.clone(), &[]),
        ("search", vec!["issue", "search", "fix"], list, &[]),
        ("ready", vec!["issue", "ready"], ready, &[]),
    ];
    for (name, mut args, reply, extra) in cases {
        args.push("--json");
        let s = Server::new(vec![(200, reply)]);
        let o = s.run(&args);
        let issues = check(name, &o, extra);
        let v = value(&o);
        if ["list", "search", "ready"].contains(&name) {
            assert_eq!(issues.len(), 2, "{name}");
            assert_eq!(
                v["meta"]["identifiers"],
                json!(["ENG-1", "ENG-2"]),
                "{name}"
            );
            assert_eq!(v["meta"]["page"]["end_cursor"], "c1", "{name}");
        } else {
            assert!(v["data"].is_object(), "{name}");
            assert_eq!(v["data"]["identifier"], "ENG-1", "{name}");
            assert_eq!(v["meta"]["identifiers"], json!(["ENG-1"]), "{name}");
        }
        let r = s.requests.lock().unwrap();
        let query = r.last().unwrap()["query"].as_str().unwrap();
        assert!(
            query.contains("createdAt") && query.contains("updatedAt"),
            "{name}"
        );
    }
}

#[test]
fn schema_documents_the_issue_json_contract() {
    let o = Server::new(vec![]).run_input(&["schema"], None, false);
    let v = value(&o);
    let contract = &v["data"]["issue_json"];
    let keys: Vec<&str> = contract["issue_keys"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k.as_str().unwrap())
        .collect();
    assert_eq!(keys, ISSUE_KEYS);
    assert!(
        v["data"]["outputs"]["issues"]["$defs"]["ResponseMeta"]["properties"]
            .get("identifiers")
            .is_some()
    );
}

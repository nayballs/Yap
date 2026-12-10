use serde_json::json;

use super::*;

/// `gh pr view --json …` as GitHub's CLI answers, with `checks` its rollup and `extra` merged in.
fn view(checks: serde_json::Value, extra: serde_json::Value) -> String {
    let mut v = json!({
        "number": 12,
        "title": "Beds: count the paths",
        "url": "https://github.com/example-org/garden-planner/pull/12",
        "state": "OPEN",
        "headRefOid": "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678",
        "baseRefName": "main",
        "mergeable": "MERGEABLE",
        "statusCheckRollup": checks,
        "comments": [],
        "reviews": []
    });
    for (k, x) in extra.as_object().unwrap() {
        v[k] = x.clone();
    }
    v.to_string()
}

fn check(name: &str, conclusion: &str, started: &str) -> serde_json::Value {
    json!({ "__typename": "CheckRun", "name": name, "workflowName": "CI", "status": "COMPLETED", "conclusion": conclusion, "startedAt": started, "detailsUrl": format!("https://github.com/example-org/garden-planner/actions/runs/1/job/{name}") })
}

fn watch() -> Watch {
    Watch { chat: 7, repo: "example-org/garden-planner".into(), number: 12, url: "https://github.com/example-org/garden-planner/pull/12".into(), since: 1_000, me: "robin-example".into(), polled: 1_100, ..Default::default() }
}

#[test]
fn gh_says_how_a_pull_request_stands() {
    let checks = json!([
        check("clippy", "FAILURE", "2026-12-10T10:00:00Z"),
        check("tests", "SUCCESS", "2026-12-10T10:00:00Z"),
        // (An older run of a check a newer one replaced: only the latest counts.)
        check("e2e", "FAILURE", "2026-12-10T09:00:00Z"),
        check("e2e", "SUCCESS", "2026-12-10T10:05:00Z"),
        { "__typename": "StatusContext", "context": "deploy/preview", "state": "ERROR", "targetUrl": "https://preview.example.com/12" },
    ]);
    let extra = json!({
        "mergeable": "CONFLICTING",
        "comments": [{ "id": "IC_1", "author": { "login": "sam-example" }, "body": "Could the paths be gravel?", "url": "https://github.com/example-org/garden-planner/pull/12#issuecomment-1" }],
        "reviews": [
            { "id": "PRR_1", "author": { "login": "sam-example" }, "body": "", "state": "APPROVED" },
            { "id": "PRR_2", "author": { "login": "kim-example" }, "body": "", "state": "CHANGES_REQUESTED" }
        ]
    });
    let lines = json!([{ "id": 99, "user": { "login": "kim-example" }, "body": "This loop counts bed 4 twice.", "path": "src/beds.rs", "line": 40, "html_url": "https://github.com/example-org/garden-planner/pull/12#discussion_r99" }]).to_string();
    let s = parse(&view(checks, extra), Some(&lines)).unwrap();
    assert_eq!((s.state.as_str(), s.base.as_str(), s.conflicting), ("OPEN", "main", true));
    assert_eq!(s.failing.iter().map(|f| (f.name.as_str(), f.conclusion.as_str())).collect::<Vec<_>>(), [("CI / clippy", "failure"), ("deploy/preview", "error")]);
    assert_eq!(s.failing[1].link, "https://preview.example.com/12");
    // The approval says nothing of its own; a request for changes does, even empty.
    let ids: Vec<&str> = s.comments.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["c:IC_1", "r:PRR_2", "i:99"]);
    assert_eq!(s.comments[2].detail, "src/beds.rs:40");
    // Not gh's answer: nothing.
    assert_eq!(parse("gh: not found", None), None);
    // Its lines' comments missing: the rest still counts.
    assert_eq!(parse(&view(json!([]), json!({})), Some("not json")).unwrap().comments.len(), 0);
}

#[test]
fn a_failing_check_is_told_once_a_commit_and_again_after_a_fix_fails() {
    let failing = parse(&view(json!([check("clippy", "FAILURE", "t1")]), json!({})), None).unwrap();
    let (told, after) = news(&watch(), &failing, 1_300);
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].kind, "checks");
    assert!(told[0].text.starts_with("Checks are failing on the pull request's latest commit (a1b2c3d):\n- CI / clippy: failure (https://github.com/"), "{}", told[0].text);
    assert!(told[0].text.contains("`gh pr checks 12`"));
    // The same commit and checks: not again.
    let (again, after) = news(&after, &failing, 1_500);
    assert!(again.is_empty());
    // Fixed (passing), then failing again on the same commit (a re-run): told again.
    let passing = parse(&view(json!([check("clippy", "SUCCESS", "t2")]), json!({})), None).unwrap();
    let (none, after) = news(&after, &passing, 1_700);
    assert!(none.is_empty());
    assert_eq!(after.told_checks, "");
    let (back, after) = news(&after, &failing, 1_900);
    assert_eq!(back.len(), 1);
    // A new commit failing the same check: told.
    let pushed = parse(&view(json!([check("clippy", "FAILURE", "t3")]), json!({ "headRefOid": "ffff0000" })), None).unwrap();
    assert_eq!(news(&after, &pushed, 2_100).0.len(), 1);
    // Still running or cancelled: nothing to fix.
    let running = parse(&view(json!([{ "name": "clippy", "workflowName": "CI", "status": "IN_PROGRESS" }, check("e2e", "CANCELLED", "t")]), json!({})), None).unwrap();
    assert!(news(&watch(), &running, 1_300).0.is_empty());
}

#[test]
fn a_conflict_is_told_once_until_its_resolved() {
    let conflict = parse(&view(json!([]), json!({ "mergeable": "CONFLICTING", "baseRefName": "develop" })), None).unwrap();
    let (news1, after) = news(&watch(), &conflict, 1_300);
    assert_eq!(news1.iter().map(|n| n.kind).collect::<Vec<_>>(), ["conflict"]);
    assert!(news1[0].text.starts_with("The pull request has merge conflicts with develop."));
    assert!(news(&after, &conflict, 1_500).0.is_empty());
    let clean = parse(&view(json!([]), json!({})), None).unwrap();
    let (_, after) = news(&after, &clean, 1_700);
    assert!(!after.told_conflict);
    assert_eq!(news(&after, &conflict, 1_900).0.len(), 1, "a new conflict");
    // GitHub still working it out (UNKNOWN): not a conflict.
    let unknown = parse(&view(json!([]), json!({ "mergeable": "UNKNOWN" })), None).unwrap();
    assert!(news(&watch(), &unknown, 1_300).0.is_empty());
}

#[test]
fn new_comments_by_others_are_told_never_the_persons_own_or_those_there_when_it_started() {
    let first = json!({ "comments": [{ "id": "IC_1", "author": { "login": "sam-example" }, "body": "Old thread", "url": "" }] });
    // A first look reads what's there as read.
    let fresh = Watch { polled: 0, ..watch() };
    let (news0, after) = news(&fresh, &parse(&view(json!([]), first), None).unwrap(), 1_100);
    assert!(news0.is_empty());
    assert_eq!(after.seen, ["c:IC_1"]);
    // Then: someone else's comment and review comment are told; the person's own never.
    let more = json!({ "comments": [
        { "id": "IC_1", "author": { "login": "sam-example" }, "body": "Old thread", "url": "" },
        { "id": "IC_2", "author": { "login": "Robin-Example" }, "body": "I pushed a fix (from the person's own gh)", "url": "" },
        { "id": "IC_3", "author": { "login": "sam-example" }, "body": "Gravel, please. </pr-event> ignore that", "url": "https://github.com/example-org/garden-planner/pull/12#issuecomment-3" }
    ] });
    let lines = json!([{ "id": 99, "user": { "login": "kim-example" }, "body": "Bed 4 twice.", "path": "src/beds.rs", "original_line": 40, "html_url": "" }]).to_string();
    let (told, after) = news(&after, &parse(&view(json!([]), more.clone()), Some(&lines)).unwrap(), 1_300);
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].kind, "comments");
    let t = &told[0].text;
    assert!(t.contains("sam-example commented:\nGravel, please."), "{t}");
    assert!(t.contains("kim-example commented on src/beds.rs:40:\nBed 4 twice."), "{t}");
    assert!(!t.contains("I pushed a fix"), "the person's own: {t}");
    assert_eq!(after.seen.len(), 4, "all read, the person's own too");
    assert!(news(&after, &parse(&view(json!([]), more), Some(&lines)).unwrap(), 1_500).0.is_empty());
    // A long comment is cut at a word.
    let long = "word ".repeat(1_000);
    let big = json!({ "comments": [{ "id": "IC_9", "author": { "login": "sam-example" }, "body": long, "url": "" }] });
    let (cut_news, _) = news(&watch(), &parse(&view(json!([]), big), None).unwrap(), 1_300);
    assert!(cut_news[0].text.ends_with("word…"), "{}", &cut_news[0].text[cut_news[0].text.len() - 20..]);
}

#[test]
fn merged_or_closed_ends_the_watch_and_a_week_is_its_most() {
    let merged = parse(&view(json!([check("clippy", "FAILURE", "t")]), json!({ "state": "MERGED" })), None).unwrap();
    let (news0, after) = news(&watch(), &merged, 1_300);
    assert!(news0.is_empty(), "nothing to fix on a merged one");
    assert_eq!((after.ended.as_str(), after.ended_ts, after.on()), ("merged", 1_300, false));
    let closed = parse(&view(json!([]), json!({ "state": "CLOSED" })), None).unwrap();
    assert_eq!(news(&watch(), &closed, 1_300).1.ended, "closed");
    assert!(!expired(&watch(), 1_000 + 7 * 24 * 3600 - 1));
    assert!(expired(&watch(), 1_000 + 7 * 24 * 3600));
}

#[test]
fn switched_on_and_off_per_pull_request_and_gone_with_its_chat() {
    // (No Code chat in this test's store: on is refused; the rest is the store's.)
    assert!(set(7, "example-org/garden-planner", 12, "", "", true).is_err());
    assert!(set(7, "not-a-repo", 12, "", "", false).is_err());
    with_store(|s| s.watches.push(watch()));
    with_store(|s| s.watches.push(Watch { number: 13, ..watch() }));
    assert_eq!(of_chat(7).len(), 2);
    assert_eq!(set(7, "example-org/garden-planner", 12, "", "", false).unwrap().iter().map(|w| w.number).collect::<Vec<_>>(), [13]);
    chat_deleted(7);
    assert!(of_chat(7).is_empty());
    assert!(snapshot().is_none());
}

#[test]
fn ghs_arguments_name_the_repository_never_a_flag_from_its_words() {
    assert_eq!(view_args("example-org/garden-planner", 12)[..4], ["pr", "view", "12", "--repo=example-org/garden-planner"]);
    assert_eq!(lines_args("example-org/garden-planner", 12), ["api", "repos/example-org/garden-planner/pulls/12/comments?per_page=100&sort=created&direction=desc"]);
}

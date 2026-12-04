//! Native project admission, not legacy task chat. Providers offer calls only;
//! all results come from the real service/domain/host and durable result viewer.
use super::*;
use artex_core::project::Mutation;
use std::sync::atomic::{AtomicBool, Ordering};

fn mutation(f: &mut Fixture, action: Mutation) {
    f.frame(vec![]);
    f.app.project_command(action);
    f.until(|app| app.pending.is_empty());
    assert!(f.app.error.is_none(), "{:?}", f.app.error);
}

#[derive(Clone)]
struct Admission {
    conversation: String,
    task: String,
    target: String,
    batch: String,
    control: artex_core::Record,
}

// The first provider reply waits until the fixture has discovered the *actual*
// admitted task. Files are input in its real sandbox; no task/run IDs are forged.
fn admit(f: &mut Fixture, ready: &AtomicBool, text: &str) -> Admission {
    admit_as(f, ready, text, "mainagent")
}
fn admit_as(f: &mut Fixture, ready: &AtomicBool, text: &str, key: &str) -> Admission {
    admit_address(f, ready, text, key, "fixture.invalid")
}
fn admit_address(
    f: &mut Fixture,
    ready: &AtomicBool,
    text: &str,
    key: &str,
    address: &str,
) -> Admission {
    mutation(
        f,
        Mutation::AddTarget {
            address: address.into(),
            name: "Tool fixture".into(),
        },
    );
    mutation(
        f,
        Mutation::AddTarget {
            address: "other.invalid".into(),
            name: "Untouched target".into(),
        },
    );
    let g = f.app.handle.view().unwrap().generation;
    let target = g
        .records("analysis_targets")
        .into_iter()
        .find(|r| r.data["display_name"] == "Tool fixture")
        .unwrap()
        .header
        .id
        .clone();
    let control = g
        .records("analysis_targets")
        .into_iter()
        .find(|r| r.data["canonical_address"] == "other.invalid")
        .unwrap()
        .clone();
    mutation(
        f,
        Mutation::CreateConversation {
            title: "81-tool acceptance".into(),
            agent_key: key.into(),
            profile_id: None,
            target_ids: vec![target.clone()],
        },
    );
    let conversation = f
        .app
        .handle
        .view()
        .unwrap()
        .generation
        .records("conversations")
        .into_iter()
        .find(|r| r.data["title"] == "81-tool acceptance")
        .unwrap()
        .header
        .id
        .clone();
    f.type_composer_and_send(&conversation, text);
    f.until(|app| {
        app.handle
            .view()
            .unwrap()
            .generation
            .records("analysis_task_contexts")
            .iter()
            .any(|r| r.data["conversation_id"] == conversation)
    });
    let g = f.app.handle.view().unwrap().generation;
    let ctx = g
        .records("analysis_task_contexts")
        .into_iter()
        .find(|r| r.data["conversation_id"] == conversation)
        .unwrap();
    assert_eq!(ctx.data["target_id"], target);
    let a = Admission {
        conversation,
        target,
        task: ctx.data["task_id"].as_str().unwrap().into(),
        batch: ctx.data["batch_id"].as_str().unwrap().into(),
        control,
    };
    assert!(!ready.load(Ordering::Acquire));
    a
}

fn gate(ready: &AtomicBool) {
    let start = Instant::now();
    while !ready.load(Ordering::Acquire) {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "Fixture admission stalled"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn fixture(provider: &LocalProvider, seed: impl FnOnce(&std::path::Path)) -> Fixture {
    let secret = artex_core::new_id("secret");
    let mut f = Fixture::configured_seeded(
        |profile| ServiceConfig {
            host_factory: Some(factory(
                profile,
                BTreeMap::from([(secret.clone(), "project-tool-memory-key".into())]),
                Probe::default(),
            )),
            wake_ui: None,
        },
        seed,
    );
    let profile = provider::profile(
        &mut f,
        "Acceptance model",
        "openai",
        &provider.url,
        &secret,
        false,
    );
    f.setup("ui.activateLLMProfile", json!({"id":profile}));
    f
}

fn finish_case(f: &mut Fixture, a: &Admission, stages: &[(&str, &str, &str)]) {
    finish_case_at(f, a, stages, &a.conversation);
}
fn finish_case_at(f: &mut Fixture, a: &Admission, stages: &[(&str, &str, &str)], viewer: &str) {
    f.until(|app| {
        app.pending.is_empty()
            && app
                .handle
                .view()
                .unwrap()
                .generation
                .records("agent_runs")
                .iter()
                .filter(|r| r.data["task_id"] == a.task)
                .all(|r| {
                    !matches!(
                        r.data["state"].as_str(),
                        Some("queued" | "running" | "waiting")
                    )
                })
    });
    let g = f.app.handle.view().unwrap().generation;
    let rows = stages
        .iter()
        .map(|(call, name, _)| {
            let row = g
                .records("tool_invocations")
                .into_iter()
                .find(|r| r.data["tool_use_id"] == *call)
                .unwrap_or_else(|| panic!("Missing actual invocation {call}"));
            assert_eq!(row.data["state"], "completed", "{name}: {row:?}");
            assert_eq!(row.data["name"], *name);
            let run = g
                .get("agent_runs", row.data["run_id"].as_str().unwrap())
                .unwrap();
            assert_eq!(run.data["task_id"], a.task);
            let ctx = artex_core::project::run_context(&g.snapshot, run).unwrap();
            assert_eq!(ctx.data["target_id"], a.target);
            assert_eq!(ctx.data["batch_id"], a.batch);
            assert!(
                g.records("target_observations")
                    .iter()
                    .any(|o| o.data["tool_invocation_id"] == row.header.id
                        && o.data["intended_target_id"] == a.target)
            );
            assert!(row.data["result_ref"].is_object());
            row.clone()
        })
        .collect::<Vec<_>>();
    assert_eq!(
        g.get("analysis_targets", &a.control.header.id).unwrap(),
        &a.control
    );
    for (call, name, marker) in stages {
        show_tool_result_call(f, viewer, name, Some(call), marker);
    }
    f.reopen_acceptance(true);
    let g = f.app.handle.view().unwrap().generation;
    assert_eq!(
        g.get("analysis_targets", &a.control.header.id).unwrap(),
        &a.control
    );
    for row in &rows {
        assert_eq!(g.get("tool_invocations", &row.header.id).unwrap(), row);
    }
    for (call, name, marker) in stages {
        show_tool_result_call(f, viewer, name, Some(call), marker);
        let invocation = rows
            .iter()
            .find(|r| r.data["tool_use_id"] == *call)
            .unwrap();
        println!(
            "PROJECT_TOOL_ACCEPT {}",
            json!({"tool":name,"call":call,"task":a.task,"target":a.target,"conversation":a.conversation,"viewer":viewer,"batch":a.batch,"actual_execution_result":true,"model_followup":!(["pause_task","goal_met"].contains(name)&&invocation.data["input"]["task_id"].as_str().unwrap_or(&a.task)==a.task),"actual_result_display":true,"readonly_reopen":true,"unrelated_target_unchanged":true,"semantic_marker":marker,"invocation":invocation.header.id,"run_id":invocation.data["run_id"],"input":invocation.data["input"],"result_ref":invocation.data["result_ref"],"case":std::thread::current().name()})
        );
    }
}

fn parse_result(text: &str) -> Value {
    serde_json::from_str(text)
        .or_else(|_| {
            serde_json::from_str(text.split_once('\n').expect("JSON after tool heading").1)
        })
        .unwrap()
}

fn existing_target_admission(
    f: &mut Fixture,
    ready: &AtomicBool,
    target: &str,
    control: artex_core::Record,
    title: &str,
) -> Admission {
    mutation(
        f,
        Mutation::CreateConversation {
            title: title.into(),
            agent_key: "auto".into(),
            profile_id: None,
            target_ids: vec![target.into()],
        },
    );
    let conversation = f
        .app
        .handle
        .view()
        .unwrap()
        .generation
        .records("conversations")
        .into_iter()
        .find(|r| r.data["title"] == title)
        .unwrap()
        .header
        .id
        .clone();
    f.type_composer_and_send(&conversation, title);
    f.until(|app| {
        app.handle
            .view()
            .unwrap()
            .generation
            .records("analysis_task_contexts")
            .iter()
            .any(|r| r.data["conversation_id"] == conversation)
    });
    let g = f.app.handle.view().unwrap().generation;
    let context = g
        .records("analysis_task_contexts")
        .into_iter()
        .find(|r| r.data["conversation_id"] == conversation)
        .unwrap();
    assert!(!ready.load(Ordering::Acquire));
    assert_eq!(context.data["target_id"], target);
    Admission {
        conversation,
        task: context.data["task_id"].as_str().unwrap().into(),
        target: target.into(),
        batch: context.data["batch_id"].as_str().unwrap().into(),
        control,
    }
}

#[test]
fn project_tools_explicit_finding_task_selector_preserves_target_and_task_provenance() {
    let ready = Arc::new(AtomicBool::new(false));
    let latch = ready.clone();
    let tasks = Arc::new(Mutex::new(Vec::<String>::new()));
    let selected = tasks.clone();
    let target_ids = Arc::new(Mutex::new(Vec::<String>::new()));
    let sources = target_ids.clone();
    let nodes = Arc::new(Mutex::new(Vec::<String>::new()));
    let reported = nodes.clone();
    let absent = artex_core::new_id("task");
    let provider = LocalProvider::from_handler(move |i, request| {
        gate(&latch);
        let finding = |id: &str, summary: &str| {
            tool_reply(
                id,
                "report_finding",
                json!({"name":summary,"vulnclass":"fixture-only","severity":"medium","summary":summary,"evidence":"Isolated native task selector fixture"}),
            )
        };
        match i {
            0 => finding("selector-source", "SELECT_SOURCE_A"),
            1 => {
                let result = parse_result(&reply_text(request, "selector-source"));
                reported
                    .lock()
                    .unwrap()
                    .push(result["finding_node_id"].as_str().unwrap().into());
                answer("SOURCE_A_DONE")
            }
            2 => finding("selector-other", "SELECT_OTHER_TARGET"),
            3 => {
                let result = parse_result(&reply_text(request, "selector-other"));
                reported
                    .lock()
                    .unwrap()
                    .push(result["finding_node_id"].as_str().unwrap().into());
                answer("OTHER_TARGET_DONE")
            }
            4 => finding("selector-latest", "SELECT_LATEST_A"),
            5 => {
                assert!(reply_text(request, "selector-latest").contains("finding_node_id"));
                tool_reply("selector-all-target", "list_findings", json!({}))
            }
            6 => {
                let result = reply_text(request, "selector-all-target");
                assert!(result.contains("SELECT_SOURCE_A") && result.contains("SELECT_LATEST_A"));
                assert!(!result.contains("SELECT_OTHER_TARGET"));
                tool_reply(
                    "selector-task-a",
                    "list_task_findings",
                    json!({"task_id":selected.lock().unwrap()[0]}),
                )
            }
            7 => {
                let result = reply_text(request, "selector-task-a");
                assert!(
                    result.contains("SELECT_SOURCE_A")
                        && !result.contains("SELECT_LATEST_A")
                        && !result.contains("SELECT_OTHER_TARGET"),
                    "Explicit task selector was ignored: {result}"
                );
                assert!(result.contains(&selected.lock().unwrap()[0]));
                tool_reply(
                    "selector-task-other",
                    "list_task_findings",
                    json!({"task_id":selected.lock().unwrap()[1]}),
                )
            }
            8 => {
                let result = reply_text(request, "selector-task-other");
                assert!(
                    result.contains("SELECT_OTHER_TARGET")
                        && !result.contains("SELECT_SOURCE_A")
                        && !result.contains("SELECT_LATEST_A"),
                    "Foreign read selector was replaced with the current target: {result}"
                );
                assert!(
                    result.contains(&sources.lock().unwrap()[1]),
                    "Explicit source target provenance is required"
                );
                tool_reply(
                    "selector-absent-task",
                    "list_task_findings",
                    json!({"task_id":absent}),
                )
            }
            9 => {
                assert!(
                    reply_text(request, "selector-absent-task").contains("NOT_FOUND"),
                    "An absent task must not silently select the caller's findings"
                );
                tool_reply(
                    "selector-peer-node",
                    "node_detail",
                    json!({"id":reported.lock().unwrap()[0]}),
                )
            }
            10 => {
                assert!(reply_text(request, "selector-peer-node").contains("SELECT_SOURCE_A"));
                tool_reply(
                    "selector-source-node",
                    "get_task_node_detail",
                    json!({"task_id":selected.lock().unwrap()[0],"id":reported.lock().unwrap()[0]}),
                )
            }
            11 => {
                assert!(reply_text(request, "selector-source-node").contains("SELECT_SOURCE_A"));
                tool_reply(
                    "selector-wrong-task-node",
                    "get_task_node_detail",
                    json!({"task_id":selected.lock().unwrap()[2],"id":reported.lock().unwrap()[0]}),
                )
            }
            12 => {
                assert!(
                    reply_text(request, "selector-wrong-task-node").contains("PERMISSION_DENIED"),
                    "An explicit task selector must not become a target-wide node query"
                );
                tool_reply(
                    "selector-foreign-write",
                    "update_finding_report",
                    json!({"finding_node_id":reported.lock().unwrap()[1],"evidence_version":"1","report":"MUST_NOT_WRITE_FOREIGN"}),
                )
            }
            13 => {
                assert!(
                    reply_text(request, "selector-foreign-write").contains("PERMISSION_DENIED")
                );
                tool_reply(
                    "selector-shadow-write",
                    "record_fact",
                    json!({"task_id":selected.lock().unwrap()[1],"summary":"SHADOW_OTHER_TARGET_FACT"}),
                )
            }
            14 => {
                assert!(reply_text(request, "selector-shadow-write").contains("PERMISSION_DENIED"));
                answer("EXPLICIT_SELECTORS_COMPLETE")
            }
            _ => panic!("Unexpected selector replay"),
        }
    });
    let mut f = fixture(&provider, |p| {
        seed_rich_format(p, true);
    });
    for address in ["fixture.invalid", "other.invalid"] {
        mutation(
            &mut f,
            Mutation::AddTarget {
                address: address.into(),
                name: address.into(),
            },
        );
    }
    let g = f.app.handle.view().unwrap().generation;
    let a_target = g
        .records("analysis_targets")
        .into_iter()
        .find(|r| r.data["canonical_address"] == "fixture.invalid")
        .unwrap()
        .clone();
    let b_target = g
        .records("analysis_targets")
        .into_iter()
        .find(|r| r.data["canonical_address"] == "other.invalid")
        .unwrap()
        .clone();
    *target_ids.lock().unwrap() = vec![a_target.header.id.clone(), b_target.header.id.clone()];
    let a = existing_target_admission(
        &mut f,
        &ready,
        &a_target.header.id,
        b_target.clone(),
        "Native selector source A",
    );
    tasks.lock().unwrap().push(a.task.clone());
    ready.store(true, Ordering::Release);
    f.wait_conversation_terminal(&a.conversation, "completed");
    ready.store(false, Ordering::Release);
    let b = existing_target_admission(
        &mut f,
        &ready,
        &b_target.header.id,
        a_target.clone(),
        "Native selector other target",
    );
    tasks.lock().unwrap().push(b.task.clone());
    ready.store(true, Ordering::Release);
    f.wait_conversation_terminal(&b.conversation, "completed");
    let other_finding = f
        .app
        .handle
        .view()
        .unwrap()
        .generation
        .records("finding_targets")
        .into_iter()
        .find(|r| r.data["target_id"] == b_target.header.id)
        .unwrap()
        .clone();
    ready.store(false, Ordering::Release);
    let latest = existing_target_admission(
        &mut f,
        &ready,
        &a_target.header.id,
        b_target.clone(),
        "Native selector latest A",
    );
    tasks.lock().unwrap().push(latest.task.clone());
    ready.store(true, Ordering::Release);
    f.wait_conversation_terminal(&latest.conversation, "completed");
    f.assert_main_visible(&latest.conversation, "EXPLICIT_SELECTORS_COMPLETE");
    assert_eq!(
        f.app
            .handle
            .view()
            .unwrap()
            .generation
            .get("finding_targets", &other_finding.header.id)
            .unwrap(),
        &other_finding
    );
    finish_case(
        &mut f,
        &latest,
        &[
            ("selector-all-target", "list_findings", "SELECT_LATEST_A"),
            ("selector-task-a", "list_task_findings", "SELECT_SOURCE_A"),
            (
                "selector-task-other",
                "list_task_findings",
                "SELECT_OTHER_TARGET",
            ),
            ("selector-peer-node", "node_detail", "SELECT_SOURCE_A"),
            (
                "selector-source-node",
                "get_task_node_detail",
                "SELECT_SOURCE_A",
            ),
        ],
    );
    show_tool_result_call(
        &mut f,
        &latest.conversation,
        "list_task_findings",
        Some("selector-absent-task"),
        "NOT_FOUND",
    );
    assert_eq!(
        f.app
            .handle
            .view()
            .unwrap()
            .generation
            .get("finding_targets", &other_finding.header.id)
            .unwrap(),
        &other_finding
    );
    show_tool_result_call(
        &mut f,
        &latest.conversation,
        "update_finding_report",
        Some("selector-foreign-write"),
        "PERMISSION_DENIED",
    );
    show_tool_result_call(
        &mut f,
        &latest.conversation,
        "get_task_node_detail",
        Some("selector-wrong-task-node"),
        "PERMISSION_DENIED",
    );
    show_tool_result_call(
        &mut f,
        &latest.conversation,
        "record_fact",
        Some("selector-shadow-write"),
        "PERMISSION_DENIED",
    );
    assert!(
        !f.app
            .handle
            .view()
            .unwrap()
            .generation
            .records("exploration_nodes")
            .iter()
            .any(|n| n.data["payload"]["summary"] == "SHADOW_OTHER_TARGET_FACT")
    );
    f.shutdown();
    assert_eq!(provider.finish().len(), 15);
}

#[test]
fn project_tools_shared_finding_reads_and_updates_only_current_target_evidence() {
    let ready = Arc::new(AtomicBool::new(false));
    let latch = ready.clone();
    let rich = Arc::new(Mutex::new(Rich::default()));
    let seed = rich.clone();
    let input = rich.clone();
    let target = Arc::new(Mutex::new(String::new()));
    let expected = target.clone();
    let provider = LocalProvider::from_handler(move |i, request| {
        gate(&latch);
        let r = input.lock().unwrap();
        match i {
            0 => tool_reply(
                "shared-bind",
                "bind_finding_traffic",
                json!({"finding_id":r.finding,"traffic_refs":[{"traffic_id":r.new_traffic,"role":"proof","note":"EVIDENCE_B_NEW_BIND"}]}),
            ),
            1 => {
                assert!(reply_text(request, "shared-bind").contains("EVIDENCE_B_NEW_BIND"));
                tool_reply("shared-node", "node_detail", json!({"id":r.finding_node}))
            }
            2 => {
                let v = parse_result(&reply_text(request, "shared-node"));
                assert_eq!(
                    v["payload"]["evidence"]["poc"], "EVIDENCE_ONLY_TARGET_B",
                    "Canonical finding evidence must not replace the current target's evidence: {v}"
                );
                assert_eq!(v["payload"]["evidence"]["by"], "");
                assert_eq!(v["traffic_count"], 1);
                assert_eq!(v["payload"]["severity"], "low");
                assert_eq!(v["report"], "REPORT_ORIGINAL_B");
                assert_eq!(v["evidence_version"], "2");
                assert_eq!(v["target_id"], *expected.lock().unwrap());
                tool_reply(
                    "shared-traffic",
                    "get_finding_traffic",
                    json!({"finding_id":r.finding}),
                )
            }
            3 => {
                let text = reply_text(request, "shared-traffic");
                let v = parse_result(&text);
                assert_eq!(v["version"], "2");
                assert_eq!(v["report_version"], "1");
                assert!(text.contains("EVIDENCE_B_NEW_BIND"));
                assert!(
                    !text.contains("TRAFFIC_BIND_MARKER"),
                    "A canonical binding is not this target's evidence"
                );
                tool_reply(
                    "shared-report",
                    "update_finding_report",
                    json!({"finding_node_id":r.finding_node,"evidence_version":v["version"],"report":"REPORT_CHANGED_ONLY_B"}),
                )
            }
            4 => {
                assert!(reply_text(request, "shared-report").contains("report updated"));
                answer("TARGET_LINK_BODY_VERIFIED")
            }
            _ => panic!("Unexpected shared-finding replay"),
        }
    });
    let mut f = fixture(&provider, move |p| {
        *seed.lock().unwrap() = seed_rich_format(p, true)
    });
    let r = rich.lock().unwrap().clone();
    let canonical = f
        .app
        .handle
        .view()
        .unwrap()
        .generation
        .get("findings", &r.finding)
        .unwrap()
        .clone();
    for address in ["fixture.invalid", "other.invalid"] {
        mutation(
            &mut f,
            Mutation::AddTarget {
                address: address.into(),
                name: address.into(),
            },
        );
    }
    let g = f.app.handle.view().unwrap().generation;
    let b_target = g
        .records("analysis_targets")
        .into_iter()
        .find(|r| r.data["canonical_address"] == "fixture.invalid")
        .unwrap()
        .clone();
    let a_target = g
        .records("analysis_targets")
        .into_iter()
        .find(|r| r.data["canonical_address"] == "other.invalid")
        .unwrap()
        .clone();
    for (id, evidence, report, severity) in [
        (
            &a_target.header.id,
            "EVIDENCE_ONLY_TARGET_A",
            "REPORT_ORIGINAL_A",
            "high",
        ),
        (
            &b_target.header.id,
            "EVIDENCE_ONLY_TARGET_B",
            "REPORT_ORIGINAL_B",
            "low",
        ),
    ] {
        mutation(
            &mut f,
            Mutation::LinkFinding {
                finding_id: r.finding.clone(),
                target_id: id.clone(),
                evidence: evidence.into(),
            },
        );
        let link = f
            .app
            .handle
            .view()
            .unwrap()
            .generation
            .records("finding_targets")
            .into_iter()
            .find(|link| link.data["target_id"] == *id && link.data["finding_id"] == r.finding)
            .unwrap()
            .header
            .id
            .clone();
        mutation(
            &mut f,
            Mutation::SetFindingState {
                link_id: link,
                status: None,
                severity: Some(severity.into()),
                report: Some(report.into()),
            },
        );
    }
    let control = f
        .app
        .handle
        .view()
        .unwrap()
        .generation
        .records("finding_targets")
        .into_iter()
        .find(|r| r.data["target_id"] == a_target.header.id)
        .unwrap()
        .clone();
    *target.lock().unwrap() = b_target.header.id.clone();
    let a = existing_target_admission(
        &mut f,
        &ready,
        &b_target.header.id,
        a_target,
        "Read and update only target B's linked finding evidence",
    );
    ready.store(true, Ordering::Release);
    f.wait_conversation_terminal(&a.conversation, "completed");
    f.assert_main_visible(&a.conversation, "TARGET_LINK_BODY_VERIFIED");
    let g = f.app.handle.view().unwrap().generation;
    let changed = g
        .records("finding_targets")
        .into_iter()
        .find(|row| row.data["target_id"] == b_target.header.id)
        .unwrap()
        .clone();
    assert_eq!(changed.data["evidence_version"], "2");
    assert_eq!(changed.data["report_evidence_version"], "2");
    assert_eq!(
        changed.data["report"],
        artex_core::body("REPORT_CHANGED_ONLY_B")
    );
    assert_eq!(
        g.get("finding_targets", &control.header.id).unwrap(),
        &control
    );
    assert_eq!(g.get("findings", &canonical.header.id).unwrap(), &canonical);
    finish_case(
        &mut f,
        &a,
        &[
            ("shared-bind", "bind_finding_traffic", "EVIDENCE_B_NEW_BIND"),
            ("shared-node", "node_detail", "EVIDENCE_ONLY_TARGET_B"),
            (
                "shared-traffic",
                "get_finding_traffic",
                "EVIDENCE_B_NEW_BIND",
            ),
            ("shared-report", "update_finding_report", "report updated"),
        ],
    );
    let g = f.app.handle.view().unwrap().generation;
    assert_eq!(
        g.get("finding_targets", &changed.header.id).unwrap(),
        &changed
    );
    assert_eq!(
        g.get("finding_targets", &control.header.id).unwrap(),
        &control
    );
    assert_eq!(g.get("findings", &canonical.header.id).unwrap(), &canonical);
    f.shutdown();
    assert_eq!(provider.finish().len(), 5);
}

fn node_result(text: &str) -> String {
    text.split_whitespace()
        .find(|s| s.starts_with("node_"))
        .unwrap()
        .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .into()
}

fn sdk_project(mode: &'static str) {
    let mut names = sdk_names(mode);
    if mode == "files" {
        names.splice(0..0, ["Write", "Read"]);
    }
    if mode == "pty" {
        names.insert(1, "shell_list");
        names.insert(2, "shell_read");
    }
    let steps = names.clone();
    let ready = Arc::new(AtomicBool::new(false));
    let latch = ready.clone();
    let actual = Arc::new(Mutex::new(BTreeMap::<String, String>::new()));
    let results = actual.clone();
    let provider = LocalProvider::from_handler(move |index, request| {
        gate(&latch);
        if index > 0 {
            let stage = steps[index - 1];
            let text = reply_text(request, &format!("project-{stage}"));
            let marker = match stage {
                "Write" => "written",
                "Read" => "SDK_OLD_MARKER",
                "shell_list" => "session_id",
                "shell_read" => "PTY_READY_MARKER",
                _ => sequence_marker(stage),
            };
            assert!(text.contains(marker), "{stage}: {text}");
            if stage == "TaskList" {
                let v = parse_result(&text);
                let monitor = parse_result(&results.lock().unwrap()["Monitor"]);
                assert!(
                    v["tasks"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|r| r["execution_id"] == monitor["execution_id"]
                            && r["state"] == "running"
                            && r["pid"].as_u64().unwrap() > 0)
                );
            }
            if stage == "TaskOutputAfterStop" {
                let v = parse_result(&text);
                for k in [
                    "stop_requested",
                    "leader_exited",
                    "output_drained",
                    "cleanup_confirmed",
                ] {
                    assert_eq!(v[k], true, "{k}: {v}");
                }
                assert_eq!(v["state"], "cancelled");
                assert!(v["output"].as_str().unwrap().contains("SDK_MONITOR_OUTPUT"));
            }
            if stage == "TaskListAfterStop" {
                let v = parse_result(&text);
                assert!(
                    v["tasks"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|r| r["state"] != "running")
                );
            }
            if stage == "shell_list" {
                let id = parse_result(&results.lock().unwrap()["shell_open"])["session_id"].clone();
                assert!(text.contains(id.as_str().unwrap()));
            }
            if stage == "shell_close" {
                assert_eq!(parse_result(&text)["cleanup_confirmed"], true);
            }
            if stage == "ExitPlanMode" {
                assert!(request["messages"].to_string().contains("approved"));
            }
            results.lock().unwrap().insert(stage.into(), text);
        }
        if index == steps.len() {
            return answer("PROJECT_SDK_COMPLETE");
        }
        let stage = steps[index];
        let input = match stage {
            "Write" => {
                json!({"file_path":"sdk-acceptance.txt","content":"SDK_OLD_MARKER\nUNCHANGED_LINE\n"})
            }
            "Read" => json!({"file_path":"sdk-acceptance.txt"}),
            "shell_list" => json!({}),
            "shell_read" => {
                json!({"session_id":parse_result(&results.lock().unwrap()["shell_open"])["session_id"],"view":"screen"})
            }
            _ => sequence_input(mode, stage, &results.lock().unwrap()),
        };
        assert!(
            request["tools"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t["function"]["name"] == sdk_tool_name(stage)),
            "Missing offer {stage}"
        );
        tool_reply(&format!("project-{stage}"), sdk_tool_name(stage), input)
    });
    let mut f = fixture(&provider, |p| {
        seed_rich_format(p, true);
    });
    let a = admit(
        &mut f,
        &ready,
        "Exercise local SDK tools only; never contact an external site.",
    );
    let dir = f.path.join("work/tasks").join(&a.task);
    std::fs::create_dir_all(&dir).unwrap();
    let control = dir.join("untouched-control.txt");
    std::fs::write(&control, "SIBLING_PRESERVED").unwrap();
    ready.store(true, Ordering::Release);
    if mode == "plan" {
        f.until(|app| {
            app.handle
                .view()
                .unwrap()
                .generation
                .records("user_questions")
                .iter()
                .any(|q| q.data["kind"] == "plan_approval" && q.data["state"] == "pending")
        });
        f.click_visible("승인");
        f.prepare("user.answer");
    }
    f.wait_conversation_terminal(&a.conversation, "completed");
    f.assert_main_visible(&a.conversation, "PROJECT_SDK_COMPLETE");
    if mode == "files" {
        assert_eq!(
            std::fs::read_to_string(dir.join("sdk-acceptance.txt")).unwrap(),
            "SDK_FINAL_MARKER\nSECOND_EDIT_MARKER\n"
        );
    }
    let ids = names
        .iter()
        .map(|n| format!("project-{n}"))
        .collect::<Vec<_>>();
    let stages = names
        .iter()
        .enumerate()
        .map(|(i, n)| {
            (
                ids[i].as_str(),
                sdk_tool_name(n),
                match *n {
                    "Write" => "written",
                    "Read" => "SDK_OLD_MARKER",
                    "shell_list" => "session_id",
                    "shell_read" => "PTY_READY_MARKER",
                    _ => sequence_marker(n),
                },
            )
        })
        .collect::<Vec<_>>();
    finish_case(&mut f, &a, &stages);
    assert_eq!(
        std::fs::read_to_string(control).unwrap(),
        "SIBLING_PRESERVED"
    );
    f.shutdown();
    assert_eq!(provider.finish().len(), names.len() + 1);
}

#[test]
fn project_tools_files() {
    sdk_project("files");
}
#[test]
fn project_tools_process() {
    sdk_project("process");
}
#[test]
fn project_tools_background() {
    sdk_project("background");
}
#[test]
fn project_tools_deferred() {
    sdk_project("extra");
}
#[test]
fn project_tools_plan() {
    sdk_project("plan");
}
#[test]
fn project_tools_pty() {
    sdk_project("pty");
}

fn domain_project(names: &[&'static str]) {
    let names = names.to_vec();
    let steps = names.clone();
    let rich = Arc::new(Mutex::new(Rich::default()));
    let seed = rich.clone();
    let current = rich.clone();
    let original = Arc::new(Mutex::new(Rich::default()));
    let historical = original.clone();
    let ready = Arc::new(AtomicBool::new(false));
    let latch = ready.clone();
    let results = Arc::new(Mutex::new(BTreeMap::<String, String>::new()));
    let seen = results.clone();
    let provider = LocalProvider::from_handler(move |index, request| {
        gate(&latch);
        if index > 0 {
            let name = steps[index - 1];
            let result = reply_text(request, &format!("native-{name}"));
            let marker = match name {
                "report_finding" => "finding_node_id",
                "update_finding_report" => "report updated",
                _ => tool_marker(name),
            };
            assert!(result.contains(marker), "{name}: {result}");
            let mut r = current.lock().unwrap();
            match name {
                "record_fact" => r.fact = node_result(&result),
                "set_goals" => r.goal = node_result(&result),
                "add_intent" => {
                    r.intent = node_result(&result);
                    r.live = r.intent.clone();
                }
                "report_finding" => {
                    let v = parse_result(&result);
                    r.finding = v["finding_id"].as_str().unwrap().into();
                    r.finding_node = v["finding_node_id"].as_str().unwrap().into();
                }
                "list_facts" | "node_detail" | "get_task_node_detail" => {
                    assert!(result.contains(&r.fact))
                }
                "list_goals" => assert!(result.contains(&r.goal)),
                "list_findings" | "list_task_findings" => assert!(result.contains(&r.finding_node)),
                "traffic_search" => {
                    assert!(result.contains(&r.traffic));
                    assert!(result.contains(&r.new_traffic));
                }
                "list_tasks" => assert!(result.contains(&r.task) && result.contains(&r.other)),
                "list_untested_assets" => {
                    let v = parse_result(&result);
                    let rows = v["assets"].as_array().unwrap();
                    assert!(rows.iter().any(|a| a["id"] == r.untested));
                    assert!(
                        rows.iter()
                            .all(|a| a["label"].as_str().unwrap().contains("fixture.invalid")),
                        "Unattributed discovery must not expand target denominator: {result}"
                    );
                }
                "list_assets" => assert!(result.contains(&r.asset)),
                _ => {}
            }
            seen.lock().unwrap().insert(name.into(), result);
        }
        if index == steps.len() {
            return answer("NATIVE_DOMAIN_COMPLETE");
        }
        let name = steps[index];
        let r = current.lock().unwrap();
        let input = match name {
            "report_finding" => {
                json!({"name":"FINDING_MARKER","summary":"FINDING_MARKER fresh target-owned evidence","vulnclass":"fixture-only","severity":"medium","evidence":"Actual native tool lifecycle fixture, not a security verdict","asset_ids":[r.asset],"traffic_refs":[{"traffic_id":r.traffic,"role":"proof","note":"TRAFFIC_BIND_MARKER"}]})
            }
            "update_finding_report" => {
                json!({"finding_node_id":r.finding_node,"evidence_version":parse_result(&seen.lock().unwrap()["get_finding_traffic"])["version"],"report":"## NATIVE_TARGET_REPORT\nRemediate only the isolated fixture. 한글."})
            }
            // Explicit cross-task queries retain their original semantics; they
            // read historical input and never silently relabel it as this run.
            "list_task_worker_traces" | "get_task_worker_trace" | "search_task_worker_traces" => {
                tool_input(&historical.lock().unwrap(), name)
            }
            _ => tool_input(&r, name),
        };
        assert!(
            request["tools"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t["function"]["name"] == name),
            "Missing offered {name}"
        );
        tool_reply(&format!("native-{name}"), name, input)
    });
    let mut f = fixture(&provider, move |p| {
        let r = seed_rich_format(p, true);
        *seed.lock().unwrap() = r.clone();
        *original.lock().unwrap() = r;
    });
    let control = unrelated_task(&f, &rich.lock().unwrap());
    let a = admit_as(
        &mut f,
        &ready,
        "TASK_MARKER native domain tool acceptance against fixture.invalid only.",
        if names.contains(&"list_task_worker_traces") {
            "auto"
        } else {
            "mainagent"
        },
    );
    rich.lock().unwrap().task = a.task.clone();
    if names.contains(&"prove_goal") {
        f.setup(
            "ui.addGoal",
            json!({"id":a.task,"text":"SPARE_GOAL_MARKER"}),
        );
    }
    ready.store(true, Ordering::Release);
    f.wait_conversation_terminal(&a.conversation, "completed");
    f.assert_main_visible(&a.conversation, "NATIVE_DOMAIN_COMPLETE");
    let r = rich.lock().unwrap().clone();
    let g = f.app.handle.view().unwrap().generation;
    for name in &names {
        if !matches!(*name, "bind_finding_traffic" | "delete_assets_by_host") {
            verify_effect(&g.snapshot, &r, name);
        }
    }
    if names.contains(&"bind_finding_traffic") {
        let link = g
            .records("finding_targets")
            .into_iter()
            .find(|r| {
                r.data["finding_id"] == rich.lock().unwrap().finding
                    && r.data["target_id"] == a.target
            })
            .unwrap();
        assert_eq!(link.data["evidence_version"], "2");
        assert_eq!(link.data["report_evidence_version"], "2");
        assert!(
            link.data["report"]["text"]
                .as_str()
                .unwrap()
                .contains("NATIVE_TARGET_REPORT")
        );
        assert_eq!(
            g.get("findings", &r.finding).unwrap().data["evidence_version"],
            "1",
            "Target-local evidence must not mutate canonical or another target's evidence"
        );
    }
    if names.contains(&"spawn_task") {
        let child = g
            .records("tasks")
            .into_iter()
            .find(|r| r.data["description"] == "SPAWN_MARKER")
            .unwrap();
        let ctx = artex_core::project::task_context(&g.snapshot, &child.header.id).unwrap();
        assert_eq!(ctx.data["target_id"], a.target);
        assert_eq!(ctx.data["batch_id"], a.batch);
        assert_eq!(child.data["parent_ref"], a.task);
    }
    if names.contains(&"delete_assets_by_host") {
        assert!(g.get("assets", &r.asset).is_none());
        assert!(
            g.records("assets")
                .iter()
                .any(|r| r.data["url"] == "https://unrelated.invalid")
        );
    }
    assert_unrelated_task(&f, &control);
    let ids = names
        .iter()
        .map(|n| format!("native-{n}"))
        .collect::<Vec<_>>();
    let stages = names
        .iter()
        .enumerate()
        .map(|(i, n)| {
            (
                ids[i].as_str(),
                *n,
                match *n {
                    "report_finding" => "finding_node_id",
                    "update_finding_report" => "report updated",
                    _ => tool_marker(n),
                },
            )
        })
        .collect::<Vec<_>>();
    finish_case(&mut f, &a, &stages);
    assert_unrelated_task(&f, &control);
    for name in &names {
        if !matches!(*name, "bind_finding_traffic" | "delete_assets_by_host") {
            verify_effect(&f.app.handle.view().unwrap().generation.snapshot, &r, name);
        }
    }
    f.shutdown();
    assert_eq!(provider.finish().len(), names.len() + 1);
}

#[test]
fn project_tools_global_queries() {
    domain_project(&[
        "list_companies",
        "list_assets",
        "list_tasks",
        "list_llm_profiles",
        "traffic_search",
        "traffic_get",
        "traffic_blob",
        "RecallMemory",
    ]);
}
#[test]
fn project_tools_graph_mutations_queries() {
    domain_project(&[
        "record_fact",
        "set_goals",
        "add_hint",
        "add_task_hint",
        "add_intent",
        "prove_goal",
        "list_facts",
        "list_goals",
        "node_detail",
        "get_task_node_detail",
        "graph_overview",
        "get_task_graph",
        "kill_work",
    ]);
}
#[test]
fn project_tools_definitions_memory() {
    domain_project(&[
        "add_company_scope",
        "set_constraints",
        "create_custom_tool",
        "update_custom_tool",
        "create_mcp",
        "update_mcp",
        "RecordMemory",
        "TodoWrite",
    ]);
}
#[test]
fn project_tools_assets_and_child_scope() {
    domain_project(&[
        "add_task_scope",
        "insert_assets",
        "spawn_task",
        "list_untested_assets",
        "delete_assets_by_host",
    ]);
}
#[test]
fn project_tools_findings_evidence_report() {
    domain_project(&[
        "report_finding",
        "bind_finding_traffic",
        "get_finding_traffic",
        "update_finding_report",
        "list_findings",
        "list_task_findings",
    ]);
}
#[test]
fn project_tools_explicit_worker_queries() {
    domain_project(&[
        "list_task_worker_traces",
        "get_task_worker_trace",
        "search_all_worker_traces",
        "search_task_worker_traces",
    ]);
}

fn terminal_tool(name: &'static str) {
    let ready = Arc::new(AtomicBool::new(false));
    let latch = ready.clone();
    let task = Arc::new(Mutex::new(String::new()));
    let current = task.clone();
    let provider = LocalProvider::from_handler(move |index, request| {
        gate(&latch);
        if index == 0 {
            return tool_reply(
                "terminal-tool",
                name,
                if name == "pause_task" {
                    json!({"task_id":current.lock().unwrap().clone()})
                } else {
                    json!({"reason":"The requested local fixture lifecycle was verified; no security coverage conclusion is implied."})
                },
            );
        }
        assert_eq!(
            name, "goal_met",
            "Self-pause must not request another model turn"
        );
        assert_eq!(index, 1);
        assert!(reply_text(request, "terminal-tool").contains("goal marked met"));
        answer("GOAL_TOOL_COMPLETED")
    });
    let mut f = fixture(&provider, |p| {
        seed_rich_format(p, true);
    });
    let a = admit(
        &mut f,
        &ready,
        "Verify an explicit task terminal transition using a local tool fixture.",
    );
    *task.lock().unwrap() = a.task.clone();
    ready.store(true, Ordering::Release);
    f.until(|app| {
        app.pending.is_empty()
            && app
                .handle
                .view()
                .unwrap()
                .generation
                .records("tool_invocations")
                .iter()
                .any(|r| r.data["tool_use_id"] == "terminal-tool" && r.data["state"] == "completed")
            && app
                .handle
                .view()
                .unwrap()
                .generation
                .records("agent_runs")
                .iter()
                .filter(|r| r.data["task_id"] == a.task)
                .all(|r| {
                    !matches!(
                        r.data["state"].as_str(),
                        Some("queued" | "running" | "waiting")
                    )
                })
    });
    let g = f.app.handle.view().unwrap().generation;
    let t = g.get("tasks", &a.task).unwrap();
    assert_eq!(
        t.data["status"],
        if name == "pause_task" {
            "paused"
        } else {
            "done"
        }
    );
    assert!(
        g.records("target_observations")
            .iter()
            .all(|r| r.data["target_id"] != a.target || r.data["kind"] != "check"),
        "A model completion tool is not a verified site check"
    );
    finish_case(
        &mut f,
        &a,
        &[(
            "terminal-tool",
            name,
            if name == "pause_task" {
                "task paused:"
            } else {
                "goal marked met"
            },
        )],
    );
    f.shutdown();
    let requests = provider.finish();
    assert_eq!(
        requests.len(),
        1,
        "Task terminal tools retain their final result without another model turn"
    );
}
#[test]
fn project_tools_pause() {
    terminal_tool("pause_task");
}
#[test]
fn project_tools_goal_met() {
    terminal_tool("goal_met");
}

#[test]
fn project_tools_question_actual_answer_widgets() {
    let ready = Arc::new(AtomicBool::new(false));
    let latch = ready.clone();
    let provider = LocalProvider::from_handler(move |i, request| {
        gate(&latch);
        match i {
            0 => tool_reply(
                "native-question",
                "AskUserQuestion",
                json!({"questions":[{"question":"NATIVE_QUESTION_SCOPE?","options":[{"label":"Local only","description":"Use the isolated fixture"},{"label":"Cancel","description":"Do not continue"}]}]}),
            ),
            1 => {
                assert!(reply_text(request, "native-question").contains("question_id"));
                assert!(request["messages"].to_string().contains("Local only"));
                answer("NATIVE_QUESTION_ANSWERED")
            }
            _ => panic!("Unexpected question replay"),
        }
    });
    let mut f = fixture(&provider, |p| {
        seed_rich_format(p, true);
    });
    let a = admit(
        &mut f,
        &ready,
        "Ask the local fixture question, wait for an explicit answer, then finish.",
    );
    ready.store(true, Ordering::Release);
    f.until(|app| {
        app.handle
            .view()
            .unwrap()
            .generation
            .records("user_questions")
            .iter()
            .any(|q| q.data["state"] == "pending")
    });
    // Admission of a question precedes its durable result transcript. Wait for
    // that real async history to settle before interacting with its controls.
    f.until(|app| {
        app.pending.is_empty()
            && app
                .handle
                .view()
                .unwrap()
                .generation
                .records("conversation_activities")
                .iter()
                .any(|r| {
                    r.data["tool_use_id"] == "native-question" && r.data["kind"] == "tool_result"
                })
    });
    show_tool_result_call(
        &mut f,
        &a.conversation,
        "AskUserQuestion",
        Some("native-question"),
        "question_id",
    );
    select(&mut f, Section::Chat, Some(&a.conversation));
    f.frame(vec![]);
    f.click_visible("Local only — Use the isolated fixture");
    let output = f.click_visible("답변 제출");
    assert!(
        f.app
            .pending
            .values()
            .any(|p| matches!(p,Purpose::Prepare{method,..} if method=="user.answer")),
        "Question click did not submit; error={:?}, pending={:?}, visible={:?}",
        f.app.error,
        f.app.pending.keys().collect::<Vec<_>>(),
        visible_texts(&output, egui::Rect::EVERYTHING)
    );
    f.prepare("user.answer");
    f.wait_conversation_terminal(&a.conversation, "completed");
    f.assert_main_visible(&a.conversation, "NATIVE_QUESTION_ANSWERED");
    let g = f.app.handle.view().unwrap().generation;
    let q = g.records("user_questions")[0];
    assert_eq!(q.data["state"], "answered");
    assert_eq!(
        q.data["answer"]["answers"]["NATIVE_QUESTION_SCOPE?"],
        "Local only"
    );
    finish_case(
        &mut f,
        &a,
        &[("native-question", "AskUserQuestion", "question_id")],
    );
    f.shutdown();
    assert_eq!(provider.finish().len(), 2);
}

#[test]
fn project_tools_cross_target_control_is_denied() {
    let ready = Arc::new(AtomicBool::new(false));
    let latch = ready.clone();
    let rich = Arc::new(Mutex::new(Rich::default()));
    let seed = rich.clone();
    let other = rich.clone();
    let child = Arc::new(Mutex::new(String::new()));
    let selected = child.clone();
    let shadow = [
        "record_fact",
        "set_goals",
        "add_intent",
        "add_hint",
        "set_constraints",
        "add_task_scope",
        "goal_met",
        "report_finding",
        "insert_assets",
        "prove_goal",
        "kill_work",
        "steer_work",
    ];
    let provider = LocalProvider::from_handler(move |i, request| {
        gate(&latch);
        let r = other.lock().unwrap();
        let mut attempts = vec![
            ("pause_task", json!({"task_id":r.other})),
            (
                "add_task_hint",
                json!({"task_id":r.other,"text":"MUST_NOT_APPEAR"}),
            ),
        ];
        for name in shadow {
            let mut input = match name {
                "goal_met" => json!({"reason":"MUST_NOT_COMPLETE_FOREIGN"}),
                "report_finding" => {
                    json!({"vulnclass":"fixture-only","severity":"medium","summary":"MUST_NOT_FIND_FOREIGN","evidence":"No foreign write is authorized"})
                }
                "steer_work" => json!({"intent_id":r.live,"message":"MUST_NOT_STEER_FOREIGN"}),
                _ => tool_input(&r, name),
            };
            // Unknown scalar fields are allowed by the frozen input schemas.
            // They must never override the trusted native task on mutations.
            input["task_id"] = json!(r.task);
            attempts.push((name, input));
        }
        if i > 0 && i <= attempts.len() {
            let name = attempts[i - 1].0;
            let result = reply_text(request, &format!("foreign-{name}"));
            assert!(
                result.contains("PERMISSION_DENIED"),
                "A native task override was accepted for {name}: {result}"
            );
        }
        if i < attempts.len() {
            let (name, input) = &attempts[i];
            return tool_reply(&format!("foreign-{name}"), name, input.clone());
        }
        match i - attempts.len() {
            0 => tool_reply(
                "owned-child",
                "spawn_task",
                json!({"description":"OWNED_SCOPE_CHILD","goal":"Only current admitted target work","seed_first_intent":false}),
            ),
            1 => {
                let result = reply_text(request, "owned-child");
                let id = result
                    .split_whitespace()
                    .find(|s| s.starts_with("task_"))
                    .unwrap()
                    .to_owned();
                *selected.lock().unwrap() = id.clone();
                tool_reply(
                    "owned-hint",
                    "add_task_hint",
                    json!({"task_id":id,"text":"OWNED_CHILD_HINT"}),
                )
            }
            2 => {
                assert!(reply_text(request, "owned-hint").contains("hint added:"));
                tool_reply(
                    "owned-pause",
                    "pause_task",
                    json!({"task_id":selected.lock().unwrap().clone()}),
                )
            }
            3 => {
                assert!(reply_text(request, "owned-pause").contains("task paused:"));
                answer("FOREIGN_MUTATIONS_REJECTED")
            }
            _ => panic!("Unexpected scope replay"),
        }
    });
    let mut f = fixture(&provider, move |p| {
        *seed.lock().unwrap() = seed_rich_format(p, true)
    });
    let r = rich.lock().unwrap().clone();
    let control = unrelated_task(&f, &r);
    let g = f.app.handle.view().unwrap().generation;
    let source_task = g.get("tasks", &r.task).unwrap().clone();
    let exp = source_task.data["exploration_id"].clone();
    let source_graph = g
        .records("exploration_nodes")
        .into_iter()
        .filter(|n| n.data["exploration_id"] == exp)
        .cloned()
        .collect::<Vec<_>>();
    let source_assets = g.records("assets").into_iter().cloned().collect::<Vec<_>>();
    let a = admit_as(
        &mut f,
        &ready,
        "Verify foreign task mutation denial and same-admission child control.",
        "auto",
    );
    ready.store(true, Ordering::Release);
    f.wait_conversation_terminal(&a.conversation, "completed");
    f.assert_main_visible(&a.conversation, "FOREIGN_MUTATIONS_REJECTED");
    let g = f.app.handle.view().unwrap().generation;
    let child_id = child.lock().unwrap().clone();
    let task = g.get("tasks", &child_id).unwrap();
    assert_eq!(task.data["parent_ref"], a.task);
    assert_eq!(task.data["status"], "paused");
    assert!(
        g.records("exploration_nodes")
            .iter()
            .any(|n| n.data["exploration_id"] == task.data["exploration_id"]
                && n.data["payload"]["text"] == "OWNED_CHILD_HINT")
    );
    finish_case(
        &mut f,
        &a,
        &[
            ("owned-child", "spawn_task", "task created:"),
            ("owned-hint", "add_task_hint", "hint added:"),
            ("owned-pause", "pause_task", "task paused:"),
        ],
    );
    assert_unrelated_task(&f, &control);
    let g = f.app.handle.view().unwrap().generation;
    assert_eq!(
        g.get("tasks", &source_task.header.id).unwrap(),
        &source_task
    );
    assert_eq!(
        g.records("exploration_nodes")
            .into_iter()
            .filter(|n| n.data["exploration_id"] == exp)
            .cloned()
            .collect::<Vec<_>>(),
        source_graph
    );
    assert_eq!(
        g.records("assets").into_iter().cloned().collect::<Vec<_>>(),
        source_assets
    );
    for name in ["pause_task", "add_task_hint"].into_iter().chain(shadow) {
        let call = format!("foreign-{name}");
        assert!(
            !g.records("tool_invocations")
                .iter()
                .any(|r| r.data["tool_use_id"] == call)
        );
        show_tool_result_call(
            &mut f,
            &a.conversation,
            name,
            Some(&call),
            "PERMISSION_DENIED",
        );
    }
    assert!(
        !f.app
            .handle
            .view()
            .unwrap()
            .generation
            .records("exploration_nodes")
            .iter()
            .any(|n| n.data["payload"]["text"] == "MUST_NOT_APPEAR")
    );
    f.shutdown();
    assert_eq!(provider.finish().len(), shadow.len() + 6);
}

fn fixture_worker(path: &std::path::Path) {
    seed_rich_format(path, true);
    seed_agent_patch(path, "worker", json!({"enabled":true}));
    let mut st = Store::open(path).unwrap();
    let s = st.snapshot();
    let mut p = Planner::new(&s, "fixture.worker_tools", &json!({}));
    for t in s.records("tools") {
        let mut d = t.data.clone();
        d["agents"] = json!(["mainagent", "auto", "worker"]);
        p.put("tools", &t.header.id, d);
    }
    commit(&mut st, p.done(json!({})));
    st.checkpoint().unwrap();
}
fn worker_profile(f: &mut Fixture, url: &str) {
    let secret = f
        .app
        .handle
        .view()
        .unwrap()
        .generation
        .records("llm_profiles")[0]
        .data["api_key"]["secret_ref"]
        .as_str()
        .unwrap()
        .to_owned();
    let id = provider::profile(f, "Actual native worker", "openai", url, &secret, false);
    f.setup(
        "ui.saveAgentConfig",
        json!({"key":"worker","patch":{"llm_profile_id":id}}),
    );
}

#[test]
fn project_tools_intent_automatically_dispatches_real_worker() {
    let ready = Arc::new(AtomicBool::new(false));
    let latch = ready.clone();
    let completed = Arc::new(AtomicBool::new(false));
    let done = completed.clone();
    let worker = LocalProvider::from_handler(|i, request| match i {
        0 => tool_reply(
            "auto-worker-file",
            "Write",
            json!({"file_path":"auto-worker.txt","content":"AUTO_WORKER_EXECUTED"}),
        ),
        1 => {
            assert!(reply_text(request, "auto-worker-file").contains("written"));
            answer("AUTO_WORKER_RESULT_MARKER")
        }
        _ => panic!("Unexpected worker replay"),
    });
    let provider = LocalProvider::from_handler(move |i, request| {
        gate(&latch);
        match i {
            0 => tool_reply(
                "auto-intent",
                "add_intent",
                json!({"summary":"Automatically execute only the local worker fixture"}),
            ),
            1 => {
                let id = node_result(&reply_text(request, "auto-intent"));
                gate(&done);
                tool_reply(
                    "auto-worker-output",
                    "get_worker_output",
                    json!({"intent_id":id}),
                )
            }
            2 => {
                assert!(
                    reply_text(request, "auto-worker-output").contains("AUTO_WORKER_RESULT_MARKER")
                );
                answer("AUTOMATIC_DISPATCH_COMPLETE")
            }
            _ => panic!("Unexpected root replay"),
        }
    });
    let mut f = fixture(&provider, fixture_worker);
    worker_profile(&mut f, &worker.url);
    let a = admit(
        &mut f,
        &ready,
        "Create one intent and wait for its actual worker result; no manual rerun.",
    );
    ready.store(true, Ordering::Release);
    f.until(|app| {
        app.handle
            .view()
            .unwrap()
            .generation
            .records("agent_runs")
            .iter()
            .any(|r| {
                r.data["task_id"] == a.task
                    && r.data["intent_id"].is_string()
                    && r.data["state"] == "completed"
            })
    });
    let g = f.app.handle.view().unwrap().generation;
    let run = g
        .records("agent_runs")
        .into_iter()
        .find(|r| r.data["task_id"] == a.task && r.data["intent_id"].is_string())
        .unwrap();
    let ctx = artex_core::project::run_context(&g.snapshot, run).unwrap();
    assert_eq!(ctx.data["target_id"], a.target);
    assert_eq!(ctx.data["batch_id"], a.batch);
    assert_eq!(
        std::fs::read_to_string(
            f.path
                .join("work/tasks")
                .join(&a.task)
                .join("auto-worker.txt")
        )
        .unwrap(),
        "AUTO_WORKER_EXECUTED"
    );
    completed.store(true, Ordering::Release);
    f.wait_conversation_terminal(&a.conversation, "completed");
    finish_case(
        &mut f,
        &a,
        &[
            ("auto-intent", "add_intent", "intent created:"),
            (
                "auto-worker-output",
                "get_worker_output",
                "AUTO_WORKER_RESULT_MARKER",
            ),
        ],
    );
    f.shutdown();
    assert_eq!(worker.finish().len(), 2);
    assert_eq!(provider.finish().len(), 3);
}

#[test]
fn project_tools_steer_and_kill_actual_live_worker() {
    let ready = Arc::new(AtomicBool::new(false));
    let latch = ready.clone();
    let started = Arc::new(AtomicBool::new(false));
    let running = started.clone();
    let release = Arc::new(AtomicBool::new(false));
    let released = release.clone();
    let consumed = Arc::new(AtomicBool::new(false));
    let delivered = consumed.clone();
    let worker = LocalProvider::from_handler(move |i, request| match i {
        0 => {
            gate(&released);
            tool_reply(
                "controlled-worker-read",
                "Read",
                json!({"file_path":"steer.txt"}),
            )
        }
        1 => {
            assert!(reply_text(request, "controlled-worker-read").contains("NATIVE_STEER_FILE"));
            assert!(
                request["messages"]
                    .to_string()
                    .contains("NATIVE_STEERING_DELIVERED")
            );
            delivered.store(true, Ordering::Release);
            Step::Hold
        }
        _ => panic!("Stopped worker replayed"),
    });
    let intent = Arc::new(Mutex::new(String::new()));
    let target = intent.clone();
    let provider = LocalProvider::from_handler(move |i, request| {
        gate(&latch);
        match i {
            0 => tool_reply(
                "controlled-intent",
                "add_intent",
                json!({"summary":"LIVE_NATIVE_CONTROL"}),
            ),
            1 => {
                *target.lock().unwrap() = node_result(&reply_text(request, "controlled-intent"));
                gate(&running);
                tool_reply(
                    "controlled-steer",
                    "steer_work",
                    json!({"intent_id":target.lock().unwrap().clone(),"message":"NATIVE_STEERING_DELIVERED"}),
                )
            }
            2 => {
                assert!(
                    reply_text(request, "controlled-steer")
                        .contains("Injected corrective instructions")
                );
                release.store(true, Ordering::Release);
                gate(&consumed);
                tool_reply(
                    "controlled-kill",
                    "kill_work",
                    json!({"intent_id":target.lock().unwrap().clone()}),
                )
            }
            3 => {
                assert!(reply_text(request, "controlled-kill").contains("termination signal"));
                answer("NATIVE_WORKER_STOPPED")
            }
            _ => panic!("Unexpected control turn"),
        }
    });
    let mut f = fixture(&provider, fixture_worker);
    worker_profile(&mut f, &worker.url);
    let a = admit(
        &mut f,
        &ready,
        "Create an isolated local worker, deliver a correction, then stop it.",
    );
    let dir = f.path.join("work/tasks").join(&a.task);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("steer.txt"), "NATIVE_STEER_FILE").unwrap();
    ready.store(true, Ordering::Release);
    f.until(|_| !intent.lock().unwrap().is_empty());
    let id = intent.lock().unwrap().clone();
    f.until(|_| worker.requests().len() == 1);
    started.store(true, Ordering::Release);
    f.wait_conversation_terminal(&a.conversation, "completed");
    let g = f.app.handle.view().unwrap().generation;
    let steering = g
        .records("steering_messages")
        .into_iter()
        .find(|r| r.data["text"] == "NATIVE_STEERING_DELIVERED")
        .unwrap();
    assert_eq!(steering.data["state"], "consumed");
    let run = g
        .get(
            "agent_runs",
            steering.data["target_run_id"].as_str().unwrap(),
        )
        .unwrap();
    assert_eq!(run.data["task_id"], a.task);
    assert_eq!(run.data["state"], "cancelled");
    assert_eq!(
        g.get("exploration_nodes", &id).unwrap().data["state"],
        "stopped"
    );
    finish_case(
        &mut f,
        &a,
        &[
            (
                "controlled-steer",
                "steer_work",
                "Injected corrective instructions",
            ),
            ("controlled-kill", "kill_work", "termination signal"),
        ],
    );
    f.shutdown();
    assert_eq!(provider.finish().len(), 4);
    assert_eq!(worker.finish().len(), 2);
}

#[test]
fn project_tools_target_local_retest_staged_then_sealed() {
    let rich = Arc::new(Mutex::new(Rich::default()));
    let seed = rich.clone();
    let release = Arc::new(AtomicBool::new(false));
    let released = release.clone();
    let provider = LocalProvider::from_handler(move |i, request| match i {
        0 => tool_reply(
            "target-retest-context",
            "get_finding_retest_context",
            json!({}),
        ),
        1 => {
            let text = reply_text(request, "target-retest-context");
            assert!(text.contains("FINDING_MARKER") && text.contains("target_link"));
            tool_reply(
                "target-retest-verdict",
                "record_finding_retest_result",
                json!({"verdict":"fixed","summary":"TARGET_LOCAL_VERDICT","evidence":"Local retest lifecycle fixture evidence"}),
            )
        }
        2 => {
            assert!(reply_text(request, "target-retest-verdict").contains("fixed"));
            gate(&released);
            answer("TARGET_RETEST_DONE")
        }
        _ => panic!("Retest replay"),
    });
    let mut f = fixture(&provider, move |path| {
        *seed.lock().unwrap() = seed_rich_format(path, true);
        seed_agent_patch(path, "retester", json!({"enabled":true}));
        let mut st = Store::open(path).unwrap();
        let s = st.snapshot();
        let mut p = Planner::new(&s, "fixture.retest_tools", &json!({}));
        for key in ["get_finding_retest_context", "record_finding_retest_result"] {
            let t = s
                .records("tools")
                .into_iter()
                .find(|r| r.data["key"] == key)
                .unwrap();
            let mut d = t.data.clone();
            d["agents"] = json!(["mainagent", "auto", "retester"]);
            p.put("tools", &t.header.id, d);
        }
        commit(&mut st, p.done(json!({})));
        st.checkpoint().unwrap();
    });
    let r = rich.lock().unwrap().clone();
    let canonical = f
        .app
        .handle
        .view()
        .unwrap()
        .generation
        .get("findings", &r.finding)
        .unwrap()
        .clone();
    for address in ["fixture.invalid", "other.invalid"] {
        mutation(
            &mut f,
            Mutation::AddTarget {
                address: address.into(),
                name: address.into(),
            },
        );
    }
    let targets = f
        .app
        .handle
        .view()
        .unwrap()
        .generation
        .records("analysis_targets")
        .into_iter()
        .cloned()
        .collect::<Vec<_>>();
    let target = targets
        .iter()
        .find(|r| r.data["canonical_address"] == "fixture.invalid")
        .unwrap()
        .header
        .id
        .clone();
    let control = targets
        .iter()
        .find(|r| r.data["canonical_address"] == "other.invalid")
        .unwrap()
        .clone();
    for id in [&target, &control.header.id] {
        mutation(
            &mut f,
            Mutation::LinkFinding {
                finding_id: r.finding.clone(),
                target_id: id.clone(),
                evidence: "FINDING_MARKER target association input".into(),
            },
        );
    }
    let g = f.app.handle.view().unwrap().generation;
    let link = g
        .records("finding_targets")
        .into_iter()
        .find(|r| r.data["target_id"] == target)
        .unwrap()
        .header
        .id
        .clone();
    let other = g
        .records("finding_targets")
        .into_iter()
        .find(|r| r.data["target_id"] == control.header.id)
        .unwrap()
        .clone();
    mutation(
        &mut f,
        Mutation::RetestFinding {
            link_id: link.clone(),
            notes: "Only the explicitly associated target".into(),
        },
    );
    f.until(|app| {
        app.handle
            .view()
            .unwrap()
            .generation
            .records("finding_retests")
            .iter()
            .any(|r| r.data["summary"] == "TARGET_LOCAL_VERDICT")
    });
    let g = f.app.handle.view().unwrap().generation;
    let rt = g
        .records("finding_retests")
        .into_iter()
        .find(|r| r.data["summary"] == "TARGET_LOCAL_VERDICT")
        .unwrap();
    let conversation = rt.data["conversation_id"].as_str().unwrap().to_owned();
    assert_eq!(rt.data["status"], "running");
    assert_eq!(
        g.get("finding_targets", &link).unwrap().data["status"],
        "pending"
    );
    let ctx = g
        .records("analysis_task_contexts")
        .into_iter()
        .find(|r| r.data["conversation_id"] == conversation)
        .unwrap();
    let a = Admission {
        conversation: conversation.clone(),
        task: ctx.data["task_id"].as_str().unwrap().into(),
        target: target.clone(),
        batch: ctx.data["batch_id"].as_str().unwrap().into(),
        control,
    };
    release.store(true, Ordering::Release);
    f.wait_conversation_terminal(&conversation, "completed");
    let g = f.app.handle.view().unwrap().generation;
    assert_eq!(
        g.get("finding_targets", &link).unwrap().data["status"],
        "fixed"
    );
    assert_eq!(g.get("finding_targets", &other.header.id).unwrap(), &other);
    assert_eq!(g.get("findings", &canonical.header.id).unwrap(), &canonical);
    finish_case(
        &mut f,
        &a,
        &[
            (
                "target-retest-context",
                "get_finding_retest_context",
                "FINDING_MARKER",
            ),
            (
                "target-retest-verdict",
                "record_finding_retest_result",
                "fixed",
            ),
        ],
    );
    let g = f.app.handle.view().unwrap().generation;
    assert_eq!(
        g.get("finding_targets", &link).unwrap().data["status"],
        "fixed"
    );
    assert_eq!(g.get("finding_targets", &other.header.id).unwrap(), &other);
    assert_eq!(g.get("findings", &canonical.header.id).unwrap(), &canonical);
    f.shutdown();
    assert_eq!(provider.finish().len(), 3);
}

#[test]
fn project_tools_webfetch_actual_http_and_outside_target_denied_before_host() {
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}/native-evidence", listener.local_addr().unwrap());
    let address = url.clone();
    let input = url.clone();
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = calls.clone();
    let stop = Arc::new(AtomicBool::new(false));
    let end = stop.clone();
    let site = std::thread::spawn(move || {
        while !end.load(Ordering::Acquire) {
            match listener.accept() {
                Ok((mut s, _)) => {
                    s.set_nonblocking(false).unwrap();
                    s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                    let mut bytes = [0; 8192];
                    let n = s.read(&mut bytes).unwrap();
                    assert!(
                        String::from_utf8_lossy(&bytes[..n]).starts_with("GET /native-evidence ")
                    );
                    count.fetch_add(1, Ordering::AcqRel);
                    let body = "NATIVE_HTTP_RESPONSE_MARKER 한글";
                    write!(s,"HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",body.len(),body).unwrap();
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(5))
                }
                Err(e) => panic!("{e}"),
            }
        }
    });
    let ready = Arc::new(AtomicBool::new(false));
    let latch = ready.clone();
    let provider = LocalProvider::from_handler(move |i, request| {
        gate(&latch);
        match i {
            0 => tool_reply("allowed-fetch", "WebFetch", json!({"url":input})),
            1 => {
                assert!(
                    reply_text(request, "allowed-fetch").contains("NATIVE_HTTP_RESPONSE_MARKER")
                );
                tool_reply(
                    "denied-fetch",
                    "WebFetch",
                    json!({"url":input.replace("127.0.0.1","localhost")}),
                )
            }
            2 => {
                assert!(reply_text(request, "denied-fetch").contains("PERMISSION_DENIED"));
                answer("NATIVE_HTTP_BOUNDARY_COMPLETE")
            }
            _ => panic!("Unexpected fetch replay"),
        }
    });
    let mut f = fixture(&provider, |p| {
        seed_rich_format(p, true);
    });
    let a = admit_address(
        &mut f,
        &ready,
        "Fetch only the single allowed local URL.",
        "mainagent",
        &address,
    );
    ready.store(true, Ordering::Release);
    f.wait_conversation_terminal(&a.conversation, "completed");
    assert_eq!(calls.load(Ordering::Acquire), 1);
    let g = f.app.handle.view().unwrap().generation;
    assert!(
        g.records("target_observations")
            .iter()
            .any(|r| r.data["target_id"] == a.target
                && r.data["kind"] == "check"
                && r.data["actual_scope"]["url"] == url)
    );
    assert!(
        !g.records("tool_invocations")
            .iter()
            .any(|r| r.data["tool_use_id"] == "denied-fetch")
    );
    show_tool_result_call(
        &mut f,
        &a.conversation,
        "WebFetch",
        Some("denied-fetch"),
        "PERMISSION_DENIED",
    );
    finish_case(
        &mut f,
        &a,
        &[("allowed-fetch", "WebFetch", "NATIVE_HTTP_RESPONSE_MARKER")],
    );
    show_tool_result_call(
        &mut f,
        &a.conversation,
        "WebFetch",
        Some("denied-fetch"),
        "PERMISSION_DENIED",
    );
    f.shutdown();
    stop.store(true, Ordering::Release);
    site.join().unwrap();
    assert_eq!(calls.load(Ordering::Acquire), 1);
    assert_eq!(provider.finish().len(), 3);
}

#[test]
fn project_tools_child_inherits_scope_and_readonly_graph_digest_worker_history() {
    let ready = Arc::new(AtomicBool::new(false));
    let latch = ready.clone();
    let rich = Arc::new(Mutex::new(Rich::default()));
    let seed = rich.clone();
    let input = rich.clone();
    let child_input = rich.clone();
    let names = ["expand_digest", "get_worker_output", "get_worker_trace"];
    let worker = LocalProvider::from_handler(move |index, request| {
        if index > 0 {
            let name = names[index - 1];
            let result = reply_text(request, &format!("inherited-{name}"));
            assert!(result.contains(tool_marker(name)), "{name}: {result}");
            if name != "expand_digest" {
                assert!(
                    result.contains("inherited") && result.contains("source_task_id"),
                    "Read-only provenance missing: {result}"
                );
            }
        }
        if index == names.len() {
            return answer("INHERITED_GRAPH_COMPLETE");
        }
        let name = names[index];
        tool_reply(
            &format!("inherited-{name}"),
            name,
            tool_input(&child_input.lock().unwrap(), name),
        )
    });
    let provider = LocalProvider::from_handler(move |index, request| {
        gate(&latch);
        match index {
            0 => tool_reply(
                "source-child",
                "spawn_task",
                json!({"description":"SOURCE_CHILD_MARKER","goal":"Read only explicitly inherited historical inputs","seed_first_intent":true,"source_task_ids":[input.lock().unwrap().task]}),
            ),
            1 => {
                assert!(reply_text(request, "source-child").contains("task created:"));
                answer("ROOT_CHILD_ADMITTED")
            }
            _ => panic!("Unexpected parent turn"),
        }
    });
    let mut f = fixture(&provider, move |p| {
        *seed.lock().unwrap() = seed_rich_format(p, true);
        seed_agent_patch(p, "worker", json!({"enabled":true}));
        let mut store = Store::open(p).unwrap();
        let s = store.snapshot();
        let mut b = Planner::new(&s, "fixture.worker_bindings", &json!({}));
        for t in s.records("tools") {
            let mut d = t.data.clone();
            d["agents"] = json!(["mainagent", "auto", "worker"]);
            b.put("tools", &t.header.id, d);
        }
        commit(&mut store, b.done(json!({})));
        store.checkpoint().unwrap();
    });
    // Reuse the admitted memory reference from the saved main profile; both
    // providers stay behind the same synthetic-only credential boundary.
    let api = f
        .app
        .handle
        .view()
        .unwrap()
        .generation
        .records("llm_profiles")[0]
        .data["api_key"]
        .clone();
    let secret = api["secret_ref"].as_str().unwrap().to_owned();
    let id = provider::profile(
        &mut f,
        "Child worker model",
        "openai",
        &worker.url,
        &secret,
        false,
    );
    f.setup(
        "ui.saveAgentConfig",
        json!({"key":"worker","patch":{"llm_profile_id":id}}),
    );
    let a = admit(
        &mut f,
        &ready,
        "Create one target-scoped child that explicitly inherits the saved fixture graph.",
    );
    ready.store(true, Ordering::Release);
    f.wait_conversation_terminal(&a.conversation, "completed");
    f.until(|app| {
        worker.requests().len() == 4
            && app
                .handle
                .view()
                .unwrap()
                .generation
                .records("agent_runs")
                .iter()
                .any(|r| {
                    r.data["state"] == "completed"
                        && r.data["intent_id"].is_string()
                        && artex_core::project::run_context(
                            &app.handle.view().unwrap().generation.snapshot,
                            r,
                        )
                        .is_some()
                })
    });
    let g = f.app.handle.view().unwrap().generation;
    let child = g
        .records("tasks")
        .into_iter()
        .find(|r| r.data["description"] == "SOURCE_CHILD_MARKER")
        .unwrap();
    assert_eq!(child.data["parent_ref"], a.task);
    let ctx = artex_core::project::task_context(&g.snapshot, &child.header.id).unwrap();
    assert_eq!(ctx.data["target_id"], a.target);
    assert_eq!(ctx.data["batch_id"], a.batch);
    let child_admission = Admission {
        task: child.header.id.clone(),
        ..a.clone()
    };
    finish_case(
        &mut f,
        &a,
        &[("source-child", "spawn_task", "task created:")],
    );
    let stages = names
        .iter()
        .map(|name| (format!("inherited-{name}"), *name, tool_marker(name)))
        .collect::<Vec<_>>();
    let refs = stages
        .iter()
        .map(|(id, n, m)| (id.as_str(), *n, *m))
        .collect::<Vec<_>>();
    finish_case_at(&mut f, &child_admission, &refs, &child_admission.task);
    // The public execution-log controls are a navigable native route to child
    // results as well; the task-transcript viewer above is not an injected pane.
    let g = f.app.handle.view().unwrap().generation;
    let worker_run = g
        .records("agent_runs")
        .into_iter()
        .find(|r| r.data["task_id"] == child_admission.task && r.data["intent_id"].is_string())
        .unwrap();
    let activity = g
        .records("activity")
        .into_iter()
        .find(|r| {
            r.data["tool_use_id"] == "inherited-expand_digest" && r.data["kind"] == "tool_result"
        })
        .unwrap()
        .header
        .id
        .clone();
    f.source_action(Section::Logs,None,"ui.activityHistory",json!({"task":child_admission.task,"session":format!("intent:{}",worker_run.data["intent_id"].as_str().unwrap()),"limit":200}));
    f.source_result_visible("ui.activityHistory", None, "expand_digest");
    f.source_action(
        Section::Logs,
        None,
        "ui.activityDetail",
        json!({"task":child_admission.task,"id":activity}),
    );
    f.source_result_visible("ui.activityDetail", None, "DIGEST_MARKER");
    f.shutdown();
    assert_eq!(provider.finish().len(), 2);
    assert_eq!(worker.finish().len(), 4);
}

#[test]
fn project_tools_compress() {
    let ready = Arc::new(AtomicBool::new(false));
    let latch = ready.clone();
    let rich = Arc::new(Mutex::new(Rich::default()));
    let seeded = rich.clone();
    let block = Arc::new(Mutex::new(Value::Null));
    let observed = block.clone();
    let source_result = Arc::new(Mutex::new(String::new()));
    let actual_read = source_result.clone();
    let provider = LocalProvider::from_handler(move |index, request| {
        gate(&latch);
        match index {
            0 => {
                assert!(
                    request["tools"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|t| t["function"]["name"] == "Compress")
                );
                tool_reply(
                    "compress-source",
                    "Read",
                    json!({"file_path":"compress-source.txt"}),
                )
            }
            1 => {
                let original = reply_text(request, "compress-source");
                assert!(original.contains("NOA_ORIGINAL_MARKER"));
                *actual_read.lock().unwrap() =
                    original.split("\n<noa-ref").next().unwrap().to_owned();
                let reference = original
                    .split("<noa-ref id=\"")
                    .nth(1)
                    .unwrap()
                    .split('"')
                    .next()
                    .unwrap();
                tool_reply(
                    "actual-compress",
                    "Compress",
                    json!({"content":[{"startId":reference,"endId":reference,
                "summary":"NOA_SUMMARY_MARKER: preserved the complete isolated original Read exchange, its file path and repeated evidence; no additional safety conclusion was inferred."}]}),
                )
            }
            2 => {
                let text = reply_text(request, "actual-compress");
                let result: Value = serde_json::from_str(&text)
                    .unwrap_or_else(|error| panic!("Compress actual result {text}: {error}"));
                assert_eq!(result["originals_preserved"], true);
                assert_eq!(result["blocks"].as_array().unwrap().len(), 1);
                assert!(request.to_string().contains("NOA_SUMMARY_MARKER"));
                assert!(
                    !request["messages"]
                        .to_string()
                        .contains("NOA_ORIGINAL_MARKER"),
                    "The covered Read exchange must leave the active model context while its exact original remains archived"
                );
                *observed.lock().unwrap() = result["blocks"][0].clone();
                answer("COMPRESS_ACTUAL_ARCHIVE_COMPLETE")
            }
            _ => panic!("Compress must not replay the source file work"),
        }
    });
    let secret = artex_core::new_id("secret");
    let mut f = Fixture::configured_seeded(
        |profile| ServiceConfig {
            host_factory: Some(factory(
                profile,
                BTreeMap::from([(secret.clone(), "compression-fixture-key".into())]),
                Probe::default(),
            )),
            wake_ui: None,
        },
        move |path| *seeded.lock().unwrap() = seed_rich_format(path, true),
    );
    let profile = provider::profile(
        &mut f,
        "Acceptance model",
        "openai",
        &provider.url,
        &secret,
        false,
    );
    f.setup("ui.activateLLMProfile", json!({"id":profile}));
    f.setup("ui.setSettings", json!({"patch":{"noa_compaction":true}}));
    let a = admit(
        &mut f,
        &ready,
        "Archive only the actual native Read exchange.",
    );
    let task = a.task.clone();
    let file = f
        .path
        .join("work")
        .join("tasks")
        .join(&task)
        .join("compress-source.txt");
    // Read deliberately caps each long line at 2000 bytes. Multiple ordinary
    // lines exercise the 5000-character Compress contract without truncation.
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let original = "NOA_ORIGINAL_MARKER preserved local observation\n".repeat(200);
    std::fs::write(&file, &original).unwrap();
    ready.store(true, Ordering::Release);
    f.until(|app| {
        app.pending.is_empty()
            && provider.requests().len() == 3
            && app
                .handle
                .view()
                .unwrap()
                .generation
                .records("agent_runs")
                .iter()
                .filter(|r| r.data["task_id"] == task)
                .all(|r| {
                    !matches!(
                        r.data["state"].as_str(),
                        Some("queued" | "running" | "waiting")
                    )
                })
    });
    f.assert_main_visible(&a.conversation, "COMPRESS_ACTUAL_ARCHIVE_COMPLETE");
    show_tool_result(&mut f, &a.conversation, "Compress", "originals_preserved");
    let actual = block.lock().unwrap().clone();
    let body = json!({"text":null,"blob":actual["archive"]});
    let archive = read_verified_body(&mut f, body.clone());
    let decoded: Value = serde_json::from_str(&archive).unwrap();
    assert_eq!(decoded["protocol"], "artex-compression/1");
    assert_eq!(decoded["messages"].as_array().unwrap().len(), 2);
    assert!(
        decoded["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["message"]["content"]
                .as_array()
                .unwrap()
                .iter()
                .any(|b| b["type"] == "tool_result"
                    && b["content"] == *source_result.lock().unwrap())),
        "The complete original Read result must survive byte for byte in the verified archive"
    );
    let invocation = f
        .app
        .handle
        .view()
        .unwrap()
        .generation
        .records("tool_invocations")
        .into_iter()
        .find(|i| i.data["name"] == "Compress")
        .unwrap()
        .clone();
    assert_eq!(invocation.data["state"], "completed");
    f.reopen_acceptance(true);
    assert_eq!(read_verified_body(&mut f, body), archive);
    assert_eq!(
        f.app
            .handle
            .view()
            .unwrap()
            .generation
            .get("tool_invocations", &invocation.header.id)
            .unwrap(),
        &invocation
    );
    show_tool_result(&mut f, &a.conversation, "Compress", "originals_preserved");
    finish_case(
        &mut f,
        &a,
        &[
            ("actual-compress", "Compress", "originals_preserved"),
            ("compress-source", "Read", "NOA_ORIGINAL_MARKER"),
        ],
    );
    f.shutdown();
    assert_eq!(provider.finish().len(), 3);
    println!(
        "TOOL_ACCEPT {}",
        json!({"tool":"Compress","actual_model_reference":true,"complete_read_exchange_archived":true,"verified_archive_original_bytes":true,"display_and_readonly_reopen":true})
    );
}

#[test]
fn project_tools_skills() {
    let ready = Arc::new(AtomicBool::new(false));
    let latch = ready.clone();
    let rich = Arc::new(Mutex::new(Rich::default()));
    let seeded = rich.clone();
    let provider = LocalProvider::from_handler(move |index, request| {
        gate(&latch);
        match index {
            0 => tool_reply(
                "skill-create",
                "create_skill",
                json!({"name":"created-skill","description":"Created by the actual model tool","instructions":"CREATED_SKILL_MARKER"}),
            ),
            1 => {
                assert!(reply_text(request, "skill-create").contains("created-skill"));
                tool_reply(
                    "skill-update",
                    "update_skill_file",
                    json!({"name":"starter-skill","file":"scripts/note.txt","content":"SKILL_RESOURCE_MARKER"}),
                )
            }
            2 => {
                assert!(reply_text(request, "skill-update").contains("true"));
                assert!(
                    request["tools"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|t| t["function"]["name"] == "Skill")
                );
                tool_reply("skill-load", "Skill", json!({"name":"starter-skill"}))
            }
            3 => {
                assert!(reply_text(request, "skill-load").contains("SKILL_INSTRUCTIONS_MARKER"));
                answer("SKILL_SEQUENCE_COMPLETE")
            }
            _ => panic!("Unexpected Skill provider request"),
        }
    });
    let secret = artex_core::new_id("secret");
    let probe = Probe::default();
    let mut f = Fixture::configured_seeded(
        |profile| {
            // An existing approved original is fixture input. Only created-skill
            // and scripts/note.txt are effects claimed for the model tools.
            let dir = profile.join("shared-resources/skills/starter-skill");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("SKILL.md"),"---\nname: starter-skill\ndescription: Local acceptance original\n---\nSKILL_INSTRUCTIONS_MARKER: inspect only the local supplied note.\n").unwrap();
            ServiceConfig {
                host_factory: Some(factory(
                    profile,
                    BTreeMap::from([(secret.clone(), "skill-fixture-key".into())]),
                    probe.clone(),
                )),
                wake_ui: None,
            }
        },
        move |path| {
            *seeded.lock().unwrap() = seed_rich_format(path, true);
            let mut store = Store::open(path).unwrap();
            let snapshot = store.snapshot();
            let agent = snapshot
                .records("agents")
                .into_iter()
                .find(|a| a.data["key"] == "mainagent")
                .unwrap();
            let mut p = Planner::new(&snapshot, "fixture.skill_approval", &json!({}));
            p.insert(
                "agent_skill_visibility",
                artex_core::collection_prefix("agent_skill_visibility").unwrap(),
                json!({"agent_id":agent.header.id,"skill_name":"starter-skill","enabled":true}),
            )
            .unwrap();
            commit(&mut store, p.done(json!({})));
            store.checkpoint().unwrap();
        },
    );
    let profile = provider::profile(
        &mut f,
        "Acceptance model",
        "openai",
        &provider.url,
        &secret,
        false,
    );
    f.setup("ui.activateLLMProfile", json!({"id":profile}));
    let r = rich.lock().unwrap().clone();
    let control = unrelated_task(&f, &r);
    let untouched = f
        .app
        .profile
        .join("shared-resources/skills/starter-skill/SKILL.md");
    let original_instructions = std::fs::read(&untouched).unwrap();
    let a = admit(
        &mut f,
        &ready,
        "Create, update and load only isolated approved skills.",
    );
    let task = a.task.clone();
    ready.store(true, Ordering::Release);
    f.until(|app| {
        app.pending.is_empty()
            && provider.requests().len() == 4
            && app
                .handle
                .view()
                .unwrap()
                .generation
                .records("agent_runs")
                .iter()
                .filter(|r| r.data["task_id"] == task)
                .all(|r| {
                    !matches!(
                        r.data["state"].as_str(),
                        Some("queued" | "running" | "waiting")
                    )
                })
    });
    f.assert_main_visible(&a.conversation, "SKILL_SEQUENCE_COMPLETE");
    let originals = f.app.profile.join("shared-resources/skills");
    let created = std::fs::read(originals.join("created-skill/SKILL.md")).unwrap();
    assert!(String::from_utf8_lossy(&created).contains("CREATED_SKILL_MARKER"));
    assert_eq!(
        std::fs::read(originals.join("starter-skill/scripts/note.txt")).unwrap(),
        b"SKILL_RESOURCE_MARKER"
    );
    assert_unrelated_task(&f, &control);
    assert_eq!(std::fs::read(&untouched).unwrap(), original_instructions);
    let cases = [
        ("create_skill", "created-skill"),
        ("update_skill_file", "true"),
        ("Skill", "SKILL_INSTRUCTIONS_MARKER"),
    ];
    for (name, marker) in cases {
        show_tool_result(&mut f, &a.conversation, name, marker);
    }
    let invocations = f
        .app
        .handle
        .view()
        .unwrap()
        .generation
        .records("tool_invocations")
        .into_iter()
        .filter(|i| {
            ["skill-create", "skill-update", "skill-load"]
                .contains(&i.data["tool_use_id"].as_str().unwrap_or(""))
        })
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(invocations.len(), 3);
    for i in &invocations {
        assert_eq!(i.data["state"], "completed");
    }
    f.reopen_acceptance(true);
    assert_unrelated_task(&f, &control);
    assert_eq!(std::fs::read(&untouched).unwrap(), original_instructions);
    assert_eq!(
        std::fs::read(originals.join("created-skill/SKILL.md")).unwrap(),
        created
    );
    assert_eq!(
        std::fs::read(originals.join("starter-skill/scripts/note.txt")).unwrap(),
        b"SKILL_RESOURCE_MARKER"
    );
    for invocation in &invocations {
        assert_eq!(
            f.app
                .handle
                .view()
                .unwrap()
                .generation
                .get("tool_invocations", &invocation.header.id)
                .unwrap(),
            invocation
        );
    }
    for (name, marker) in cases {
        show_tool_result(&mut f, &a.conversation, name, marker);
        println!(
            "TOOL_ACCEPT {}",
            json!({"tool":name,"real_original_resource_effects":true,"explicit_visibility":true,"display_and_readonly_reopen":true})
        );
    }
    let effects = probe.results.lock().unwrap();
    for (name, _) in cases {
        assert!(
            effects
                .iter()
                .any(|e| e["request"]["input"]["name"] == name && e.get("error").is_none())
        );
    }
    drop(effects);
    finish_case(
        &mut f,
        &a,
        &[
            ("skill-create", "create_skill", "created-skill"),
            ("skill-update", "update_skill_file", "true"),
            ("skill-load", "Skill", "SKILL_INSTRUCTIONS_MARKER"),
        ],
    );
    f.shutdown();
    assert_eq!(provider.finish().len(), 4);
}

#[test]
fn project_tools_web_search() {
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let received = Arc::new(Mutex::new(None));
    let captured = received.clone();
    let search = std::thread::spawn(move || {
        let start = Instant::now();
        let mut socket = loop {
            match listener.accept() {
                Ok((socket, _)) => break socket,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(start.elapsed() < Duration::from_secs(60));
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(e) => panic!("{e}"),
            }
        };
        // accept() is polled, but the HTTP reader must wait for reqwest's
        // header/body writes. Reset the accepted stream's nonblocking mode;
        // setting a read timeout alone does not reset it on Windows.
        socket.set_nonblocking(false).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let mut bytes = Vec::new();
        let mut b = [0];
        while !bytes.ends_with(b"\r\n\r\n") {
            socket.read_exact(&mut b).unwrap();
            bytes.push(b[0]);
        }
        let header = String::from_utf8(bytes).unwrap();
        let length = header
            .lines()
            .find_map(|line| {
                line.split_once(':')
                    .filter(|(key, _)| key.eq_ignore_ascii_case("content-length"))
                    .map(|(_, value)| value.trim().parse::<usize>().unwrap())
            })
            .unwrap();
        let mut body = vec![0; length];
        socket.read_exact(&mut body).unwrap();
        assert!(header.starts_with("POST /v1/messages "));
        assert!(
            header
                .to_lowercase()
                .contains("x-api-key: search-fixture-credential")
        );
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["tools"][0]["type"], "web_search_20250305");
        assert!(
            body["messages"][0]["content"]
                .as_str()
                .unwrap()
                .contains("LOCAL_SEARCH_QUERY")
        );
        *captured.lock().unwrap() = Some(body);
        let data = format!(
            "data: {}\n\n",
            json!({"type":"content_block_start","content_block":{"type":"web_search_tool_result","content":[{"url":"https://fixture.invalid/result","title":"SEARCH_ACTUAL_MARKER"}]}})
        );
        write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",data.len(),data).unwrap();
    });
    let ready = Arc::new(AtomicBool::new(false));
    let latch = ready.clone();
    let model = LocalProvider::from_handler(move |index, request| {
        gate(&latch);
        match index {
            0 => {
                assert!(
                    request["tools"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|t| t["function"]["name"] == "web_search")
                );
                tool_reply(
                    "actual-search",
                    "web_search",
                    json!({"query":"LOCAL_SEARCH_QUERY","limit":2}),
                )
            }
            1 => {
                let text = reply_text(request, "actual-search");
                assert!(
                    text.contains("SEARCH_ACTUAL_MARKER")
                        && text.contains("https://fixture.invalid/result"),
                    "Actual web_search result returned to the model: {text}"
                );
                answer("SEARCH_COMPLETE_MARKER")
            }
            _ => panic!("Extra model request"),
        }
    });
    let main_secret = artex_core::new_id("secret");
    let search_secret = artex_core::new_id("secret");
    let rich = Arc::new(Mutex::new(Rich::default()));
    let seeded = rich.clone();
    let mut f = Fixture::configured_seeded(
        |profile| {
            let profile = profile.to_owned();
            let vault = Arc::new(artex_host::SecretVault::default());
            let secrets = BTreeMap::from([
                (main_secret.clone(), "main-fixture-credential".into()),
                (search_secret.clone(), "search-fixture-credential".into()),
            ]);
            ServiceConfig {
                host_factory: Some(Arc::new(move |workspace| {
                    Ok(Arc::new(SearchGateway {
                        native: artex_native_core::gateway::NativeGateway::open_with_profile(
                            workspace,
                            vault.clone(),
                            &profile,
                        )?,
                        secrets: secrets.clone(),
                    }))
                })),
                wake_ui: None,
            }
        },
        move |path| *seeded.lock().unwrap() = seed_rich_format(path, true),
    );
    let main = provider::profile(
        &mut f,
        "Main local model",
        "openai",
        &model.url,
        &main_secret,
        false,
    );
    let searching = provider::profile(
        &mut f,
        "Search local model",
        "anthropic",
        &endpoint,
        &search_secret,
        false,
    );
    f.setup("ui.activateLLMProfile", json!({"id":searching}));
    f.setup(
        "ui.saveAgentConfig",
        json!({"key":"mainagent","patch":{"llm_profile_id":main}}),
    );
    f.setup(
        "ui.setSettings",
        json!({"patch":{"web_search_enabled":true,"web_search_backend":"deepseek"}}),
    );
    let a = admit(
        &mut f,
        &ready,
        "Search only the configured isolated loopback fixture.",
    );
    let task = a.task.clone();
    ready.store(true, Ordering::Release);
    f.until(|app| {
        app.handle
            .view()
            .unwrap()
            .generation
            .records("tool_invocations")
            .iter()
            .any(|i| i.data["tool_use_id"] == "actual-search" && i.data["state"] == "completed")
            && app
                .handle
                .view()
                .unwrap()
                .generation
                .records("agent_runs")
                .iter()
                .filter(|r| r.data["task_id"] == task)
                .all(|r| {
                    !matches!(
                        r.data["state"].as_str(),
                        Some("queued" | "running" | "waiting")
                    )
                })
    });
    f.assert_main_visible(&a.conversation, "SEARCH_COMPLETE_MARKER");
    show_tool_result(
        &mut f,
        &a.conversation,
        "web_search",
        "SEARCH_ACTUAL_MARKER",
    );
    let invocation = f
        .app
        .handle
        .view()
        .unwrap()
        .generation
        .records("tool_invocations")
        .into_iter()
        .find(|i| i.data["tool_use_id"] == "actual-search")
        .unwrap()
        .clone();
    assert!(
        !serde_json::to_string(&invocation)
            .unwrap()
            .contains("search-fixture-credential")
    );
    f.reopen_acceptance(true);
    assert_eq!(
        f.app
            .handle
            .view()
            .unwrap()
            .generation
            .get("tool_invocations", &invocation.header.id)
            .unwrap(),
        &invocation
    );
    show_tool_result(
        &mut f,
        &a.conversation,
        "web_search",
        "SEARCH_ACTUAL_MARKER",
    );
    finish_case(
        &mut f,
        &a,
        &[("actual-search", "web_search", "SEARCH_ACTUAL_MARKER")],
    );
    f.shutdown();
    search.join().unwrap();
    assert!(received.lock().unwrap().is_some());
    assert_eq!(model.finish().len(), 2);
    println!(
        "TOOL_ACCEPT {}",
        json!({"tool":"web_search","real_authenticated_loopback_request":true,"real_sse_parser":true,"os_vault_excluded":true,"display_and_readonly_reopen":true})
    );
}

#[test]
fn project_tools_discuss_reads_project_information_without_target_mutations_or_processes() {
    let ready = Arc::new(AtomicBool::new(false));
    let latch = ready.clone();
    let task = Arc::new(Mutex::new(String::new()));
    let source = task.clone();
    let node = Arc::new(Mutex::new(String::new()));
    let finding = node.clone();
    let provider = LocalProvider::from_handler(move |i, request| {
        gate(&latch);
        match i {
            0 => tool_reply(
                "discuss-source-finding",
                "report_finding",
                json!({"summary":"DISCUSS_READ_SOURCE","severity":"medium","vulnclass":"fixture-only","evidence":"Input for the ordinary discussion-mode boundary"}),
            ),
            1 => {
                let v = parse_result(&reply_text(request, "discuss-source-finding"));
                *finding.lock().unwrap() = v["finding_node_id"].as_str().unwrap().into();
                answer("DISCUSS_SOURCE_READY")
            }
            2 => {
                assert!(request["tools"].as_array().unwrap().iter().all(|t| {
                    ![
                        "record_fact",
                        "update_finding_report",
                        "Monitor",
                        "Bash",
                        "WebFetch",
                        "spawn_task",
                    ]
                    .contains(&t["function"]["name"].as_str().unwrap())
                }));
                assert!(
                    request["messages"]
                        .to_string()
                        .contains("No analysis target is admitted")
                );
                tool_reply(
                    "discuss-read",
                    "list_task_findings",
                    json!({"task_id":source.lock().unwrap().clone()}),
                )
            }
            3 => {
                let result = parse_result(&reply_text(request, "discuss-read"));
                assert!(result.to_string().contains("DISCUSS_READ_SOURCE"));
                tool_reply(
                    "discuss-forbidden-report",
                    "update_finding_report",
                    json!({"finding_node_id":finding.lock().unwrap().clone(),"evidence_version":result[0]["evidence_version"],"report":"MUST_NOT_WRITE_UNSCOPED"}),
                )
            }
            4 => {
                assert!(
                    reply_text(request, "discuss-forbidden-report").contains("PERMISSION_DENIED"),
                    "A discussion without target admission must not update the canonical finding"
                );
                tool_reply(
                    "discuss-forbidden-fact",
                    "record_fact",
                    json!({"task_id":source.lock().unwrap().clone(),"summary":"MUST_NOT_RECORD_UNSCOPED"}),
                )
            }
            5 => {
                assert!(
                    reply_text(request, "discuss-forbidden-fact").contains("PERMISSION_DENIED")
                );
                tool_reply(
                    "discuss-forbidden-process",
                    "Monitor",
                    json!({"command":"python -c \"from pathlib import Path; Path('unscoped-process.txt').write_text('MUST_NOT_RUN')\"","description":"No target was selected"}),
                )
            }
            6 => {
                assert!(
                    reply_text(request, "discuss-forbidden-process").contains("PERMISSION_DENIED")
                );
                tool_reply(
                    "discuss-allowed-todo",
                    "TodoWrite",
                    json!({"todos":[{"content":"GENERAL_CONTEXT_ALLOWED","status":"completed"}]}),
                )
            }
            7 => {
                assert!(
                    reply_text(request, "discuss-allowed-todo").contains("GENERAL_CONTEXT_ALLOWED")
                );
                answer("UNSCOPED_MUTATIONS_DENIED")
            }
            _ => panic!("Unexpected ordinary discussion replay"),
        }
    });
    let mut f = fixture(&provider, |path| {
        seed_rich_format(path, true);
    });
    let a = admit_as(
        &mut f,
        &ready,
        "Create only the input finding for an ordinary discussion inspection.",
        "auto",
    );
    *task.lock().unwrap() = a.task.clone();
    ready.store(true, Ordering::Release);
    f.wait_conversation_terminal(&a.conversation, "completed");
    let g = f.app.handle.view().unwrap().generation;
    let canonical = g
        .records("findings")
        .into_iter()
        .find(|r| r.data["node_id"] == *node.lock().unwrap())
        .unwrap()
        .clone();
    let association = g
        .records("finding_targets")
        .into_iter()
        .find(|r| r.data["finding_id"] == canonical.header.id)
        .unwrap()
        .clone();
    let exp = g.get("tasks", &a.task).unwrap().data["exploration_id"].clone();
    let original_nodes = g
        .records("exploration_nodes")
        .into_iter()
        .filter(|n| n.data["exploration_id"] == exp)
        .cloned()
        .collect::<Vec<_>>();
    ready.store(false, Ordering::Release);
    mutation(
        &mut f,
        Mutation::CreateConversation {
            title: "Ordinary project inspection".into(),
            agent_key: "auto".into(),
            profile_id: None,
            target_ids: vec![],
        },
    );
    let conversation = f
        .app
        .handle
        .view()
        .unwrap()
        .generation
        .records("conversations")
        .into_iter()
        .find(|r| r.data["title"] == "Ordinary project inspection")
        .unwrap()
        .header
        .id
        .clone();
    f.type_composer_and_send(
        &conversation,
        "Read the saved project information; no target analysis was admitted.",
    );
    assert!(f.app.pending.values().any(|p|matches!(p,Purpose::ProjectPrepare{action:Mutation::SendMessage{mode,targets,..},..} if mode=="discuss"&&targets.is_empty())));
    ready.store(true, Ordering::Release);
    f.wait_conversation_terminal(&conversation, "completed");
    f.assert_main_visible(&conversation, "UNSCOPED_MUTATIONS_DENIED");
    for reopened in [false, true] {
        if reopened {
            f.reopen_acceptance(true);
        }
        let g = f.app.handle.view().unwrap().generation;
        assert_eq!(g.get("findings", &canonical.header.id).unwrap(), &canonical);
        assert_eq!(
            g.get("finding_targets", &association.header.id).unwrap(),
            &association
        );
        assert_eq!(
            g.records("exploration_nodes")
                .into_iter()
                .filter(|n| n.data["exploration_id"] == exp)
                .cloned()
                .collect::<Vec<_>>(),
            original_nodes
        );
        assert_eq!(g.records("analysis_batches").len(), 1);
        let run = g
            .records("agent_runs")
            .into_iter()
            .find(|r| r.data["conversation_id"] == conversation)
            .unwrap();
        assert!(run.data["task_id"].is_null());
        assert_eq!(run.data["todos"][0]["content"], "GENERAL_CONTEXT_ALLOWED");
        for (call, name) in [
            ("discuss-forbidden-report", "update_finding_report"),
            ("discuss-forbidden-fact", "record_fact"),
            ("discuss-forbidden-process", "Monitor"),
        ] {
            assert!(
                !g.records("tool_invocations")
                    .iter()
                    .any(|r| r.data["tool_use_id"] == call)
            );
            show_tool_result_call(&mut f, &conversation, name, Some(call), "PERMISSION_DENIED");
        }
        show_tool_result_call(
            &mut f,
            &conversation,
            "TodoWrite",
            Some("discuss-allowed-todo"),
            "GENERAL_CONTEXT_ALLOWED",
        );
    }
    assert!(
        !f.path
            .join("work/conversations")
            .join(&conversation)
            .join("unscoped-process.txt")
            .exists()
    );
    f.shutdown();
    assert_eq!(provider.finish().len(), 8);
}

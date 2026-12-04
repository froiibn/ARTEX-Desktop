use super::*;
use artex_core::project::{Mutation, Query, ReportFilter, TargetRef};
fn complete(value: NativeDispatch) -> Value {
    match value {
        NativeDispatch::Complete(reply) => reply.value,
        NativeDispatch::Deferred => panic!("Unexpected deferred reply"),
    }
}
fn apply(r: &mut Router, a: Mutation) -> Value {
    let scope = r.native_scope().unwrap();
    let prepared = complete(
        r.native_project_query(&scope, Query::Prepare { action: a.clone() })
            .unwrap(),
    );
    let command = NativeProjectCommand {
        id: new_id("command"),
        expected: serde_json::from_value(prepared["expected"].clone()).unwrap(),
        action: a,
    };
    complete(
        r.native_project_command(&NativeTicket::new(), &scope, &command)
            .unwrap(),
    )
}
fn opened() -> (tempfile::TempDir, Router) {
    let dir = tempfile::tempdir().unwrap();
    let mut r = Router::new(BTreeMap::new());
    r.native_open(&OpenOptions {
        path: dir.path().join("project"),
        mode: OpenMode::ProjectCreate {
            name: "Isolated native project".into(),
        },
        read_only: false,
    })
    .unwrap();
    let s = r.snapshot().unwrap();
    let mut p = artex_domain::Planner::new(&s, "fixture.profile", &json!({}));
    p.insert("llm_profiles","profile",json!({"name":"isolated","model":"fixture","format":"openai","api_key":{"secret_ref":new_id("secret"),"hint":"never resolved"},"is_default":true})).unwrap();
    r.internal_commit(p.done(json!({}))).unwrap();
    (dir, r)
}
#[test]
fn project_native_admission_is_atomic_deduplicated_and_epoch_owned() {
    let (_dir, mut r) = opened();
    let scope = r.native_scope().unwrap();
    let mut targets = vec![];
    for address in ["first.example", "192.0.2.10"] {
        let v = apply(
            &mut r,
            Mutation::AddTarget {
                address: address.into(),
                name: address.into(),
            },
        );
        targets.push(TargetRef {
            id: v["target_id"].as_str().unwrap().into(),
            scope_revision: "1".into(),
        });
    }
    let conv = apply(
        &mut r,
        Mutation::CreateConversation {
            title: "Two targets".into(),
            agent_key: "pentest".into(),
            profile_id: None,
            target_ids: targets.iter().map(|t| t.id.clone()).collect(),
        },
    )["conversation_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let action = Mutation::SendMessage {
        conversation_id: conv,
        mode: "analyze".into(),
        targets: targets.clone(),
        message: "Authorized fixture only".into(),
        attachments: vec![],
    };
    let prepared = complete(
        r.native_project_query(
            &scope,
            Query::Prepare {
                action: action.clone(),
            },
        )
        .unwrap(),
    );
    let command = NativeProjectCommand {
        id: new_id("command"),
        expected: serde_json::from_value(prepared["expected"].clone()).unwrap(),
        action,
    };
    let first = complete(
        r.native_project_command(&NativeTicket::new(), &scope, &command)
            .unwrap(),
    );
    let seq = r.snapshot().unwrap().commit_seq;
    let again = complete(
        r.native_project_command(&NativeTicket::new(), &scope, &command)
            .unwrap(),
    );
    assert_eq!(first, again);
    assert_eq!(r.snapshot().unwrap().commit_seq, seq);
    assert_eq!(r.snapshot().unwrap().records("analysis_batches").len(), 1);
    assert_eq!(r.snapshot().unwrap().records("agent_runs").len(), 2);
    let mut reused = command.clone();
    if let Mutation::SendMessage { message, .. } = &mut reused.action {
        *message = "different".into();
    }
    assert_eq!(
        r.native_project_command(&NativeTicket::new(), &scope, &reused)
            .err()
            .unwrap()
            .code,
        "COMMAND_ID_REUSE"
    );
    let same_target = targets[0].clone();
    let second = apply(
        &mut r,
        Mutation::CreateConversation {
            title: "Same target, another conversation".into(),
            agent_key: "pentest".into(),
            profile_id: None,
            target_ids: vec![same_target.id.clone()],
        },
    )["conversation_id"]
        .as_str()
        .unwrap()
        .to_owned();
    apply(
        &mut r,
        Mutation::SendMessage {
            conversation_id: second,
            mode: "analyze".into(),
            targets: vec![same_target.clone()],
            message: "Another explicitly scoped analysis".into(),
            attachments: vec![],
        },
    );
    assert_eq!(
        r.snapshot()
            .unwrap()
            .records("analysis_task_contexts")
            .iter()
            .filter(|c| c.data["target_id"] == same_target.id)
            .count(),
        2
    );
    let mut late = scope.clone();
    late.engine_epoch = new_id("epoch");
    assert_eq!(
        r.native_project_command(&NativeTicket::new(), &late, &command)
            .err()
            .unwrap()
            .code,
        "STALE_EPOCH"
    );
    let mut bad = command.action.clone();
    if let Mutation::SendMessage {
        conversation_id,
        targets,
        ..
    } = &mut bad
    {
        *conversation_id = apply(
            &mut r,
            Mutation::CreateConversation {
                title: "Atomic denial".into(),
                agent_key: "pentest".into(),
                profile_id: None,
                target_ids: vec![],
            },
        )["conversation_id"]
            .as_str()
            .unwrap()
            .into();
        targets[1].scope_revision = "999".into();
    }
    let before = r.snapshot().unwrap().commit_seq;
    assert!(
        r.native_project_query(&scope, Query::Prepare { action: bad })
            .is_err()
    );
    assert_eq!(r.snapshot().unwrap().commit_seq, before);
    let s = r.snapshot().unwrap();
    for run in s.records("agent_runs") {
        let c = artex_agent::context_for_run(
            &{
                let mut s = s.snapshot.as_ref().clone();
                s.collections
                    .get_mut("agent_runs")
                    .unwrap()
                    .get_mut(&run.header.id)
                    .unwrap()
                    .data["state"] = json!("running");
                s
            },
            &run.header.id,
            &r.engine_epoch,
        )
        .unwrap();
        assert!(c.task_id.is_some() && c.conversation_id.is_some());
    }
    r.native_shutdown().unwrap();
}
#[test]
fn project_native_report_duplicate_retry_captured_source_and_reopen() {
    let (dir, mut r) = opened();
    let target = apply(
        &mut r,
        Mutation::AddTarget {
            address: "capture.example".into(),
            name: "Capture".into(),
        },
    )["target_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let scope = r.native_scope().unwrap();
    let action = Mutation::GenerateReport {
        target_id: target.clone(),
        filter: ReportFilter::default(),
    };
    let expected = complete(
        r.native_project_query(
            &scope,
            Query::Prepare {
                action: action.clone(),
            },
        )
        .unwrap(),
    )["expected"]
        .clone();
    let command = NativeProjectCommand {
        id: new_id("command"),
        expected: serde_json::from_value(expected).unwrap(),
        action,
    };
    let result = complete(
        r.native_project_command(&NativeTicket::new(), &scope, &command)
            .unwrap(),
    );
    let id = result["report_id"].as_str().unwrap();
    assert_eq!(
        complete(
            r.native_project_command(&NativeTicket::new(), &scope, &command)
                .unwrap()
        ),
        result
    );
    let end = Instant::now() + std::time::Duration::from_secs(10);
    while r
        .snapshot()
        .unwrap()
        .get("target_reports", id)
        .unwrap()
        .data["state"]
        == "building"
    {
        assert!(Instant::now() < end);
        r.poll_project_reports().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let published = r
        .snapshot()
        .unwrap()
        .get("target_reports", id)
        .unwrap()
        .clone();
    assert_eq!(published.data["state"], "published");
    assert!(
        published.data["markdown"]["text"]
            .as_str()
            .unwrap()
            .contains("not_checked")
    );
    r.native_close(&scope).unwrap();
    r.native_open(&OpenOptions {
        path: dir.path().join("project"),
        mode: OpenMode::ProjectExisting,
        read_only: true,
    })
    .unwrap();
    assert_eq!(
        r.snapshot()
            .unwrap()
            .get("target_reports", id)
            .unwrap()
            .data,
        published.data
    );
    assert!(
        r.native_project_command(&NativeTicket::new(), &r.native_scope().unwrap(), &command)
            .is_err()
    );
    r.native_shutdown().unwrap();
}
#[test]
fn project_native_trigger_cannot_drop_or_merge_target_context() {
    let (_dir, mut r) = opened();
    let mut tasks = vec![];
    for address in ["a.example", "b.example"] {
        let target = apply(
            &mut r,
            Mutation::AddTarget {
                address: address.into(),
                name: address.into(),
            },
        )["target_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let conv = apply(
            &mut r,
            Mutation::CreateConversation {
                title: address.into(),
                agent_key: "pentest".into(),
                profile_id: None,
                target_ids: vec![target.clone()],
            },
        )["conversation_id"]
            .as_str()
            .unwrap()
            .to_owned();
        apply(
            &mut r,
            Mutation::SendMessage {
                conversation_id: conv,
                mode: "analyze".into(),
                targets: vec![TargetRef {
                    id: target,
                    scope_revision: "1".into(),
                }],
                message: "same-target trigger fixture".into(),
                attachments: vec![],
            },
        );
    }
    let s = r.snapshot().unwrap();
    for ctx in s.records("analysis_task_contexts") {
        tasks.push(text(&ctx.data, "task_id").to_owned());
    }
    for task in &tasks {
        let s = r.snapshot().unwrap();
        let run = s
            .records("agent_runs")
            .into_iter()
            .find(|row| row.data["task_id"] == *task)
            .unwrap();
        let rid = run.header.id.clone();
        let mut p = artex_domain::Planner::new(&s, "fixture.start", &json!({}));
        let mut data = run.data.clone();
        data["state"] = json!("running");
        p.put("agent_runs", &rid, data);
        r.internal_commit(p.done(json!({}))).unwrap();
        let s = r.snapshot().unwrap();
        let c = artex_agent::context_for_run(&s, &rid, &r.engine_epoch).unwrap();
        let b=r.invoke_plan(&json!({"run_id":rid,"tool_use_id":format!("finding-{task}"),"name":"report_finding","input":{"name":task,"vulnclass":"fixture","severity":"high","summary":"trigger event fixture","evidence":"local only"},"raw_input":null}),&c).unwrap();
        r.internal_commit(b).unwrap();
    }
    r.native_automation_admitted = true;
    r.schedule_activations().unwrap();
    let s = r.snapshot().unwrap();
    let reporter = s
        .records("agents")
        .into_iter()
        .find(|r| r.data["key"] == "reporter")
        .unwrap();
    let runs = s
        .records("agent_runs")
        .into_iter()
        .filter(|r| r.data["agent_id"] == reporter.header.id)
        .collect::<Vec<_>>();
    assert_eq!(runs.len(), 1);
    assert!(runs[0].data["task_id"].is_string());
    let ctx = domain::run_context(&s, runs[0]).unwrap();
    let origin = text(&ctx.data, "conversation_id");
    assert!(artex_core::project::conversation_owns_run(
        &s, runs[0], origin
    ));
    let cid = text(&runs[0].data, "conversation_id");
    assert_eq!(
        s.get("conversations", cid).unwrap().data["project_target_defaults"],
        json!([ctx.data["target_id"]])
    );
    let detail = s
        .records("conversation_activities")
        .into_iter()
        .find(|a| a.data["conversation_id"] == cid)
        .unwrap()
        .data["detail"]["text"]
        .as_str()
        .unwrap()
        .to_owned();
    let other = tasks
        .iter()
        .find(|id| **id != text(&runs[0].data, "task_id"))
        .unwrap();
    assert!(!detail.contains(other));
    let original_conversation = origin.to_owned();
    let task = text(&runs[0].data, "task_id").to_owned();
    let before_runs = s
        .records("agent_runs")
        .iter()
        .filter(|r| r.data["task_id"] == task)
        .count();
    let source_run = s
        .records("agent_runs")
        .into_iter()
        .find(|run| run.data["task_id"] == task && run.data["agent_id"] != reporter.header.id)
        .unwrap()
        .header
        .id
        .clone();
    let owner = artex_agent::context_for_run(&s, &source_run, &r.engine_epoch).unwrap();
    let event=r.invoke_plan(&json!({"run_id":source_run,"tool_use_id":"pending-after-reporter-admission","name":"report_finding","input":{"name":"Pending reporter regression","vulnclass":"fixture","severity":"low","summary":"local pending delivery proof","evidence":"stored only"},"raw_input":null}),&owner).unwrap();
    r.internal_commit(event).unwrap();
    r.schedule_activations().unwrap();
    let s = r.snapshot().unwrap();
    assert!(
        domain::pending_for_task(&s, &task) > 0,
        "Fixture did not create a pending continuation"
    );
    let stop = artex_domain::conversation::plan(
        "conversation.stop",
        &json!({"id":original_conversation}),
        &s,
        &super::context(&r.engine_epoch),
    )
    .unwrap();
    r.internal_commit(stop).unwrap();
    let s = r.snapshot().unwrap();
    assert_eq!(domain::pending_for_task(&s, &task), 0);
    let change = artex_domain::native_lifecycle::conversation_plan(
        &s,
        &super::context(&r.engine_epoch),
        &[original_conversation],
        "trash",
    )
    .unwrap();
    r.internal_commit(change).unwrap();
    let stopped = r.snapshot().unwrap();
    assert_eq!(stopped.get("tasks", &task).unwrap().data["paused"], true);
    assert_eq!(domain::pending_for_task(&stopped, &task), 0);
    assert!(
        stopped
            .records("agent_runs")
            .iter()
            .filter(|r| r.data["task_id"] == task)
            .all(|r| !matches!(text(&r.data, "state"), "queued" | "running" | "waiting"))
    );
    assert!(
        stopped
            .records("agent_runs")
            .iter()
            .any(|r| r.data["task_id"] != task && r.data["state"] == "running")
    );
    r.schedule_activations().unwrap();
    assert_eq!(
        r.snapshot()
            .unwrap()
            .records("agent_runs")
            .iter()
            .filter(|r| r.data["task_id"] == task)
            .count(),
        before_runs,
        "Deleted conversation revived through pending delivery"
    );
    r.native_shutdown().unwrap();
}

#[test]
fn project_native_large_utf8_report_interrupt_resume_gc_and_full_blob_bytes() {
    let (dir, mut r) = opened();
    let target = apply(
        &mut r,
        Mutation::AddTarget {
            address: "large.example".into(),
            name: "Large fixture".into(),
        },
    )["target_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let conv = apply(
        &mut r,
        Mutation::CreateConversation {
            title: "Large evidence fixture".into(),
            agent_key: "pentest".into(),
            profile_id: None,
            target_ids: vec![target.clone()],
        },
    )["conversation_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let admission = apply(
        &mut r,
        Mutation::SendMessage {
            conversation_id: conv,
            mode: "analyze".into(),
            targets: vec![TargetRef {
                id: target.clone(),
                scope_revision: "1".into(),
            }],
            message: "Local stored-evidence fixture only".into(),
            attachments: vec![],
        },
    );
    let rid = admission["run_ids"][0].as_str().unwrap();
    let mut s = r.snapshot().unwrap().snapshot.as_ref().clone();
    s.collections
        .get_mut("agent_runs")
        .unwrap()
        .get_mut(rid)
        .unwrap()
        .data["state"] = json!("running");
    let c = artex_agent::context_for_run(&s, rid, &r.engine_epoch).unwrap();
    let b=artex_domain::findings::plan("report_finding",&json!({"name":"UTF8 evidence","vulnclass":"fixture","severity":"high","summary":"stored only","evidence":"large report fixture"}),&s,&c).unwrap();
    r.internal_commit(b).unwrap();
    let s = r.snapshot().unwrap();
    let link = s.records("finding_targets")[0].header.id.clone();
    let detail = "한글 é UTF8 | 표 셀\n```markdown\n## 독립 제목\n```\n".repeat(6000);
    apply(
        &mut r,
        Mutation::SetFindingState {
            link_id: link,
            status: None,
            severity: None,
            report: Some(detail.clone()),
        },
    );
    let report = apply(
        &mut r,
        Mutation::GenerateReport {
            target_id: target.clone(),
            filter: ReportFilter::default(),
        },
    )["report_id"]
        .as_str()
        .unwrap()
        .to_owned();
    // Publishing only occurs on the writer poll. Retiring a finished-or-running
    // worker before that poll must keep an interrupted capture, not publish R+1.
    r.retire_project_reports().unwrap();
    let before = r
        .snapshot()
        .unwrap()
        .get("target_reports", &report)
        .unwrap()
        .data
        .clone();
    assert_eq!(before["state"], "interrupted");
    let captured = before["manifest"].clone();
    let scope = r.native_scope().unwrap();
    r.native_close(&scope).unwrap();
    r.native_open(&OpenOptions {
        path: dir.path().join("project"),
        mode: OpenMode::ProjectExisting,
        read_only: false,
    })
    .unwrap();
    assert!(r.project_report_jobs.is_empty());
    assert!(!r.native_automation_admitted);
    apply(
        &mut r,
        Mutation::ResumeReport {
            report_id: report.clone(),
        },
    );
    let end = Instant::now() + std::time::Duration::from_secs(15);
    while r
        .snapshot()
        .unwrap()
        .get("target_reports", &report)
        .unwrap()
        .data["state"]
        == "building"
    {
        assert!(Instant::now() < end);
        r.poll_project_reports().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let published = r
        .snapshot()
        .unwrap()
        .get("target_reports", &report)
        .unwrap()
        .data
        .clone();
    assert_eq!(published["state"], "published");
    assert_eq!(published["source_read_seq"], before["source_read_seq"]);
    assert_eq!(published["revision"], "1");
    assert!(published["markdown"]["blob"].is_object());
    let md = r
        .read_blob_bytes(&published["markdown"]["blob"], MAX_QUEUE_BYTES as u64)
        .unwrap();
    let text = std::str::from_utf8(&md).unwrap();
    assert!(text.contains(&detail));
    assert!(text.contains("````markdown"));
    use sha2::Digest;
    assert_eq!(
        published["digest"],
        format!("{:x}", sha2::Sha256::digest(&md))
    );
    let store = r.store.as_mut().unwrap();
    store.checkpoint().unwrap();
    store.checkpoint().unwrap();
    let collected = store
        .maintenance(artex_store::GcOptions {
            now: std::time::SystemTime::now() + std::time::Duration::from_secs(172800),
            ..Default::default()
        })
        .unwrap();
    assert!(collected.failures.is_empty());
    assert_eq!(
        r.read_blob_bytes(&published["markdown"]["blob"], MAX_QUEUE_BYTES as u64)
            .unwrap(),
        md
    );
    let original = artex_domain::traffic_ui::body_bytes(&captured, &|b| {
        r.read_blob_bytes(b, MAX_QUEUE_BYTES as u64)
    })
    .unwrap();
    let capture: Value = serde_json::from_slice(&original).unwrap();
    assert_eq!(
        capture["source"]["source_read_seq"],
        before["source_read_seq"]
    );
    r.native_shutdown().unwrap();
}

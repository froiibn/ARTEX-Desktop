//! Real target widgets -> typed Prepare/CAS -> local provider + HTTP host ->
//! persisted findings -> target report worker -> export -> reopen. No user data.
use super::transport::*;
use super::*;
use artex_core::project::{Mutation, ReportFilter};
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::atomic::{AtomicBool, Ordering},
};

fn snapshot(f: &Fixture) -> Arc<artex_store::ReadGeneration> {
    f.app.handle.view().unwrap().generation
}
fn settle(f: &mut Fixture) {
    f.until(|app| app.pending.is_empty());
    assert!(f.app.error.is_none(), "{:?}", f.app.error);
}
fn mutation(f: &mut Fixture, a: Mutation) {
    f.frame(vec![]);
    f.app.project_command(a);
    settle(f);
}
fn tool(name: &str, input: Value) -> Step {
    Step::Reply(200,"application/json",json!({"choices":[{"message":{"content":null,"tool_calls":[{"id":format!("project-{name}"),"type":"function","function":{"name":name,"arguments":input.to_string()}}]},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}).to_string())
}
fn result(request: &Value, name: &str) -> Option<String> {
    request["messages"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|m| m["role"] == "tool" && m["tool_call_id"] == format!("project-{name}"))
        .and_then(|m| m["content"].as_str().map(str::to_owned))
}
struct Site {
    url: String,
    stopped: Arc<AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
}
impl Site {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        listener.set_nonblocking(true).unwrap();
        let v6 = TcpListener::bind((std::net::Ipv6Addr::LOCALHOST, port)).unwrap();
        v6.set_nonblocking(true).unwrap();
        let listeners = vec![listener, v6];
        let stopped = Arc::new(AtomicBool::new(false));
        let flag = stopped.clone();
        let worker = std::thread::spawn(move || {
            while !flag.load(Ordering::Acquire) {
                for listener in &listeners {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            stream
                                .set_read_timeout(Some(Duration::from_secs(2)))
                                .unwrap();
                            let mut b = [0; 8192];
                            let n = stream.read(&mut b).unwrap_or(0);
                            if n == 0 {
                                continue;
                            }
                            let text = "PROJECT_TARGET_HTTP_EVIDENCE 한글 local fixture";
                            let response = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                                text.len()
                            );
                            let _ = stream.write_all(response.as_bytes());
                        }
                        Err(_) => std::thread::sleep(Duration::from_millis(10)),
                    }
                }
            }
        });
        Self {
            url: format!("http://127.0.0.1:{port}/fixture"),
            stopped,
            worker: Some(worker),
        }
    }
}
impl Drop for Site {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
        if let Some(h) = self.worker.take() {
            h.join().unwrap();
        }
    }
}

#[test]
fn project_target_actual_ui_multitarget_tools_reports_export_reopen_and_common_settings() {
    let site = Site::new();
    let port = site
        .url
        .split(':')
        .nth(2)
        .unwrap()
        .split('/')
        .next()
        .unwrap()
        .parse::<u16>()
        .unwrap();
    let provider = LocalProvider::from_handler(move |_, request| {
        let system = request["messages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["role"] == "system")
            .unwrap()["content"]
            .as_str()
            .unwrap();
        let scope_text = system
            .split("Authoritative analysis scope (other selected targets have separate runs): ")
            .nth(1)
            .unwrap()
            .split(". Do not expand scope")
            .next()
            .unwrap();
        let scope: Value = serde_json::from_str(scope_text).unwrap();
        let host = scope["address"].as_str().unwrap();
        let history = request["messages"].to_string();
        let other = if host == "localhost" {
            "127.0.0.1"
        } else {
            "localhost"
        };
        assert!(
            !history.contains(&format!("FINDING_ONLY_{other}")),
            "Other target leaked into transcript: {history}"
        );
        let retest = request["messages"].as_array().unwrap().iter().any(|m| {
            m["role"] == "user"
                && m["content"]
                    .as_str()
                    .is_some_and(|text| text.contains("First call get_finding_retest_context"))
        });
        if retest {
            if let Some(value) = result(request, "record_finding_retest_result") {
                assert!(value.contains("saved"), "{value}");
                return Step::Reply(200,"application/json",json!({"choices":[{"message":{"content":"Target retest fixture completed; this is not a live security verdict."},"finish_reason":"stop"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}).to_string());
            }
            if let Some(value) = result(request, "get_finding_retest_context") {
                assert!(value.contains("FINDING_ONLY_127.0.0.1"), "{value}");
                return tool(
                    "record_finding_retest_result",
                    json!({"verdict":"fixed","summary":"Isolated retest lifecycle fixture","evidence":"Recorded fixture verdict to validate target-local completion, not a real vulnerability check."}),
                );
            }
            return tool("get_finding_retest_context", json!({}));
        }
        if let Some(value) = result(request, "update_finding_report") {
            assert!(value.contains("report updated"), "{value}");
            return Step::Reply(200,"application/json",json!({"choices":[{"message":{"content":format!("TARGET_ANALYSIS_DONE_{host}")},"finish_reason":"stop"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}).to_string());
        }
        if let Some(value) = result(request, "report_finding") {
            let v: Value = serde_json::from_str(value.split_once('\n').unwrap().1).unwrap();
            return tool(
                "update_finding_report",
                json!({"finding_node_id":v["finding_node_id"],"evidence_version":v["evidence_version"],"report":format!("## TARGET_REPAIR_{host}\nDisable the fixture option. 한글 개선.")}),
            );
        }
        if let Some(value) = result(request, "WebFetch") {
            assert!(
                value.contains("PROJECT_TARGET_HTTP_EVIDENCE"),
                "Host for {host}, expected port {port}: {value}"
            );
            return tool(
                "report_finding",
                json!({"name":format!("FINDING_ONLY_{host}"),"vulnclass":"fixture-only","severity":"high","summary":format!("ISSUE_ONLY_{host}"),"evidence":value}),
            );
        }
        tool(
            "WebFetch",
            json!({"url":format!("http://{host}:{port}/fixture")}),
        )
    });
    let probe = Probe::default();
    let secret = artex_core::new_id("secret");
    let mut f = Fixture::configured_seeded(
        |profile| ServiceConfig {
            host_factory: Some(factory(
                profile,
                BTreeMap::from([(secret.clone(), "project-memory-key".into())]),
                probe.clone(),
            )),
            wake_ui: None,
        },
        |path| {
            drop(artex_store::Store::create_project(path, "Target fixture").unwrap());
        },
    );
    let triggers = snapshot(&f)
        .records("agent_triggers")
        .into_iter()
        .filter(|r| r.data["agent_key"] == "reporter")
        .cloned()
        .collect::<Vec<_>>();
    for trigger in triggers {
        let mut dto = json!({"enabled":false,"tool_names":["report_finding"]});
        for key in [
            "interval_sec",
            "on_finding",
            "on_goal_met",
            "on_task_timeout",
            "on_tool_call",
            "on_task_create",
            "interval_message",
            "finding_message",
            "goal_message",
            "task_timeout_message",
            "tool_call_message",
            "task_create_message",
        ] {
            dto[key] = trigger.data[key].clone();
        }
        f.setup("ui.updateTrigger", json!({"id":trigger.header.id,"t":dto}));
    }
    let profile = super::provider::profile(
        &mut f,
        "Shared target fixture",
        "openai",
        &provider.url,
        &secret,
        false,
    );
    f.setup("ui.activateLLMProfile", json!({"id":profile}));
    // Reporter fanout has its own regression. This root-flow case explicitly
    // opts its pentest agent into the existing report tool through public config.
    let tool = snapshot(&f)
        .records("tools")
        .into_iter()
        .find(|t| t.data["key"] == "update_finding_report")
        .unwrap()
        .data
        .clone();
    let mut agents = tool["agents"].as_array().unwrap().clone();
    if !agents.iter().any(|a| a == "pentest") {
        agents.push(json!("pentest"));
    }
    f.setup("ui.saveTool",json!({"key":"update_finding_report","patch":{"enabled":true,"agents":agents,"description":tool["description"],"schema":tool["schema"]}}));
    // Set drafts only; each create still travels through the actual button.
    select(&mut f, Section::Targets, None);
    f.app.project.draft_target(&site.url, "IP fixture");
    f.click_visible("대상 추가");
    settle(&mut f);
    let ip = snapshot(&f).records("analysis_targets")[0]
        .header
        .id
        .clone();
    select(&mut f,Section::Targets,None);
    f.app.project.draft_target(
        &site.url.replace("127.0.0.1", "localhost"),
        "Domain fixture",
    );
    f.click_visible("대상 추가");
    settle(&mut f);
    let domain = snapshot(&f)
        .records("analysis_targets")
        .into_iter()
        .find(|r| r.data["kind"] == "domain")
        .unwrap()
        .header
        .id
        .clone();
    // Same IP endpoint never merges the domain identity with the IP identity.
    assert_ne!(ip, domain);
    assert_eq!(snapshot(&f).records("analysis_targets").len(), 2);
    f.click_visible("새 분석 대화");
    settle(&mut f);
    assert_eq!(f.app.section, Section::Chat);
    let conv = f.app.selected[&Section::Chat].clone().unwrap();
    f.click_visible("대상 · localhost");
    f.click_visible("IP fixture");
    f.click_visible("대상 · localhost, 127.0.0.1");
    f.type_composer_and_send(
        &conv,
        "Check only both selected local fixtures and save separate evidence.",
    );
    let action = f
        .app
        .pending
        .values()
        .find_map(|p| {
            if let Purpose::ProjectPrepare { action, .. } = p {
                Some(action)
            } else {
                None
            }
        })
        .unwrap();
    assert!(
        matches!(action,Mutation::SendMessage{mode,targets,..}if mode=="analyze"&&targets.len()==2),
        "Actual selected target admission: {action:?}; conversations {:?}",
        snapshot(&f).records("conversations")
    );
    f.until(|app| {
        let g = app.handle.view().unwrap().generation;
        g.records("agent_runs")
            .iter()
            .filter(|r| r.data["conversation_id"] == conv && r.data["state"] == "completed")
            .count()
            == 2
    });
    settle(&mut f);
    let g = snapshot(&f);
    assert_eq!(g.records("analysis_batches").len(), 1);
    assert_eq!(g.records("analysis_task_contexts").len(), 2);
    assert_eq!(g.records("findings").len(), 2);
    assert_eq!(g.records("finding_targets").len(), 2);
    assert!(g.records("tasks").iter().all(|r| r.data["paused"] == true));
    for target in [&ip, &domain] {
        assert_eq!(
            g.records("target_observations")
                .iter()
                .filter(|r| r.data["target_id"] == *target && r.data["kind"] == "check")
                .count(),
            1
        );
        let link = g
            .records("finding_targets")
            .into_iter()
            .find(|r| r.data["target_id"] == *target)
            .unwrap();
        let expected = if target == &ip {
            "127.0.0.1"
        } else {
            "localhost"
        };
        assert!(
            link.data["report"]["text"]
                .as_str()
                .unwrap()
                .contains(&format!("TARGET_REPAIR_{expected}")),
            "Target {target} link {link:?}"
        );
    }
    drop(g);
    select(&mut f, Section::Targets, Some(&ip));
    f.click_visible("종합 보고서");
    f.click_visible("보고서 관리");
    f.click_visible("현재 저장 결과로 보고서 발행");
    f.click_visible("보고서 관리");
    settle(&mut f);
    f.until(|app| {
        app.handle
            .view()
            .unwrap()
            .generation
            .records("target_reports")
            .iter()
            .any(|r| r.data["target_id"] == ip && r.data["state"] == "published")
    });
    f.frame(vec![]);
    let report = snapshot(&f).records("target_reports")[0].clone();
    f.click_visible("개선안 보기");
    let reading=f.frame(vec![]);
    assert!(Fixture::texts(&reading).join("\n").contains("TARGET_REPAIR_127.0.0.1"),"Published native table must open the captured repair, not a live finding");
    f.click_visible("개선안 보기");
    let source = report.data["markdown"]["text"].as_str().unwrap().to_owned();
    assert!(source.contains("FINDING\\_ONLY\\_127.0.0.1"));
    assert!(!source.contains("FINDING\\_ONLY\\_localhost"));
    assert!(source.contains("부분") || source.contains("partial"));
    let exported = f._dir.path().join("target-report.md");
    TEST_EXPORT_DESTINATIONS.with(|q| q.borrow_mut().push_back(Some(exported.clone())));
    f.click_visible("Markdown 내보내기");
    settle(&mut f);
    assert_eq!(std::fs::read(&exported).unwrap(), source.as_bytes());
    // Later target edits must not alter an already published revision.
    let link = snapshot(&f)
        .records("finding_targets")
        .into_iter()
        .find(|r| r.data["target_id"] == ip)
        .unwrap()
        .header
        .id
        .clone();
    mutation(
        &mut f,
        Mutation::RetestFinding {
            link_id: link.clone(),
            notes: "Isolated completion/triage fixture".into(),
        },
    );
    f.until(|app| {
        app.handle
            .view()
            .unwrap()
            .generation
            .records("finding_retests")
            .iter()
            .any(|r| r.data["status"] == "completed")
    });
    let g = snapshot(&f);
    assert_eq!(
        g.get("finding_targets", &link).unwrap().data["status"],
        "fixed"
    );
    assert_eq!(
        g.records("analysis_task_contexts")
            .iter()
            .filter(|c| c.data["target_id"] == ip)
            .count(),
        2
    );
    assert!(
        g.records("finding_targets")
            .iter()
            .filter(|r| r.data["target_id"] == domain)
            .all(|r| r.data["status"] == "pending")
    );
    drop(g);
    assert_eq!(
        snapshot(&f)
            .get("target_reports", &report.header.id)
            .unwrap()
            .data,
        report.data
    );
    mutation(
        &mut f,
        Mutation::GenerateReport {
            target_id: domain.clone(),
            filter: ReportFilter::default(),
        },
    );
    f.until(|app| {
        app.handle
            .view()
            .unwrap()
            .generation
            .records("target_reports")
            .iter()
            .filter(|r| r.data["state"] == "published")
            .count()
            == 2
    });
    f.source_action(
        Section::Chat,
        Some(&conv),
        "ui.deleteConversation",
        json!({"id":conv}),
    );
    assert!(snapshot(&f).get("conversations", &conv).is_none());
    assert!(
        snapshot(&f)
            .records("analysis_batches")
            .iter()
            .filter(|b| b.data["source_snapshot"]["conversation_id"] == conv)
            .all(|b| b.data["source_message_id"].is_null())
    );
    assert_eq!(
        snapshot(&f)
            .get("target_reports", &report.header.id)
            .unwrap()
            .data,
        report.data
    );
    f.app.close();
    f.until(|app| app.handle.status().phase == ServicePhase::Closed && app.pending.is_empty());
    f.app.submit(
        NativeAction::Open(OpenOptions {
            path: f.path.clone(),
            mode: OpenMode::ProjectExisting,
            read_only: true,
        }),
        Purpose::Open(f.path.clone()),
    );
    f.until(|app| app.handle.status().phase == ServicePhase::Ready && app.pending.is_empty());
    assert_eq!(
        snapshot(&f)
            .get("target_reports", &report.header.id)
            .unwrap()
            .data,
        report.data
    );
    assert!(snapshot(&f).get("llm_profiles", &profile).is_some());
    select(&mut f, Section::Targets, Some(&ip));
    f.click_visible("종합 보고서");
    let read_only_export = f._dir.path().join("readonly-target-report.md");
    TEST_EXPORT_DESTINATIONS.with(|q| q.borrow_mut().push_back(Some(read_only_export.clone())));
    f.click_visible("Markdown 내보내기");
    settle(&mut f);
    assert_eq!(std::fs::read(&read_only_export).unwrap(), source.as_bytes());
    f.app.project_command(Mutation::GenerateReport {
        target_id: ip,
        filter: ReportFilter::default(),
    });
    f.until(|app| app.pending.is_empty());
    // The existing native write gate uses RECOVERY_REQUIRED for both
    // explicitly read-only and recovery read-only views. Assert the write is
    // rejected, without inventing a different project-only error contract.
    assert_eq!(f.app.error.as_ref().unwrap().code, "RECOVERY_REQUIRED");
    f.app.error = None;
    f.shutdown();
    let requests = provider.finish();
    assert_eq!(requests.len(), 11);
    assert_eq!(
        probe
            .attempts
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r["input"]["name"] == "WebFetch")
            .count(),
        2
    );
}
#[test]
fn project_target_storage_scope_lineage_cas_and_immutable_reports() {
    use artex_core::{
        Actor, Context, body, new_id,
        project::{Query, TargetRef},
    };
    use artex_domain::{Planner, project_targets as d};
    use artex_store::Store;
    fn apply(st: &mut Store, c: &Context, a: Mutation) -> Value {
        let mut b = d::plan(&a, &st.snapshot(), c).unwrap();
        d::augment(&st.snapshot(), &mut b).unwrap();
        artex_domain::augment_expected(&mut b, &st.snapshot()).unwrap();
        b.command_id = new_id("command");
        st.commit(b).unwrap().result
    }
    fn commit(st: &mut Store, mut b: artex_core::CommandBatch) {
        d::augment(&st.snapshot(), &mut b).unwrap();
        artex_domain::augment_expected(&mut b, &st.snapshot()).unwrap();
        b.command_id = new_id("command");
        st.commit(b).unwrap();
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project");
    let mut st = Store::create_project(&path, "Native boundary fixture").unwrap();
    assert_eq!(st.project_model_version(), 1);
    assert_eq!(st.info()["format_version"], 3);
    let c = Context {
        actor: Actor {
            kind: "user".into(),
            agent_id: None,
            run_id: None,
            engine_epoch: new_id("epoch"),
        },
        task_id: None,
        intent_id: None,
        conversation_id: None,
    };
    let initial = st.snapshot();
    commit(&mut st, artex_domain::bootstrap_plan(&initial, &c).unwrap());
    let snap = st.snapshot();
    let mut p = Planner::new(&snap, "fixture.profile", &json!({}));
    let profile=p.insert("llm_profiles","profile",json!({"name":"fixture","format":"openai","model":"fixture","base_url":"http://127.0.0.1","api_key":{"secret_ref":new_id("secret"),"hint":"isolated only"},"is_default":true})).unwrap();
    commit(&mut st, p.done(json!({})));
    let a = apply(
        &mut st,
        &c,
        Mutation::AddTarget {
            address: "HTTPS://EXAMPLE.COM./allowed".into(),
            name: "Domain".into(),
        },
    )["target_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let same = apply(
        &mut st,
        &c,
        Mutation::AddTarget {
            address: "example.com".into(),
            name: "duplicate".into(),
        },
    );
    assert_eq!(same["target_id"], a);
    let b = apply(
        &mut st,
        &c,
        Mutation::AddTarget {
            address: "2001:0db8::1".into(),
            name: "IP".into(),
        },
    )["target_id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        st.snapshot().get("analysis_targets", &b).unwrap().data["canonical_address"],
        "2001:db8::1"
    );
    assert_eq!(
        d::normalize("fe80::1%eth0").unwrap()["network_zone"],
        "eth0"
    );
    assert_eq!(
        d::normalize("한글.example").unwrap()["canonical_address"],
        "xn--bj0bj06e.example"
    );
    let conv = apply(
        &mut st,
        &c,
        Mutation::CreateConversation {
            title: "Scoped".into(),
            agent_key: "pentest".into(),
            profile_id: Some(profile),
            target_ids: vec![a.clone(), b.clone()],
        },
    )["conversation_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let action = Mutation::SendMessage {
        conversation_id: conv.clone(),
        mode: "analyze".into(),
        targets: vec![
            TargetRef {
                id: a.clone(),
                scope_revision: "1".into(),
            },
            TargetRef {
                id: b.clone(),
                scope_revision: "1".into(),
            },
        ],
        message: "isolated admission".into(),
        attachments: vec![],
    };
    let out = apply(&mut st, &c, action.clone());
    let batch = out["batch_id"].as_str().unwrap();
    assert_eq!(st.snapshot().records("analysis_task_contexts").len(), 2);
    let snapshot = st.snapshot();
    let ctx = snapshot
        .records("analysis_task_contexts")
        .into_iter()
        .find(|ctx| ctx.data["target_id"] == a)
        .unwrap();
    let mut agent = c.clone();
    agent.actor.kind = "agent".into();
    agent.actor.agent_id = snapshot
        .records("agents")
        .into_iter()
        .find(|r| r.data["key"] == "pentest")
        .map(|r| r.header.id.clone());
    agent.task_id = ctx.data["task_id"].as_str().map(str::to_owned);
    agent.conversation_id = Some(conv.clone());
    assert!(
        d::guard_tool(
            &snapshot,
            &agent,
            "WebFetch",
            &json!({"url":"https://example.com/allowed/check"})
        )
        .is_ok()
    );
    assert!(
        d::guard_tool(
            &snapshot,
            &agent,
            "WebFetch",
            &json!({"url":"https://example.com/allowed-other"})
        )
        .is_err()
    );
    assert!(
        d::guard_tool(
            &snapshot,
            &agent,
            "WebFetch",
            &json!({"url":"https://other.example/allowed"})
        )
        .is_err()
    );
    assert!(
        d::guard_tool(
            &snapshot,
            &agent,
            "spawn_task",
            &json!({"parent_ref":new_id("task")})
        )
        .is_err()
    );
    let input = d::guard_tool(
        &snapshot,
        &agent,
        "spawn_task",
        &json!({"description":"inherited child","goal":"same allowed target"}),
    )
    .unwrap();
    let spawned = artex_domain::tasks::plan("spawn_task", &input, &snapshot, &agent).unwrap();
    commit(&mut st, spawned);
    let after = st.snapshot();
    let inherited = after
        .records("analysis_task_contexts")
        .into_iter()
        .find(|r| !r.data["parent_context_id"].is_null())
        .unwrap();
    assert_eq!(inherited.data["target_id"], a);
    assert_eq!(inherited.data["batch_id"], batch);
    assert_eq!(inherited.data["scope_snapshot"], ctx.data["scope_snapshot"]);
    let old = st.snapshot();
    let mut registration = artex_domain::assets::plan(
        "insert_assets",
        &json!({"assets":[{"type":"ip","ip":"192.0.2.9"}]}),
        &old,
        &agent,
    )
    .unwrap();
    let registered = registration.result.clone();
    d::observe_registered_assets(&old, &mut registration, &agent, &registered).unwrap();
    commit(&mut st, registration);
    let snapshot = st.snapshot();
    let observed = snapshot
        .records("target_observations")
        .into_iter()
        .find(|r| r.data["kind"] == "asset")
        .unwrap();
    assert!(observed.data["target_id"].is_null());
    assert_eq!(observed.data["intended_target_id"], a);
    assert_eq!(snapshot.records("analysis_targets").len(), 2);
    let asset = observed.data["asset_id"].clone();
    assert!(
        d::guard_tool(
            &snapshot,
            &agent,
            "report_finding",
            &json!({"asset_ids":[asset]})
        )
        .is_err()
    );
    assert!(
        d::guard_tool(
            &snapshot,
            &agent,
            "delete_assets_by_host",
            &json!({"host":"192.0.2.9"})
        )
        .is_err()
    );
    let saved = st.snapshot();
    let mut traffic = Planner::new(&saved, "fixture.target_traffic", &json!({}));
    let own = traffic
        .insert(
            "exchanges",
            "traffic",
            json!({"url":"https://example.com/allowed/evidence","host":"example.com"}),
        )
        .unwrap();
    let foreign = traffic
        .insert(
            "exchanges",
            "traffic",
            json!({"url":"https://outside.example/evidence","host":"outside.example"}),
        )
        .unwrap();
    let exploration = saved
        .get("tasks", agent.task_id.as_deref().unwrap())
        .unwrap()
        .data["exploration_id"]
        .clone();
    let hint=traffic.insert("exploration_nodes","node",json!({"exploration_id":exploration,"kind":"hint","state":"active","payload":{"traffic_refs":[{"traffic_id":foreign}]}})).unwrap();
    commit(&mut st, traffic.done(json!({})));
    let saved = st.snapshot();
    for name in ["report_finding", "bind_finding_traffic"] {
        assert!(
            d::guard_tool(
                &saved,
                &agent,
                name,
                &json!({"traffic_refs":[{"traffic_id":own}]})
            )
            .is_ok()
        );
        assert_eq!(
            d::guard_tool(
                &saved,
                &agent,
                name,
                &json!({"traffic_refs":[{"traffic_id":foreign}]})
            )
            .unwrap_err()
            .code,
            "PERMISSION_DENIED"
        );
    }
    assert_eq!(
        d::guard_tool(
            &saved,
            &agent,
            "report_finding",
            &json!({"evidence_hint_id":hint})
        )
        .unwrap_err()
        .code,
        "PERMISSION_DENIED"
    );
    let input = json!({"name":"shared canonical","vulnclass":"fixture","summary":"one canonical finding","severity":"high","evidence":"domain evidence"});
    let planned =
        artex_domain::findings::plan("report_finding", &input, &st.snapshot(), &agent).unwrap();
    let fid = planned.result["finding_id"].as_str().unwrap().to_owned();
    commit(&mut st, planned);
    let link_b = apply(
        &mut st,
        &c,
        Mutation::LinkFinding {
            finding_id: fid.clone(),
            target_id: b.clone(),
            evidence: "independent IP evidence".into(),
        },
    )["link_id"]
        .as_str()
        .unwrap()
        .to_owned();
    apply(
        &mut st,
        &c,
        Mutation::SetFindingState {
            link_id: link_b.clone(),
            status: Some("fixed".into()),
            severity: Some("low".into()),
            report: None,
        },
    );
    let s = st.snapshot();
    let link_a = s
        .records("finding_targets")
        .into_iter()
        .find(|r| r.data["target_id"] == a)
        .unwrap();
    assert_eq!(link_a.data["status"], "pending");
    assert_eq!(
        s.get("finding_targets", &link_b).unwrap().data["evidence"]["text"],
        "independent IP evidence"
    );
    // Capture first, then mutate live data. Rendering must consult only R.
    let report = apply(
        &mut st,
        &c,
        Mutation::GenerateReport {
            target_id: a.clone(),
            filter: ReportFilter::default(),
        },
    )["report_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let s = st.snapshot();
    let row = s.get("target_reports", &report).unwrap();
    let manifest: Value =
        serde_json::from_str(row.data["manifest"]["text"].as_str().unwrap()).unwrap();
    let read = |_: &Value| -> artex_core::Result<Vec<u8>> { panic!("Unexpected blob") };
    let (sections, md, complete) = d::render_report(&manifest, &read).unwrap();
    assert!(md.contains("shared canonical"));
    assert!(!md.contains("independent IP evidence"));
    commit(
        &mut st,
        d::publish_report(&s, &report, sections, md.clone(), complete).unwrap(),
    );
    let published = st
        .snapshot()
        .get("target_reports", &report)
        .unwrap()
        .clone();
    let s = st.snapshot();
    let mut p = Planner::new(&s, "fixture.illegal", &json!({}));
    let mut data = published.data.clone();
    data["markdown"] = body("rewritten");
    p.put("target_reports", &report, data);
    let mut invalid = p.done(json!({}));
    invalid.command_id = new_id("command");
    assert!(st.commit(invalid).is_err());
    assert_eq!(
        st.snapshot().get("target_reports", &report).unwrap().data,
        published.data
    );
    // A target edit after planning fails CAS and commits none of the admission.
    let mut stale = d::plan(
        &Mutation::AddTarget {
            address: "new.example".into(),
            name: "new".into(),
        },
        &st.snapshot(),
        &c,
    )
    .unwrap();
    stale.expected.push(crate::model::expected(
        st.snapshot().get("analysis_targets", &a).unwrap(),
    ));
    apply(
        &mut st,
        &c,
        Mutation::SetScope {
            target_id: a.clone(),
            policy: json!({"mode":"host","include_subdomains":false}),
        },
    );
    stale.command_id = new_id("command");
    let before = st.snapshot().commit_seq;
    assert_eq!(st.commit(stale).unwrap_err().code, "VERSION_CONFLICT");
    assert_eq!(st.snapshot().commit_seq, before);
    for tool in artex_core::contracts::read("tools.v1.json")["tools"]
        .as_array()
        .unwrap()
    {
        let name = tool["name"].as_str().unwrap();
        assert!(
            d::guard_tool(&st.snapshot(), &agent, name, &json!({})).is_err(),
            "Stale context accepted by {name}"
        );
    }
    assert!(d::guard_tool(&st.snapshot(), &agent, "Read", &json!({"file_path":"a"})).is_err());
    let queried = d::query(
        &Query::Report {
            report_id: report.clone(),
            section: None,
        },
        &st.snapshot(),
        &read,
    )
    .unwrap();
    assert_eq!(queried["body"]["text"], md);
    st.checkpoint().unwrap();
    let recovery = dir.path().join("recovery-copy");
    st.export_recovery_copy(&recovery).unwrap();
    let copy = Store::open_read_only(&recovery).unwrap();
    assert_eq!(copy.project_model_version(), 1);
    assert_eq!(
        copy.snapshot().get("target_reports", &report).unwrap().data,
        published.data
    );
    drop(copy);
    drop(st);
    let mut st = Store::open_with_mode(&path, true).unwrap();
    assert_eq!(st.project_model_version(), 1);
    assert_eq!(
        st.snapshot().get("target_reports", &report).unwrap().data,
        published.data
    );
    assert!(
        st.commit(artex_domain::empty_batch("illegal", &json!({})))
            .is_err()
    );
}
#[test]
fn project_target_scope_reduction_stops_active_model_before_excluding() {
    let provider = LocalProvider::new(vec![Step::Hold]);
    let secret = artex_core::new_id("secret");
    let mut f = Fixture::configured_seeded(
        |profile| ServiceConfig {
            host_factory: Some(factory(
                profile,
                BTreeMap::from([(secret.clone(), "isolated-scope-key".into())]),
                Probe::default(),
            )),
            wake_ui: None,
        },
        |path| {
            drop(artex_store::Store::create_project(path, "Scope fixture").unwrap());
        },
    );
    let profile = super::provider::profile(
        &mut f,
        "Scope fixture model",
        "openai",
        &provider.url,
        &secret,
        false,
    );
    f.setup("ui.activateLLMProfile", json!({"id":profile}));
    select(&mut f, Section::Targets, None);
    f.app
        .project
        .draft_target("192.0.2.44", "Scope fixture target");
    f.click_visible("대상 추가");
    settle(&mut f);
    let target = snapshot(&f).records("analysis_targets")[0]
        .header
        .id
        .clone();
    f.click_visible("새 분석 대화");
    settle(&mut f);
    let conv = f.app.selected[&Section::Chat].clone().unwrap();
    f.type_composer_and_send(
        &conv,
        "Hold the isolated model request until user scope reduction.",
    );
    f.until(|_| !provider.requests().is_empty());
    select(&mut f, Section::Targets, Some(&target));
    f.click_visible("대상 설정");
    f.click_visible("분석 범위에 포함");
    settle(&mut f);
    let g = snapshot(&f);
    assert_eq!(
        g.get("analysis_targets", &target).unwrap().data["inclusion"],
        "excluded"
    );
    assert_eq!(
        g.get("analysis_targets", &target).unwrap().data["scope_revision"],
        "2"
    );
    assert!(g.records("agent_runs").iter().all(|r| !matches!(
        r.data["state"].as_str(),
        Some("running" | "queued" | "waiting")
    )));
    assert!(g.records("tasks").iter().all(|r| r.data["paused"] == true));
    drop(g);
    f.shutdown();
    assert_eq!(provider.finish().len(), 1);
}

#[test]
fn project_target_new_project_preserves_existing_common_model_keys_agents_and_tools() {
    let provider=LocalProvider::new(vec![Step::Reply(200,"application/json",json!({"choices":[{"message":{"content":"COMMON_KEY_IN_NEW_PROJECT"},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1}}).to_string())]);
    let secret = artex_core::new_id("secret");
    let mut f = Fixture::configured(|profile| ServiceConfig {
        host_factory: Some(factory(
            profile,
            BTreeMap::from([(secret.clone(), "isolated-existing-key".into())]),
            Probe::default(),
        )),
        wake_ui: None,
    });
    let model = super::provider::profile(
        &mut f,
        "Existing common model",
        "openai",
        &provider.url,
        &secret,
        false,
    );
    f.setup("ui.activateLLMProfile", json!({"id":model}));
    f.setup(
        "ui.saveAgentConfig",
        json!({"key":"pentest","patch":{"max_turns":73,"run_seconds":0}}),
    );
    let read = snapshot(&f)
        .records("tools")
        .into_iter()
        .find(|r| r.data["key"] == "Read")
        .unwrap()
        .data
        .clone();
    f.setup("ui.saveTool",json!({"key":"Read","patch":{"enabled":false,"description":"Shared fixture tool preference","agents":read["agents"],"schema":read["schema"]}}));
    let before = snapshot(&f);
    let normalize = |snapshot: &artex_core::Snapshot, row: &artex_core::Record| {
        let mut data = row.data.clone();
        for key in ["id", "created_at", "updated_at"] {
            data.as_object_mut().unwrap().remove(key);
        }
        if let Some(pid) = data["current_prompt_id"].as_str() {
            let prompt = snapshot.get("agent_prompts", pid).unwrap();
            data["current_prompt_id"] = json!({"template_text":prompt.data["template_text"],"note":prompt.data["note"],"updated_by":prompt.data["updated_by"]});
        }
        data
    };
    let stored = before.get("llm_profiles", &model).unwrap().data.clone();
    let tools = before
        .records("tools")
        .into_iter()
        .map(|r| {
            (
                r.data["key"].as_str().unwrap().to_owned(),
                normalize(&before, r),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let agents = before
        .records("agents")
        .into_iter()
        .map(|r| {
            (
                r.data["key"].as_str().unwrap().to_owned(),
                normalize(&before, r),
            )
        })
        .collect::<BTreeMap<_, _>>();
    drop(before);
    f.app.close();
    f.until(|app| app.handle.status().phase == ServicePhase::Closed && app.pending.is_empty());
    f.path = f._dir.path().join("new-model-project");
    f.app.submit(
        NativeAction::Open(OpenOptions {
            path: f.path.clone(),
            mode: OpenMode::ProjectCreate {
                name: "New model project".into(),
            },
            read_only: false,
        }),
        Purpose::Open(f.path.clone()),
    );
    f.until(|app| app.handle.status().phase == ServicePhase::Ready && app.pending.is_empty());
    let after = snapshot(&f);
    assert_eq!(
        f.app.handle.view().unwrap().workspace.project_model_version,
        1
    );
    let stable = |data: &Value| {
        let mut value = data.clone();
        value.as_object_mut().unwrap().remove("created_at");
        value.as_object_mut().unwrap().remove("updated_at");
        value
    };
    // Configuration is projected by semantic key with project-local object and
    // prompt history IDs (shared_configuration.rs). Verify all portable values
    // and the exact model/SecretRef, rather than equating local histories.
    assert_eq!(
        stable(&after.get("llm_profiles", &model).unwrap().data),
        stable(&stored)
    );
    for (collection, expected) in [("tools", tools), ("agents", agents)] {
        let rows = after.records(collection);
        assert_eq!(rows.len(), expected.len());
        for row in rows {
            assert_eq!(
                normalize(&after, row),
                expected
                    .get(row.data["key"].as_str().unwrap())
                    .expect("Shared semantic key changed")
                    .clone(),
                "Shared configuration changed: {collection}/{}",
                row.header.id
            );
        }
    }
    assert!(after.records("conversations").is_empty());
    assert!(after.records("analysis_targets").is_empty());
    let header: Value = serde_json::from_slice(
        &std::fs::read(f.app.profile.join("shared-settings/project.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(header["format_version"], 2);
    select(&mut f, Section::Models, Some(&model));
    let out = f.frame(vec![]);
    assert!(
        visible_texts(&out, egui::Rect::EVERYTHING)
            .iter()
            .any(|t| t.contains("Existing common model"))
    );
    drop(after);
    // Resolve the preserved SecretRef through the new project's actual gateway;
    // a matching stored ID alone is not proof that the connection still works.
    mutation(
        &mut f,
        Mutation::CreateConversation {
            title: "Common connection check".into(),
            agent_key: "auto".into(),
            profile_id: None,
            target_ids: vec![],
        },
    );
    let conversation = snapshot(&f).records("conversations")[0].header.id.clone();
    f.type_composer_and_send(&conversation, "Check the existing common connection.");
    f.until(|app| {
        app.handle
            .view()
            .unwrap()
            .generation
            .records("agent_runs")
            .iter()
            .any(|r| r.data["conversation_id"] == conversation && r.data["state"] == "completed")
    });
    f.assert_main_visible(&conversation, "COMMON_KEY_IN_NEW_PROJECT");
    f.shutdown();
    assert_eq!(provider.finish().len(), 1);
}

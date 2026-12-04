//! Real NativeApp input -> native memory-only vault -> local HTTP -> CAS store.
//! Only the isolated endpoint/transport defaults are seeded, never results.
use super::transport::*;
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
fn text(f: &mut Fixture, hint: &str, value: &str) {
    f.click_visible(hint);
    f.frame(vec![egui::Event::Text(value.into())]);
}
fn replace(f: &mut Fixture, value: &str, next: &str) {
    f.click_visible(value);
    f.frame(vec![
        egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers {
                ctrl: true,
                command: true,
                ..Default::default()
            },
        },
        egui::Event::Text(next.into()),
    ]);
}
fn user(request: &Value) -> String {
    let messages = request
        .get("messages")
        .or_else(|| request.get("input"))
        .unwrap()
        .as_array()
        .unwrap();
    let c = &messages.iter().find(|m| m["role"] == "user").unwrap()["content"];
    c.as_str().map(str::to_owned).unwrap_or_else(|| {
        c.as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v["text"].as_str())
            .collect::<Vec<_>>()
            .join(" ")
    })
}

#[test]
fn llm_setup_first_connection_discovers_seals_tests_saves_default_and_checks_tools_reopen() {
    let provider = LocalProvider::from_handler(|_, request| {
        if request["fixture_method"] == "GET" {
            return Step::Reply(
                200,
                "application/json",
                json!({"data":[{"id":"fixture-model"}]}).to_string(),
            );
        }
        assert_eq!(request["model"], "fixture-model");
        if request["tools"].as_array().is_some_and(|v| !v.is_empty()) {
            let message = user(request);
            let nonce = message
                .split("nonce ")
                .nth(1)
                .unwrap()
                .split('.')
                .next()
                .unwrap();
            Step::Reply(200,"application/json",json!({"content":[{"type":"tool_use","id":"fixture-tool-probe","name":"artex_connection_check","input":{"nonce":nonce}}],"stop_reason":"tool_use","usage":{"input_tokens":1,"output_tokens":1}}).to_string())
        } else {
            Step::Reply(
                200,
                "application/json",
                anthropic("LLM_SETUP_CONNECTION_OK", false),
            )
        }
    });
    let probe = Probe::default();
    let observed = probe.clone();
    let mut f = Fixture::configured(|profile| ServiceConfig {
        host_factory: Some(factory(profile, BTreeMap::new(), probe)),
        wake_ui: None,
    });
    select(&mut f, Section::Models, None);
    let painted = Fixture::texts(&f.frame(vec![]));
    if !painted.iter().any(|s| s == "Anthropic (Claude)") {
        f.click_visible(if painted.iter().any(|s| s == "OpenAI") {
            "OpenAI"
        } else {
            "서비스 선택"
        });
        f.click_visible("Anthropic (Claude)");
    }
    f.app
        .forms
        .model_setup_endpoint_for_app_test(&provider.url, 321);
    text(&mut f, "API 키 붙여넣기", "fixture-typed-private-key");
    assert!(
        !Fixture::texts(&f.frame(vec![]))
            .iter()
            .any(|s| s.contains("fixture-typed-private-key"))
    );
    f.click_visible("모델 조회");
    println!(
        "LLM_SETUP discovery submitted {}",
        f.app.forms.model_setup_debug_for_app_test()
    );
    let stage = Instant::now();
    while provider.requests().len() != 1 {
        assert!(
            stage.elapsed() < Duration::from_secs(30),
            "LLM_SETUP discovery: {}",
            f.app.forms.model_setup_debug_for_app_test()
        );
        f.frame(vec![]);
        std::thread::sleep(Duration::from_millis(10));
    }
    f.until(|app| app.pending.is_empty());
    f.click_visible("조회한 모델에서 선택");
    f.click_visible("fixture-model");
    f.click_visible("저장하고 연결 확인");
    println!(
        "LLM_SETUP connect submitted {}",
        f.app.forms.model_setup_debug_for_app_test()
    );
    f.until(|app| {
        app.pending.is_empty()
            && app
                .handle
                .view()
                .unwrap()
                .generation
                .records("llm_profiles")
                .iter()
                .any(|p| p.data["model"] == "fixture-model" && p.data["is_default"] == true)
    });
    assert!(f.app.error.is_none(), "{:?}", f.app.error);
    let saved = f
        .app
        .handle
        .view()
        .unwrap()
        .generation
        .records("llm_profiles")[0]
        .clone();
    assert_eq!(saved.data["max_tokens"], 321);
    assert!(saved.data["api_key"]["secret_ref"].is_string());
    assert!(saved.data.get("make_default").is_none());
    assert_eq!(
        f.app.selected[&Section::Models],
        Some(saved.header.id.clone())
    );
    f.assert_drawer_texts(&["응답 확인됨", "현재 기본 모델"]);
    let posted = provider.requests();
    assert_eq!(posted.len(), 2);
    assert_eq!(
        posted[1]["max_tokens"], 321,
        "Probe must use edited output settings"
    );
    f.click_visible("분석 기능 확인");
    println!(
        "LLM_SETUP capability submitted {}",
        f.app.forms.model_setup_debug_for_app_test()
    );
    f.until(|_| provider.requests().len() == 3);
    f.until(|app| app.pending.is_empty());
    f.assert_drawer_texts(&["도구 호출 확인됨"]);
    assert!(
        observed.attempts.lock().unwrap().is_empty(),
        "A capability probe must never execute a host tool"
    );
    let view = f.app.handle.view().unwrap();
    assert!(!format!("{:?}", view.generation.snapshot).contains("fixture-typed-private-key"));
    f.reopen_acceptance(true);
    assert_eq!(
        f.app
            .handle
            .view()
            .unwrap()
            .generation
            .get("llm_profiles", &saved.header.id),
        Some(&saved)
    );
    select(&mut f, Section::Models, Some(&saved.header.id));
    f.assert_drawer_texts(&["현재 기본 모델"]);
    f.shutdown();
    assert_eq!(provider.finish().len(), 3);
}
#[test]
fn llm_setup_failed_and_cancelled_draft_probe_preserve_saved_default_and_advanced_fields() {
    let release = Arc::new(AtomicBool::new(false));
    let gate = release.clone();
    let provider = LocalProvider::from_handler(move |index, _| {
        if index == 0 {
            Step::Reply(
                401,
                "application/json",
                json!({"error":{"message":"fixture rejected key"}}).to_string(),
            )
        } else {
            assert_eq!(index, 1);
            let start = Instant::now();
            while !gate.load(Ordering::Acquire) {
                assert!(start.elapsed() < Duration::from_secs(15));
                std::thread::sleep(Duration::from_millis(5));
            }
            Step::Reply(
                200,
                "application/json",
                anthropic("CANCELLED_DRAFT_MUST_NOT_SAVE", false),
            )
        }
    });
    let secret = artex_core::new_id("secret");
    let mut f = Fixture::configured(|profile| ServiceConfig {
        host_factory: Some(factory(
            profile,
            BTreeMap::from([(secret.clone(), "local-fixture-value".into())]),
            Probe::default(),
        )),
        wake_ui: None,
    });
    let id=f.setup("ui.saveLLMProfile",json!({"p":{"name":"Preserved connection","format":"anthropic","model":"saved-model","base_url":provider.url,"streaming":false,"api_key":{"secret_ref":secret,"hint":"fixture"},"context_window_k":99,"retry":{"connect":{"attempts":-1,"interval_ms":0},"empty":{"attempts":-1,"interval_ms":0},"stream":{"attempts":-1,"interval_ms":0}}}}))["id"].as_str().unwrap().to_owned();
    f.setup("ui.activateLLMProfile", json!({"id":id}));
    let saved = f
        .app
        .handle
        .view()
        .unwrap()
        .generation
        .get("llm_profiles", &id)
        .unwrap()
        .clone();
    select(&mut f, Section::Models, Some(&id));
    replace(&mut f, "saved-model", "edited-model");
    f.click_visible("저장하고 연결 확인");
    f.until(|_| provider.requests().len() == 1);
    f.until(|app| app.pending.is_empty());
    f.assert_drawer_texts(&["응답 확인 실패", "API 키가 유효한지"]);
    assert_eq!(
        f.app
            .handle
            .view()
            .unwrap()
            .generation
            .get("llm_profiles", &id),
        Some(&saved)
    );
    f.click_visible("저장하고 연결 확인");
    f.until(|_| provider.requests().len() == 2);
    f.click_visible("연속 작업 취소");
    release.store(true, Ordering::Release);
    f.until(|app| app.pending.is_empty());
    f.frame(vec![]);
    assert_eq!(
        f.app
            .handle
            .view()
            .unwrap()
            .generation
            .get("llm_profiles", &id),
        Some(&saved)
    );
    f.reopen_acceptance(true);
    assert_eq!(
        f.app
            .handle
            .view()
            .unwrap()
            .generation
            .get("llm_profiles", &id),
        Some(&saved)
    );
    f.shutdown();
    assert_eq!(provider.finish().len(), 2);
}

#[test]
fn llm_setup_tool_probe_requires_exact_nonce_for_all_protocols_without_host_execution() {
    for format in ["anthropic", "openai", "openai-responses"] {
        for correct in [true, false] {
            let provider = LocalProvider::from_handler(move |index, request| {
                assert_eq!(index, 0);
                let message = user(request);
                let nonce = message
                    .split("nonce ")
                    .nth(1)
                    .unwrap()
                    .split('.')
                    .next()
                    .unwrap();
                let input = json!({"nonce":if correct{nonce}else{"wrong-fixture-nonce"}});
                let body = match format {
                    "anthropic" => {
                        json!({"content":[{"type":"tool_use","id":"fixture-call","name":"artex_connection_check","input":input}],"stop_reason":"tool_use","usage":{"input_tokens":1,"output_tokens":1}})
                    }
                    "openai" => {
                        json!({"choices":[{"message":{"content":null,"tool_calls":[{"id":"fixture-call","type":"function","function":{"name":"artex_connection_check","arguments":input.to_string()}}]},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":1,"completion_tokens":1}})
                    }
                    _ => {
                        json!({"status":"completed","output":[{"type":"function_call","call_id":"fixture-call","name":"artex_connection_check","arguments":input.to_string()}],"usage":{"input_tokens":1,"output_tokens":1}})
                    }
                };
                Step::Reply(200, "application/json", body.to_string())
            });
            let secret = artex_core::new_id("secret");
            let probe = Probe::default();
            let observed = probe.clone();
            let mut f = Fixture::configured(|profile| ServiceConfig {
                host_factory: Some(factory(
                    profile,
                    BTreeMap::from([(secret.clone(), "fixture-key-only".into())]),
                    probe,
                )),
                wake_ui: None,
            });
            let id=f.setup("ui.saveLLMProfile",json!({"p":{"name":"Protocol capability","format":format,"model":"fixture-model","base_url":provider.url,"api_key":{"secret_ref":secret,"hint":"fixture"},"streaming":false}}))["id"].as_str().unwrap().to_owned();
            let saved = f
                .app
                .handle
                .view()
                .unwrap()
                .generation
                .get("llm_profiles", &id)
                .unwrap()
                .clone();
            select(&mut f, Section::Models, Some(&id));
            f.click_visible("분석 기능 확인");
            f.until(|_| provider.requests().len() == 1);
            f.until(|app| app.pending.is_empty());
            f.assert_drawer_texts(&[if correct {
                "도구 호출 확인됨"
            } else {
                "도구 호출 확인 실패"
            }]);
            assert_eq!(
                f.app
                    .handle
                    .view()
                    .unwrap()
                    .generation
                    .get("llm_profiles", &id),
                Some(&saved)
            );
            assert!(observed.attempts.lock().unwrap().is_empty());
            f.shutdown();
            assert_eq!(provider.finish().len(), 1);
        }
    }
}

#[test]
fn llm_setup_offline_keyless_profile_saves_inactive_and_reopens_without_network() {
    let provider =
        LocalProvider::from_handler(|_, _| panic!("Offline save must not issue a model request"));
    let probe = Probe::default();
    let observed = probe.clone();
    let mut f = Fixture::configured(|profile| ServiceConfig {
        host_factory: Some(factory(profile, BTreeMap::new(), probe)),
        wake_ui: None,
    });
    select(&mut f, Section::Models, None);
    let painted = Fixture::texts(&f.frame(vec![]));
    if !painted.iter().any(|s| s == "Anthropic (Claude)") {
        f.click_visible(if painted.iter().any(|s| s == "OpenAI") {
            "OpenAI"
        } else {
            "서비스 선택"
        });
        f.click_visible("Anthropic (Claude)");
    }
    f.app
        .forms
        .model_setup_endpoint_for_app_test(&provider.url, 321);
    text(
        &mut f,
        "모델 이름 입력 또는 목록에서 선택",
        "offline-fixture-model",
    );
    f.click_visible("기본 모델로 사용");
    f.click_visible("설정만 저장");
    f.until(|app| {
        app.pending.is_empty()
            && app
                .handle
                .view()
                .unwrap()
                .generation
                .records("llm_profiles")
                .len()
                == 1
    });
    assert!(f.app.error.is_none(), "{:?}", f.app.error);
    let saved = f
        .app
        .handle
        .view()
        .unwrap()
        .generation
        .records("llm_profiles")[0]
        .clone();
    assert!(saved.data["api_key"].is_null());
    assert_eq!(saved.data["is_default"], false);
    assert!(provider.requests().is_empty());
    assert!(observed.attempts.lock().unwrap().is_empty());
    f.reopen_acceptance(true);
    assert_eq!(
        f.app
            .handle
            .view()
            .unwrap()
            .generation
            .get("llm_profiles", &saved.header.id),
        Some(&saved)
    );
    select(&mut f, Section::Models, Some(&saved.header.id));
    f.assert_drawer_texts(&["offline-fixture-model", "기본 모델이 없습니다"]);
    f.shutdown();
    assert!(provider.finish().is_empty());
}

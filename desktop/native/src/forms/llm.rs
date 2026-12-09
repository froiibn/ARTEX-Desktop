//! Draft-owned LLM setup. Never publish a connection or switch the default on
//! a failed/stale probe. The writer still owns secret references and profile CAS.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Action {
    ConnectSave,
    SaveOnly,
    Discover,
    Tools,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Ready,
    Secret,
    Probe,
    Save,
    Models,
}
#[derive(Clone)]
pub(super) struct Receipt {
    params: Value,
    result: Value,
    at: String,
}
pub(super) struct State {
    pub(super) reload: bool,
    legacy_test: bool,
    provider: usize,
    pub(super) make_default: bool,
    pending: Option<(Action, Step)>,
    pub(super) connection: Option<Receipt>,
    pub(super) tools: Option<Receipt>,
    pub(super) message: Option<String>,
    models: Vec<String>,
    models_for: Value,
    search: String,
    names: BTreeSet<String>,
}
impl State {
    pub(super) fn new(p: &Value, selected: Option<&str>, s: &Snapshot) -> Self {
        Self {
            reload: false,
            legacy_test: false,
            provider: if p["p"]["base_url"].as_str().is_some_and(|s| !s.is_empty()) {
                2
            } else {
                match p["p"]["format"].as_str() {
                    Some("anthropic") => 0,
                    Some("openai" | "openai-responses") => 1,
                    _ => 3,
                }
            },
            make_default: selected
                .and_then(|id| s.get("llm_profiles", id))
                .is_some_and(|r| r.data["is_default"] == true)
                || (selected.is_none()
                    && !s
                        .records("llm_profiles")
                        .iter()
                        .any(|r| r.data["is_default"] == true)),
            pending: None,
            connection: None,
            tools: None,
            message: None,
            models: Vec::new(),
            models_for: Value::Null,
            search: String::new(),
            names: s
                .records("llm_profiles")
                .into_iter()
                .filter(|r| Some(r.header.id.as_str()) != selected)
                .filter_map(|r| r.data["name"].as_str().map(str::to_owned))
                .collect(),
        }
    }
    pub(super) fn stop(&mut self) {
        self.pending = None;
    }
    pub(super) fn saving(&self) -> bool {
        self.pending.is_some_and(|(_, step)| step == Step::Save)
    }
}
fn key_path() -> Vec<String> {
    vec!["p".into(), "api_key".into()]
}
fn key_id() -> String {
    serde_json::to_string(&key_path()).unwrap()
}
fn probe(e: &Editor, tools: bool) -> Value {
    let p = &e.params["p"];
    let mut v = json!({"provider":p["format"],"model":p["model"],"base_url":p["base_url"].as_str().unwrap_or(""),"api_key":p["api_key"]});
    for key in [
        "proxy",
        "thinking_type",
        "reasoning_effort",
        "streaming",
        "session_header_key",
    ] {
        if let Some(value) = p.get(key).filter(|v| !v.is_null()) {
            v[key] = value.clone();
        }
    }
    if tools {
        v["probe_tools"] = json!(true);
    }
    let mut candidate = schema::shape(
        p,
        &schema::resolve(&schema::method("ui.saveLLMProfile")["properties"]["p"]),
    );
    candidate.as_object_mut().unwrap().remove("id");
    candidate.as_object_mut().unwrap().remove("make_default");
    v["candidate"] = candidate;
    v
}
fn discovery(e: &Editor) -> Value {
    let mut p = probe(e, false);
    for key in [
        "model",
        "thinking_type",
        "reasoning_effort",
        "streaming",
        "session_header_key",
        "candidate",
    ] {
        p.as_object_mut().unwrap().remove(key);
    }
    p
}
fn valid(e: &Editor, action: Action) -> std::result::Result<(), String> {
    let p = &e.params["p"];
    if !matches!(
        p["format"].as_str(),
        Some("anthropic" | "openai" | "openai-responses")
    ) {
        return Err("API 형식을 선택하세요.".into());
    }
    if e.llm.provider == 2 && p["base_url"].as_str().is_none_or(|s| s.trim().is_empty()) {
        return Err("사용자 지정 API 주소를 입력하세요.".into());
    }
    if action != Action::Discover && p["model"].as_str().is_none_or(|s| s.trim().is_empty()) {
        return Err("사용할 모델을 선택하거나 직접 입력하세요.".into());
    }
    // Preserve offline registration of an inactive profile without credentials.
    // A probe or default selection still needs the existing key boundary.
    let needs_key = action != Action::SaveOnly || e.llm.make_default;
    if needs_key
        && !e
            .secrets
            .get(&key_id())
            .is_some_and(|s| !s.trim().is_empty())
        && !p["api_key"]["secret_ref"].is_string()
    {
        return Err(if action == Action::SaveOnly {
            "키 없이 설정만 저장하려면 ‘기본 모델로 사용’을 해제하세요.".into()
        } else {
            "API 키를 입력하세요.".into()
        });
    }
    Ok(())
}
fn begin(
    e: &mut Editor,
    action: Action,
    allowed: &BTreeSet<String>,
    out: &mut Vec<FormSubmission>,
) {
    if e.busy
        || e.conflict
        || e.llm.pending.is_some()
        || !e.pending_secrets.is_empty()
        || !e.pending_reads.is_empty()
    {
        return;
    }
    let required = match action {
        Action::Discover => "ui.fetchLLMModels",
        Action::SaveOnly => "ui.saveLLMProfile",
        _ => "ui.testLLM",
    };
    if !allowed.contains(required) {
        return;
    }
    if let Err(error) = valid(e, action) {
        e.error = Some(error);
        return;
    }
    e.error = None;
    e.llm.message = None;
    e.llm.legacy_test = false;
    e.llm.pending = Some((action, Step::Ready));
    if let Some(buffer) = e.secrets.get_mut(&key_id()).filter(|b| !b.is_empty()) {
        if !allowed.contains("native.secret.set") {
            e.error = Some("키를 저장할 권한이 없습니다.".into());
            e.llm.stop();
            return;
        }
        let value = std::mem::take(buffer);
        e.pending_secrets.insert(key_id());
        e.llm.pending = Some((action, Step::Secret));
        out.push(FormSubmission {operation:"native.secret.set".into(),params:json!({"field":"p.api_key","value":value,"target":{"form_token":e.token,"collection":e.collection,"id":e.selected,"path":key_path()}}),expected:vec![]});
    }
}
fn advance(
    e: &mut Editor,
    allowed: &BTreeSet<String>,
    out: &mut Vec<FormSubmission>,
    requests: &mut Vec<(String, Value)>,
) {
    let Some((action, step)) = e.llm.pending else {
        return;
    };
    if e.conflict {
        e.llm.stop();
        return;
    }
    if step == Step::Secret && !e.pending_secrets.is_empty() {
        return;
    }
    if !matches!(step, Step::Ready | Step::Secret) {
        return;
    }
    if action == Action::Discover {
        let p = discovery(e);
        e.llm.models.clear();
        e.llm.models_for = p.clone();
        e.requested.remove("ui.fetchLLMModels");
        e.projections.remove("ui.fetchLLMModels");
        e.queue("ui.fetchLLMModels", p, requests);
        e.busy = true;
        e.llm.pending = Some((action, Step::Models));
    } else if action == Action::SaveOnly {
        save(e, allowed, out);
    } else {
        fill_name(e);
        let p = probe(e, action == Action::Tools);
        e.submit("ui.testLLM", p, allowed, out);
        if e.model_test_pending {
            e.llm.pending = Some((action, Step::Probe));
        } else {
            e.llm.stop();
        }
    }
}
fn fill_name(e: &mut Editor) {
    if e.params["p"]["name"]
        .as_str()
        .is_none_or(|s| s.trim().is_empty())
    {
        let base = format!(
            "{} · {}",
            schema::enum_label(e.params["p"]["format"].as_str().unwrap_or("")),
            e.params["p"]["model"].as_str().unwrap_or("")
        );
        let mut name = base.clone();
        let mut suffix = 2;
        // Multiple accounts may use the same provider/model. Derive a display
        // name from the current saved names without inventing another model ID.
        while e.llm.names.contains(&name) {
            name = format!("{base} ({suffix})");
            suffix += 1;
        }
        e.params["p"]["name"] = json!(name);
    }
}
fn save(e: &mut Editor, allowed: &BTreeSet<String>, out: &mut Vec<FormSubmission>) {
    fill_name(e);
    let mut params = e.params.clone();
    params["p"]["make_default"] = json!(e.llm.make_default);
    e.submit("ui.saveLLMProfile", params, allowed, out);
    if e.busy {
        e.llm.pending = Some((Action::SaveOnly, Step::Save));
    } else {
        e.llm.stop();
    }
}
pub(super) fn tested(e: &mut Editor, value: &Value) {
    let Some((action, Step::Probe)) = e.llm.pending else {
        return;
    };
    let receipt = Receipt {
        params: probe(e, action == Action::Tools),
        result: value.clone(),
        at: artex_core::now(),
    };
    if action == Action::Tools {
        e.llm.tools = Some(receipt);
    } else {
        e.llm.connection = Some(receipt);
    }
    // A successful probe only schedules a CAS save. Conflicts and lifetime
    // retirement can still veto that save before the next rendered frame.
    e.llm.pending = if value["ok"] == true && action == Action::ConnectSave {
        Some((Action::SaveOnly, Step::Ready))
    } else {
        None
    };
}
pub(super) fn discovered(e: &mut Editor, result: &Value) {
    if !matches!(e.llm.pending, Some((Action::Discover, Step::Models))) {
        return;
    }
    e.llm.stop();
    if result["ok"] == true {
        e.llm.models = result["models"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect();
        e.llm.models.sort();
        e.llm.models.dedup();
        e.llm.message = Some(if e.llm.models.is_empty() {
            "조회된 모델이 없습니다. 모델 이름을 직접 입력할 수 있습니다.".into()
        } else {
            format!("모델 {}개를 조회했습니다.", e.llm.models.len())
        });
    } else {
        e.llm.message = Some(format!(
            "모델 목록을 가져오지 못했습니다. 직접 입력할 수 있습니다. {}",
            result["error"].as_str().unwrap_or("")
        ));
    }
}
fn field(
    ui: &mut Ui,
    e: &mut Editor,
    key: &str,
    allowed: &BTreeSet<String>,
    out: &mut Vec<FormSubmission>,
    requests: &mut Vec<(String, Value)>,
) {
    let mut state = widgets::WidgetState {
        token: &e.token,
        collection: &e.collection,
        selected: e.selected.as_deref(),
        references: &e.references,
        secrets: &mut e.secrets,
        pending_secrets: &mut e.pending_secrets,
        pending_reads: &mut e.pending_reads,
        submissions: out,
        requests,
        can_secret: allowed.contains("native.secret.set"),
        invalid_secret: false,
        shared_only: false,
    };
    let def = schema::resolve(&schema::method("ui.saveLLMProfile")["properties"]["p"]);
    let group = json!({"type":"object","properties":{key:def["properties"][key]},"required":def["required"]});
    widgets::field(
        ui,
        "",
        &mut e.params["p"],
        &group,
        &["p".into()],
        &mut state,
        2,
    );
}
fn receipt(ui: &mut Ui, label: &str, r: &Option<Receipt>, params: &Value) {
    if let Some(r) = r.as_ref().filter(|r| r.params == *params) {
        if r.result["ok"] == true {
            ui.label(format!("{label} 확인됨 · 이번 앱 실행에서 확인"));
        } else {
            ui.colored_label(ui.visuals().error_fg_color, format!("{label} 확인 실패"));
            let detail = r.result["error"]
                .as_str()
                .unwrap_or("응답을 확인하지 못했습니다.");
            let advice = if detail.contains("401") {
                "API 키가 유효한지 확인하세요."
            } else if detail.contains("403") {
                "이 모델의 사용 권한을 확인하세요."
            } else if detail.contains("404") {
                "API 주소와 모델 이름을 확인하세요."
            } else if label == "도구 호출" {
                "이 모델의 도구 호출 지원과 API 형식을 확인하세요."
            } else {
                "주소·네트워크·모델 설정을 확인하세요."
            };
            ui.label(advice);
            ui.collapsing("오류 상세", |ui| {
                ui.label(detail);
            });
        }
        ui.weak(format!("마지막 확인: {}", r.at));
        if let Some(ms) = r.result["latency_ms"].as_u64() {
            ui.weak(format!("응답 시간: {ms} ms"));
        }
    } else {
        ui.weak(format!("{label} 미확인"));
    }
}
pub(super) fn show(
    ui: &mut Ui,
    e: &mut Editor,
    s: &Snapshot,
    allowed: &BTreeSet<String>,
    read_only: bool,
    requests: &mut Vec<(String, Value)>,
    tail: &mut dyn FnMut(&mut Ui),
) -> Vec<FormSubmission> {
    let mut out = Vec::new();
    if read_only {
        e.llm.stop();
    } else {
        advance(e, allowed, &mut out, requests);
    }
    let ready = !read_only
        && !e.conflict
        && !e.busy
        && e.llm.pending.is_none()
        && e.pending_secrets.is_empty()
        && e.pending_reads.is_empty();
    let mut clicked = None;
    let mut cancelled = false;
    // Size the footer from its real wrapped controls, not a fixed pixel budget.
    // Queue intent here, then read the edited inputs after drawing the body.
    egui::TopBottomPanel::bottom(ui.make_persistent_id("llm-setup-actions"))
        .frame(crate::theme::toolbar_frame(ui.style()))
        .show_inside(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled_ui(
                        ready
                            && allowed.contains("ui.testLLM")
                            && allowed.contains("ui.saveLLMProfile"),
                        |ui| crate::theme::primary_button(ui, "저장하고 연결 확인"),
                    )
                    .inner
                    .clicked()
                {
                    clicked = Some(Action::ConnectSave);
                }
                if ui
                    .add_enabled_ui(ready && allowed.contains("ui.saveLLMProfile"), |ui| {
                        crate::theme::secondary_button(ui, "설정만 저장")
                    })
                    .inner
                    .clicked()
                {
                    clicked = Some(Action::SaveOnly);
                }
                if e.busy || e.llm.pending.is_some() {
                    ui.spinner();
                    ui.label(match e.llm.pending.map(|(_, step)| step) {
                        Some(Step::Secret) => "키 보관 중…",
                        Some(Step::Models) => "모델 조회 중…",
                        Some(Step::Save) => "설정 저장 중…",
                        _ => "연결 확인 중…",
                    });
                    if e.llm.pending.is_some_and(|(_, step)| step != Step::Save)
                        && crate::theme::secondary_button(ui, "연속 작업 취소").clicked()
                    {
                        cancelled = true;
                    }
                }
            });
            // Keep the outcome beside the pinned actions in short windows. A
            // receipt only describes the exact draft that was actually probed.
            if let Some(error) = &e.error {
                ui.add(
                    egui::Label::new(egui::RichText::new(error).color(ui.visuals().error_fg_color))
                        .truncate(),
                )
                .on_hover_text(error);
            } else if !e.busy
                && e.llm.pending.is_none()
                && e.pending_secrets.is_empty()
                && !e.secrets.get(&key_id()).is_some_and(|key| !key.is_empty())
            {
                let latest = [
                    ("응답", false, &e.llm.connection),
                    ("도구 호출", true, &e.llm.tools),
                ]
                .into_iter()
                .filter_map(|(label, tools, receipt)| {
                    receipt
                        .as_ref()
                        .filter(|r| r.params == probe(e, tools))
                        .map(|r| (label, r))
                })
                .max_by(|(_, a), (_, b)| a.at.cmp(&b.at));
                if let Some((label, r)) = latest {
                    if r.result["ok"] == true {
                        ui.label(format!("{label} 확인 성공"));
                    } else {
                        ui.colored_label(
                            ui.visuals().error_fg_color,
                            format!("{label} 확인 실패 · 본문의 오류 상세를 확인하세요."),
                        );
                    }
                }
            }
        });
    egui::ScrollArea::vertical()
        .id_salt((&e.token, "model-setup-body"))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.heading(if e.selected.is_some() {
                "AI 모델 연결"
            } else {
                "새 AI 모델 연결"
            });
            ui.weak("모든 프로젝트에서 공통으로 사용합니다.");
            if let Some(current) = s
                .records("llm_profiles")
                .into_iter()
                .find(|r| r.data["is_default"] == true)
            {
                ui.label(format!(
                    "현재 기본 모델: {} · {}",
                    current.data["name"].as_str().unwrap_or(""),
                    current.data["model"].as_str().unwrap_or("")
                ));
            }
            if !s
                .records("llm_profiles")
                .iter()
                .any(|r| r.data["is_default"] == true)
            {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    if read_only {
                        "기본 모델이 없습니다. 읽기 전용 공간에서는 연결 설정을 변경할 수 없습니다."
                    } else {
                        "기본 모델이 지정되지 않았습니다. ‘기본 모델로 사용’을 선택해 저장하세요."
                    },
                );
            }
            if let Some(error) = &e.error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
            if e.conflict {
                ui.label("저장 데이터가 변경되었습니다. 편집 내용은 유지됩니다.");
            }
            ui.add_enabled_ui(ready, |ui| {
                crate::theme::group(ui, "연결 설정", |ui| {
                    crate::theme::field_row(ui, "서비스", |ui| {
                        let before = e.llm.provider;
                        egui::ComboBox::from_id_salt((&e.token, "provider"))
                            .selected_text(
                                [
                                    "Anthropic (Claude)",
                                    "OpenAI",
                                    "사용자 지정 / 호환 API",
                                    "서비스 선택",
                                ][e.llm.provider],
                            )
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                for (i, name) in
                                    ["Anthropic (Claude)", "OpenAI", "사용자 지정 / 호환 API"]
                                        .iter()
                                        .enumerate()
                                {
                                    ui.selectable_value(&mut e.llm.provider, i, *name);
                                }
                            });
                        if before != e.llm.provider && e.llm.provider == 2 && before == 3 {
                            e.params["p"]["format"] = json!("openai");
                        }
                        if before != e.llm.provider && e.llm.provider != 2 {
                            e.params["p"]["format"] = json!(if e.llm.provider == 0 {
                                "anthropic"
                            } else {
                                "openai"
                            });
                            e.params["p"]["base_url"] = json!("");
                            e.llm.models.clear();
                        }
                    });
                    crate::theme::field_row(ui, "API 키", |ui| {
                        let hint = if e.params["p"]["api_key"]["secret_ref"].is_string() {
                            "키 저장됨 · 변경할 때만 입력"
                        } else {
                            "API 키 붙여넣기"
                        };
                        ui.add(
                            crate::theme::line_edit(ui, e.secrets.entry(key_id()).or_default())
                                .password(true)
                                .hint_text(hint)
                                .desired_width(f32::INFINITY),
                        );
                        if e.params["p"]["api_key"]["secret_ref"].is_string() {
                            let hint = e.params["p"]["api_key"]["hint"]
                                .as_str()
                                .unwrap_or("configured");
                            ui.weak(if hint == "configured" {
                                "API 키 등록됨".into()
                            } else {
                                format!("저장됨: {hint}")
                            });
                        }
                    });
                    crate::theme::field_row(ui, "모델", |ui| {
                        let mut model = e.params["p"]["model"].as_str().unwrap_or("").to_owned();
                        // Reserve exactly the lookup button, the gap before it and
                        // the input's own side margins. A fixed 100px was too
                        // little at the form's text size: the button dropped to
                        // a second line and the input ended short of the others.
                        let lookup = egui::WidgetText::from("모델 조회")
                            .into_galley(
                                ui,
                                Some(egui::TextWrapMode::Extend),
                                f32::INFINITY,
                                egui::TextStyle::Button,
                            )
                            .size()
                            .x
                            + 2.0 * ui.spacing().button_padding.x;
                        let width = (ui.available_width()
                            - lookup
                            - ui.spacing().item_spacing.x
                            - 2.0 * crate::theme::LINE_EDIT_MARGIN_X)
                            .max(100.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add(
                                    crate::theme::line_edit(ui, &mut model)
                                        .hint_text("모델 이름 입력 또는 목록에서 선택")
                                        .desired_width(width),
                                )
                                .changed()
                            {
                                e.params["p"]["model"] = json!(model);
                            }
                            if ui.button("모델 조회").clicked() {
                                begin(e, Action::Discover, allowed, &mut out);
                            }
                        });
                        if !e.llm.models.is_empty() && e.llm.models_for == discovery(e) {
                            egui::ComboBox::from_id_salt((&e.token, "models"))
                                .selected_text("조회한 모델에서 선택")
                                .width(ui.available_width())
                                .show_ui(ui, |ui| {
                                    ui.add(
                                        crate::theme::line_edit(ui, &mut e.llm.search)
                                            .hint_text("모델 검색"),
                                    );
                                    for name in &e.llm.models {
                                        if name
                                            .to_lowercase()
                                            .contains(&e.llm.search.to_lowercase())
                                            && ui
                                                .selectable_label(
                                                    e.params["p"]["model"] == *name,
                                                    name,
                                                )
                                                .clicked()
                                        {
                                            e.params["p"]["model"] = json!(name);
                                        }
                                    }
                                });
                        }
                    });
                    if let Some(message) = &e.llm.message {
                        ui.weak(message);
                    }
                });
                egui::CollapsingHeader::new("사용자 지정 주소 · API 형식")
                    .default_open(e.llm.provider == 2)
                    .id_salt((&e.token, "address"))
                    .show(ui, |ui| {
                        ui.weak(if e.llm.provider == 2 {
                            "사용자 지정 API에서 제공한 주소와 API 형식을 입력하세요."
                        } else {
                            "주소를 비워 두면 공급자의 기본 주소를 사용합니다."
                        });
                        field(ui, e, "base_url", allowed, &mut out, requests);
                        field(ui, e, "format", allowed, &mut out, requests);
                    });
                ui.collapsing("연결 이름 (선택)", |ui| {
                    ui.weak("비워 두면 서비스와 모델 이름으로 표시합니다.");
                    field(ui, e, "name", allowed, &mut out, requests);
                });
                ui.collapsing("고급 설정", |ui| {
                    let props =
                schema::resolve(&schema::method(&e.operation)["properties"]["p"])["properties"]
                    .as_object()
                    .unwrap()
                    .clone();
                    for (title, keys) in [
                        (
                            "응답",
                            vec![
                                "max_tokens",
                                "context_window_k",
                                "streaming",
                                "max_tokens_field",
                            ],
                        ),
                        (
                            "추론",
                            if e.params["p"]["format"] == "anthropic" {
                                vec!["thinking_type"]
                            } else {
                                vec!["reasoning_effort"]
                            },
                        ),
                        ("연결", vec!["proxy", "session_header_key"]),
                        (
                            "재시도 · 요청 한도",
                            vec!["retry", "rate_per_second", "rate_per_minute"],
                        ),
                        ("모델 풀", vec!["priority", "pool_exclude"]),
                    ] {
                        ui.collapsing(title, |ui| {
                            for key in keys {
                                if props.contains_key(key) {
                                    field(ui, e, key, allowed, &mut out, requests);
                                }
                            }
                        });
                    }
                    if e.selected.is_some() {
                        ui.collapsing("저장된 설정 작업", |ui| {
                            if let Some(saved) = e
                                .selected
                                .as_deref()
                                .and_then(|id| s.get("llm_profiles", id))
                            {
                                if ui
                                    .add_enabled(
                                        e.can_test_saved_profile(s, allowed, read_only),
                                        egui::Button::new("저장된 모델 연결 시험"),
                                    )
                                    .clicked()
                                {
                                    e.llm.legacy_test = true;
                                    e.submit(
                                        "ui.testLLM",
                                        saved_model_test_params(saved),
                                        allowed,
                                        &mut out,
                                    );
                                }
                                if ui
                                    .add_enabled(
                                        e.can_activate_saved_profile(s, allowed),
                                        egui::Button::new("기본 모델로 설정"),
                                    )
                                    .clicked()
                                {
                                    e.activate_saved_profile(s, allowed, &mut out);
                                }
                                if let Some(result) = e
                                    .projections
                                    .get("ui.testLLM")
                                    .filter(|_| e.llm.legacy_test)
                                {
                                    ui.label(if result["ok"] == true {
                                        "연결 시험 성공"
                                    } else {
                                        "연결 시험 실패"
                                    });
                                }
                            }
                        });
                    }
                });
                let is_default = e
                    .selected
                    .as_deref()
                    .and_then(|id| s.get("llm_profiles", id))
                    .is_some_and(|r| r.data["is_default"] == true);
                ui.add_enabled(
                    !is_default,
                    crate::theme::checkbox(&mut e.llm.make_default, "기본 모델로 사용"),
                );
            });
            // A newly typed key has not been checked even while the last SecretRef is
            // still in the draft; do not show a prior connection as verified.
            let key_changed = e.secrets.get(&key_id()).is_some_and(|s| !s.is_empty())
                || !e.pending_secrets.is_empty();
            receipt(
                ui,
                "응답",
                &e.llm.connection,
                &if key_changed {
                    Value::Null
                } else {
                    probe(e, false)
                },
            );
            receipt(
                ui,
                "도구 호출",
                &e.llm.tools,
                &if key_changed {
                    Value::Null
                } else {
                    probe(e, true)
                },
            );
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        ready && allowed.contains("ui.testLLM"),
                        egui::Button::new("분석 기능 확인"),
                    )
                    .clicked()
                {
                    begin(e, Action::Tools, allowed, &mut out);
                }
                ui.weak("도구 호출 응답만 검사하며 사이트나 외부 도구를 실행하지 않습니다.");
            });
            if ui.button("저장 데이터 다시 불러오기").clicked()
                && !e.busy
                && e.llm.pending.is_none()
            {
                e.llm.reload = true;
            }
            if e.selected.is_some() {
                ui.collapsing("연결 삭제", |ui| {
                    ui.add_enabled(
                        ready,
                        crate::theme::checkbox(
                            &mut e.delete_confirm,
                            "이 항목을 삭제하는 것을 확인합니다.",
                        ),
                    );
                    if ui
                        .add_enabled(ready && e.delete_confirm, egui::Button::new("삭제"))
                        .clicked()
                    {
                        e.submit(
                            "ui.deleteLLMProfile",
                            json!({"id":e.selected}),
                            allowed,
                            &mut out,
                        );
                    }
                });
            }
            ui.separator();
            tail(ui);
        });
    if cancelled {
        e.llm.stop();
        e.llm.message = Some(
            "저장하지 않았습니다. 진행 중인 확인 응답을 기다린 뒤 다시 입력할 수 있습니다.".into(),
        );
    }
    if let Some(action) = clicked {
        begin(e, action, allowed, &mut out);
    }
    if !read_only {
        advance(e, allowed, &mut out, requests);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Forms, String, Snapshot, BTreeSet<String>) {
        let snapshot = Snapshot {
            workspace_id: "workspace-fixture".into(),
            commit_seq: 0,
            collections: BTreeMap::new(),
        };
        let mut e = Editor::new("llm-owner".into(), "llm_profiles", None, &snapshot).unwrap();
        e.params["p"]["format"] = json!("anthropic");
        e.params["p"]["model"] = json!("draft-model");
        e.params["p"]["name"] = json!("Draft fixture");
        e.params["p"]["api_key"] =
            json!({"secret_ref":artex_core::new_id("secret"),"hint":"fixture"});
        e.llm.provider = 0;
        let mut forms = Forms::default();
        forms.active = Some("owner".into());
        forms.editors.insert("owner".into(), e);
        (
            forms,
            "owner".into(),
            snapshot,
            Forms::all_known_operations().into_iter().collect(),
        )
    }
    #[test]
    fn draft_probe_then_atomic_save_never_uses_saved_values_or_publishes_early() {
        let (mut f, key, _, allowed) = fixture();
        let mut out = vec![];
        let mut requests = vec![];
        let e = f.editors.get_mut(&key).unwrap();
        e.params["p"]["name"] = json!("");
        e.llm.names.insert("Anthropic · draft-model".into());
        begin(e, Action::ConnectSave, &allowed, &mut out);
        advance(e, &allowed, &mut out, &mut requests);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].operation, "ui.testLLM");
        assert_eq!(out[0].params["model"], "draft-model");
        assert!(out[0].params["api_key"]["secret_ref"].is_string());
        assert!(out[0].params.get("profile_id").is_none());
        out.clear();
        f.set_model_test_result_for("unrelated", &json!({"ok":true}));
        assert!(f.editors[&key].busy);
        f.set_model_test_result_for("llm-owner", &json!({"ok":true,"reply":"fixture"}));
        assert!(!f.editors[&key].busy);
        advance(
            f.editors.get_mut(&key).unwrap(),
            &allowed,
            &mut out,
            &mut requests,
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].operation, "ui.saveLLMProfile");
        assert_eq!(out[0].params["p"]["make_default"], true);
        assert_eq!(out[0].params["p"]["name"], "Anthropic · draft-model (2)");
        assert!(f.editors[&key].llm.saving());
    }
    #[test]
    fn failed_cancelled_or_conflicted_probe_cannot_save_or_activate() {
        for case in ["failure", "transport", "cancel", "conflict"] {
            let (mut f, key, mut s, allowed) = fixture();
            let mut out = vec![];
            let mut requests = vec![];
            let before = f.editors[&key].params.clone();
            let e = f.editors.get_mut(&key).unwrap();
            begin(e, Action::ConnectSave, &allowed, &mut out);
            advance(e, &allowed, &mut out, &mut requests);
            out.clear();
            if case == "cancel" {
                f.editors.get_mut(&key).unwrap().llm.stop();
            }
            if case == "transport" {
                f.set_model_test_error_for("llm-owner", "TIMEOUT", "fixture");
            } else {
                f.set_model_test_result_for("llm-owner", &json!({"ok":case!="failure"}));
            }
            if case == "conflict" {
                let id = artex_core::new_id("profile");
                let data = artex_core::default_data("llm_profiles").unwrap();
                s.collections
                    .entry("llm_profiles".into())
                    .or_default()
                    .insert(
                        id.clone(),
                        artex_core::Record {
                            header: artex_core::Header {
                                id,
                                collection: "llm_profiles".into(),
                                version: "1".into(),
                                commit_seq: "1".into(),
                                created_at: artex_core::now(),
                                updated_at: artex_core::now(),
                                legacy_key: Value::Null,
                            },
                            data,
                        },
                    );
                f.editors.get_mut(&key).unwrap().refresh_conflict(&s);
                assert!(f.editors[&key].conflict);
            }
            advance(
                f.editors.get_mut(&key).unwrap(),
                &allowed,
                &mut out,
                &mut requests,
            );
            assert!(out.is_empty(), "{case} must not save");
            assert_eq!(f.editors[&key].params, before);
            assert!(!f.editors[&key].busy);
        }
    }
    #[test]
    fn key_is_sealed_before_discovery_and_refresh_keeps_manual_fallback() {
        let (mut f, key, _, allowed) = fixture();
        let mut out = vec![];
        let mut requests = vec![];
        let e = f.editors.get_mut(&key).unwrap();
        e.params["p"]["api_key"] = Value::Null;
        e.secrets.insert(key_id(), "fixture-private-key".into());
        begin(e, Action::Discover, &allowed, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].operation, "native.secret.set");
        assert!(e.secrets[&key_id()].is_empty());
        let target = out[0].params["target"].to_string();
        let reference = json!({"secret_ref":artex_core::new_id("secret"),"hint":"fixture"});
        f.set_secret_reference(&target, reference.clone());
        out.clear();
        advance(
            f.editors.get_mut(&key).unwrap(),
            &allowed,
            &mut out,
            &mut requests,
        );
        assert!(out.is_empty());
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].0, "ui.fetchLLMModels");
        assert_eq!(requests[0].1["api_key"], reference);
        assert!(!requests[0].1.to_string().contains("fixture-private-key"));
        assert!(requests[0].1.get("model").is_none());
        f.set_projection_for(
            "llm-owner",
            "ui.fetchLLMModels",
            &json!({"ok":false,"error":"fixture unavailable"}),
        );
        assert!(!f.editors[&key].busy);
        assert!(f.editors[&key].llm.pending.is_none());
        assert_eq!(f.editors[&key].params["p"]["model"], "draft-model");
        begin(
            f.editors.get_mut(&key).unwrap(),
            Action::Discover,
            &allowed,
            &mut out,
        );
        advance(
            f.editors.get_mut(&key).unwrap(),
            &allowed,
            &mut out,
            &mut requests,
        );
        assert_eq!(requests.len(), 2);
    }
    #[test]
    fn deleted_save_result_is_handled_without_discarding_the_private_draft() {
        let (mut f, key, s, allowed) = fixture();
        let mut out = vec![];
        let mut requests = vec![];
        let e = f.editors.get_mut(&key).unwrap();
        begin(e, Action::SaveOnly, &allowed, &mut out);
        advance(e, &allowed, &mut out, &mut requests);
        assert!(f.editors[&key].llm.saving());
        let before = f.editors[&key].params.clone();
        let id = artex_core::new_id("profile");
        assert_eq!(
            f.acknowledge_model_saved_for("llm-owner", &json!({"id":id}), &s, 1),
            Some(None)
        );
        assert!(f.editors[&key].conflict);
        assert_eq!(f.editors[&key].params, before);
        assert!(!f.editors[&key].busy);
    }
    #[test]
    fn model_actions_stay_visible_in_a_short_window_while_the_body_scrolls() {
        let (mut forms, _, snapshot, _) = fixture();
        forms.set_allowed_operations(Forms::all_known_operations());
        let ctx = egui::Context::default();
        crate::app::configure(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(720.0, 520.0));
        let render = |forms: &mut Forms, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        forms.show(ui, "llm_profiles", &snapshot, None);
                    });
                },
            )
        };
        render(&mut forms, vec![]);
        let before = render(&mut forms, vec![]);
        let actions = |out: &egui::FullOutput| {
            ["저장하고 연결 확인", "설정만 저장"].map(|label| {
                out.shapes
                    .iter()
                    .find_map(|s| {
                        if let egui::epaint::Shape::Text(t) = &s.shape {
                            let rect = t.visual_bounding_rect();
                            (t.galley.text() == label
                                && s.clip_rect.contains_rect(rect)
                                && screen.contains_rect(rect))
                            .then_some(rect)
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| panic!("Pinned action missing: {label}"))
            })
        };
        let original = actions(&before);
        let pos = egui::pos2(400.0, 240.0);
        let after = render(
            &mut forms,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -900.0),
                    modifiers: Default::default(),
                },
            ],
        );
        for (first, last) in original.into_iter().zip(actions(&after)) {
            assert!(
                (first.center().y - last.center().y).abs() < 0.5,
                "Save actions must not scroll with the body"
            );
        }
        let key = forms.active.clone().expect("Real visible editor");
        forms.editors.get_mut(&key).unwrap().error = Some("fixture connection failure".into());
        // egui measures a newly added footer status before placing the next frame.
        render(&mut forms, vec![]);
        let failed = render(&mut forms, vec![]);
        assert!(failed.shapes.iter().any(|s| matches!(&s.shape,egui::epaint::Shape::Text(t) if t.galley.text()=="fixture connection failure" && s.clip_rect.contains_rect(t.visual_bounding_rect()) && screen.contains_rect(t.visual_bounding_rect()))),"Failed connection feedback must stay visible beside the save actions");
        actions(&failed);
    }
    #[test]
    fn offline_profile_can_be_saved_without_a_key_but_not_activated_or_probed() {
        for action in [
            Action::SaveOnly,
            Action::ConnectSave,
            Action::Discover,
            Action::Tools,
        ] {
            for make_default in [false, true] {
                let (mut f, key, _, allowed) = fixture();
                let e = f.editors.get_mut(&key).unwrap();
                e.params["p"]["api_key"] = Value::Null;
                e.llm.make_default = make_default;
                let mut out = vec![];
                let mut requests = vec![];
                begin(e, action, &allowed, &mut out);
                advance(e, &allowed, &mut out, &mut requests);
                if action == Action::SaveOnly && !make_default {
                    assert_eq!(out.len(), 1);
                    assert_eq!(out[0].operation, "ui.saveLLMProfile");
                    assert!(out[0].params["p"]["api_key"].is_null());
                    assert_eq!(out[0].params["p"]["make_default"], false);
                } else {
                    assert!(out.is_empty());
                    assert!(e.error.is_some());
                }
                assert!(requests.is_empty());
            }
        }
    }
}

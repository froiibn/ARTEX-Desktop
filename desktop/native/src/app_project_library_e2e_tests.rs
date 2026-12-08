//! Actual native library controls -> confirmed service switch -> SQLite/reopen.
use super::transport::{LocalProvider, Probe, Step, anthropic, factory};
use super::*;
use artex_core::project::Mutation;

fn model_configuration(mut value: Value) -> Value {
    // Shared configuration keeps IDs, bindings and secrets. A workspace's
    // projection timestamps are not the canonical app configuration identity.
    let fields = value.as_object_mut().unwrap();
    fields.remove("created_at");
    fields.remove("updated_at");
    value
}
fn named_project() -> Fixture {
    Fixture::configured_seeded(
        |_| ServiceConfig::default(),
        |path| {
            drop(artex_store::Store::create_project(path, "Existing service A").unwrap());
        },
    )
}
fn type_name(f: &mut Fixture, name: &str) {
    // Wait for the actual editor focus acknowledgement after menu retirement.
    f.until(|app|!app.project_name_focus);
    f.frame(vec![egui::Event::Text(name.into())]);
    assert_eq!(f.app.workspace_name, name);
}
fn create_conversation(f: &mut Fixture, title: &str) -> String {
    f.app.project_command(Mutation::CreateConversation {
        title: title.into(),
        agent_key: "auto".into(),
        profile_id: None,
        target_ids: vec![],
    });
    f.until(|app| app.pending.is_empty());
    f.app
        .handle
        .view()
        .unwrap()
        .generation
        .records("conversations")
        .into_iter()
        .find(|c| c.data["title"] == title)
        .unwrap()
        .header
        .id
        .clone()
}
#[test]
fn project_library_ux_empty_home_creates_by_name_and_current_selection_does_not_reopen() {
    let mut f = named_project();
    f.screen_size = egui::vec2(1100., 820.);
    f.app.close();
    f.until(|app| app.pending.is_empty() && app.handle.status().phase == ServicePhase::Closed);
    // Empty-library initial input; the old isolated project remains untouched.
    f.app.recent.clear();
    f.app.projects.clear();
    f.app.workspace_name.clear();
    f.app.project_name_focus = true;
    std::fs::remove_file(f.app.profile.join("recent-workspaces.json")).unwrap();
    let out = f.frame(vec![]);
    let text = visible_texts(&out, egui::Rect::EVERYTHING).join("\n");
    assert!(text.contains("아직 프로젝트가 없습니다."));
    assert!(
        !text.contains("폴더에서")
            && !text.contains("상위 폴더")
            && !text.contains(&f.app.profile.to_string_lossy().to_string())
    );
    f.app.create_managed_project();
    assert_eq!(f.app.error.as_ref().unwrap().code, "INVALID_PARAMS");
    assert!(f.app.pending.is_empty());
    f.app.error = None;
    type_name(&mut f, "첫 서비스 / sample");
    f.click_visible("프로젝트 만들기");
    f.until(|app| app.pending.is_empty() && app.handle.status().phase == ServicePhase::Ready);
    assert!(f.app.error.is_none(), "{:?}", f.app.error);
    let view = f.app.handle.view().unwrap();
    let path = view.workspace.root.clone();
    assert!(path.starts_with(std::fs::canonicalize(f.app.profile.join("projects")).unwrap()));
    assert!(
        path.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("project_")
    );
    let header: Value =
        serde_json::from_slice(&std::fs::read(path.join("project.json")).unwrap()).unwrap();
    assert_eq!(header["name"], "첫 서비스 / sample");
    assert_eq!(header["format_version"], 3);
    assert_eq!(
        crate::project_library::read_recent(&f.app.profile).unwrap(),
        vec![path.clone()]
    );
    assert_eq!(f.app.workspace_title(&view), "첫 서비스 / sample");
    let scene=f.frame(vec![]);
    let visible=visible_texts(&scene,egui::Rect::EVERYTHING).join("\n");
    assert!(!visible.contains(&path.file_name().unwrap().to_string_lossy().to_string()),
        "Generated storage directory must not appear as the project name: {visible}");
    let scope = view.workspace.scope.clone();
    let seq = view.generation.commit_seq;
    // An open project's overview keeps the section list (2026-12-08), so the
    // sidebar project list is reached through the library. Its row for the
    // open project must still return without reopening.
    // The row is the bare project name (its glyph was removed 2026-12-08) and
    // other widgets show that name too, so it is identified by its place:
    // inside the sidebar, under the "최근 프로젝트" caption.
    fn recent_row(out: &egui::FullOutput, name: &str) -> Option<egui::Pos2> {
        let texts = |label: &str| {
            out.shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text)
                        if text.galley.text() == label
                            && clipped.clip_rect.contains_rect(text.visual_bounding_rect()) =>
                    {
                        Some(text.visual_bounding_rect())
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let caption = texts("최근 프로젝트").into_iter().next()?;
        texts(name)
            .into_iter()
            .find(|row| row.right() < crate::theme::REFERENCE_SIDEBAR && row.top() > caption.bottom())
            .map(|row| row.center())
    }
    assert!(recent_row(&scene, "첫 서비스 / sample").is_none(),
        "The overview of an open project must keep the section list");
    assert!(Fixture::texts(&scene).iter().any(|s| s.trim() == Section::Targets.label()),
        "The overview of an open project must keep the section list");
    f.click_visible("⋯");
    f.click_visible("모든 프로젝트");
    assert!(f.app.project_home);
    let library = f.frame(vec![]);
    assert!(!Fixture::texts(&library).iter().any(|s| s.contains('▱')),
        "Recent-project rows must not carry the project glyph");
    let pos = recent_row(&library, "첫 서비스 / sample")
        .expect("The library sidebar must list the open project by its bare name");
    f.frame(vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        },
    ]);
    f.frame(vec![egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Default::default(),
    }]);
    assert_eq!(f.app.handle.scope().unwrap(), scope);
    assert!(!f.app.project_home);
    f.click_visible("⋯");
    f.click_visible("모든 프로젝트");
    assert!(f.app.project_home);
    assert!(f.app.incoming_workspace.is_none());
    f.click_visible("첫 서비스 / sample\n현재 열려 있는 프로젝트");
    assert!(!f.app.project_home);
    assert_eq!(f.app.handle.scope().unwrap(), scope);
    let after = f.app.handle.view().unwrap();
    assert_eq!(after.generation.commit_seq, seq);
    assert!(after.generation.records("agent_runs").is_empty());
    println!(
        "PROJECT_LIBRARY_ACCEPT actual_name_input=true app_owned_storage=true current_selection_no_reopen=true no_autorun=true"
    );
    f.path = path;
    f.shutdown();
}
#[test]
fn project_library_ux_switch_cancel_preserves_data_common_model_keys_and_readonly_reopen() {
    let model = LocalProvider::new(vec![
        Step::Reply(200, "application/json", anthropic("LIBRARY_MODEL_A", false)),
        Step::Reply(200, "application/json", anthropic("LIBRARY_MODEL_B", false)),
    ]);
    let secret = artex_core::new_id("secret");
    let key = secret.clone();
    let mut f = Fixture::configured_seeded(
        |profile| ServiceConfig {
            host_factory: Some(factory(
                profile,
                BTreeMap::from([(key, "library-synthetic-key".into())]),
                Probe::default(),
            )),
            wake_ui: None,
        },
        |path| {
            drop(artex_store::Store::create_project(path, "Existing service A").unwrap());
        },
    );
    f.screen_size = egui::vec2(1360., 900.);
    let original = f.path.clone();
    let profile = super::provider::profile(
        &mut f,
        "Retained shared model",
        "anthropic",
        &model.url,
        &secret,
        false,
    );
    f.setup("ui.activateLLMProfile", json!({"id":profile}));
    let category = f.setup(
        "ui.createTaskCategory",
        json!({"name":"LIBRARY_PRESERVED_DATA"}),
    )["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let a = create_conversation(&mut f, "Original conversation");
    f.type_composer_and_send(&a, "Check only the local model fixture A.");
    f.wait_conversation_terminal(&a, "completed");
    f.assert_main_visible(&a, "LIBRARY_MODEL_A");
    let scope = f.app.handle.scope().unwrap();
    let saved_model = model_configuration(
        f.app
            .handle
            .view()
            .unwrap()
            .generation
            .get("llm_profiles", &profile)
            .unwrap()
            .data
            .clone(),
    );
    f.click_visible("⋯");
    f.click_visible("새 프로젝트");
    assert!(f.app.project_home);
    type_name(&mut f, "Cancelled project");
    f.click_visible("프로젝트 만들기");
    let cancelled = f.app.incoming_workspace.as_ref().unwrap().path.clone();
    assert!(!cancelled.exists());
    f.click_visible("현재 공간 유지");
    assert!(!cancelled.exists());
    assert_eq!(f.app.handle.scope().unwrap(), scope);
    assert!(!f.app.project_home);
    f.click_visible("⋯");
    f.click_visible("새 프로젝트");
    type_name(&mut f, "Managed service B");
    f.click_visible("프로젝트 만들기");
    let destination = f.app.incoming_workspace.as_ref().unwrap().path.clone();
    assert!(!destination.exists());
    f.click_visible("저장 후 전환");
    assert!(f.app.pending.values().any(|p| matches!(p, Purpose::Close)));
    f.until(|app| {
        app.pending.is_empty()
            && app.handle.status().phase == ServicePhase::Ready
            && app
                .handle
                .scope()
                .is_some_and(|s| s.workspace_id != scope.workspace_id)
    });
    assert!(f.app.error.is_none(), "{:?}", f.app.error);
    let view = f.app.handle.view().unwrap();
    assert!(
        view.workspace
            .root
            .starts_with(std::fs::canonicalize(f.app.profile.join("projects")).unwrap())
    );
    assert!(view.generation.get("task_categories", &category).is_none());
    assert_eq!(
        model_configuration(
            view.generation
                .get("llm_profiles", &profile)
                .unwrap()
                .data
                .clone()
        ),
        saved_model
    );
    assert_eq!(f.app.projects.len(), 2);
    let b = create_conversation(&mut f, "Common model in B");
    f.type_composer_and_send(
        &b,
        "Check only the local model fixture B without reconfiguration.",
    );
    f.wait_conversation_terminal(&b, "completed");
    f.assert_main_visible(&b, "LIBRARY_MODEL_B");
    f.app.close();
    f.until(|app| app.pending.is_empty() && app.handle.status().phase == ServicePhase::Closed);
    // Reload persisted discovery inputs, rather than retaining widget rows.
    f.app.projects.clear();
    f.app.recent = crate::project_library::read_recent(&f.app.profile).unwrap();
    f.click_visible("목록 새로고침");
    assert_eq!(f.app.projects.len(), 2);
    f.click_visible("읽기 전용으로 열기");
    f.click_visible("Existing service A\n클릭하여 이어서 작업");
    f.until(|app| app.pending.is_empty() && app.handle.status().phase == ServicePhase::Ready);
    let view = f.app.handle.view().unwrap();
    assert!(view.workspace.read_only);
    assert_eq!(view.workspace.scope.workspace_id, scope.workspace_id);
    assert_eq!(
        view.generation
            .get("task_categories", &category)
            .unwrap()
            .data["name"],
        "LIBRARY_PRESERVED_DATA"
    );
    assert_eq!(
        model_configuration(
            view.generation
                .get("llm_profiles", &profile)
                .unwrap()
                .data
                .clone()
        ),
        saved_model
    );
    f.assert_main_visible(&a, "LIBRARY_MODEL_A");
    println!(
        "PROJECT_LIBRARY_ACCEPT actual_switch_close_before_open=true cancellation_creates_nothing=true project_data_isolated=true common_model_and_secret_preserved=true actual_model_calls=2 readonly_reopen=true"
    );
    f.path = original;
    f.shutdown();
    assert_eq!(model.finish().len(), 2);
}

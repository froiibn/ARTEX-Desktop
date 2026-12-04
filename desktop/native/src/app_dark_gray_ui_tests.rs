//! Real pointer navigation for the redesigned project overview and report.
//! The optional retained fixture is synthetic and never a production fallback.
use super::transport::{Probe, factory};
use super::*;

fn settled(f: &mut Fixture) {
    f.until(|app| app.pending.is_empty());
    assert!(f.app.error.is_none(), "{:?}", f.app.error);
}

#[test]
fn overview_routes_to_target_conversation_and_report_without_writes_on_paint() {
    let provider = super::transport::LocalProvider::new(vec![super::transport::Step::Reply(
        200,
        "application/json",
        super::transport::anthropic(
            "이 화면은 격리된 UI 검증입니다. 공개 페이지·HTTPS·보안 헤더를 확인할 범위를 정리하고, 실제 분석 요청 전에 대상과 권한을 확인하세요.",
            false,
        ),
    )]);
    let secret = artex_core::new_id("secret");
    let mut f = Fixture::configured_seeded(
        |profile| ServiceConfig {
            host_factory: Some(factory(
                profile,
                BTreeMap::from([(secret.clone(), "local-review-only".into())]),
                Probe::default(),
            )),
            wake_ui: None,
        },
        |path| {
            drop(artex_store::Store::create_project(path, "UI 검증 프로젝트").unwrap());
        },
    );
    let model = super::provider::profile(
        &mut f,
        "검증용 로컬 모델",
        "anthropic",
        &provider.url,
        &secret,
        false,
    );
    f.setup("ui.activateLLMProfile", json!({"id":model}));
    f.screen_size = egui::vec2(1600.0, 1000.0);
    select(&mut f, Section::Targets, None);
    f.app.project.draft_target("example.com", "예시 도메인");
    f.click_visible("대상 추가");
    settled(&mut f);
    let target = f
        .app
        .handle
        .view()
        .unwrap()
        .generation
        .records("analysis_targets")[0]
        .header
        .id
        .clone();

    select(&mut f, Section::Overview, None);
    let before = f
        .app
        .handle
        .view()
        .unwrap()
        .generation
        .snapshot
        .commit_seq
        .clone();
    for size in [egui::vec2(900.0, 700.0), egui::vec2(1600.0, 1000.0)] {
        f.screen_size = size;
        f.frame(vec![
            egui::Event::PointerMoved(egui::pos2(size.x - 120.0, 200.0)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, 10000.0),
                modifiers: Default::default(),
            },
        ]);
        f.frame(vec![]);
        let out = f.frame(vec![]);
        let text =
            visible_texts(&out, egui::Rect::from_min_size(egui::Pos2::ZERO, size)).join("\n");
        assert!(text.contains("UI 검증 프로젝트"), "{size:?}: {text}");
        assert!(text.contains("분석 대상"), "{size:?}: {text}");
        let checkboxes=out.shapes.iter().filter_map(|shape|match &shape.shape {
            egui::Shape::Rect(rect) if (rect.stroke.width-1.25).abs()<0.01 && (rect.rect.width()-f.ctx.style().spacing.icon_width).abs()<0.01 => Some((rect.rect,shape.clip_rect)),_=>None,
        }).collect::<Vec<_>>();
        assert!(!checkboxes.is_empty(),"Overview must visibly paint selection boxes");
        assert!(checkboxes.iter().all(|(rect,clip)|clip.contains_rect(*rect)),"Idle checkbox outline must fit its table cell at {size:?}: {checkboxes:?}");

        if size.x >= 1600.0 {
            assert!(text.contains("최근 대화"), "{text}");
            let painted=|label:&str|out.shapes.iter().find_map(|shape|match &shape.shape {
                egui::Shape::Text(t) if t.galley.text()==label=>Some(t.visual_bounding_rect()),_=>None,
            }).unwrap();
            assert!(painted("상태").left()>painted("대상").right()+100.0,"Table columns must reserve their widths");
            assert!(painted("⚙  공통 설정").top()>size.y-150.0,"Common settings must remain at the sidebar foot");
        } else {
            // On a small window the two panels stack. Verify the lower action
            // is reachable by real scrolling rather than requiring both above fold.
            f.click_visible("＋ 새 대화");
            assert_eq!(f.app.section, Section::Chat);
            select(&mut f, Section::Overview, None);
        }
        assert_eq!(
            f.app.handle.view().unwrap().generation.snapshot.commit_seq,
            before
        );
        f.frame(vec![
            egui::Event::PointerMoved(egui::pos2(size.x - 120.0, 200.0)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, 10000.0),
                modifiers: Default::default(),
            },
        ]);
        f.frame(vec![]);
        f.click_visible("example.com");
        assert_eq!(f.app.section, Section::Targets);
        assert_eq!(
            f.app.selected[&Section::Targets].as_deref(),
            Some(target.as_str())
        );
        select(&mut f, Section::Overview, None);
    }
    f.click_visible("＋ 새 대화");
    assert_eq!(f.app.section, Section::Chat);
    f.app.panes.title = "공개 페이지 보안 점검".into();
    f.click_visible("대화 만들기");
    settled(&mut f);
    let conversation = f.app.selected[&Section::Chat].clone().unwrap();
    // The OS capture visits every Section before returning to Chat. Check
    // that same lifecycle, including real default/minimum viewport sizes.
    for size in [egui::vec2(1440.0,900.0),egui::vec2(900.0,620.0),egui::vec2(1600.0,1000.0)] {
        f.screen_size=size;
        for section in Section::ALL {f.app.section=section;f.frame(vec![]);}
        select(&mut f,Section::Chat,Some(&conversation));f.frame(vec![]);
        let out=f.frame(vec![]);
        let footer=out.shapes.iter().find_map(|shape|match &shape.shape {
            egui::Shape::Text(t) if t.galley.text()=="⚙  공통 설정"=>Some((t.visual_bounding_rect(),shape.clip_rect)),_=>None,
        }).unwrap();
        assert!(footer.1.contains_rect(footer.0)&&footer.0.top()>size.y-150.0,"Chat must keep common settings visible after all screens at {size:?}: {footer:?}");
    }
    f.type_composer_and_send(
        &conversation,
        "공개 페이지와 보안 헤더를 가볍게 점검하려고 합니다. 검사 범위를 먼저 정리해 주세요.",
    );
    f.until(|app| {
        app.handle
            .view()
            .unwrap()
            .generation
            .records("agent_runs")
            .iter()
            .any(|r| r.data["state"] == "completed")
            && app.pending.is_empty()
    });
    f.assert_main_visible(&conversation, "이 화면은 격리된 UI 검증입니다.");
    // Populate the comparison screen through the same real widgets as users.
    for (address, name) in [("api.example.com", "API 예시"), ("192.0.2.10", "테스트 IP")] {
        select(&mut f, Section::Targets, None);
        f.app.project.draft_target(address, name);
        f.click_visible("대상 추가");
        settled(&mut f);
    }
    for title in ["API 인증 흐름 확인", "분석 범위 정리"] {
        select(&mut f, Section::Chat, None);
        f.app.panes.title = title.into();
        f.click_visible("대화 만들기");
        settled(&mut f);
    }
    select(&mut f, Section::Overview, None);
    f.click_visible("공개 페이지 보안 점검");
    assert_eq!(
        f.app.selected[&Section::Chat].as_deref(),
        Some(conversation.as_str())
    );

    select(&mut f, Section::Targets, Some(&target));
    f.click_visible("⋯");
    let menu=f.frame(vec![]);
    assert!(!Fixture::texts(&menu).iter().any(|s|s=="상세"),"Target main content must not advertise a suppressed inspector");
    assert!(Fixture::texts(&menu).iter().any(|s|s=="추가 관리"),"Retained management actions must remain reachable");
    f.click_visible("⋯");
    f.click_visible("종합 보고서");
    f.click_visible("보고서 관리");
    f.click_visible("현재 저장 결과로 보고서 발행");
    f.until(|app| {
        app.pending.is_empty()
            && app
                .handle
                .view()
                .unwrap()
                .generation
                .records("target_reports")
                .iter()
                .any(|r| r.data["state"] == "published")
    });
    f.click_visible("보고서 관리"); // close the publication popup
    let out = f.frame(vec![]);
    let text = Fixture::texts(&out).join("\n");
    assert!(text.contains("보고서 목차"), "{text}");
    f.click_visible("미검증 범위");
    let report = f
        .app
        .handle
        .view()
        .unwrap()
        .generation
        .records("target_reports")[0]
        .clone();
    let export = f._dir.path().join("gray-ui-report.md");
    TEST_EXPORT_DESTINATIONS.with(|q| q.borrow_mut().push_back(Some(export.clone())));
    f.click_visible("Markdown 내보내기");
    settled(&mut f);
    assert_eq!(
        std::fs::read_to_string(export).unwrap(),
        report.data["markdown"]["text"].as_str().unwrap()
    );
    f.reopen_same_workspace();
    assert_eq!(
        f.app
            .handle
            .view()
            .unwrap()
            .generation
            .get("target_reports", &report.header.id)
            .unwrap()
            .data,
        report.data
    );
    assert!(
        f.app
            .handle
            .view()
            .unwrap()
            .generation
            .records("agent_runs")
            .iter()
            .all(|r| r.data["state"] == "completed")
    );
    f.app.close();
    f.until(|app| app.pending.is_empty() && app.handle.status().phase == ServicePhase::Closed);
    // Allows a reviewer to open the SAME real SQLite project in a native
    // window. Explicit opt-in, new absolute destination, no user profile/key.
    if let Some(root) = std::env::var_os("ARTEX_UI_REVIEW_FIXTURE") {
        let root = PathBuf::from(root);
        assert!(root.is_absolute() && !root.exists());
        fn copy_fixture(from: &std::path::Path, to: &std::path::Path) {
            std::fs::create_dir(to).unwrap();
            for entry in std::fs::read_dir(from).unwrap() {
                let entry = entry.unwrap();
                assert!(!entry.file_type().unwrap().is_symlink());
                let target = to.join(entry.file_name());
                if entry.file_type().unwrap().is_dir() {
                    copy_fixture(&entry.path(), &target);
                } else {
                    std::fs::copy(entry.path(), target).unwrap();
                }
            }
        }
        copy_fixture(&f.path, &root);
    }
    f.shutdown();
}

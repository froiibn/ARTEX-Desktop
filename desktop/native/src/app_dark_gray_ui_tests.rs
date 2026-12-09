//! Real pointer navigation for the redesigned project overview and report.
//! The optional retained fixture is synthetic and never a production fallback.
use super::transport::{Probe, factory};
use super::*;

#[test]
fn chat_revision_reference_list_paints_to_main_pane_without_an_unpainted_gap() {
    println!("CHAT_BOUNDARY opening isolated project");
    let mut f = Fixture::configured_seeded(
        |_| ServiceConfig::default(),
        |path| {
            drop(artex_store::Store::create_project(path, "Chat boundary fixture").unwrap());
        },
    );
    println!("CHAT_BOUNDARY isolated project ready");
    for address in [
        "first-long-approved-security-target.example.com",
        "second-long-approved-security-target.example.com",
        "third-long-approved-security-target.example.com",
    ] {
        f.app
            .project_command(artex_core::project::Mutation::AddTarget {
                address: address.into(),
                name: address.into(),
            });
        f.until(|app| app.pending.is_empty());
    }
    let targets = f
        .app
        .handle
        .view()
        .unwrap()
        .generation
        .records("analysis_targets")
        .iter()
        .map(|r| r.header.id.clone())
        .collect();
    f.app
        .project_command(artex_core::project::Mutation::CreateConversation {
            title: "CHAT_BOUNDARY_FIXTURE".into(),
            agent_key: "auto".into(),
            profile_id: None,
            target_ids: targets,
        });
    f.until(|app| app.pending.is_empty());
    let id = f
        .app
        .handle
        .view()
        .unwrap()
        .generation
        .records("conversations")[0]
        .header
        .id
        .clone();
    select(&mut f, Section::Chat, Some(&id));
    f.app.drawer.open = false;
    for width in [1200.0, 1440.0, 1920.0] {
        f.screen_size = egui::vec2(width, 900.0);
        for _ in 0..5 {
            let out = f.frame(vec![]);
            let panel = egui::containers::panel::PanelState::load(
                &f.ctx,
                egui::Id::new("reference_section_objects"),
            )
            .unwrap()
            .rect;
            let painted = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Rect(r)
                        if r.fill == crate::theme::palette(true).panel
                            && r.rect.height() > 400.0
                            && (r.rect.left() - panel.left()).abs() < 1.0 =>
                    {
                        Some(r.rect)
                    }
                    _ => None,
                })
                .max_by(|a, b| a.left().total_cmp(&b.left()))
                .expect("Actual list panel must paint");
            assert!(
                (painted.right() - panel.right()).abs() < 1.0,
                "List reserved more space than it painted at {width}: painted={painted:?}, reserved={panel:?}"
            );
            assert!(
                panel.width() <= 340.5,
                "List escaped its configured width: {panel:?}"
            );
        }
    }
    f.shutdown();
}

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
    // Exercise real editor focus and keyboard events through typed project
    // Prepare, the local provider, SQLite history and subsequent report/reopen.
    let out = f.frame(vec![]);
    let pos = out
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t)
                if t.galley.text().starts_with("메시지를 입력하세요.")
                    && s.clip_rect.contains_rect(t.visual_bounding_rect()) =>
            {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
        .unwrap();
    f.frame(vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        },
    ]);
    f.frame(vec![
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        },
        egui::Event::Text("공개 페이지와 보안 헤더를 가볍게 점검하려고 합니다.".into()),
    ]);
    let enter = |pressed, shift| egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers {
            shift,
            ..Default::default()
        },
    };
    f.frame(vec![enter(true, true)]);
    assert!(
        !f.app.pending.values().any(|p|matches!(p,Purpose::ProjectPrepare{action:artex_core::project::Mutation::SendMessage{..},..})),
        "Shift+Enter must not prepare a model request"
    );
    f.frame(vec![
        enter(false, false),
        egui::Event::Text("검사 범위를 먼저 정리해 주세요.".into()),
    ]);
    let message =
        "공개 페이지와 보안 헤더를 가볍게 점검하려고 합니다.\n검사 범위를 먼저 정리해 주세요.";
    assert_eq!(f.app.panes.draft_message, message);
    f.frame(vec![enter(true, false)]);
    let (action, pinned, scope) = f
        .app
        .pending
        .values()
        .find_map(|p| match p {
            Purpose::ProjectPrepare {
                action,
                pinned,
                scope,
                ..
            } => Some((action, pinned, scope)),
            _ => None,
        })
        .expect("Enter must submit the existing project Prepare");
    assert_eq!(&pinned.workspace.scope, scope);
    assert!(
        matches!(action,artex_core::project::Mutation::SendMessage{conversation_id,message:sent,..}if conversation_id==&conversation&&sent==message)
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
    assert_eq!(
        provider.requests().len(),
        1,
        "Only Enter sends; Shift+Enter must stay local"
    );
    let saved_user=f.app.handle.view().unwrap().generation.records("conversation_activities")
        .into_iter().find(|r|r.data["conversation_id"]==conversation&&r.data["kind"]=="user")
        .expect("Actual durable user message").clone();
    // The storage contract wraps the display text and expanded references in
    // JSON inside a Body; verify the exact multiline text within that envelope.
    let user_body:Value=serde_json::from_str(saved_user.data["detail"]["text"].as_str().unwrap()).unwrap();
    assert_eq!(user_body["display_text"],message);
    assert_eq!(user_body["text"],message);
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
    assert_eq!(f.app.handle.view().unwrap().generation.get("conversation_activities",&saved_user.header.id),Some(&saved_user));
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

/// The two side-by-side overview cards used to grow with their own row counts,
/// so a project with several targets or conversations left one card longer
/// than the other. Both must end on one line, show only the recent rows until
/// "더보기" is clicked, and stay balanced while one of them is expanded.
#[test]
fn overview_cards_share_one_height_and_reveal_older_rows_on_request() {
    let mut f = Fixture::configured_seeded(
        |_| ServiceConfig::default(),
        |path| {
            drop(artex_store::Store::create_project(path, "Overview balance fixture").unwrap());
        },
    );
    for n in 1..=8 {
        let address = format!("target-{n}.example.com");
        f.app
            .project_command(artex_core::project::Mutation::AddTarget {
                address: address.clone(),
                name: address,
            });
        f.until(|app| app.pending.is_empty());
        // `updated_at` has millisecond resolution; keep the creation order
        // distinguishable so "older" is well defined for the assertions.
        std::thread::sleep(Duration::from_millis(5));
    }
    for n in 1..=12 {
        f.app
            .project_command(artex_core::project::Mutation::CreateConversation {
                title: format!("대화 {n:02}"),
                agent_key: "auto".into(),
                profile_id: None,
                target_ids: vec![],
            });
        f.until(|app| app.pending.is_empty());
    }
    assert!(f.app.error.is_none(), "{:?}", f.app.error);
    f.app.drawer.open = false;
    // Tall enough that every row of an expanded card is painted.
    f.screen_size = egui::vec2(1600.0, 1600.0);
    select(&mut f, Section::Overview, None);
    let before = f.app.handle.view().unwrap().generation.snapshot.commit_seq.clone();

    // The cards are the only rounded surface frames of at least the card
    // floor height; conversation rows and the run panel are shorter.
    fn cards(out: &egui::FullOutput) -> Vec<egui::Rect> {
        let mut rects = out
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(r)
                    if r.fill == crate::theme::palette(true).surface
                        && r.corner_radius == egui::CornerRadius::same(10)
                        && r.rect.height() >= 300.0 =>
                {
                    Some(r.rect)
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        rects.sort_by(|a, b| a.left().total_cmp(&b.left()));
        rects
    }
    // The run panel is the full-width rounded surface under the two cards.
    fn run_panel(out: &egui::FullOutput, below: f32) -> egui::Rect {
        out.shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(r)
                    if r.fill == crate::theme::palette(true).surface
                        && r.corner_radius == egui::CornerRadius::same(10)
                        && r.rect.top() > below =>
                {
                    Some(r.rect)
                }
                _ => None,
            })
            .min_by(|a, b| a.top().total_cmp(&b.top()))
            .expect("The run panel must be painted under the cards")
    }
    // The shared height applies one frame after a card changes, so settle
    // before measuring.
    fn balanced(f: &mut Fixture, step: &str) -> (egui::FullOutput, f32) {
        f.frame(vec![]);
        f.frame(vec![]);
        let out = f.frame(vec![]);
        let rects = cards(&out);
        assert_eq!(rects.len(), 2, "{step}: {rects:?}");
        assert!(rects[0].right() < rects[1].left(), "{step}: cards must sit side by side: {rects:?}");
        assert!(
            (rects[0].top() - rects[1].top()).abs() < 0.5
                && (rects[0].bottom() - rects[1].bottom()).abs() < 0.5,
            "{step}: overview cards must share one height: {rects:?}"
        );
        // One size, and one distance between all three panels: the cards
        // used to be 62/38 wide and closer to each other than to the run
        // panel below them.
        assert!(
            (rects[0].width() - rects[1].width()).abs() < 0.5,
            "{step}: overview cards must share one width: {rects:?}"
        );
        let below = run_panel(&out, rects[0].bottom());
        let (between, under) = (rects[1].left() - rects[0].right(), below.top() - rects[0].bottom());
        assert!(
            (between - under).abs() < 0.5,
            "{step}: gap between the cards {between} must equal the gap above the run panel {under}"
        );
        assert!(
            (below.left() - rects[0].left()).abs() < 0.5 && (below.right() - rects[1].right()).abs() < 0.5,
            "{step}: the cards must span the run panel's width: {rects:?} {below:?}"
        );
        let height = rects[0].height();
        (out, height)
    }
    let has = |out: &egui::FullOutput, label: &str| Fixture::texts(out).iter().any(|t| t == label);

    let (out, preview_height) = balanced(&mut f, "preview");
    for n in 4..=8 {
        assert!(has(&out, &format!("target-{n}.example.com")), "recent target {n} must be listed");
    }
    for n in 1..=3 {
        assert!(!has(&out, &format!("target-{n}.example.com")), "older target {n} must wait behind 더보기");
    }
    for n in 6..=12 {
        assert!(has(&out, &format!("대화 {n:02}")), "recent conversation {n} must be listed");
    }
    for n in 1..=5 {
        assert!(!has(&out, &format!("대화 {n:02}")), "older conversation {n} must wait behind 더보기");
    }
    assert!(has(&out, "더보기 · 3개") && has(&out, "더보기 · 5개"), "{:?}", Fixture::texts(&out));
    assert!(!has(&out, "접기"));
    // The narrower equal card still shows all five table columns.
    assert!(has(&out, "발견") && has(&out, "최근 분석"), "{:?}", Fixture::texts(&out));
    // Each card carries its own add button in its header; the target one
    // used to sit in the page header next to the project settings button.
    let painted = |label: &str| {
        out.shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.text() == label => Some(t.visual_bounding_rect()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let panels = cards(&out);
    let (add_target, add_chat) = (painted("＋ 분석 대상"), painted("＋ 새 대화"));
    assert_eq!((add_target.len(), add_chat.len()), (1, 1), "{add_target:?} {add_chat:?}");
    assert!(panels[0].contains_rect(add_target[0]), "{:?} {:?}", panels[0], add_target[0]);
    assert!(panels[1].contains_rect(add_chat[0]), "{:?} {:?}", panels[1], add_chat[0]);
    assert!(
        (add_target[0].center().y - add_chat[0].center().y).abs() < 0.5
            && (panels[0].right() - add_target[0].right() - (panels[1].right() - add_chat[0].right())).abs() < 0.5,
        "The two add buttons must sit at the same place of their cards: {add_target:?} {add_chat:?}"
    );
    assert!(painted("프로젝트 설정")[0].bottom() < panels[0].top());

    // The header checkbox checks the drawn rows only.
    let header_box = out
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Rect(r)
                if (r.stroke.width - 1.25).abs() < 0.01
                    && (r.rect.width() - f.ctx.style().spacing.icon_width).abs() < 0.01 =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .min_by(|a, b| a.top().total_cmp(&b.top()))
        .expect("The target table must paint its header checkbox")
        .center();
    f.frame(vec![
        egui::Event::PointerMoved(header_box),
        egui::Event::PointerButton {
            pos: header_box,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        },
    ]);
    f.frame(vec![egui::Event::PointerButton {
        pos: header_box,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Default::default(),
    }]);
    let (out, _) = balanced(&mut f, "selection row");
    assert!(has(&out, "5개 선택"), "{:?}", Fixture::texts(&out));

    f.click_visible("더보기 · 5개");
    let (out, expanded_height) = balanced(&mut f, "conversations expanded");
    for n in 1..=12 {
        assert!(has(&out, &format!("대화 {n:02}")), "conversation {n} must be listed after 더보기");
    }
    assert!(expanded_height > preview_height + 100.0, "{preview_height} -> {expanded_height}");
    assert!(has(&out, "접기") && !has(&out, "더보기 · 5개"));

    f.click_visible("더보기 · 3개");
    let (out, _) = balanced(&mut f, "targets expanded");
    for n in 1..=8 {
        assert!(has(&out, &format!("target-{n}.example.com")), "target {n} must be listed after 더보기");
    }
    // Revealing rows does not check them.
    assert!(has(&out, "5개 선택"), "{:?}", Fixture::texts(&out));

    // Both cards now offer 접기; each click folds one of them.
    f.click_visible("접기");
    f.click_visible("접기");
    let (out, folded_height) = balanced(&mut f, "folded");
    assert!(!has(&out, "대화 01") && !has(&out, "target-1.example.com"));
    assert!(has(&out, "더보기 · 3개") && has(&out, "더보기 · 5개") && !has(&out, "접기"));
    assert!(folded_height < expanded_height - 100.0, "{expanded_height} -> {folded_height}");

    // A 1280-wide window showed the five columns under the 62/38 split and
    // still does with equal cards.
    f.screen_size = egui::vec2(1280.0, 1600.0);
    let (out, _) = balanced(&mut f, "1280 wide");
    assert!(has(&out, "발견") && has(&out, "최근 분석"), "{:?}", Fixture::texts(&out));

    // Stacked on a narrow window the cards keep their own heights but the
    // same preview applies.
    f.screen_size = egui::vec2(900.0, 1600.0);
    f.frame(vec![]);
    let out = f.frame(vec![]);
    assert!(has(&out, "대화 12") && !has(&out, "대화 01"));

    assert_eq!(
        f.app.handle.view().unwrap().generation.snapshot.commit_seq,
        before,
        "Balancing and 더보기 are view state and must not write"
    );

    // The moved button still opens the target screen on its empty
    // registration form, here from the stacked layout.
    f.click_visible("＋ 분석 대상");
    assert_eq!(f.app.section, Section::Targets);
    assert_eq!(f.app.selected[&Section::Targets].as_deref(), Some(""));
    assert_eq!(f.app.handle.view().unwrap().generation.snapshot.commit_seq, before);
    f.shutdown();
}

/// In the new layout the titlebar ☰ button is the only pointer path to the
/// application menus (theme, background running, save-and-close, licenses).
/// Its four menus used to be independent popups inside the ☰ popup, so the
/// click that opened one also closed the ☰ popup that owned it and no entry
/// could be reached.
#[test]
fn titlebar_menu_button_opens_its_application_menus() {
    let mut f = Fixture::configured_seeded(
        |_| ServiceConfig::default(),
        |path| {
            drop(artex_store::Store::create_project(path, "Menu fixture").unwrap());
        },
    );
    assert!(f.app.reference_shell(), "The fixture must use the new layout");
    f.app.drawer.open = false;
    f.screen_size = egui::vec2(1440.0, 900.0);
    select(&mut f, Section::Overview, None);
    let before = f.app.handle.view().unwrap().generation.snapshot.commit_seq.clone();
    let has = |out: &egui::FullOutput, label: &str| Fixture::texts(out).iter().any(|t| t == label);

    f.click_visible("☰");
    let out = f.frame(vec![]);
    for menu in ["파일", "보기", "설정", "도움말"] {
        assert!(has(&out, menu), "{menu} must be listed: {:?}", Fixture::texts(&out));
    }

    f.click_visible("설정");
    let out = f.frame(vec![]);
    for entry in ["어두운 테마", "창을 닫으면 백그라운드 실행"] {
        assert!(has(&out, entry), "설정 must open and offer {entry}: {:?}", Fixture::texts(&out));
    }

    f.click_visible("파일");
    let out = f.frame(vec![]);
    for entry in ["읽기 전용으로 열기", "저장 후 프로젝트 닫기"] {
        assert!(has(&out, entry), "파일 must open and offer {entry}: {:?}", Fixture::texts(&out));
    }

    // An entry runs its existing command and the whole menu closes.
    assert!(!f.app.about_open);
    f.click_visible("도움말");
    f.click_visible("ARTEX 정보 · 라이선스          F1");
    assert!(f.app.about_open, "The licenses entry must open the about dialog");
    f.frame(vec![]);
    let out = f.frame(vec![]);
    assert!(!has(&out, "파일") && !has(&out, "도움말"), "The menu must close after an entry is chosen");
    assert_eq!(
        f.app.handle.view().unwrap().generation.snapshot.commit_seq,
        before,
        "Opening menus must not write"
    );
    f.shutdown();
}

/// The per-target report is a tab of the 분석 대상 screen and had no other
/// entry, so it looked missing. The left menu's 종합 보고서 entry and the
/// overview's report counter must both lead to that tab without writing.
#[test]
fn report_is_reachable_from_the_menu_and_the_overview_counter() {
    let mut f = Fixture::configured_seeded(
        |_| ServiceConfig::default(),
        |path| {
            drop(artex_store::Store::create_project(path, "Report entry fixture").unwrap());
        },
    );
    assert!(f.app.reference_shell(), "The fixture must use the new layout");
    let mut ids = vec![];
    for address in ["report-a.example.com", "report-b.example.com"] {
        f.app
            .project_command(artex_core::project::Mutation::AddTarget {
                address: address.into(),
                name: address.into(),
            });
        f.until(|app| app.pending.is_empty());
        let view = f.app.handle.view().unwrap();
        ids.push(
            view.generation
                .records("analysis_targets")
                .into_iter()
                .find(|r| r.data["canonical_address"] == address)
                .unwrap()
                .header
                .id
                .clone(),
        );
        // Keep the list order (most recently updated first) well defined.
        std::thread::sleep(Duration::from_millis(5));
    }
    let (a, b) = (ids[0].clone(), ids[1].clone());
    f.app.drawer.open = false;
    f.screen_size = egui::vec2(1600.0, 1000.0);
    let has = |out: &egui::FullOutput, label: &str| Fixture::texts(out).iter().any(|t| t == label);
    let selected = |f: &Fixture| f.app.selected.get(&Section::Targets).cloned().flatten();
    // Menu rows are drawn with a leading indent for their icon.
    let (menu_report, menu_targets) = ("      종합 보고서", "      분석 대상");
    let unpublished = "아직 발행된 보고서가 없습니다. 보고서 관리에서 저장된 검사 결과를 발행하세요.";

    // Nothing selected and nothing published: the first listed target opens.
    // (Adding a target leaves it selected, so clear that first.)
    select(&mut f, Section::Targets, None);
    select(&mut f, Section::Overview, None);
    assert!(selected(&f).is_none());
    f.click_visible(menu_report);
    assert_eq!(f.app.section, Section::Targets);
    assert!(f.app.project.report_tab_open());
    assert_eq!(selected(&f).as_deref(), Some(b.as_str()), "The most recently updated target is listed first");
    let out = f.frame(vec![]);
    assert!(has(&out, unpublished), "{:?}", Fixture::texts(&out));

    // The menu's 분석 대상 entry returns to the target summary.
    f.click_visible(menu_targets);
    assert_eq!(f.app.section, Section::Targets);
    assert!(!f.app.project.report_tab_open());
    assert_eq!(selected(&f).as_deref(), Some(b.as_str()));

    // Without a published report the overview counter is plain text.
    select(&mut f, Section::Overview, None);
    f.click_visible("보고서");
    assert_eq!(f.app.section, Section::Overview);

    // Publish a report for the older target through the real widgets.
    select(&mut f, Section::Targets, Some(&a));
    f.click_visible("종합 보고서");
    assert!(f.app.project.report_tab_open());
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
    assert!(f.app.error.is_none(), "{:?}", f.app.error);
    f.click_visible("보고서 관리"); // close the publication popup
    let before = f.app.handle.view().unwrap().generation.snapshot.commit_seq.clone();

    // The counter opens the published report even while another target is
    // the selected one.
    f.click_visible(menu_targets);
    select(&mut f, Section::Targets, Some(&b));
    select(&mut f, Section::Overview, None);
    f.click_visible("보고서");
    assert_eq!(f.app.section, Section::Targets);
    assert!(f.app.project.report_tab_open());
    assert_eq!(selected(&f).as_deref(), Some(a.as_str()));
    let out = f.frame(vec![]);
    assert!(has(&out, "보고서 목차"), "{:?}", Fixture::texts(&out));

    // The menu entry keeps the target the user is looking at.
    f.click_visible(menu_targets);
    select(&mut f, Section::Targets, Some(&b));
    assert!(!f.app.project.report_tab_open());
    f.click_visible(menu_report);
    assert!(f.app.project.report_tab_open());
    assert_eq!(selected(&f).as_deref(), Some(b.as_str()));
    let out = f.frame(vec![]);
    assert!(has(&out, unpublished), "{:?}", Fixture::texts(&out));

    // With nothing selected it opens the published report.
    select(&mut f, Section::Targets, None);
    select(&mut f, Section::Overview, None);
    f.click_visible(menu_report);
    assert_eq!(selected(&f).as_deref(), Some(a.as_str()));
    let out = f.frame(vec![]);
    assert!(has(&out, "보고서 목차"), "{:?}", Fixture::texts(&out));

    assert_eq!(
        f.app.handle.view().unwrap().generation.snapshot.commit_seq,
        before,
        "Opening the report is navigation and must not write"
    );
    f.shutdown();
}

/// In the new layout every list panel opens at the conversation/target list
/// width. 1100px is the narrowest window that still opens the list by
/// default; the entry form beside it must stay inside the window there.
#[test]
fn list_panel_opens_at_the_reference_width_and_leaves_the_entry_form_unclipped_at_1100() {
    let mut f = Fixture::configured_seeded(
        |_| ServiceConfig::default(),
        |path| {
            drop(artex_store::Store::create_project(path, "List width fixture").unwrap());
        },
    );
    assert!(f.app.reference_shell(), "The fixture must use the new layout");
    f.app.drawer.open = false;
    f.screen_size = egui::vec2(1100.0, 700.0);
    select(&mut f, Section::Tasks, None);
    f.frame(vec![]);
    let out = f.frame(vec![]);
    let panel = egui::containers::panel::PanelState::load(
        &f.ctx,
        egui::Id::new("section_object_list"),
    )
    .expect("The task list must be open at 1100px")
    .rect;
    assert!(
        (panel.width() - crate::theme::REFERENCE_LIST).abs() < 1.0,
        "List panel default width: {panel:?}"
    );
    let painted = |label: &str| {
        out.shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == label => {
                    Some((text.visual_bounding_rect(), shape.clip_rect))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{label} must be painted: {:?}", Fixture::texts(&out)))
    };
    let (title, title_clip) = painted("작업 목록");
    assert!(
        title_clip.contains_rect(title) && title.right() <= panel.right(),
        "List title must fit its panel: {title:?} in {panel:?}"
    );
    for label in ["새 작업", "작업 템플릿", "이름"] {
        let (bounds, clip) = painted(label);
        assert!(
            bounds.left() >= panel.right() && bounds.right() <= 1100.0,
            "{label} must sit beside the list inside the window: {bounds:?}"
        );
        assert!(
            bounds.left() >= clip.left() - 1.0 && bounds.right() <= clip.right() + 1.0,
            "{label} is clipped: {bounds:?} vs {clip:?}"
        );
    }
    f.shutdown();
}

/// The pane header shows the selected item's name and, in a read-only
/// project, a state chip at the right. A long name used to fill the row and
/// run underneath the chip once the pane was narrow enough.
#[test]
fn read_only_chip_does_not_cover_a_long_item_name_in_the_pane_header() {
    let mut f = Fixture::configured_seeded(
        |_| ServiceConfig::default(),
        |path| {
            drop(artex_store::Store::create_project(path, "Header fixture").unwrap());
        },
    );
    let name = "header-overlap-long-approved-security-target.example.com";
    f.app
        .project_command(artex_core::project::Mutation::AddTarget {
            address: name.into(),
            name: name.into(),
        });
    f.until(|app| app.pending.is_empty());
    f.reopen_acceptance(true);
    let target = f.app.handle.view().unwrap().generation.records("analysis_targets")[0]
        .header
        .id
        .clone();
    f.app.drawer.open = false;
    f.screen_size = egui::vec2(1100.0, 700.0);
    select(&mut f, Section::Targets, Some(&target));
    f.frame(vec![]);
    let out = f.frame(vec![]);
    let rects = |label: &str| {
        out.shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == label => {
                    Some(text.visual_bounding_rect())
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let chip = rects("읽기 전용 · 조회와 내보내기 가능");
    assert_eq!(chip.len(), 1, "{:?}", Fixture::texts(&out));
    let chip = chip[0];
    let header_name = rects(name)
        .into_iter()
        .find(|rect| rect.center().y > chip.top() - 8.0 && rect.center().y < chip.bottom() + 8.0)
        .expect("The selected target name must be in the pane header");
    assert!(
        header_name.right() <= chip.left(),
        "Item name {header_name:?} runs under the read-only chip {chip:?}"
    );
    f.shutdown();
}

/// Agent runs and approval requests are produced by running agents and have
/// no entry form. Their list panels must not offer an add button that could
/// only clear the selection; a list with an entry form (작업) keeps it.
#[test]
fn list_panels_offer_the_add_button_only_where_an_entry_form_exists() {
    let mut f = Fixture::new();
    f.app.drawer.open = false;
    for (section, offered) in [
        (Section::Tasks, true),
        (Section::Sessions, false),
        (Section::Approvals, false),
    ] {
        select(&mut f, section, None);
        let texts = Fixture::texts(&f.frame(vec![]));
        let title = format!("{} 목록", section.label());
        assert!(
            texts.iter().any(|text| text == &title),
            "The {title} panel must be open: {texts:?}"
        );
        assert_eq!(
            texts.iter().any(|text| text == "＋"),
            offered,
            "Add button in {title}: {texts:?}"
        );
    }
    f.shutdown();
}

#[test]
fn activity_log_names_events_in_korean_and_keeps_the_stored_kind_recoverable() {
    // User decision 2026-12-07: the log shows a display name, the record keeps
    // its kind. The hover text is the reverse lookup, so every name must lead
    // back to exactly one kind.
    for (kind, label) in crate::app::EVENT_LABELS {
        assert_eq!(crate::app::event_label(kind), *label);
        assert_eq!(crate::app::event_kind(label), Some(*kind), "{label} must name one kind");
        assert!(crate::app::event_kind(kind).is_none(), "{kind} must not double as a name");
    }
    // A kind without a name is shown as stored instead of being dropped.
    assert_eq!(crate::app::event_label("FixtureUnlistedEvent"), "FixtureUnlistedEvent");
    assert!(crate::app::event_kind("내보내기를 완료했습니다.").is_none());

    // Opening a new project seeds its defaults, which the service reports as a
    // `ConfigurationSeeded` event. The log line must be the display name.
    let mut f = Fixture::configured_seeded(
        |_| ServiceConfig::default(),
        |path| {
            drop(artex_store::Store::create_project(path, "Event name fixture").unwrap());
        },
    );
    f.frame(vec![]);
    let notices = f.app.notices.iter().cloned().collect::<Vec<_>>();
    assert!(
        notices.iter().any(|notice| notice == "기본 설정 준비"),
        "The seeded-defaults event must appear by its display name: {notices:?}"
    );
    assert!(
        !notices
            .iter()
            .any(|notice| crate::app::EVENT_LABELS.iter().any(|(kind, _)| kind == notice)),
        "No listed event may appear by its stored kind: {notices:?}"
    );
    f.shutdown();
}

//! Geometry and input checks use the actual pane, not a replacement chat widget.
use super::*;

#[test]
fn chat_reading_column_centers_messages_composer_and_creation_without_narrow_overflow() {
    for width in [460.0, 1000.0, 1800.0] {
        let ctx = egui::Context::default();
        crate::app::configure(&ctx);
        let cid = artex_core::new_id("conversation");
        let conversation: Record = serde_json::from_value(json!({
            "header":{"id":cid,"collection":"conversations","version":"1","commit_seq":"1",
                "created_at":"2026-10-20T00:00:00Z","updated_at":"2026-10-20T00:00:00Z","legacy_key":null},
            "data":{"id":cid,"title":"Column fixture","agent_key":"auto"}
        })).unwrap();
        let snapshot = Snapshot {
            workspace_id: artex_core::new_id("workspace"),
            commit_seq: 1,
            collections: BTreeMap::new(),
        };
        let mut panes = Panes::default();
        panes.flow.history.insert(cid.clone(),json!({"items":[{
            "seq":"fixture-history","kind":"assistant","summary":"CENTERED_TRANSCRIPT_MARKER",
            "detail":{"text":"CENTERED_TRANSCRIPT_MARKER","blob":null},"ts":"2026-10-20T00:00:00Z"
        }]}));
        for creation in [true, false] {
            let mut output = None;
            let mut area = egui::Rect::NOTHING;
            for _ in 0..6 {
                let mut effects = vec![];
                output = Some(ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 760.0),
                        )),
                        events: vec![egui::Event::PointerGone],
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            area = ui.available_rect_before_wrap();
                            panes.chat(
                                ui,
                                &snapshot,
                                if creation { None } else { Some(&conversation) },
                                None,
                                &mut effects,
                            );
                        });
                    },
                ));
                assert!(
                    effects.is_empty(),
                    "A layout repaint must not send a command"
                );
            }
            let output = output.unwrap();
            let left = area.center().x - (area.width() - 40.0).min(1040.0) / 2.0;
            let marker = if creation {
                "새 대화"
            } else {
                "Column fixture"
            };
            let text = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == marker => Some(t),
                    _ => None,
                })
                .expect("Actual heading must render");
            if creation {
                assert!(
                    (text.pos.x - left).abs() < 2.0,
                    "Creation form not in reading column at {width}"
                );
            } else {
                // The selected title is centered inside its original sized
                // label. Its glyph position is not the column's left edge.
                assert!(text.pos.x >= left && text.pos.x < left + 260.0);
            }
            if !creation {
                let composer = output
                    .shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        egui::Shape::Rect(r)
                            if r.fill
                                == crate::theme::palette(ctx.style().visuals.dark_mode).surface
                                && r.rect.width() > 200.0 =>
                        {
                            Some(r.rect)
                        }
                        _ => None,
                    })
                    .expect("Actual composer surface must render");
                assert!(
                    (composer.center().x - area.center().x).abs() < 2.0,
                    "Composer center differs at width {width}"
                );
                if width >= 1800.0 {
                    assert!(
                        composer.width() > 1000.0,
                        "Wide chat must expand beyond its previous 860-point cap"
                    );
                }
                assert!(
                    composer.width() <= 1040.5 && area.contains_rect(composer),
                    "Composer overflows at {width}: {composer:?} vs {area:?}"
                );
                let text = output
                    .shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        egui::Shape::Text(t) if t.galley.text() == "CENTERED_TRANSCRIPT_MARKER" => {
                            Some((t, s.clip_rect))
                        }
                        _ => None,
                    })
                    .expect("Actual history must remain visible");
                assert!(text.1.contains_rect(text.0.visual_bounding_rect()));
                assert!(
                    (text.0.pos.x - left - 10.0).abs() < 3.0,
                    "Transcript must share reading column"
                );
            }
        }
    }
}

#[test]
fn transcript_scrollbar_and_gutter_scroll_span_the_pane_without_moving_the_composer() {
    let ctx = egui::Context::default();
    crate::app::configure(&ctx);
    let cid = artex_core::new_id("conversation");
    let conversation:Record=serde_json::from_value(json!({"header":{"id":cid,"collection":"conversations","version":"1","commit_seq":"1","created_at":"2026-12-03T00:00:00Z","updated_at":"2026-12-03T00:00:00Z","legacy_key":null},"data":{"id":cid,"title":"Edge scrolling fixture","agent_key":"auto"}})).unwrap();
    let snapshot = Snapshot {
        workspace_id: artex_core::new_id("workspace"),
        commit_seq: 1,
        collections: BTreeMap::new(),
    };
    let original = snapshot.clone();
    let mut panes = Panes::default();
    panes.draft_message = "COMPOSER_DRAFT_RETAINED".into();
    let items=(0..80).map(|i|{let text=format!("GUTTER_MESSAGE_{i:03} {}","Wrapped history content. ".repeat(12));json!({"seq":format!("history-{i}"),"kind":"assistant","summary":text,"detail":{"text":text,"blob":null},"ts":"2026-12-03T00:00:00Z"})}).collect::<Vec<_>>();
    panes
        .flow
        .history
        .insert(cid.clone(), json!({"items":items}));
    let mut area = egui::Rect::NOTHING;
    let mut effects = vec![];
    let mut render = |events| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1800.0, 900.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    area = ui.available_rect_before_wrap();
                    panes.chat(ui, &snapshot, Some(&conversation), None, &mut effects);
                });
            },
        )
    };
    for _ in 0..10 {
        render(vec![]);
    }
    let before = render(vec![]);
    let composer = |out: &egui::FullOutput| {
        out.shapes
            .iter()
            .find_map(|s| {
                if let egui::Shape::Text(t) = &s.shape {
                    (t.galley.text() == "COMPOSER_DRAFT_RETAINED")
                        .then_some(t.visual_bounding_rect())
                } else {
                    None
                }
            })
            .expect("Composer draft must remain visible")
    };
    let visible = |out: &egui::FullOutput| {
        out.shapes
            .iter()
            .filter_map(|s| {
                if let egui::Shape::Text(t) = &s.shape {
                    (t.galley.text().starts_with("GUTTER_MESSAGE_")
                        && s.clip_rect.intersects(t.visual_bounding_rect()))
                    .then(|| t.galley.text().to_owned())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
    };
    // Track paint is real egui output, so a centered but narrow ScrollArea fails
    // this check even if it reports a full-width parent geometry.
    let track = before
        .shapes
        .iter()
        .filter_map(|s| {
            if let egui::Shape::Rect(r) = &s.shape {
                (r.rect.width() <= 12.0 && r.rect.height() > 100.0).then_some(r.rect)
            } else {
                None
            }
        })
        .max_by(|a, b| a.right().total_cmp(&b.right()))
        .expect("Overflow transcript must paint its scrollbar track");
    let screen_right = 1792.0;
    assert!(
        (track.right() - screen_right).abs() < 2.0,
        "Scrollbar must reach the pane edge: {track:?}"
    );
    let pointer = egui::pos2(screen_right - 30.0, track.center().y);
    render(vec![
        egui::Event::PointerMoved(pointer),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, 900.0),
            modifiers: Default::default(),
        },
    ]);
    for _ in 0..12 {
        render(vec![]);
    }
    let after = render(vec![]);
    drop(render);
    assert!(!visible(&before).is_empty() && !visible(&after).is_empty());
    assert_ne!(
        visible(&before),
        visible(&after),
        "Wheel input in the blank gutter must scroll the transcript"
    );
    assert_eq!(
        composer(&before),
        composer(&after),
        "Scrolling history must not move the input"
    );
    assert_eq!(panes.draft_message, "COMPOSER_DRAFT_RETAINED");
    assert_eq!(snapshot, original);
    assert!(effects.is_empty());
}

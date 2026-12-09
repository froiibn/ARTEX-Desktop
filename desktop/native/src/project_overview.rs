//! Dense reference layout over authoritative project records. UI selection is
//! separate from inclusion/authorization and never marks a target as verified.
use super::*;
use egui::{Align, Layout, RichText};

fn short_time(value: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(value)
        .map(|v| {
            v.with_timezone(&chrono::Local)
                .format("%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_else(|_| "—".into())
}
fn target_runs<'a>(s: &'a Snapshot, id: &str) -> Vec<&'a Record> {
    s.records("agent_runs")
        .into_iter()
        .filter(|r| target_of(s, r).is_some_and(|c| c.data["target_id"] == id))
        .collect()
}
fn target_state(s: &Snapshot, target: &Record, epoch: &str) -> (&'static str, BadgeTone, String) {
    if target.data["lifecycle"] == "archived" {
        return ("보관됨", BadgeTone::Neutral, String::new());
    }
    let mut runs = target_runs(s, &target.header.id);
    runs.sort_by_key(|r| std::cmp::Reverse(r.header.commit_seq.parse::<u64>().unwrap_or(0)));
    if runs.iter().any(|r| {
        r.data["engine_epoch"] == epoch
            && matches!(text(&r.data, "state"), "running" | "queued" | "waiting")
    }) {
        return (
            "분석 중",
            BadgeTone::Info,
            runs.first()
                .map(|r| r.header.updated_at.clone())
                .unwrap_or_default(),
        );
    }
    let Some(run) = runs.first() else {
        return ("미검증", BadgeTone::Neutral, String::new());
    };
    let (name, tone) = match text(&run.data, "state") {
        "completed" => ("실행 완료", BadgeTone::Success),
        "failed" | "cancelled" | "interrupted" | "recovery_required" => {
            ("중단·실패", BadgeTone::Warning)
        }
        _ => ("이전 실행", BadgeTone::Warning),
    };
    (name, tone, run.header.updated_at.clone())
}
/// Rows an overview card shows before "더보기". The conversation card has no
/// search box or column header, so it previews more rows to reach about the
/// height of the target card. Presentation only: no record is dropped, the
/// rest is one click away and both full lists stay in their own sections.
const TARGET_PREVIEW_ROWS: usize = 5;
const RECENT_PREVIEW_ROWS: usize = 7;
/// Rows one "더보기" click reveals.
const MORE_ROWS: usize = 10;
/// Label of the overview counter that links to the latest published report.
const REPORT_COUNTER: &str = "보고서";
/// Height floor of the two cards, as before they were balanced.
const CARD_MIN_HEIGHT: f32 = 300.0;
/// Room added between two overview panels. The layout's own row spacing comes
/// on top of it, and `panel_gap` is the distance that is actually visible.
const PANEL_SPACE: f32 = 16.0;
/// Narrowest address column of the five-column target table. Below it the
/// table drops the finding-count and last-analysis columns, which stay on the
/// target itself, instead of truncating every address. The rule used to be a
/// card width of 550 under the 62/38 split; with two equal cards this value
/// keeps the five columns down to about the same page width as before.
const TARGET_NAME_MIN: f32 = 120.0;

/// Visible distance between two overview panels, vertical or horizontal.
fn panel_gap(ui: &egui::Ui) -> f32 {
    PANEL_SPACE + ui.spacing().item_spacing.y
}

/// How many of `total` rows a card draws once `extra` rows were revealed.
fn shown_rows(total: usize, preview: usize, extra: usize) -> usize {
    total.min(preview.saturating_add(extra))
}
/// Row under a previewed list: "더보기" while older rows remain hidden and
/// "접기" once more than the preview is shown. Draws nothing when the list
/// fits the preview, and changes `extra` only on a click.
fn more_row(ui: &mut egui::Ui, total: usize, preview: usize, extra: &mut usize) {
    if total <= preview {
        return;
    }
    let shown = shown_rows(total, preview, *extra);
    ui.horizontal(|ui| {
        if shown < total
            && theme::secondary_button(ui, &format!("더보기 · {}개", total - shown))
                .on_hover_text("이전 항목을 더 표시합니다.")
                .clicked()
        {
            *extra = extra.saturating_add(MORE_ROWS);
        }
        if shown > preview
            && ui
                .small_button("접기")
                .on_hover_text("최근 항목만 표시합니다.")
                .clicked()
        {
            *extra = 0;
        }
    });
}
/// Reports the height the card's own content needed, then stretches the card
/// to `shared` and never below the earlier floor. The reported height excludes
/// the stretch, so both cards shrink again when the taller one gets shorter.
fn finish_card(ui: &mut egui::Ui, shared: f32) -> f32 {
    let content = ui.min_rect();
    let height = content.height().max(shared).max(CARD_MIN_HEIGHT);
    ui.expand_to_include_rect(egui::Rect::from_min_size(
        content.min,
        egui::vec2(content.width(), height),
    ));
    content.height()
}
pub(super) fn cells(
    ui: &mut egui::Ui,
    widths: &[f32],
    height: f32,
    mut contents: impl FnMut(usize, &mut egui::Ui),
) {
    // Reserve one row in the vertical parent before drawing its cells. A
    // nested horizontal layout can stretch the row around centered children.
    let (row, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    let mut x = row.left();
    for (i, width) in widths.iter().enumerate() {
        let rect = egui::Rect::from_min_size(egui::pos2(x, row.top()), egui::vec2(*width, height));
        let mut cell = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("table-cell", i))
                .max_rect(rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        cell.set_clip_rect(ui.clip_rect().intersect(rect));
        contents(i, &mut cell);
        x += width + 8.0;
    }
}
impl ProjectUi {
    pub fn overview(
        &mut self,
        ui: &mut egui::Ui,
        s: &Snapshot,
        title: &str,
        epoch: &str,
        effects: &mut Vec<Effect>,
    ) {
        ui.small(format!("프로젝트  /  {title}"));
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            theme::icon(ui, Icon::Workspace, 30.0);
            ui.label(crate::theme::strong_text(ui, title, crate::theme::TEXT_PAGE));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::secondary_button(ui, "프로젝트 설정").clicked() {
                    effects.push(Effect::Select {
                        section: Section::Settings,
                        id: String::new(),
                    });
                }
            });
        });
        ui.weak("분석 대상과 대화를 한곳에서 관리합니다.");
        ui.add_space(20.0);
        let metrics = [
            (
                "분석 대상",
                s.records("analysis_targets").len(),
                Icon::Target,
            ),
            (
                "진행 중",
                s.records("agent_runs")
                    .into_iter()
                    .filter(|r| {
                        r.data["engine_epoch"] == epoch
                            && matches!(text(&r.data, "state"), "running" | "queued" | "waiting")
                    })
                    .count(),
                Icon::Agents,
            ),
            (
                "발견 사항",
                s.records("finding_targets").len(),
                Icon::Findings,
            ),
            (
                REPORT_COUNTER,
                s.records("target_reports")
                    .into_iter()
                    .filter(|r| r.data["state"] == "published")
                    .count(),
                Icon::Files,
            ),
        ];
        // The report counter opens the most recently published report: the
        // report is a tab of its target and had no entry from this page.
        // Without a published report there is nothing to open and the
        // counter stays plain text like the other three.
        let report_target = super::latest_published_report_target(s).map(str::to_owned);
        ui.columns(4, |columns| {
            for (column, (label, count, icon)) in columns.iter_mut().zip(metrics) {
                // Reserved first so the hover fill is painted under the text.
                let hover_fill = column.painter().add(egui::Shape::Noop);
                let row = column.horizontal(|ui| {
                    theme::icon(ui, icon, 22.0);
                    ui.label(RichText::new(label).color(theme::muted(ui)));
                    ui.label(crate::theme::strong_text(ui, count.to_string(), crate::theme::TEXT_STAT));
                });
                let Some(target) = report_target.as_ref().filter(|_| label == REPORT_COUNTER) else {
                    continue;
                };
                // A widget of its own, registered after the row: re-sensing
                // the row's response would stay underneath its labels, which
                // take the click for text selection.
                let response = column
                    .interact(
                        row.response.rect,
                        column.id().with("report-counter-link"),
                        egui::Sense::click(),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("최근에 발행한 종합 보고서 열기");
                if response.hovered() {
                    column.painter().set(
                        hover_fill,
                        egui::Shape::rect_filled(
                            response.rect.expand2(egui::vec2(8.0, 4.0)),
                            8.0,
                            column.visuals().widgets.hovered.weak_bg_fill,
                        ),
                    );
                }
                if response.clicked() {
                    self.open_report_tab();
                    effects.push(Effect::Select {
                        section: Section::Targets,
                        id: target.clone(),
                    });
                }
            }
        });
        ui.add_space(20.0);
        let width = ui.available_width();
        if width >= 860.0 {
            // Two cards of one size (user decision 2026-12-09, replacing the
            // reference's 62/38 split), separated by the same distance that
            // separates them from the run panel below. A horizontal layout
            // spaces by `item_spacing.x`, which is narrower than that
            // distance, so the difference is added between the cards.
            let gap = panel_gap(ui);
            let card = (width - gap) / 2.0;
            // Side by side the two cards end on one line. egui lays a card
            // out before it knows its neighbour's height, so each card
            // reports what its content needed and the taller value applies
            // from the next frame, which is requested here.
            let shared = self.overview_card_height;
            let mut needed = [0.0_f32; 2];
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(card, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| needed[0] = self.overview_target_table(ui, s, epoch, shared, effects),
                );
                ui.add_space((gap - ui.spacing().item_spacing.x).max(0.0));
                ui.allocate_ui_with_layout(
                    egui::vec2(card, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| needed[1] = self.overview_recent(ui, s, shared, effects),
                );
            });
            let tallest = needed[0].max(needed[1]);
            if (tallest - shared).abs() > 0.5 {
                self.overview_card_height = tallest;
                ui.ctx().request_repaint();
            }
        } else {
            // Stacked cards keep their own heights.
            self.overview_card_height = 0.0;
            self.overview_target_table(ui, s, epoch, 0.0, effects);
            ui.add_space(PANEL_SPACE);
            self.overview_recent(ui, s, 0.0, effects);
        }
        ui.add_space(PANEL_SPACE);
        Self::overview_execution(ui, s, epoch, self.read_only || self.pending, effects);
    }
    /// Returns the height the card content needed; see `finish_card`.
    fn overview_target_table(
        &mut self,
        ui: &mut egui::Ui,
        s: &Snapshot,
        epoch: &str,
        shared_height: f32,
        effects: &mut Vec<Effect>,
    ) -> f32 {
        let width = ui.available_width();
        theme::surface_frame(ui.style()).show(ui, |ui| {
            ui.set_width((width - 34.0).max(1.0));
            // The add button sits in the card it adds to, like `＋ 새 대화`
            // in the conversation card (user decision 2026-12-09; it used to
            // be in the page header). Same effect as before: the target
            // screen opens on its empty registration form.
            theme::panel_header(ui, "분석 대상", Icon::Target, |ui| {
                if theme::primary_button(ui, "＋ 분석 대상").clicked() {
                    effects.push(Effect::Select {
                        section: Section::Targets,
                        id: String::new(),
                    });
                }
            });
            theme::outlined_input(ui, &mut self.overview_query, "대상 검색 (도메인 또는 IP)");
            ui.add_space(8.0);
            let query = self.overview_query.to_lowercase();
            let mut targets = s
                .records("analysis_targets")
                .into_iter()
                .filter(|t| {
                    query.is_empty()
                        || display_name(t).to_lowercase().contains(&query)
                        || text(&t.data, "canonical_address")
                            .to_lowercase()
                            .contains(&query)
                })
                .collect::<Vec<_>>();
            // Same order as the 분석 대상 list (`model::records`): most
            // recently updated first, so the rows behind "더보기" are the
            // older ones. The snapshot itself iterates in random-ID order.
            targets.sort_by(|a, b| {
                b.header
                    .updated_at
                    .cmp(&a.header.updated_at)
                    .then(a.header.id.cmp(&b.header.id))
            });
            // The header checkbox and the rows below act on the drawn rows
            // only; a hidden row is never checked by a click the user cannot
            // see. Rows checked earlier stay checked and stay counted.
            let visible =
                &targets[..shown_rows(targets.len(), TARGET_PREVIEW_ROWS, self.overview_target_extra)];
            self.overview_checks
                .retain(|id| s.get("analysis_targets", id).is_some_and(enabled));
            // egui's textless checkbox reserves a square of interact_size.y;
            // a narrower cell clips the idle outline at its right edge.
            let checkbox_width = ui.spacing().interact_size.y;
            // What the address column gets next to the other four columns.
            let wide_name = ui.available_width() - checkbox_width - 92.0 - 44.0 - 112.0 - 32.0;
            let narrow = wide_name < TARGET_NAME_MIN;
            let widths = if narrow {
                vec![
                    checkbox_width,
                    (ui.available_width() - checkbox_width - 84.0 - 16.0).max(40.0),
                    84.0,
                ]
            } else {
                vec![
                    checkbox_width,
                    wide_name,
                    92.0,
                    44.0,
                    112.0,
                ]
            };
            cells(ui, &widths, 28.0, |i, ui| {
                if i == 0 {
                    // No eligible rows must not look like an all-selected list.
                    let mut all = visible.iter().any(|t| enabled(t))
                        && visible
                            .iter()
                            .filter(|t| enabled(t))
                            .all(|t| self.overview_checks.contains(&t.header.id));
                    if theme::list_checkbox(ui, &mut all).changed() {
                        for t in visible {
                            if enabled(t) {
                                if all {
                                    self.overview_checks.insert(t.header.id.clone());
                                } else {
                                    self.overview_checks.remove(&t.header.id);
                                }
                            }
                        }
                    }
                } else {
                    ui.weak(if narrow {
                        ["", "대상", "상태"][i]
                    } else {
                        ["", "대상", "상태", "발견", "최근 분석"][i]
                    });
                }
            });
            ui.separator();
            for target in visible {
                let (state, tone, time) = target_state(s, target, epoch);
                let checked = self.overview_checks.contains(&target.header.id);
                egui::Frame::new()
                    .fill(if checked {
                        theme::palette(ui.visuals().dark_mode).selection
                    } else {
                        egui::Color32::TRANSPARENT
                    })
                    .corner_radius(6)
                    .show(ui, |ui| {
                        cells(ui, &widths, theme::REFERENCE_ROW, |i, ui| match i {
                            0 => {
                                let mut checked = checked;
                                if ui
                                    .add_enabled_ui(enabled(target), |ui| {
                                        theme::list_checkbox(ui, &mut checked)
                                    })
                                    .inner
                                    .changed()
                                {
                                    if checked {
                                        self.overview_checks.insert(target.header.id.clone());
                                    } else {
                                        self.overview_checks.remove(&target.header.id);
                                    }
                                }
                            }
                            1 => {
                                let name = text(&target.data, "canonical_address");
                                if ui
                                    .add(egui::Button::new(name).frame(false).truncate())
                                    .on_hover_text(format!("{} · 대상 열기", display_name(target)))
                                    .clicked()
                                {
                                    effects.push(Effect::Select {
                                        section: Section::Targets,
                                        id: target.header.id.clone(),
                                    });
                                }
                            }
                            2 => {
                                theme::badge(ui, state, tone).on_hover_text(
                                    "실행 상태입니다. 검사 기록과 미검증 범위를 별도로 확인하세요.",
                                );
                            }
                            3 => {
                                ui.label(
                                    s.records("finding_targets")
                                        .into_iter()
                                        .filter(|l| l.data["target_id"] == target.header.id)
                                        .count()
                                        .to_string(),
                                );
                            }
                            _ => {
                                ui.small(short_time(&time));
                            }
                        });
                    });
                ui.separator();
            }
            if targets.is_empty() {
                ui.weak("등록된 분석 대상이 없습니다. 위의 ‘분석 대상’ 버튼으로 추가하세요.");
            }
            more_row(
                ui,
                targets.len(),
                TARGET_PREVIEW_ROWS,
                &mut self.overview_target_extra,
            );
            if !self.overview_checks.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.small(format!("{}개 선택", self.overview_checks.len()));
                    if ui
                        .add_enabled_ui(!self.read_only && !self.pending, |ui| {
                            theme::secondary_button(ui, "선택 대상으로 대화")
                        })
                        .inner
                        .clicked()
                    {
                        effects.push(Effect::Project(Mutation::CreateConversation {
                            title: "새 대상 대화".into(),
                            agent_key: "pentest".into(),
                            profile_id: None,
                            target_ids: self.overview_checks.iter().cloned().collect(),
                        }));
                    }
                    if ui.small_button("선택 해제").clicked() {
                        self.overview_checks.clear();
                    }
                });
            }
            ui.small("미검증 대상의 발견 0건은 안전함을 뜻하지 않습니다.");
            finish_card(ui, shared_height)
        })
        .inner
    }
    /// Returns the height the card content needed; see `finish_card`.
    fn overview_recent(
        &mut self,
        ui: &mut egui::Ui,
        s: &Snapshot,
        shared_height: f32,
        effects: &mut Vec<Effect>,
    ) -> f32 {
        let width = ui.available_width();
        theme::surface_frame(ui.style()).show(ui, |ui| {
            ui.set_width((width - 34.0).max(1.0));
            theme::panel_header(ui, "최근 대화", Icon::Chat, |ui| {
                if theme::primary_button(ui, "＋ 새 대화").clicked() {
                    effects.push(Effect::Select {
                        section: Section::Chat,
                        id: String::new(),
                    });
                }
            });
            let mut conversations = s.records("conversations");
            conversations.retain(|r| r.data["trashed_at"].is_null());
            conversations.sort_by_key(|r| {
                std::cmp::Reverse(r.header.commit_seq.parse::<u64>().unwrap_or(0))
            });
            if conversations.is_empty() {
                ui.weak("새 대화를 만들어 분석 범위를 정리하세요.");
            }
            // Newest first above, so the preview keeps the recent
            // conversations and "더보기" reveals the older ones.
            let total = conversations.len();
            let shown = shown_rows(total, RECENT_PREVIEW_ROWS, self.overview_recent_extra);
            for conversation in conversations.into_iter().take(shown) {
                let p = theme::palette(ui.visuals().dark_mode);
                let mut clicked = false;
                egui::Frame::new()
                    .fill(p.surface)
                    .stroke(egui::Stroke::new(1.0_f32, p.border))
                    .corner_radius(6)
                    .inner_margin(6)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let width = (ui.available_width() - 108.0).max(40.0);
                            // Bounded child: the title truncates before the time
                            // column, and min_size keeps the whole cell clickable.
                            // egui aligns button text by the layout, so a top-down
                            // child starts the text at the left edge like other lists.
                            clicked = ui
                                .allocate_ui_with_layout(
                                    egui::vec2(width, 32.0),
                                    Layout::top_down(Align::Min),
                                    |ui| {
                                        ui.add(
                                            egui::Button::new(display_name(conversation))
                                                .frame(false)
                                                .truncate()
                                                .min_size(egui::vec2(width, 32.0)),
                                        )
                                    },
                                )
                                .inner
                                .on_hover_text(display_name(conversation))
                                .clicked();
                            // The time takes the rest of the row and sits at its
                            // right edge, so the row frame reaches the card edge
                            // under the header button instead of stopping short.
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    egui::RichText::new(short_time(&conversation.header.created_at))
                                        .small()
                                        .weak(),
                                );
                            });
                        });
                    });
                if clicked {
                    effects.push(Effect::Select {
                        section: Section::Chat,
                        id: conversation.header.id.clone(),
                    });
                }
            }
            more_row(
                ui,
                total,
                RECENT_PREVIEW_ROWS,
                &mut self.overview_recent_extra,
            );
            finish_card(ui, shared_height)
        })
        .inner
    }
    fn overview_execution(
        ui: &mut egui::Ui,
        s: &Snapshot,
        epoch: &str,
        busy: bool,
        effects: &mut Vec<Effect>,
    ) {
        let width = ui.available_width();
        theme::surface_frame(ui.style()).show(ui, |ui| {
            ui.set_width((width - 34.0).max(1.0));
            ui.set_min_height(140.0);
            theme::panel_header(ui, "실행 현황", Icon::Agents, |_| {});
            let widths = [
                ui.available_width() * 0.22,
                ui.available_width() * 0.22,
                ui.available_width() * 0.20,
                ui.available_width() * 0.10,
                (ui.available_width() * 0.26 - 32.0).max(60.0),
            ];
            cells(ui, &widths, 24.0, |i, ui| {
                ui.weak(["에이전트", "대상", "단계", "경과 시간", ""][i]);
            });
            ui.separator();
            let runs = s
                .records("agent_runs")
                .into_iter()
                .filter(|r| {
                    r.data["engine_epoch"] == epoch
                        && matches!(text(&r.data, "state"), "running" | "queued" | "waiting")
                })
                .collect::<Vec<_>>();
            if runs.is_empty() {
                ui.add_space(10.0);
                ui.weak("현재 실행 중인 에이전트가 없습니다.");
            }
            for run in runs {
                let target = target_of(s, run)
                    .and_then(|c| s.get("analysis_targets", text(&c.data, "target_id")));
                cells(ui, &widths, theme::REFERENCE_ROW, |i, ui| match i {
                    0 => {
                        ui.add(
                            egui::Label::new(
                                s.get("agents", text(&run.data, "agent_id"))
                                    .map(display_name)
                                    .unwrap_or_else(|| text(&run.data, "agent_key").into()),
                            )
                            .truncate(),
                        );
                    }
                    1 => {
                        ui.add(
                            egui::Label::new(
                                target
                                    .map(|t| text(&t.data, "canonical_address"))
                                    .unwrap_or("일반 대화"),
                            )
                            .truncate(),
                        );
                    }
                    2 => {
                        theme::badge(
                            ui,
                            crate::panes::state_label(text(&run.data, "state")),
                            BadgeTone::Info,
                        );
                    }
                    3 => {
                        let elapsed = chrono::DateTime::parse_from_rfc3339(&run.header.created_at)
                            .map(|t| {
                                (chrono::Utc::now() - t.with_timezone(&chrono::Utc))
                                    .num_seconds()
                                    .max(0)
                            })
                            .unwrap_or(0);
                        ui.small(format!("{:02}:{:02}", elapsed / 60, elapsed % 60));
                    }
                    _ => {
                        ui.horizontal(|ui| {
                            if theme::secondary_button(ui, "실행 상세").clicked() {
                                effects.push(Effect::Select {
                                    section: Section::Sessions,
                                    id: run.header.id.clone(),
                                });
                            }
                            if let Some(target) = target {
                                if ui
                                    .add_enabled_ui(!busy, |ui| theme::secondary_button(ui, "중지"))
                                    .inner
                                    .on_hover_text("이 대상의 실행과 외부 자원을 중지·정리합니다.")
                                    .clicked()
                                {
                                    effects.push(Effect::Project(Mutation::Stop {
                                        target_id: Some(target.header.id.clone()),
                                        batch_id: None,
                                        conversation_id: None,
                                        force: false,
                                    }));
                                }
                            }
                        });
                    }
                });
            }
        });
    }
}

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
                if theme::primary_button(ui, "＋ 분석 대상").clicked() {
                    effects.push(Effect::Select {
                        section: Section::Targets,
                        id: String::new(),
                    });
                }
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
                "보고서",
                s.records("target_reports")
                    .into_iter()
                    .filter(|r| r.data["state"] == "published")
                    .count(),
                Icon::Files,
            ),
        ];
        ui.columns(4, |columns| {
            for (column, (label, count, icon)) in columns.iter_mut().zip(metrics) {
                column.horizontal(|ui| {
                    theme::icon(ui, icon, 22.0);
                    ui.label(RichText::new(label).color(theme::muted(ui)));
                    ui.label(crate::theme::strong_text(ui, count.to_string(), crate::theme::TEXT_STAT));
                });
            }
        });
        ui.add_space(20.0);
        let width = ui.available_width();
        if width >= 860.0 {
            // The reference uses a 62/38 split, not two equal dashboard cards.
            let left = (width - ui.spacing().item_spacing.x) * 0.62;
            let right = width - ui.spacing().item_spacing.x - left;
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(left, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| self.overview_target_table(ui, s, epoch, effects),
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(right, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| Self::overview_recent(ui, s, effects),
                );
            });
        } else {
            self.overview_target_table(ui, s, epoch, effects);
            ui.add_space(16.0);
            Self::overview_recent(ui, s, effects);
        }
        ui.add_space(16.0);
        Self::overview_execution(ui, s, epoch, self.read_only || self.pending, effects);
    }
    fn overview_target_table(
        &mut self,
        ui: &mut egui::Ui,
        s: &Snapshot,
        epoch: &str,
        effects: &mut Vec<Effect>,
    ) {
        let width = ui.available_width();
        theme::surface_frame(ui.style()).show(ui, |ui| {
            ui.set_width((width - 34.0).max(1.0));
            ui.set_min_height(300.0);
            theme::panel_header(ui, "분석 대상", Icon::Target, |_| {});
            theme::outlined_input(ui, &mut self.overview_query, "대상 검색 (도메인 또는 IP)");
            ui.add_space(8.0);
            let query = self.overview_query.to_lowercase();
            let targets = s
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
            self.overview_checks
                .retain(|id| s.get("analysis_targets", id).is_some_and(enabled));
            let narrow = ui.available_width() < 550.0;
            // egui's textless checkbox reserves a square of interact_size.y;
            // a narrower cell clips the idle outline at its right edge.
            let checkbox_width = ui.spacing().interact_size.y;
            let widths = if narrow {
                vec![
                    checkbox_width,
                    (ui.available_width() - checkbox_width - 84.0 - 16.0).max(40.0),
                    84.0,
                ]
            } else {
                vec![
                    checkbox_width,
                    (ui.available_width() - checkbox_width - 92.0 - 44.0 - 112.0 - 32.0).max(40.0),
                    92.0,
                    44.0,
                    112.0,
                ]
            };
            cells(ui, &widths, 28.0, |i, ui| {
                if i == 0 {
                    // No eligible rows must not look like an all-selected list.
                    let mut all = targets.iter().any(|t| enabled(t))
                        && targets
                            .iter()
                            .filter(|t| enabled(t))
                            .all(|t| self.overview_checks.contains(&t.header.id));
                    if theme::list_checkbox(ui, &mut all).changed() {
                        for t in &targets {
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
            for target in &targets {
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
        });
    }
    fn overview_recent(ui: &mut egui::Ui, s: &Snapshot, effects: &mut Vec<Effect>) {
        let width = ui.available_width();
        theme::surface_frame(ui.style()).show(ui, |ui| {
            ui.set_width((width - 34.0).max(1.0));
            ui.set_min_height(300.0);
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
            for conversation in conversations {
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
        });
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

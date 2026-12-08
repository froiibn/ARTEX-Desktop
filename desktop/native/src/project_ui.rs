//! Project and target views use persisted IDs, never address/name heuristics to
//! assign findings. Commands remain pinned to the generation that was painted.
use crate::{
    model::{Section, display_name, text},
    panes::Effect,
    theme::{self, BadgeTone, Icon},
};
use artex_core::{
    Expected, Record, Snapshot,
    project::{Mutation, ReportFilter, TargetRef},
};
use eframe::egui;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
#[path="project_overview.rs"]
mod overview;
#[path="project_report.rs"]
mod report;

#[derive(Default)]
pub(crate) struct ProjectUi {
    overview_query: String,
    overview_checks: BTreeSet<String>,
    /// Rows each overview card shows beyond its preview after "더보기".
    /// View state only: it is not stored and selects no record.
    overview_target_extra: usize,
    overview_recent_extra: usize,
    /// Height the taller of the two side-by-side overview cards needed in the
    /// last frame. Both cards are stretched to it so they end on one line.
    overview_card_height: f32,
    address: String,
    name: String,
    tab: usize,
    selections: BTreeMap<String, Vec<String>>,
    scope_drafts: BTreeMap<String, ScopeDraft>,
    report_drafts: BTreeMap<String, (String, Expected)>,
    selected_reports: BTreeMap<String, String>,
    report_sections: BTreeMap<String, Option<usize>>,
    report_filters: BTreeMap<String, ReportFilter>,
    pub body_pages: BTreeMap<String, (u64, Option<u64>, String)>,
    pub report_bodies: BTreeMap<String, (Value, String)>,
    pub pending: bool,
    pub read_only: bool,
}
struct ScopeDraft {
    mode: String,
    scheme: String,
    port: u16,
    path: String,
    subdomains: bool,
    expected: Expected,
}
impl ScopeDraft {
    fn from(target: &Record) -> Self {
        let p = &target.data["scope_policy"];
        Self {
            mode: text(p, "mode").into(),
            scheme: p["scheme"].as_str().unwrap_or("https").into(),
            port: p["port"]
                .as_u64()
                .and_then(|n| u16::try_from(n).ok())
                .unwrap_or(443),
            path: p["path"].as_str().unwrap_or("/").into(),
            subdomains: p["include_subdomains"] == true,
            expected: crate::model::expected(target),
        }
    }
}
/// Stored index of the target page's 종합 보고서 tab (see the tab list in
/// `ProjectUi::targets`, whose indices stay stable).
const REPORT_TAB: usize = 2;
/// Target of the most recently published report, when one is published and
/// its target still exists. The left menu and the overview counter open this
/// target's report; a draft or failed report is not a destination.
pub(crate) fn latest_published_report_target(s: &Snapshot) -> Option<&str> {
    s.records("target_reports")
        .into_iter()
        .filter(|r| r.data["state"] == "published")
        .max_by_key(|r| r.header.commit_seq.parse::<u64>().unwrap_or(0))
        .and_then(|r| r.data["target_id"].as_str())
        .filter(|id| s.get("analysis_targets", id).is_some())
}
fn target_of<'a>(s: &'a Snapshot, run: &Record) -> Option<&'a Record> {
    s.records("analysis_task_contexts").into_iter().find(|c| {
        run.data["task_id"]
            .as_str()
            .is_some_and(|id| c.data["task_id"] == id)
    })
}
/// Display name of a target's stored `kind` on its detail page. Target
/// normalization stores "ip" or "domain"; those two are named and any other
/// stored value is shown as it is. The caller keeps the stored word on hover.
fn target_kind_label(kind: &str) -> &str {
    match kind {
        "ip" => "IP",
        "domain" => "도메인",
        other => other,
    }
}
#[cfg(test)]
mod target_kind_tests {
    /// Only the two kinds the normalization writes are renamed; an unknown
    /// stored kind must reach the screen unchanged instead of being hidden.
    #[test]
    fn target_kind_chip_names_the_two_stored_kinds_and_passes_others_through() {
        assert_eq!(super::target_kind_label("ip"), "IP");
        assert_eq!(super::target_kind_label("domain"), "도메인");
        assert_eq!(super::target_kind_label("cidr"), "cidr");
        assert_eq!(super::target_kind_label(""), "");
    }
}
fn enabled(target: &Record) -> bool {
    target.data["lifecycle"] == "active" && target.data["inclusion"] == "included"
}
impl ProjectUi {
    pub fn scope_saved(&mut self, target: &str) {
        self.scope_drafts.remove(target);
    }
    fn scope_editor(&mut self, ui: &mut egui::Ui, target: &Record, effects: &mut Vec<Effect>) {
        ui.collapsing("현재 허용 범위",|ui|{ui.monospace(target.data["scope_policy"].to_string());let draft=self.scope_drafts.entry(target.header.id.clone()).or_insert_with(||ScopeDraft::from(target));ui.add_enabled_ui(!self.read_only&&!self.pending,|ui|{ui.horizontal_wrapped(|ui|{ui.selectable_value(&mut draft.mode,"host".into(),"호스트 전체");ui.selectable_value(&mut draft.mode,"url".into(),"URL 범위");});if draft.mode=="url"{ui.horizontal_wrapped(|ui|{egui::ComboBox::from_id_salt("scope-scheme").selected_text(&draft.scheme).show_ui(ui,|ui|{ui.selectable_value(&mut draft.scheme,"https".into(),"https");ui.selectable_value(&mut draft.scheme,"http".into(),"http");});ui.label("포트");ui.add(egui::DragValue::new(&mut draft.port).range(1..=u16::MAX));});crate::theme::field_row(ui,"허용 경로",|ui|{ui.add(crate::theme::line_edit(ui, &mut draft.path).desired_width(f32::INFINITY));});}if target.data["kind"]=="domain"{crate::theme::labeled_checkbox(ui,&mut draft.subdomains,"하위 도메인 포함");}if crate::theme::secondary_button(ui,"범위 저장 · 실행 정리 후 적용").clicked(){effects.push(Effect::ProjectPinned{action:Mutation::SetScope{target_id:target.header.id.clone(),policy:json!({"mode":draft.mode,"scheme":draft.scheme,"port":draft.port,"path":draft.path,"include_subdomains":draft.subdomains})},expected:vec![draft.expected.clone()]});}});if ui.button("현재 범위 다시 불러오기").clicked(){*draft=ScopeDraft::from(target);}ui.small("범위 변경은 실행과 외부 자원을 정리한 뒤 반영합니다. 다른 변경과 충돌하면 현재 범위를 다시 불러오세요.");});
    }

    #[cfg(test)]
    pub(crate) fn draft_target(&mut self, address: &str, name: &str) {
        self.address = address.into();
        self.name = name.into();
    }

    fn status(&self, ui: &mut egui::Ui, s: &Snapshot, target: &str) {
        let runs = s
            .records("agent_runs")
            .into_iter()
            .filter(|r| target_of(s, r).is_some_and(|c| c.data["target_id"] == target))
            .collect::<Vec<_>>();
        let active = runs
            .iter()
            .filter(|r| ["queued", "running", "waiting"].contains(&text(&r.data, "state")))
            .count();
        let pending = s
            .records("agent_deliveries")
            .into_iter()
            .filter(|d| d.data["state"] == "pending")
            .filter(|d| {
                let task = d.data["event_id"]
                    .as_str()
                    .and_then(|id| s.get("domain_events", id))
                    .and_then(|e| e.data["task_id"].as_str());
                task.is_some_and(|task| {
                    s.records("analysis_task_contexts")
                        .into_iter()
                        .any(|c| c.data["task_id"] == task && c.data["target_id"] == target)
                })
            })
            .count();
        let failed = runs
            .iter()
            .filter(|r| {
                ["failed", "cancelled", "interrupted", "recovery_required"]
                    .contains(&text(&r.data, "state"))
            })
            .count();
        let checks = s
            .records("target_observations")
            .into_iter()
            .filter(|r| r.data["target_id"] == target && r.data["kind"] == "check")
            .count();
        // Same five stored counts as before, as counters instead of one
        // run-on sentence. No count is derived or hidden here.
        theme::stat_row(ui, &[
            ("실행 중", active.to_string()),
            ("에이전트 응답 대기", pending.to_string()),
            ("저장 실행", runs.len().to_string()),
            ("실패·중단", failed.to_string()),
            ("검사 기록", checks.to_string()),
        ]);
        ui.small(if checks == 0 {
            "미검증 · 검사 기록이 없습니다. 발견 0건은 안전함을 뜻하지 않습니다."
        } else {
            "부분 검사 · 실행 종료와 검사 범위 전체 검증을 구분하세요."
        });
        // Five zeros alone do not say what to do next. Shown only while the
        // stored counts above are all empty; it names the existing button and
        // adds no state of its own.
        if runs.is_empty() && checks == 0 {
            ui.add_space(8.0);
            ui.weak("아직 이 대상의 분석 실행이 없습니다. 위의 ‘새 분석 대화’에서 분석을 시작할 수 있습니다.");
        }
    }
    pub fn targets(
        &mut self,
        ui: &mut egui::Ui,
        s: &Snapshot,
        target: Option<&Record>,
        effects: &mut Vec<Effect>,
    ) {
        let Some(t) = target else {
            ui.add_space(12.0);
            ui.label(crate::theme::strong_text(ui, "분석 대상 추가", crate::theme::TEXT_PAGE));
            ui.weak("도메인·IP·URL을 등록하고 대상별 검사와 보고서를 관리하세요.");
            ui.add_space(24.0);
            self.add_target_form(ui, effects);
            return;
        };
        let id = &t.header.id;
        let p = theme::palette(ui.visuals().dark_mode);
        ui.horizontal_wrapped(|ui| {
            theme::icon(ui, Icon::Target, 30.0);
            ui.label(crate::theme::strong_text(ui, text(&t.data, "canonical_address"), crate::theme::TEXT_PAGE));
            let kind = text(&t.data,"kind");
            let shown = target_kind_label(kind);
            let chip = theme::badge(ui, shown, BadgeTone::Neutral);
            if shown != kind { chip.on_hover_text(kind); }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button("대상 설정", |ui| {
                    ui.set_min_width(330.0);
                    ui.menu_button("새 대상 추가", |ui| self.add_target_form(ui,effects));
                    ui.separator();
                    crate::theme::strong_label(ui, "대상 설정");
                    self.target_controls(ui,s,t,effects);
                    self.scope_editor(ui,t,effects);
                });
                ui.add_enabled_ui(!self.read_only && enabled(t) && !self.pending, |ui| {
                    if theme::primary_button(ui,"새 분석 대화").on_hover_text("이 대상을 선택한 대화를 만듭니다. 요청을 전송하면 분석을 시작합니다.").clicked() {
                        effects.push(Effect::Project(Mutation::CreateConversation {
                            title:format!("{} 분석",display_name(t)),agent_key:"pentest".into(),profile_id:None,target_ids:vec![id.clone()],
                        }));
                    }
                });
            });
        });
        ui.label(egui::RichText::new(display_name(t)).color(p.muted));
        ui.add_space(18.0);
        ui.horizontal_wrapped(|ui| {
            // Persisted tab indices stay stable; only their presentation order
            // changes to put checks and the published report next to findings.
            for (i,name) in [(0,"개요"),(1,"발견 사항"),(4,"검사 내역"),(2,"종합 보고서"),(3,"자산")] {
                if theme::tab(ui,name,self.tab==i).clicked() { self.tab=i; }
            }
        });
        ui.separator();
        ui.add_space(16.0);
        self.target_tab(ui,s,t,effects);
    }
    fn add_target_form(&mut self,ui:&mut egui::Ui,effects:&mut Vec<Effect>) {
        ui.vertical(|ui| {
            ui.label("도메인·IP·URL");
            theme::outlined_input(ui,&mut self.address,"분석할 대상 주소");
            theme::outlined_input(ui,&mut self.name,"표시 이름 (선택)");
            if ui
                .add_enabled(
                    !self.read_only && !self.pending && !self.address.trim().is_empty(),
                    egui::Button::new("대상 추가"),
                )
                .clicked()
            {
                effects.push(Effect::Project(Mutation::AddTarget {
                    address: self.address.clone(),
                    name: self.name.clone(),
                }));
            }
        });
    }
    fn target_controls(&mut self,ui:&mut egui::Ui,s:&Snapshot,t:&Record,effects:&mut Vec<Effect>) {
        let id = &t.header.id;
        ui.small(format!("허용 범위 v{}",text(&t.data,"scope_revision")));
        self.status(ui, s, id);
        ui.horizontal_wrapped(|ui| {
            let mut include = t.data["inclusion"] == "included";
            if ui
                .add_enabled(
                    !self.read_only && !self.pending,
                    crate::theme::checkbox(&mut include, "분석 범위에 포함"),
                )
                .changed()
            {
                effects.push(Effect::Project(Mutation::SetInclusion {
                    target_id: id.clone(),
                    inclusion: if include { "included" } else { "excluded" }.into(),
                }));
            }
            let archived = t.data["lifecycle"] == "archived";
            if ui
                .add_enabled(
                    !self.read_only && !self.pending,
                    egui::Button::new(if archived {
                        "보관 해제"
                    } else {
                        "대상 보관"
                    }),
                )
                .clicked()
            {
                effects.push(Effect::Project(Mutation::ArchiveTarget {
                    target_id: id.clone(),
                    archived: !archived,
                }));
            }
            if ui
                .add_enabled(
                    !self.read_only && enabled(t) && !self.pending,
                    egui::Button::new("이 대상으로 대화 만들기"),
                )
                .clicked()
            {
                effects.push(Effect::Project(Mutation::CreateConversation {
                    title: format!("{} 분석", display_name(t)),
                    agent_key: "pentest".into(),
                    profile_id: None,
                    target_ids: vec![id.clone()],
                }));
            }
            if ui
                .add_enabled(
                    !self.read_only && !self.pending,
                    egui::Button::new("대상 실행 중지·정리"),
                )
                .clicked()
            {
                effects.push(Effect::Project(Mutation::Stop {
                    target_id: Some(id.clone()),
                    batch_id: None,
                    conversation_id: None,
                    force: false,
                }));
            }
        });
    }
    pub(crate) fn open_report_tab(&mut self) { self.tab=REPORT_TAB; }
    /// True while the target page shows its 종합 보고서 tab.
    pub(crate) fn report_tab_open(&self) -> bool { self.tab==REPORT_TAB }
    /// Leaves the report tab for the target summary. Any other tab is kept,
    /// so only the menu's 분석 대상 entry after 종합 보고서 changes the tab.
    pub(crate) fn leave_report_tab(&mut self) { if self.tab==REPORT_TAB { self.tab=0; } }
    fn target_tab(&mut self,ui:&mut egui::Ui,s:&Snapshot,t:&Record,effects:&mut Vec<Effect>) {
        let id=&t.header.id;
        match self.tab {
            0 => {
                self.status(ui,s,id);
                ui.add_space(16.0);
                for c in s
                    .records("analysis_task_contexts")
                    .into_iter()
                    .filter(|c| c.data["target_id"] == *id)
                {
                    ui.push_id(&c.header.id, |ui| {
                        ui.label(format!(
                            "분석 {} · 범위 {}",
                            text(&c.data, "batch_id"),
                            text(&c.data["scope_snapshot"], "scope_revision")
                        ));
                        for run in s
                            .records("agent_runs")
                            .into_iter()
                            .filter(|r| r.data["task_id"] == c.data["task_id"])
                        {
                            ui.label(format!("{} · {}", text(&run.data, "state"), run.header.id));
                            if crate::theme::secondary_button(ui, "실행 상세").clicked() {
                                effects.push(Effect::Select {
                                    section: Section::Sessions,
                                    id: run.header.id.clone(),
                                });
                            }
                        }
                        if let Some(conv) = c.data["conversation_id"].as_str() {
                            if crate::theme::secondary_button(ui, "대화 열기").clicked() {
                                effects.push(Effect::Select {
                                    section: Section::Chat,
                                    id: conv.into(),
                                });
                            }
                        }
                        ui.separator();
                    });
                }
            }
            1 => self.findings(ui, s, Some(id), effects),
            2 => self.reports(ui, s, t, effects),
            3 => {
                ui.small("발견된 자산은 별도의 분석 허용 대상이 아닙니다. 대상에 등록하거나 허용 범위를 명시적으로 수정한 뒤 분석하세요.");
                for obs in s.records("target_observations").into_iter().filter(|r| {
                    r.data["kind"] == "asset"
                        && (r.data["target_id"] == *id || r.data["intended_target_id"] == *id)
                }) {
                    ui.push_id(&obs.header.id, |ui| {
                        let host = text(&obs.data["source_snapshot"], "host");
                        ui.horizontal_wrapped(|ui| {
                            crate::theme::strong_label(ui, host);
                            ui.label(text(&obs.data["source_snapshot"], "asset_type"));
                            if let Some(asset) = obs.data["asset_id"]
                                .as_str()
                                .and_then(|id| s.get("assets", id))
                            {
                                if crate::theme::secondary_button(ui, "자산 상세").clicked() {
                                    effects.push(Effect::Select {
                                        section: Section::Assets,
                                        id: asset.header.id.clone(),
                                    });
                                }
                            }
                            if !host.is_empty()
                                && ui
                                    .add_enabled(
                                        !self.read_only && !self.pending,
                                        egui::Button::new("분석 대상으로 등록"),
                                    )
                                    .clicked()
                            {
                                effects.push(Effect::Project(Mutation::AddTarget {
                                    address: host.into(),
                                    name: String::new(),
                                }));
                            }
                        });
                        self.body(ui, &obs.header.id, &obs.data["payload"], effects);
                    });
                }
            }
            _ => {
                for obs in s
                    .records("target_observations")
                    .into_iter()
                    .filter(|r| r.data["target_id"] == *id || r.data["intended_target_id"] == *id)
                {
                    ui.collapsing(
                        format!(
                            "{} · {} · {}",
                            text(&obs.data, "kind"),
                            text(&obs.data, "outcome"),
                            text(&obs.data, "observed_at")
                        ),
                        |ui| {
                            ui.monospace(obs.data["source_snapshot"].to_string());
                            self.body(ui, &obs.header.id, &obs.data["payload"], effects);
                            ui.label(if obs.data["target_id"].is_null() {
                                "대상 미귀속 · 이 대상의 검사 완료로 계산하지 않음"
                            } else {
                                "대상 귀속 관측"
                            });
                        },
                    );
                }
            }
        }
    }
    pub fn findings(
        &mut self,
        ui: &mut egui::Ui,
        s: &Snapshot,
        target: Option<&str>,
        effects: &mut Vec<Effect>,
    ) {
        let mut count = 0;
        for link in s
            .records("finding_targets")
            .into_iter()
            .filter(|r| target.is_none_or(|id| r.data["target_id"] == id))
        {
            let Some(f) = s.get("findings", text(&link.data, "finding_id")) else {
                continue;
            };
            count += 1;
            ui.push_id(&link.header.id, |ui| {
                let name = s
                    .get("analysis_targets", text(&link.data, "target_id"))
                    .map(display_name)
                    .unwrap_or_default();
                egui::CollapsingHeader::new(format!(
                    "{} · {} · {}",
                    text(&link.data, "severity"),
                    display_name(f),
                    name
                ))
                .show(ui, |ui| {
                    ui.label(text(&f.data, "summary"));
                    if ui
                        .add_enabled(
                            !self.read_only && !self.pending,
                            egui::Button::new("이 대상의 발견 재검증"),
                        )
                        .clicked()
                    {
                        effects.push(Effect::Project(Mutation::RetestFinding {
                            link_id: link.header.id.clone(),
                            notes: String::new(),
                        }));
                    }
                    let mut status = text(&link.data, "status").to_string();
                    egui::ComboBox::from_id_salt("finding-status")
                        .selected_text(&status)
                        .show_ui(ui, |ui| {
                            for value in [
                                "pending",
                                "in_progress",
                                "confirmed",
                                "resolved",
                                "fixed",
                                "false_positive",
                                "ignored",
                                "duplicate",
                                "risk_accepted",
                            ] {
                                ui.selectable_value(&mut status, value.into(), value);
                            }
                        });
                    if status != text(&link.data, "status") && !self.read_only {
                        effects.push(Effect::Project(Mutation::SetFindingState {
                            link_id: link.header.id.clone(),
                            status: Some(status),
                            severity: None,
                            report: None,
                        }));
                    }
                    let mut severity = text(&link.data, "severity").to_owned();
                    egui::ComboBox::from_id_salt("target-severity")
                        .selected_text(&severity)
                        .show_ui(ui, |ui| {
                            for value in ["critical", "high", "medium", "low"] {
                                ui.selectable_value(&mut severity, value.into(), value);
                            }
                        });
                    if severity != text(&link.data, "severity") && !self.read_only {
                        effects.push(Effect::Project(Mutation::SetFindingState {
                            link_id: link.header.id.clone(),
                            status: None,
                            severity: Some(severity),
                            report: None,
                        }));
                    }
                    if let Some(source) = link.data["report"]["text"].as_str() {
                        ui.collapsing("대상별 상세 보고서 편집", |ui| {
                            let draft = self
                                .report_drafts
                                .entry(link.header.id.clone())
                                .or_insert_with(|| (source.into(), crate::model::expected(link)));
                            ui.add_enabled(
                                !self.read_only && !self.pending,
                                egui::TextEdit::multiline(&mut draft.0)
                                    .desired_rows(6)
                                    .desired_width(f32::INFINITY),
                            );
                            if ui
                                .add_enabled(
                                    !self.read_only && !self.pending,
                                    egui::Button::new("상세 보고서 저장"),
                                )
                                .clicked()
                            {
                                effects.push(Effect::ProjectPinned {
                                    action: Mutation::SetFindingState {
                                        link_id: link.header.id.clone(),
                                        status: None,
                                        severity: None,
                                        report: Some(draft.0.clone()),
                                    },
                                    expected: vec![draft.1.clone()],
                                });
                            }
                            if ui.button("저장된 보고서 다시 불러오기").clicked() {
                                *draft = (source.into(), crate::model::expected(link));
                            }
                        });
                    }
                    self.body(ui, &link.header.id, &link.data["report"], effects);
                });
            });
        }
        if count == 0 {
            ui.label("저장된 대상별 발견 사항이 없습니다. 검사 이력과 미검증 범위도 확인하세요.");
        }
    }
    fn body(&mut self, ui: &mut egui::Ui, id: &str, body: &Value, effects: &mut Vec<Effect>) {
        if let Some(source) = body["text"].as_str() {
            crate::markdown::show(ui, source);
        } else if body["blob"].is_object() {
            if let Some((cached, source)) = self
                .report_bodies
                .get(id)
                .filter(|(cached, _)| cached == body)
            {
                let _ = cached;
                if let Some((offset, next, total)) = self.body_pages.get(id) {
                    ui.small(format!("본문 페이지 · 시작 {offset} / 전체 {total} 바이트. 전체 원문은 내보내기를 사용하세요."));
                    if let Some(next) = next {
                        if crate::theme::secondary_button(ui, "다음 본문 페이지").clicked() {
                            effects.push(Effect::ProjectBody {
                                report_id: id.into(),
                                body: body.clone(),
                                offset: *next,
                            });
                        }
                    }
                    if *offset > 0 && crate::theme::secondary_button(ui, "처음 페이지").clicked()
                    {
                        effects.push(Effect::ProjectBody {
                            report_id: id.into(),
                            body: body.clone(),
                            offset: 0,
                        });
                    }
                }
                if self
                    .body_pages
                    .get(id)
                    .is_some_and(|(offset, next, _)| *offset > 0 || next.is_some())
                {
                    // Physical Blob pages may split a Markdown fence/table.
                    // Never parse an incomplete fragment as an independent
                    // document; complete inline/section Bodies still render.
                    ui.weak("긴 본문의 일부 페이지는 원문으로 표시합니다. 전체 문서는 Markdown 내보내기로 확인하세요.");
                    ui.add(
                        egui::Label::new(egui::RichText::new(source).monospace())
                            .wrap()
                            .selectable(true),
                    );
                } else {
                    crate::markdown::show(ui, source);
                }
            } else {
                ui.label("저장된 보고서 본문");
                if crate::theme::secondary_button(ui, "본문 불러오기").clicked() {
                    effects.push(Effect::ProjectBody {
                        report_id: id.into(),
                        body: body.clone(),
                        offset: 0,
                    });
                }
            }
        }
    }
    fn reports(&mut self, ui: &mut egui::Ui, s: &Snapshot, t: &Record, effects: &mut Vec<Effect>) {
        let id = &t.header.id;
        let mut reports = s
            .records("target_reports")
            .into_iter()
            .filter(|r| r.data["target_id"] == *id)
            .collect::<Vec<_>>();
        reports.sort_by_key(|r| std::cmp::Reverse(r.header.commit_seq.parse::<u64>().unwrap_or(0)));
        ui.horizontal(|ui| {
            ui.label(crate::theme::strong_text(ui, "종합 분석 보고서", crate::theme::TEXT_TITLE));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(r)=self.selected_reports.get(id).and_then(|rid|s.get("target_reports",rid)).or_else(||reports.first().copied()).filter(|r|r.data["state"]=="published") {
                if crate::theme::secondary_button(ui, "Markdown 내보내기").clicked() {
                    effects.push(Effect::ExportBody {
                        name: format!(
                            "target-report-{}.md",
                            r.data["revision"].as_str().unwrap_or("")
                        ),
                        body: r.data["markdown"].clone(),
                    });
                }
                }
                ui.menu_button("보고서 관리",|ui| {
                    ui.set_min_width(360.0); ui.set_max_width(460.0);
                    self.report_controls(ui,s,t,effects);
                    ui.separator(); crate::theme::strong_label(ui, "발행 이력");
        for r in &reports {
            let label = format!(
                "{} · 개정 {} · 기준 {} · {}",
                text(&r.data, "state"),
                text(&r.data, "revision"),
                text(&r.data, "source_read_seq"),
                text(&r.data, "captured_at")
            );
            if ui
                .selectable_label(self.selected_reports.get(id) == Some(&r.header.id), label)
                .clicked()
            {
                self.selected_reports
                    .insert(id.clone(), r.header.id.clone());
            }
        }
                });
            });
        });
        ui.weak("대상별 검사와 발견 사항, 개선 우선순위, 미검증 범위");
        ui.add_space(12.0);
        let selected = self
            .selected_reports
            .get(id)
            .and_then(|rid| s.get("target_reports", rid))
            .or_else(|| reports.first().copied());
        if let Some(r) = selected {
            if r.data["state"] == "published" {
                let latest = s
                    .records("target_observations")
                    .into_iter()
                    .filter(|o| o.data["target_id"] == *id || o.data["intended_target_id"] == *id)
                    .chain(
                        s.records("finding_targets")
                            .into_iter()
                            .filter(|l| l.data["target_id"] == *id),
                    )
                    .map(|r| r.header.commit_seq.parse::<u64>().unwrap_or(0))
                    .max()
                    .unwrap_or(0);
                if latest > text(&r.data, "source_read_seq").parse::<u64>().unwrap_or(0) {
                    ui.label("캡처 이후 새 결과가 있습니다. 최신 결과는 새 개정으로 발행하세요.");
                }
                // Publication is not proof of full analysis completion. Keep
                // that distinction visible above the immutable report body.
                ui.horizontal_wrapped(|ui| {
                    theme::badge(ui, "발행됨", BadgeTone::Success);
                    ui.weak("검사 범위와 미검증 항목을 함께 확인하세요.");
                });
                ui.add_space(16.0);
                self.published_report(ui,r,effects);
            } else {
                ui.label(format!("보고서 상태: {}", text(&r.data, "state")));
                if let Some(error) = r.data["error"].as_str() {
                    ui.label(error);
                }
                if ["failed", "cancelled", "interrupted"].contains(&text(&r.data, "state"))
                    && ui
                        .add_enabled(
                            !self.read_only && !self.pending,
                            egui::Button::new("캡처된 자료로 다시 생성"),
                        )
                        .clicked()
                {
                    effects.push(Effect::Project(Mutation::ResumeReport {
                        report_id: r.header.id.clone(),
                    }));
                }
                ui.small("생성 중 보고서는 발행본으로 표시하지 않습니다.");
            }
        } else {
            ui.add_space(24.0);
            ui.weak("아직 발행된 보고서가 없습니다. 보고서 관리에서 저장된 검사 결과를 발행하세요.");
        }
    }
    fn report_controls(&mut self,ui:&mut egui::Ui,s:&Snapshot,t:&Record,effects:&mut Vec<Effect>) {
        let id=&t.header.id;
        let filter = self.report_filters.entry(id.clone()).or_default();
        ui.collapsing("보고서 대상 기록 선택",|ui|{ui.small("전체 기록이 기본값입니다. 선택한 분석 요청 또는 기간으로 보고서를 좁힐 수 있습니다.");let batches=s.records("analysis_task_contexts").into_iter().filter(|c|c.data["target_id"]==*id).filter_map(|c|c.data["batch_id"].as_str()).collect::<std::collections::BTreeSet<_>>();for batch in batches{let mut selected=filter.batch_ids.iter().any(|id|id==batch);let name=s.get("analysis_batches",batch).map(|b|format!("{} · {}",text(&b.data,"requested_at"),text(&b.data,"state"))).unwrap_or_else(||batch.into());if ui.add_enabled(!self.read_only,crate::theme::checkbox(&mut selected,name)).changed(){if selected{filter.batch_ids.push(batch.into());}else{filter.batch_ids.retain(|id|id!=batch);}}}let mut since=filter.since.clone().unwrap_or_default();let mut until=filter.until.clone().unwrap_or_default();crate::theme::field_row(ui,"시작 시각 (선택)",|ui|{ui.add(crate::theme::line_edit(ui, &mut since).hint_text("ISO 8601 · 시차 포함"));});crate::theme::field_row(ui,"종료 시각 (선택)",|ui|{ui.add(crate::theme::line_edit(ui, &mut until).hint_text("ISO 8601 · 시차 포함"));});filter.since=(!since.trim().is_empty()).then_some(since);filter.until=(!until.trim().is_empty()).then_some(until);if ui.button("전체 기록으로 되돌리기").clicked(){*filter=ReportFilter::default();}});
        let filter = filter.clone();
        if ui.add_enabled_ui(
                !self.read_only && !self.pending && t.data["lifecycle"] == "active",
                |ui| theme::primary_button(ui, "현재 저장 결과로 보고서 발행"),
            ).inner.clicked()
        {
            effects.push(Effect::Project(Mutation::GenerateReport {
                target_id: id.clone(),
                filter,
            }));
        }
        ui.small("발행 시점의 검사·발견·실패·미검증 항목을 고정합니다. LLM이나 추가 검사를 실행하지 않습니다.");
    }
    fn published_report(&mut self, ui: &mut egui::Ui, report: &Record, effects: &mut Vec<Effect>) {
        let mut section = self.report_sections.get(&report.header.id).copied().flatten();
        let render = |this: &mut Self, ui: &mut egui::Ui, section: Option<usize>, effects: &mut Vec<Effect>| {
            if section.is_none() && this.report_summary(ui,report,effects) {
                // The reader puts actions and checks first. The exact original
                // Markdown (including capture provenance) remains available in
                // section navigation and byte-for-byte export.
                for i in [3] {
                    if let Some(content)=report.data["sections"].get(i) {
                        this.body(ui,&format!("{}:section-{i}",report.header.id),content,effects);
                        ui.add_space(14.0);
                    }
                }
                return;
            }
            let content = section.and_then(|i| report.data["sections"].get(i)).unwrap_or(&report.data["markdown"]);
            let key = section.map(|i| format!("{}:section-{i}", report.header.id)).unwrap_or_else(|| report.header.id.clone());
            this.body(ui, &key, content, effects);
        };
        if ui.available_width() >= 820.0 {
            let body_width = ui.available_width() - 200.0 - 2.0 * ui.spacing().item_spacing.x;
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(egui::vec2(body_width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    render(self, ui, section, effects);
                });
                ui.separator();
                ui.allocate_ui_with_layout(egui::vec2(190.0, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    Self::report_navigation(ui, &mut section, false);
                });
            });
        } else {
            Self::report_navigation(ui, &mut section, true);
            render(self, ui, section, effects);
        }
        self.report_sections.insert(report.header.id.clone(), section);
    }
    fn report_summary(&mut self,ui:&mut egui::Ui,report:&Record,effects:&mut Vec<Effect>)->bool {
        // Never use live project totals for an immutable historical report.
        // Large Blob manifests retain the existing verified body reader rather
        // than inventing a summary when the captured source is not inline.
        let Some(manifest)=report.data["manifest"]["text"].as_str().and_then(|v|serde_json::from_str::<Value>(v).ok()) else{return false;};
        let source=&manifest["source"];
        let Some(observations)=source["observations"].as_array() else{return false;};
        let checks=observations.iter().filter(|o|o["data"]["kind"]=="check").collect::<Vec<_>>();
        let completed=checks.iter().filter(|o|o["data"]["outcome"]=="completed").count();
        let gaps=checks.len()-completed;
        let findings=source["findings"].as_array().map(Vec::len).unwrap_or(0);
        ui.columns(4,|columns| {
            for (ui,(label,value,tone)) in columns.iter_mut().zip([
                ("저장 검사",checks.len(),BadgeTone::Neutral),
                ("실행 완료",completed,BadgeTone::Success),
                ("미완료 검사",gaps,BadgeTone::Warning),
                ("발견 사항",findings,BadgeTone::Warning),
            ]) {
                ui.weak(label);
                let p=theme::palette(ui.visuals().dark_mode);
                // A count of zero is not a result to flag. The tone colors the
                // number only once there is something behind it.
                let color=match tone {BadgeTone::Success if value>0=>p.success,BadgeTone::Warning if value>0=>p.warning,_=>p.text};
                ui.label(crate::theme::strong_text(ui, value.to_string(), crate::theme::TEXT_STAT).color(color));
            }
        });
        ui.add_space(10.0);
        ui.small("완료 수는 저장된 검사에 한정됩니다. 검사 계획 밖의 범위는 포함하지 않습니다.");
        if let Some(plan)=source["plan"].as_array().filter(|v|!v.is_empty()) {
            ui.collapsing("저장된 검사 목표",|ui|for goal in plan {
                let payload=&goal["data"]["payload"];
                ui.label(payload["summary"].as_str().or_else(||payload["text"].as_str()).unwrap_or("저장된 목표"));
            });
        }
        else {
            ui.colored_label(theme::palette(ui.visuals().dark_mode).warning,"저장된 검사 계획이 없습니다. 전체 완료율을 산출하지 않습니다.");
        }
        ui.add_space(18.0);
        self.report_evidence_tables(ui,report,source,effects);
        true
    }
    fn report_navigation(ui: &mut egui::Ui, section: &mut Option<usize>, compact: bool) {
        const SECTIONS: [&str; 4] = ["개요·검사 목표", "검사·관측 내역", "발견·개선 우선순위", "미검증 범위"];
        // These are the existing persisted section indices, not headings
        // guessed from Markdown; Blob paging and exact exports stay unchanged.
        let choices = |ui: &mut egui::Ui, section: &mut Option<usize>| {
            ui.selectable_value(section, None, "전체 보고서");
            for (i, name) in SECTIONS.into_iter().enumerate() {
                ui.selectable_value(section, Some(i), name);
            }
        };
        if compact {
            egui::ComboBox::from_id_salt("target-report-section")
                .selected_text(section.and_then(|i| SECTIONS.get(i).copied()).unwrap_or("전체 보고서"))
                .show_ui(ui, |ui| choices(ui, section));
        } else {
            crate::theme::strong_label(ui, "보고서 목차");
            ui.separator();
            choices(ui, section);
        }
    }
    pub fn chat_targets(
        &mut self,
        ui: &mut egui::Ui,
        s: &Snapshot,
        conv: Option<&Record>,
        effects: &mut Vec<Effect>,
    ) {
        let key = conv.map(|c| c.header.id.as_str()).unwrap_or("new");
        let ids = self.selections.entry(key.into()).or_insert_with(|| {
            conv.and_then(|c| c.data["project_target_defaults"].as_array())
                .into_iter()
                .flatten()
                .filter_map(|id| id.as_str().map(str::to_owned))
                .collect()
        });
        let label=if ids.is_empty() {"일반 대화 · 대상 선택".to_owned()} else {
            let names=ids.iter().filter_map(|id|s.get("analysis_targets",id)).map(|t|text(&t.data,"canonical_address")).collect::<Vec<_>>().join(", ");
            format!("대상 · {names}")
        };
        ui.menu_button(label, |ui| {
            ui.set_min_width(300.0); ui.set_max_width(440.0);
        ui.horizontal_wrapped(|ui| {
            crate::theme::strong_label(ui, if ids.is_empty() {
                "일반 대화"
            } else {
                "대상 분석"
            });
            for t in s
                .records("analysis_targets")
                .into_iter()
                .filter(|t| enabled(t) || ids.contains(&t.header.id))
                .collect::<Vec<_>>()
            {
                let mut selected = ids.contains(&t.header.id);
                if ui
                    .add_enabled(
                        !self.read_only,
                        crate::theme::checkbox(&mut selected, display_name(t)),
                    )
                    .changed()
                {
                    if selected {
                        ids.push(t.header.id.clone());
                    } else {
                        ids.retain(|id| id != &t.header.id);
                    }
                }
            }
            if let Some(c) = conv {
                if ui
                    .add_enabled(
                        !self.read_only && !self.pending,
                        egui::Button::new("기본 대상 저장"),
                    )
                    .clicked()
                {
                    effects.push(Effect::Project(Mutation::SetConversationDefaults {
                        conversation_id: c.header.id.clone(),
                        target_ids: ids.clone(),
                    }));
                }
                if ui
                    .add_enabled(
                        !self.read_only && !self.pending,
                        egui::Button::new("대화의 분석 중지·정리"),
                    )
                    .clicked()
                {
                    effects.push(Effect::Project(Mutation::Stop {
                        target_id: None,
                        batch_id: None,
                        conversation_id: Some(c.header.id.clone()),
                        force: false,
                    }));
                }
            }
        });
        ui.small(if ids.is_empty() {
            "대상을 선택하지 않으면 분석 요청을 만들지 않고 대화합니다."
        } else {
            "전송 시 선택한 대상별로 별도 실행합니다. 각 응답의 대상과 실행 상태를 확인하세요."
        });
        if let Some(c) = conv {
            if let Some(batch) = s
                .records("analysis_batches")
                .into_iter()
                .filter(|b| b.data["conversation_id"] == c.header.id)
                .max_by_key(|b| b.header.commit_seq.parse::<u64>().unwrap_or(0))
            {
                ui.label(format!(
                    "최근 분석: {} · 대상별 검사 내역은 분석 대상에서 확인하세요.",
                    text(&batch.data, "state")
                ));
                let contexts = s
                    .records("analysis_task_contexts")
                    .into_iter()
                    .filter(|ctx| ctx.data["batch_id"] == batch.header.id)
                    .collect::<Vec<_>>();
                for ctx in contexts {
                    let target = s
                        .get("analysis_targets", text(&ctx.data, "target_id"))
                        .map(display_name)
                        .unwrap_or_default();
                    let states = s
                        .records("agent_runs")
                        .into_iter()
                        .filter(|r| r.data["task_id"] == ctx.data["task_id"])
                        .map(|r| text(&r.data, "state").to_owned())
                        .collect::<Vec<_>>()
                        .join(", ");
                    ui.small(format!("{target} · {states}"));
                }
            }
        }
        });
    }
    pub fn chat_action(&self, method: &str, p: &Value, s: &Snapshot) -> Option<Mutation> {
        if method == "ui.stopConversation" {
            return Some(Mutation::Stop {
                target_id: None,
                batch_id: None,
                conversation_id: Some(text(p, "id").into()),
                force: false,
            });
        }
        if method == "ui.createConversation" {
            return Some(Mutation::CreateConversation {
                title: text(p, "title").into(),
                agent_key: text(p, "agent_key").into(),
                profile_id: p["llm_profile_id"]
                    .as_str()
                    .filter(|v| !v.is_empty())
                    .map(str::to_owned),
                target_ids: self.selections.get("new").cloned().unwrap_or_default(),
            });
        }
        if method == "ui.sendConversationMessage" {
            let id = text(p, "id");
            let ids = self.selections.get(id).cloned().unwrap_or_else(|| {
                s.get("conversations", id)
                    .and_then(|c| c.data["project_target_defaults"].as_array())
                    .into_iter()
                    .flatten()
                    .filter_map(|id| id.as_str().map(str::to_owned))
                    .collect()
            });
            let targets = ids
                .iter()
                .map(|id| TargetRef {
                    id: id.clone(),
                    scope_revision: s
                        .get("analysis_targets", id)
                        .map(|t| text(&t.data, "scope_revision").to_owned())
                        .unwrap_or_default(),
                })
                .collect();
            return Some(Mutation::SendMessage {
                conversation_id: id.into(),
                mode: if ids.is_empty() { "discuss" } else { "analyze" }.into(),
                targets,
                message: text(p, "message").into(),
                attachments: p["attachments"].as_array().cloned().unwrap_or_default(),
            });
        }
        None
    }
}

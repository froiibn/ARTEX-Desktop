//! Native reading tables over the published manifest. Never mix a historical
//! report with current findings, model output, or a newly inferred recommendation.
use super::*;

impl ProjectUi {
    pub(super) fn report_evidence_tables(
        &mut self,
        ui: &mut egui::Ui,
        report: &Record,
        source: &Value,
        effects: &mut Vec<Effect>,
    ) {
        ui.label(
            crate::theme::strong_text(ui, "발견 사항과 개선 우선순위", crate::theme::TEXT_SECTION),
        );
        let findings = source["findings"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let width = ui.available_width();
        theme::surface_frame(ui.style()).inner_margin(12).show(ui,|ui| {
            ui.set_width((width-26.0).max(1.0));
            if findings.is_empty() {
                ui.weak("저장된 발견 사항이 없습니다. 취약점이 없다는 결론은 아닙니다.");
                return;
            }
            let space=(ui.available_width()-16.0).max(1.0);
            let widths=[space*0.18,space*0.44,space*0.38];
            super::overview::cells(ui,&widths,28.0,|i,ui| {crate::theme::strong_label(ui, ["위험도","발견 사항","개선안"][i]);});
            ui.separator();
            for (index,item) in findings.iter().enumerate() {
                ui.push_id((&report.header.id,"captured-finding",index),|ui| {
                    let finding=&item["finding"]["data"];
                    let link=&item["link"]["data"];
                    super::overview::cells(ui,&widths,theme::REFERENCE_ROW,|i,ui|match i {
                        0=>{
                            let severity=text(link,"severity");
                            let (label,tone)=match severity {
                                "critical"=>("치명적",BadgeTone::Error),"high"=>("높음",BadgeTone::Error),
                                "medium"=>("보통",BadgeTone::Warning),"low"=>("낮음",BadgeTone::Neutral),
                                "info"=>("정보",BadgeTone::Neutral),_ =>(severity,BadgeTone::Neutral),
                            };
                            theme::badge(ui,label,tone).on_hover_text("발행 당시 저장된 위험도입니다. 별도의 우선순위 판정을 생성하지 않습니다.");
                        }
                        1=>{ui.add(egui::Label::new(text(finding,"name")).truncate()).on_hover_text(text(finding,"summary"));}
                        _=>{
                            let body=&link["report"];
                            if body["blob"].is_object() || body["text"].as_str().is_some_and(|v|!v.is_empty()) {
                                let stale=link["evidence_version"]!=link["report_evidence_version"];
                                ui.menu_button(if stale {"개선안 재확인"}else{"개선안 보기"},|ui| {
                                    ui.set_width(420.0);
                                    ui.small("발행 시점의 개별 발견 보고서 · 독립적인 분석 기록");
                                    ui.separator();
                                    if stale {ui.colored_label(theme::palette(ui.visuals().dark_mode).warning,"증거가 변경되어 상세 개선안 재확인이 필요합니다.");}
                                    // A captured report may be much taller than
                                    // a menu; keep all of it reachable in-window.
                                    egui::ScrollArea::vertical().id_salt((&report.header.id,index,"repair-reader"))
                                        .max_height(ui.ctx().content_rect().height()*0.6).show(ui,|ui| {
                                    self.body(ui,&format!("{}:finding-{index}",report.header.id),body,effects);
                                    ui.collapsing("저장 근거",|ui| {
                                        ui.monospace(format!("발견 {} · 연결 {}",text(&item["finding"]["header"],"id"),text(&item["link"]["header"],"id")));
                                        ui.label(format!("증거 버전 {} · 보고서 근거 버전 {}",text(link,"evidence_version"),text(link,"report_evidence_version")));
                                    });
                                    });
                                });
                            } else {ui.weak("개선안 미작성");}
                        }
                    });
                    ui.separator();
                });
            }
        });
        ui.add_space(18.0);
        ui.label(crate::theme::strong_text(ui, "검사 내역", crate::theme::TEXT_SECTION));
        let observations = source["observations"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let checks = observations
            .iter()
            .filter(|o| o["data"]["kind"] == "check")
            .collect::<Vec<_>>();
        let width = ui.available_width();
        theme::surface_frame(ui.style())
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_width((width - 26.0).max(1.0));
                if checks.is_empty() {
                    ui.weak("저장된 검사가 없습니다. 미검증 상태입니다.");
                    return;
                }
                let space = (ui.available_width() - 16.0).max(1.0);
                let widths = [space * 0.40, space * 0.22, space * 0.38];
                super::overview::cells(ui, &widths, 28.0, |i, ui| {
                    crate::theme::strong_label(ui, ["검사 항목", "결과", "확인 범위"][i]);
                });
                ui.separator();
                for observation in &checks {
                    let data = &observation["data"];
                    super::overview::cells(ui, &widths, theme::REFERENCE_ROW, |i, ui| match i {
                        0 => {
                            ui.add(
                                egui::Label::new(text(&data["source_snapshot"], "tool")).truncate(),
                            )
                            .on_hover_text(format!(
                                "{} · 실행 {}",
                                text(data, "observed_at"),
                                text(data, "source_run_id")
                            ));
                        }
                        1 => {
                            let (label, tone) = match text(data, "outcome") {
                                "completed" => ("완료", BadgeTone::Success),
                                "failed" => ("실패", BadgeTone::Error),
                                _ => ("미확정", BadgeTone::Warning),
                            };
                            theme::badge(ui, label, tone);
                        }
                        _ => {
                            let scope = data["actual_scope"]["url"]
                                .as_str()
                                .or_else(|| data["actual_scope"]["host"].as_str())
                                .unwrap_or("");
                            ui.add(egui::Label::new(scope).truncate())
                                .on_hover_text(scope);
                        }
                    });
                    ui.separator();
                }
            });
        ui.small("발행 당시 저장된 검사입니다. 전체 관측·시각·출처는 목차의 ‘검사·관측 내역’에서 확인하세요.");
        ui.add_space(18.0);
    }
}

//! Project library home. Storage paths are implementation details, not inputs.
use crate::{project_library::ProjectEntry, theme};
use eframe::egui::{self, RichText, Stroke};
use std::path::{Path, PathBuf};

pub(crate) enum Action {
    Create,
    Select(PathBuf),
    Refresh,
    Resume,
}

pub(crate) fn project_button(
    ui: &mut egui::Ui,
    item: &ProjectEntry,
    active: bool,
    busy: bool,
) -> egui::Response {
    render_project_button(ui, item, active, busy, false)
}
pub(crate) fn sidebar_project_button(
    ui: &mut egui::Ui,
    item: &ProjectEntry,
    active: bool,
    busy: bool,
) -> egui::Response {
    render_project_button(ui, item, active, busy, true)
}
fn render_project_button(
    ui: &mut egui::Ui,
    item: &ProjectEntry,
    active: bool,
    busy: bool,
    compact: bool,
) -> egui::Response {
    let subtitle = item.unavailable.as_deref().unwrap_or(if active {
        "현재 열려 있는 프로젝트"
    } else {
        "클릭하여 이어서 작업"
    });
    let p = theme::palette(ui.visuals().dark_mode);
    ui.add_enabled(
        !busy && item.unavailable.is_none(),
        egui::Button::new(
            RichText::new(if compact {
                if active {
                    format!("{} (열림)", item.name)
                } else {
                    item.name.clone()
                }
            } else {
                format!("{}\n{subtitle}", item.name)
            })
            .color(if active { p.selection_text } else { p.text }),
        )
        .frame(true)
        .fill(if active { p.selection } else { p.surface })
        .stroke(Stroke::new(
            1.0_f32,
            if active {
                p.accent
            } else {
                p.border.gamma_multiply(0.6)
            },
        ))
        .corner_radius(8)
        .min_size(egui::vec2(
            ui.available_width(),
            if compact { 34.0 } else { 54.0 },
        ))
        .wrap(),
    )
}

pub(crate) fn show(
    ui: &mut egui::Ui,
    name: &mut String,
    focus_name: &mut bool,
    projects: &[ProjectEntry],
    active: Option<&Path>,
    read_only: &mut bool,
    suspended: bool,
    can_resume: bool,
    busy: bool,
) -> Option<Action> {
    let mut action = None;
    let width = ui.available_width().min(960.0);
    let p = theme::palette(ui.visuals().dark_mode);
    egui::ScrollArea::vertical().id_salt("project-library-home").auto_shrink([false,false]).show(ui,|ui| {
        ui.add_space(32.0);
        ui.vertical_centered(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(width,0.0),egui::Layout::top_down(egui::Align::Min),|ui| {
                ui.label(RichText::new("ARTEX").size(18.0).color(p.accent));
                ui.heading("프로젝트");
                ui.weak("분석할 서비스를 프로젝트로 관리하고, 언제든 이어서 작업하세요.");
                ui.add_space(24.0);
                card(ui,|ui| {
                    ui.heading("새 프로젝트 만들기");
                    ui.weak("저장 위치는 앱이 관리합니다. 프로젝트 이름만 입력하세요.");
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        let create_width=130.0;
                        let edit_width=(ui.available_width()-create_width-ui.spacing().item_spacing.x).max(1.0);
                        let edit=ui.add_enabled_ui(!busy,|ui|ui.add_sized(egui::vec2(edit_width,40.0),
                            egui::TextEdit::singleline(name).id_salt("managed-project-name")
                                .margin(egui::vec2(10.0,9.0)).hint_text("예: 내 서비스 보안 점검"))).inner;
                        if *focus_name && !busy {
                            // Closing a project menu can retire focus at the
                            // end of its frame. Keep the request until the real
                            // editor acknowledges it after that popup closes.
                            if edit.has_focus() { *focus_name=false; }
                            else if !egui::Popup::is_any_open(ui.ctx()) {
                                edit.request_focus();ui.ctx().request_repaint();
                            }
                        }
                        if ui.add_enabled(!busy&&!name.trim().is_empty(),button(ui,"프로젝트 만들기",true)
                            .min_size(egui::vec2(create_width,38.0))).clicked() {action=Some(Action::Create);}
                    });
                });
                ui.add_space(24.0);
                ui.horizontal(|ui| {
                    ui.heading("기존 프로젝트");
                    ui.weak(format!("{}개",projects.len()));
                    if ui.add_enabled_ui(!busy,|ui|theme::secondary_button(ui,"목록 새로고침")).inner.clicked(){action=Some(Action::Refresh);}
                });
                ui.add_enabled_ui(!busy,|ui|theme::labeled_checkbox(ui,read_only,"읽기 전용으로 열기"));
                ui.add_space(10.0);
                if projects.is_empty() {
                    card(ui,|ui| {ui.label("아직 프로젝트가 없습니다.");ui.weak("위에서 첫 프로젝트를 만들어 시작하세요.");});
                }
                for item in projects {
                    ui.push_id(&item.path,|ui| {
                        if project_button(ui,item,active==Some(item.path.as_path()),busy).clicked(){action=Some(Action::Select(item.path.clone()));}
                    });
                    if let Ok(created)=chrono::DateTime::parse_from_rfc3339(&item.created_at) {
                        ui.small(format!("생성 {}",created.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S")));
                    }
                    ui.add_space(8.0);
                }
                if suspended {
                    ui.add_space(16.0);
                    ui.colored_label(p.warning,"절전으로 실행을 중지했습니다. 프로젝트를 다시 열어 상태를 확인하세요.");
                    if ui.add_enabled(can_resume&&!busy,button(ui,"중단한 프로젝트 다시 열기",false)).clicked(){action=Some(Action::Resume);}
                }
                if busy {ui.add_space(12.0);ui.horizontal(|ui|{ui.spinner();ui.label("프로젝트를 준비하고 있습니다…");});}
            });
        });
        ui.add_space(24.0);
    });
    action
}
fn card(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui)) {
    let p = theme::palette(ui.visuals().dark_mode);
    let width = ui.available_width();
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border.gamma_multiply(0.6)))
        .corner_radius(12)
        .inner_margin(20)
        .show(ui, |ui| {
            ui.set_width((width - 40.0).max(1.0));
            contents(ui);
        });
}
fn button(ui: &egui::Ui, label: &str, primary: bool) -> egui::Button<'static> {
    let p = theme::palette(ui.visuals().dark_mode);
    egui::Button::new(RichText::new(label.to_owned()).color(if primary {
        p.primary_text
    } else {
        p.text
    }))
    .frame(true)
    .fill(if primary { p.primary } else { p.surface })
    .stroke(Stroke::new(
        1.0_f32,
        if primary { p.accent } else { p.border },
    ))
    .corner_radius(8)
    .min_size(egui::vec2(0.0, 36.0))
    .wrap()
}

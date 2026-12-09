//! Reference-matched shell. Navigation emits the existing project transition
//! and Section actions; hidden technical controls remain in the application menu.
use super::*;
use crate::model::text;

impl NativeApp {
    pub(crate) fn reference_chat_header(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &artex_core::Snapshot,
        conversation: Option<&artex_core::Record>,
        effects: &mut Vec<Effect>,
    ) {
        let width = ui.available_width();
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(24, 12))
            .show(ui, |ui| {
                ui.set_width((width - 48.0).max(1.0));
                ui.horizontal(|ui| {
                    let title = conversation
                        .map(display_name)
                        .unwrap_or_else(|| "새 대화".into());
                    // Left-aligned like every other page title (`add_sized`
                    // centered it). The reserved width is unchanged, so the
                    // buttons keep their place at the right edge.
                    let size = egui::vec2((ui.available_width() - 130.0).max(80.0), 30.0);
                    ui.allocate_ui_with_layout(
                        size,
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_size(size);
                            ui.add(
                                egui::Label::new(crate::theme::strong_text(ui, title, crate::theme::TEXT_HEADING))
                                    .truncate(),
                            );
                        },
                    );
                    if conversation.is_some() && theme::secondary_button(ui, "상세").clicked() {
                        self.set_details_open(!self.details_open());
                    }
                    ui.menu_button("⋯", |ui| {
                        if let Some(c) = conversation {
                            if ui
                                .add_enabled(
                                    !self.handle.view().is_some_and(|v| v.workspace.read_only)
                                        && crate::panes::chat_can_stop(
                                            snapshot,
                                            Some(&c.header.id),
                                            None,
                                        ),
                                    egui::Button::new("응답 중지"),
                                )
                                .clicked()
                            {
                                effects.push(Effect::Command {
                                    method: "ui.stopConversation".into(),
                                    params: json!({"id":c.header.id}),
                                    expected: vec![crate::model::expected(c)],
                                });
                                ui.close();
                            }
                            if ui.button("기록 새로고침").clicked() {
                                effects.push(Effect::Query {
                                    method: "ui.conversationHistory".into(),
                                    params: json!({"id":c.header.id,"limit":100}),
                                });
                                ui.close();
                            }
                        }
                        self.reference_context_menu(ui);
                    });
                });
                self.project
                    .chat_targets(ui, snapshot, conversation, effects);
            });
        ui.separator();
    }
    pub(crate) fn reference_shell(&self) -> bool {
        self.handle
            .view()
            .is_none_or(|v| v.workspace.project_model_version == artex_core::project::MODEL_VERSION)
    }
    pub(crate) fn reference_context_menu(&mut self, ui: &mut egui::Ui) {
        let Some(view) = self.handle.view() else {
            return;
        };
        let bypass = workspace_bypass(&view.generation.snapshot);
        let pending = self
            .pending
            .values()
            .any(|p| bypass_pending(p, &view.workspace.scope));
        // The settings store has no project name to show, and Bypass is
        // consent given for one project, so those two entries are left out.
        let settings_only = self.settings_only();
        if !settings_only {
            ui.small(self.workspace_title(&view));
        }
        if ui
            .add_enabled(
                self.workspace_choices_enabled(),
                egui::Button::new("모든 프로젝트"),
            )
            .clicked()
        {
            self.choose(false);
            ui.close();
        }
        if ui
            .add_enabled(
                self.workspace_choices_enabled(),
                egui::Button::new("새 프로젝트"),
            )
            .clicked()
        {
            self.choose(true);
            ui.close();
        }
        ui.separator();
        if view.workspace.read_only {
            ui.weak("읽기 전용");
        }
        if !settings_only
            && ui
            .add_enabled(
                !view.workspace.read_only && !pending,
                egui::Button::new(if bypass {
                    "Bypass 끄기"
                } else {
                    "Bypass 켜기"
                }),
            )
            .clicked()
        {
            self.toggle_workspace_bypass(&view);
            ui.close();
        }
        if self.section == Section::Settings {
            if ui
                .selectable_label(!self.list_preferences.settings_records, "일반 설정")
                .clicked()
            {
                self.list_preferences.general_settings();
                self.selected.insert(Section::Settings, None);
                ui.close();
            }
            if ui
                .selectable_label(self.list_preferences.settings_records, "고급 레코드")
                .clicked()
            {
                self.list_preferences.advanced_settings();
                ui.close();
            }
        }
        if self.section.collection().is_some() && ui.button("목록 열기/접기").clicked() {
            let open = self.list_preferences.open(self.section);
            self.list_preferences.set_open(self.section, !open);
            ui.close();
        }
        // These project panes own their detail content in the main area;
        // NativeApp deliberately does not render a separate inspector there.
        if !matches!(self.section,Section::Targets|Section::Findings) && inspector_item(
            &view.generation.snapshot,
            self.section,
            self.selected.get(&self.section).and_then(Option::as_deref),
        )
        .is_some()
            && ui.button("상세").clicked()
        {
            self.set_details_open(!self.details_open());
            ui.close();
        }
        if self.management_available() && ui.button("추가 관리").clicked() {
            self.drawer.toggle(DrawerTab::Management);
            ui.close();
        }
        if ui.button("실행·변경 기록").clicked() {
            self.drawer.toggle(DrawerTab::Activity);
            ui.close();
        }
    }
    /// Directory of the settings store inside the app profile. It lies
    /// outside `projects/` and is never added to the recent list, so project
    /// discovery does not find it.
    pub(crate) fn settings_root(&self) -> PathBuf {
        self.profile.join("settings-project")
    }
    /// Whether the open store is the settings store rather than a project.
    pub(crate) fn settings_only(&self) -> bool {
        self.settings_store.as_ref().is_some_and(|root| {
            self.handle
                .view()
                .is_some_and(|view| &view.workspace.root == root)
        })
    }
    /// Whether 추가 관리 may be offered for the screen in front. Its
    /// operations belong to that screen. Over the settings store only the
    /// shared screens have any that apply (model list, MCP tool refresh, web
    /// search test and the like); the project list shown there has none.
    pub(crate) fn management_available(&self) -> bool {
        !self.settings_only()
            || (!self.project_home && SHARED_SETTINGS_SECTIONS.contains(&self.section))
    }
    /// Shows one of the shared configuration screens.
    ///
    /// These screens read the projection of the common settings in the open
    /// store, and a change is committed there before the common catalog is
    /// sealed (`shared_settings.rs`), so some store has to be open. With a
    /// project open that is the project, as before. Without one this opens a
    /// profile-owned store that exists only for this purpose (user decision
    /// 2026-12-09: the common settings were unreachable until a project
    /// existed). It goes through the ordinary Open action, so projection,
    /// recovery and the single writer are the ones every project uses, and
    /// the next project to open receives the settings the same way as today.
    pub(crate) fn open_shared_settings(&mut self, section: Section) {
        if self.handle.view().is_some() {
            self.navigate(section);
            return;
        }
        if workspace_choice_route(self.handle.status().phase, self.workspace_transition_pending())
            != WorkspaceChoiceRoute::OpenNow
        {
            self.workspace_choice_busy();
            return;
        }
        let path = self.settings_root();
        // Same marker project discovery uses. An existing store is opened as
        // it is; a damaged one reports its error and is never replaced by an
        // empty store.
        let mode = if path.join("project.json").is_file() {
            OpenMode::ProjectExisting
        } else {
            OpenMode::ProjectCreate { name: "공통 설정".into() }
        };
        self.settings_section = Some(section);
        self.submit(
            NativeAction::Open(OpenOptions { path: path.clone(), mode, read_only: false }),
            Purpose::Open(path),
        );
    }
    fn reference_settings(&mut self, ui: &mut egui::Ui) {
        let view = self.handle.view();
        ui.separator();
        // Without an open store the entries open the settings store first,
        // which is refused while another transition is in flight.
        ui.add_enabled_ui(view.is_some() || self.workspace_choices_enabled(), |ui| {
            egui::containers::menu::MenuButton::from_button(
                egui::Button::new("⚙  공통 설정").min_size(egui::vec2(ui.available_width(), 34.0)),
            )
            .ui(ui, |ui| {
                for section in SHARED_SETTINGS_SECTIONS {
                    if ui.button(section.label()).clicked() {
                        self.open_shared_settings(section);
                        ui.close();
                    }
                }
            })
            .0
            .on_disabled_hover_text(
                "프로젝트 전환이나 저장·정리가 끝나면 설정을 열 수 있습니다.",
            );
        });
        let model = view.as_ref().and_then(|v| {
            v.generation
                .records("llm_profiles")
                .into_iter()
                .find(|p| p.data["is_default"] == true)
                .cloned()
        });
        ui.horizontal(|ui| {
            let p = theme::palette(ui.visuals().dark_mode);
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
            ui.painter().circle_filled(
                rect.center(),
                3.0,
                if model.is_some() { p.success } else { p.muted },
            );
            ui.add(
                egui::Label::new(
                    RichText::new(
                        model
                            .map(|m| format!("기본 모델 · {}", display_name(&m)))
                            .unwrap_or_else(|| "모델 설정 필요".into()),
                    )
                    .small()
                    .color(p.muted),
                )
                .truncate(),
            )
            .on_hover_text("저장된 기본 모델 설정입니다. 실제 API 연결 성공을 뜻하지 않습니다.");
        });
    }
    pub(crate) fn draw_reference_navigation(&mut self, ctx: &egui::Context) {
        let view = self.handle.view();
        // The project library replaces the section list only while the library
        // itself is on screen. The overview of an open project is a section
        // like the others, so it keeps the section list and the project
        // switcher (user decision, 2026-12-08). Without an open project the
        // earlier rule is preserved unchanged.
        // The settings store is not a project either: next to its screens the
        // panel keeps listing the projects instead of project sections.
        let home = self.project_home
            || self.settings_only()
            || (view.is_none() && self.section == Section::Overview);
        let busy = !self.workspace_choices_enabled();
        let projects = self.projects.clone();
        let current = view.as_ref().map(|v| v.workspace.root.clone());
        let title = view
            .as_ref()
            .map(|v| self.workspace_title(v))
            .unwrap_or_else(|| "프로젝트 선택".into());
        egui::SidePanel::left("reference_navigation")
            .resizable(true)
            .default_width(theme::REFERENCE_SIDEBAR)
            .width_range(210.0..=300.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::palette(ctx.theme() == egui::Theme::Dark).panel)
                    .inner_margin(egui::Margin::symmetric(14, 18)),
            )
            .show(ctx, |ui| {
                theme::reference_content(ui);
                // Let the native panel layout reserve the footer first. It
                // must stay visible after visiting tall configuration screens,
                // independently of navigation content or the list beside it.
                egui::TopBottomPanel::bottom("reference-shared-settings")
                    .frame(egui::Frame::NONE)
                    .resizable(false)
                    .show_inside(ui, |ui| self.reference_settings(ui));
                egui::ScrollArea::vertical()
                    .id_salt("reference-navigation-scroll")
                    .max_height(ui.available_height())
                    .min_scrolled_height(0.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if home {
                            let p = theme::palette(ui.visuals().dark_mode);
                            if ui
                                .add_enabled(
                                    !busy,
                                    egui::Button::new(
                                        RichText::new("＋  새 프로젝트").color(p.primary_text),
                                    )
                                    .fill(p.primary)
                                    .min_size(egui::vec2(ui.available_width(), 42.0))
                                    .corner_radius(7),
                                )
                                .clicked()
                            {
                                self.choose(true);
                            }
                            ui.add_space(12.0);
                            let id = egui::Id::new("reference-project-filter");
                            let mut filter =
                                ctx.data_mut(|d| d.get_temp::<String>(id).unwrap_or_default());
                            theme::outlined_input(ui, &mut filter, "프로젝트 검색");
                            ctx.data_mut(|d| d.insert_temp(id, filter.clone()));
                            ui.add_space(16.0);
                            ui.small("최근 프로젝트");
                            for item in projects.iter().filter(|p| {
                                filter.is_empty()
                                    || p.name.to_lowercase().contains(&filter.to_lowercase())
                            }) {
                                ui.push_id(&item.path, |ui| {
                                    let active = current.as_ref() == Some(&item.path);
                                    if ui
                                        .add_enabled(
                                            !busy && item.unavailable.is_none(),
                                            // The row shows the bare name: the
                                            // list is headed "최근 프로젝트" and
                                            // holds nothing else, so a per-row
                                            // project glyph added no information
                                            // (user decision, 2026-12-08).
                                            egui::Button::selectable(
                                                active,
                                                item.name.as_str(),
                                            )
                                            .truncate()
                                            .min_size(egui::vec2(ui.available_width(), 42.0)),
                                        )
                                        .clicked()
                                    {
                                        self.select_project(item.path.clone());
                                    }
                                });
                            }
                            if projects.is_empty() {
                                ui.weak("아직 프로젝트가 없습니다.");
                            }
                        } else {
                            ui.horizontal(|ui| {
                                theme::icon(ui, Icon::Workspace, 24.0);
                                ui.label(crate::theme::strong_text(ui, "ARTEX", crate::theme::TEXT_SECTION));
                            });
                            ui.add_space(16.0);
                            ui.small("프로젝트");
                            egui::containers::menu::MenuButton::from_button(
                                egui::Button::new(RichText::new(title.clone()).strong())
                                    .min_size(egui::vec2(ui.available_width(), 38.0)),
                            )
                            .ui(ui, |ui| {
                                if ui
                                    .add_enabled(!busy, egui::Button::new("모든 프로젝트"))
                                    .clicked()
                                {
                                    self.choose(false);
                                    ui.close();
                                }
                                if ui
                                    .add_enabled(!busy, egui::Button::new("새 프로젝트"))
                                    .clicked()
                                {
                                    self.choose(true);
                                    ui.close();
                                }
                                ui.separator();
                                for item in &projects {
                                    if ui
                                        .add_enabled(
                                            !busy && item.unavailable.is_none(),
                                            egui::Button::new(&item.name),
                                        )
                                        .clicked()
                                    {
                                        self.select_project(item.path.clone());
                                        ui.close();
                                    }
                                }
                            });
                            ui.add_space(20.0);
                            let primary = [
                                Section::Overview,
                                Section::Targets,
                                Section::Chat,
                                Section::Sessions,
                                Section::Findings,
                                Section::Approvals,
                            ];
                            // The per-target report is a tab of the 분석 대상
                            // screen and had no entry of its own, so it was
                            // hard to find. While that tab is shown the
                            // report entry is the selected one, not 분석 대상.
                            let report_view = self.section == Section::Targets
                                && self.project.report_tab_open();
                            for section in primary {
                                let active = self.section == section
                                    && !(section == Section::Targets && report_view);
                                if navigation_button(ui, section, active).clicked() {
                                    if section == Section::Targets {
                                        self.project.leave_report_tab();
                                    }
                                    self.navigate(section);
                                }
                                if section == Section::Findings
                                    && navigation_entry(ui, "종합 보고서", Icon::Files, report_view)
                                        .on_hover_text("분석 대상별 종합 보고서")
                                        .clicked()
                                {
                                    self.open_target_report();
                                }
                            }
                            ui.add_space(16.0);
                            ui.separator();
                            egui::CollapsingHeader::new("고급 도구")
                                .id_salt("reference-advanced-nav")
                                .default_open(!primary.contains(&self.section))
                                .show(ui, |ui| {
                                    for (_, sections) in NAVIGATION_GROUPS {
                                        for section in *sections {
                                            if primary.contains(section)
                                                || *section == Section::Tasks
                                            {
                                                continue;
                                            }
                                            if navigation_button(
                                                ui,
                                                *section,
                                                self.section == *section,
                                            )
                                            .clicked()
                                            {
                                                self.navigate(*section);
                                            }
                                        }
                                    }
                                });
                        }
                    });
            });
    }
    /// Opens the 분석 대상 screen on its 종합 보고서 tab. The report belongs to
    /// one target: the selected target is kept, otherwise the target of the
    /// most recently published report, otherwise the first listed target.
    /// With no target at all the screen shows its add-target form. Selection
    /// and tab are view state; nothing is written.
    pub(crate) fn open_target_report(&mut self) {
        if let Some(view) = self.handle.view() {
            let snapshot = &view.generation.snapshot;
            let selected = self
                .selected
                .get(&Section::Targets)
                .cloned()
                .flatten()
                .filter(|id| snapshot.get("analysis_targets", id).is_some());
            let target = selected
                .or_else(|| {
                    crate::project_ui::latest_published_report_target(snapshot).map(str::to_owned)
                })
                .or_else(|| {
                    records(snapshot, Section::Targets, "")
                        .first()
                        .map(|record| record.header.id.clone())
                });
            if let Some(id) = target {
                self.selected.insert(Section::Targets, Some(id));
            }
        }
        self.project.open_report_tab();
        self.navigate(Section::Targets);
    }
    pub(crate) fn draw_reference_status(&mut self, ctx: &egui::Context) {
        let status = self.handle.status();
        egui::TopBottomPanel::bottom("reference_status")
            .exact_height(24.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::palette(ctx.theme() == egui::Theme::Dark).panel)
                    .inner_margin(egui::Margin::symmetric(14, 2)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().interact_size.y = 18.0;
                ui.spacing_mut().button_padding.y = 0.0;
                ui.horizontal(|ui| {
                    let view = self.handle.view();
                    // Match the existing lifecycle labels. Background reads
                    // are not running analysis or a pending user mutation.
                    let text=match status.phase {
                        ServicePhase::Closed=>"프로젝트 선택",
                        ServicePhase::Opening=>"프로젝트 여는 중",
                        ServicePhase::Closing=>"저장·종료 중",
                        ServicePhase::Shutdown=>"종료",
                        ServicePhase::RecoveryRequired=>"복구 필요",
                        ServicePhase::Ready if view.as_ref().is_some_and(|v|v.workspace.read_only)=>"읽기 전용",
                        ServicePhase::Ready if self.pending.values().any(|p|!background_observation(p))=>"처리 중",
                        ServicePhase::Ready=>"저장됨",
                    };
                    ui.small(text).on_hover_text(
                        view.map(|v| format!("저장 세대 {}", v.generation.commit_seq))
                            .unwrap_or_default(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button(if self.error.is_some() {
                                "오류·실행 기록"
                            } else {
                                "실행·변경 기록"
                            })
                            .clicked()
                        {
                            self.drawer.toggle(DrawerTab::Activity);
                        }
                    });
                });
            });
    }
    pub(crate) fn draw_reference_objects(
        &mut self,
        ctx: &egui::Context,
        snapshot: &artex_core::Snapshot,
        read_only: bool,
    ) {
        if !self.list_preferences.open(self.section) {
            return;
        }
        egui::SidePanel::left("reference_section_objects")
            .resizable(true)
            .default_width(theme::REFERENCE_LIST)
            .width_range(208.0..=340.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::palette(ctx.theme() == egui::Theme::Dark).panel)
                    .inner_margin(egui::Margin::symmetric(12, 18)),
            )
            .show(ctx, |ui| {
                theme::reference_content(ui);
                ui.horizontal(|ui| {
                    ui.label(crate::theme::strong_text(ui, self.section.label(), crate::theme::TEXT_SECTION));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled_ui(!read_only, |ui| theme::primary_button(ui, "＋"))
                            .inner
                            .on_hover_text("새 항목")
                            .clicked()
                        {
                            self.selected.insert(self.section, None);
                            self.list_preferences.selected(self.section);
                        }
                        if self.section==Section::Chat {
                            ui.menu_button("⋯", |ui| {
                                self.panes.object_batch_toolbar(ui, snapshot, self.section);
                            });
                        }
                    });
                });
                ui.add_space(10.0);
                let response = theme::outlined_input(
                    ui,
                    &mut self.search,
                    if self.section == Section::Chat {
                        "대화 검색…"
                    } else {
                        "대상 검색…"
                    },
                );
                if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F)) {
                    response.request_focus();
                }
                ui.add_space(12.0);
                egui::ScrollArea::vertical()
                    .id_salt(("reference-records", self.section))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let rows = records(snapshot, self.section, &self.search);
                        if rows.is_empty() {
                            ui.weak("표시할 항목이 없습니다.");
                        }
                        for record in rows {
                            let selected =
                                self.selected.get(&self.section).and_then(Option::as_deref)
                                    == Some(&record.header.id);
                            let label = if self.section == Section::Targets {
                                text(&record.data, "canonical_address").to_owned()
                            } else if self.section == Section::Chat {
                                let targets = record.data["project_target_defaults"]
                                    .as_array()
                                    .into_iter()
                                    .flatten()
                                    .filter_map(|id| {
                                        id.as_str()
                                            .and_then(|id| snapshot.get("analysis_targets", id))
                                    })
                                    .map(|t| text(&t.data, "canonical_address"))
                                    .collect::<Vec<_>>()
                                    .join(", ");
                                format!(
                                    "{}\n{}{}{}",
                                    display_name(record),
                                    targets,
                                    if targets.is_empty() { "" } else { " · " },
                                    crate::panes::presentation_short_time(
                                        &record.header.updated_at
                                    )
                                )
                            } else {
                                list_presentation_name(snapshot, self.section, record)
                            };
                            if object_list_row(
                                ui,
                                &mut self.panes,
                                snapshot,
                                self.section,
                                record,
                                selected,
                                &label,
                            )
                            .clicked()
                            {
                                self.selected
                                    .insert(self.section, Some(record.header.id.clone()));
                                self.panes.projection.clear();
                                self.list_preferences.selected(self.section);
                            }
                            ui.add_space(4.0);
                        }
                    });
            });
    }
}

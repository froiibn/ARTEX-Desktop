use crate::{
    forms::{
        Forms,
        operations::{OperationSubmission, SourceOperations},
    },
    graph::Graph,
    model::{NAVIGATION_GROUPS, Section, display_name, records, selected_record},
    panes::{Effect, Panes},
    tray::{NativeTray, TrayAction},
};
use artex_core::{Error, Expected, Result};
use artex_host::{LaunchListener, ProfileInstanceLock, SecretVault};
use artex_native_core::lifecycle::{NativePower, PowerNotice};
use artex_native_core::{
    NativeAction, NativeCommand, NativeFileArea, NativeQuery, NativeReadView, NativeTicket,
    OpenMode, OpenOptions, Service, ServiceConfig, ServiceHandle, ServicePhase, WorkspaceScope,
    gateway::NativeGateway,
};
use eframe::egui::{self, RichText, Vec2};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

#[path = "workbench.rs"]
mod workbench;
pub use workbench::DrawerTab;
#[cfg(test)]
pub(crate) use workbench::{
    CompactToolbarPresentation, compact_toolbar, drawer_panel, drawer_scroll,
};

#[derive(Clone)]
enum Purpose {
    ProjectPrepare { action:artex_core::project::Mutation, expected:Vec<Expected>, pinned:NativeReadView, scope:WorkspaceScope },
    ProjectCommand { action:artex_core::project::Mutation, scope:WorkspaceScope },
    ProjectBody { report_id:String, body:Value, offset:u64, scope:WorkspaceScope },
    Prepare {
        method: String,
        params: Value,
        expected: Vec<Expected>,
        pinned: NativeReadView,
        scope: WorkspaceScope,
        then: Box<Purpose>,
    },
    Open(PathBuf),
    Command {
        method: String,
        params: Value,
        section: Section,
        selected: Option<String>,
        scope: WorkspaceScope,
    },
    FormsSave {
        token: Option<String>,
        scope: WorkspaceScope,
    },
    FormsModelTest {
        token: Option<String>,
        scope: WorkspaceScope,
    },
    Projection {
        method: String,
        params: Value,
        section: Section,
        selected: Option<String>,
        scope: WorkspaceScope,
        form_token: Option<String>,
    },
    NativeOperation {
        token: String,
        scope: WorkspaceScope,
        mutation: bool,
    },
    Secret {
        target: String,
        scope: WorkspaceScope,
    },
    Checkpoint,
    BypassToggle {
        scope: WorkspaceScope,
        enabled: bool,
    },
    Close,
    Suspend,
    Shutdown,
    FileRead {
        path: String,
        scope: WorkspaceScope,
    },
    FileWrite {
        path: String,
        scope: WorkspaceScope,
        submitted: String,
    },
    SkillFileSave {
        token: String,
        file_token: u64,
        scope: WorkspaceScope,
        submitted: String,
    },
    SourceOperation {
        method: String,
        token: String,
        scope: WorkspaceScope,
    },
    SourceBody {
        token: String,
        path: Vec<String>,
        scope: WorkspaceScope,
    },
    SourceSecret {
        token: String,
        target: String,
        scope: WorkspaceScope,
    },
    StageFile {
        purpose: String,
        scope: WorkspaceScope,
    },
    SaveFile {
        token: String,
        scope: WorkspaceScope,
    },
    ReleaseFile,
    ExportFile {
        name: String,
        scope: WorkspaceScope,
    },
}
pub struct NativeApp {
    service: Option<Service>,
    pub handle: ServiceHandle,
    power: NativePower,
    suspended: bool,
    last_workspace: Option<PathBuf>,
    last_read_only: bool,
    power_warning_recorded: bool,
    _instance: Arc<ProfileInstanceLock>,
    launch: LaunchListener,
    tray: NativeTray,
    background: bool,
    tray_warning_recorded: bool,
    incoming_workspace: Option<OpenOptions>,
    next_workspace: Option<OpenOptions>,
    pub section: Section,
    selected: BTreeMap<Section, Option<String>>,
    pub panes: Panes,
    forms: Forms,
    source_operations: SourceOperations,
    graph: Graph,
    project:crate::project_ui::ProjectUi,
    pending: HashMap<NativeTicket, Purpose>,
    recent: Vec<PathBuf>,
    projects: Vec<crate::project_library::ProjectEntry>,
    project_home: bool,
    /// Root of the profile-owned settings store while it is the open store;
    /// see `open_shared_settings`. It is storage for the shared configuration
    /// screens only and is never presented as a project.
    settings_store: Option<PathBuf>,
    /// Screen to show once the settings store has opened.
    settings_section: Option<Section>,
    project_name_focus: bool,
    project_open_read_only: bool,
    profile: PathBuf,
    workspace_name: String,
    search: String,
    error: Option<Error>,
    notices: VecDeque<String>,
    analysis_status: crate::analysis_status::StatusTracker,
    analysis_notice: Option<String>,
    close_confirmation: bool,
    exit_after_close: bool,
    allow_exit: bool,
    last_query: Instant,
    pub screenshot: Option<PathBuf>,
    pub smoke: bool,
    pub smoke_target: Section,
    pub smoke_report: bool,
    pub smoke_dock: Option<DrawerTab>,
    pub smoke_dialog: bool,
    pub smoke_trash: bool,
    pub smoke_about: bool,
    pub smoke_hold_until: Option<PathBuf>,
    smoke_hold_released: bool,
    smoke_about_started: Option<Instant>,
    smoke_final_started: Option<Instant>,
    smoke_about_settled: bool,
    smoke_started: Instant,
    smoke_sections: Vec<Section>,
    // Retain actual render-time scope after orderly close releases the service.
    smoke_scope: Option<String>,
    smoke_final_requested: bool,
    command_read: Option<NativeReadView>,
    smoke_capture: bool,
    smoke_management: Option<Value>,
    smoke_launch_requests: Vec<Value>,
    skill_catalog: Vec<Value>,
    drawer: workbench::DrawerState,
    inspector_preferences: BTreeMap<Section, bool>,
    list_preferences: workbench::ListPreferences,
    about_open: bool,
    navigation_reveal: bool,
}
impl NativeApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        profile: PathBuf,
        workspace: Option<OpenOptions>,
        smoke: bool,
        screenshot: Option<PathBuf>,
        instance: Arc<ProfileInstanceLock>,
    ) -> Result<Self> {
        configure(&cc.egui_ctx);
        let vault = Arc::new(SecretVault::default());
        let host_profile = profile.clone();
        let factory: artex_native_core::HostFactory = Arc::new(move |workspace| {
            Ok(Arc::new(NativeGateway::open_with_profile(
                workspace,
                vault.clone(),
                &host_profile,
            )?))
        });
        let ctx = cc.egui_ctx.clone();
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || ctx.request_repaint());
        let service = Service::spawn_with_profile(ServiceConfig {
            host_factory: Some(factory),
            wake_ui: Some(wake.clone()),
        }, &profile)?;
        let handle = service.handle();
        let power = NativePower::start(handle.clone(), wake.clone());
        let foreground = cc.egui_ctx.clone();
        let launch = instance.start_launch_listener(Arc::new(move || {
            foreground.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            foreground.send_viewport_cmd(egui::ViewportCommand::Focus);
            foreground.request_repaint();
        }))?;
        let tray = NativeTray::new(wake);
        let preferences = std::fs::read(profile.join("native-ui-preferences.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .unwrap_or_default();
        let background = preferences["close_to_tray"] == true;
        cc.egui_ctx
            .set_theme(if preferences["dark_theme"].as_bool().unwrap_or(true) {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            });
        let (recent, mut library_error) = match crate::project_library::read_recent(&profile) {
            Ok(recent) => (recent, None), Err(error) => (vec![], Some(error)),
        };
        let projects = match crate::project_library::load(&profile, &recent) {
            Ok(projects) => projects,
            Err(error) => { library_error = Some(error); vec![] },
        };
        let mut forms = Forms::default();
        forms.set_allowed_operations(Forms::all_known_operations());
        let mut app = Self {
            service: Some(service),
            handle,
            power,
            suspended: false,
            last_workspace: None,
            last_read_only: false,
            power_warning_recorded: false,
            _instance: instance,
            launch,
            tray,
            background,
            tray_warning_recorded: false,
            incoming_workspace: None,
            next_workspace: None,
            section: Section::Overview,
            selected: BTreeMap::new(),
            panes: Panes::default(),
            forms,
            source_operations: SourceOperations::default(),
            graph: Graph::default(),
            project:Default::default(),
            pending: HashMap::new(),
            recent,
            projects,
            project_home: true,
            settings_store: None,
            settings_section: None,
            project_name_focus: true,
            project_open_read_only: false,
            profile,
            workspace_name: String::new(),
            search: String::new(),
            error: library_error,
            notices: VecDeque::new(),
            analysis_status: crate::analysis_status::StatusTracker::default(),
            analysis_notice: None,
            close_confirmation: false,
            exit_after_close: false,
            allow_exit: false,
            last_query: Instant::now(),
            screenshot,
            smoke,
            smoke_target: Section::Overview,
            smoke_report:false,
            smoke_dock: None,
            smoke_dialog: false,
            smoke_trash: false,
            smoke_about: false,
            smoke_hold_until: None,
            smoke_hold_released: false,
            smoke_about_started: None,
            smoke_final_started: None,
            smoke_about_settled: false,
            smoke_started: Instant::now(),
            smoke_sections: Vec::new(),
            smoke_scope: None,
            smoke_final_requested: false,
            command_read: None,
            smoke_capture: false,
            smoke_management: None,
            smoke_launch_requests: Vec::new(),
            skill_catalog: Vec::new(),
            drawer: workbench::DrawerState::default(),
            inspector_preferences: BTreeMap::new(),
            list_preferences: workbench::ListPreferences::default(),
            about_open: false,
            navigation_reveal: true,
        };
        if let Some(options) = workspace {
            let path = options.path.clone();
            app.submit(NativeAction::Open(options), Purpose::Open(path));
        }
        Ok(app)
    }
    fn submit(&mut self, action: NativeAction, purpose: Purpose) {
        match self.handle.try_submit(action) {
            Ok(ticket) => {
                self.pending.insert(ticket, purpose);
            }
            Err(error) => self.failed(&purpose, error),
        }
    }
    fn command(
        &mut self,
        method: String,
        params: Value,
        expected: Vec<Expected>,
        purpose: Purpose,
    ) {
        if let Some(scope) = self.handle.scope() {
            let Some(pinned) = self.command_read.clone().or_else(|| self.handle.view()) else {
                return;
            };
            // A new foreground command owns its pending/error presentation.
            // Keep the previous failure in Activity instead of attributing an
            // old settings validation error to a new conversation request.
            if let Some(previous) = self.error.take() {
                self.notices.push_back(format!(
                    "이전 오류 기록 · {} · {}: {}",
                    previous.details["native_operation"].as_str().unwrap_or("이전 작업"),
                    previous.code, previous.message
                ));
            }
            self.submit(
                NativeAction::Query {
                    scope: scope.clone(),
                    query: NativeQuery::Prepare {
                        method: method.clone(),
                        params: params.clone(),
                    },
                },
                Purpose::Prepare {
                    method,
                    params,
                    expected,
                    pinned,
                    scope,
                    then: Box::new(purpose),
                },
            );
        }
    }
    fn query(&mut self, method: String, mut params: Value) {
        // Close can be queued before the service publishes Closing. Prevent
        // timers and editor hydration from enqueueing a lookup behind it.
        if self.handle.status().phase != ServicePhase::Ready
            || self.pending.values().any(|purpose| {
                matches!(
                    purpose,
                    Purpose::Close | Purpose::Suspend | Purpose::Shutdown
                )
            })
        {
            return;
        }
        let Some(scope) = self.handle.scope() else {
            return;
        };
        let selected = self.selected.get(&self.section).cloned().flatten();
        self.panes.pin_history_request(&method, &mut params);
        let requested = params.clone();
        let form_token = params["_form_token"].as_str().map(str::to_owned);
        if let Some(object) = params.as_object_mut() {
            for key in [
                "_form_token",
                "_form_path",
                "_file_token",
                "_pane_token",
                "_pane_target",
            ] {
                object.remove(key);
            }
        }
        if self.pending.values().any(|p|matches!(p,Purpose::Projection{method:m,params:p,scope:s,..}if *m==method&&*p==requested&&*s==scope)){return;}
        let action = if method == "ui.readSkillFile" {
            NativeAction::FileRead {
                scope: scope.clone(),
                area: NativeFileArea::Resources,
                path: format!(
                    "skills/{}/{}",
                    params["name"].as_str().unwrap_or(""),
                    params["file"].as_str().unwrap_or("")
                ),
            }
        } else if method == "native.skill.meta.read" {
            NativeAction::SkillMetaRead {
                scope: scope.clone(),
                name: params["name"].as_str().unwrap_or("").into(),
            }
        } else {
            let query = if method == "native.report.page" {
                NativeQuery::BodyPage {
                    body: params["body"].clone(),
                    offset: params["offset"].as_u64().unwrap_or(0),
                }
            } else if method == "native.body.read" {
                NativeQuery::Body {
                    body: params
                        .get("body")
                        .cloned()
                        .unwrap_or_else(|| json!({"text":null,"blob":params["reference"]})),
                }
            } else {
                NativeQuery::Feature {
                    method: method.clone(),
                    params: params.clone(),
                }
            };
            NativeAction::Query {
                scope: scope.clone(),
                query,
            }
        };
        self.submit(
            action,
            Purpose::Projection {
                method,
                params: requested,
                section: self.section,
                selected,
                scope,
                form_token,
            },
        );
    }
    fn poll(&mut self, ctx: &egui::Context) {
        for action in self.tray.poll() {
            match action {
                TrayAction::Show => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayAction::Quit => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    self.request_close(true);
                }
            }
        }
        if !self.tray_warning_recorded {
            if let Some(reason) = self.tray.error() {
                self.notices.push_back(format!(
                    "트레이 상태: {reason}. 창을 닫으면 정상 종료합니다."
                ));
                self.tray_warning_recorded = true;
            }
        }
        for request in self.launch.poll() {
            self.smoke_launch_requests.push(json!({"request_id":request.request_id,"workspace":request.workspace,"read_only":request.read_only}));
            if self.smoke_launch_requests.len() > 32 {
                self.smoke_launch_requests.remove(0);
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            if let Some(path) = request.workspace {
                if self.handle.view().is_some_and(|v| {
                    v.workspace.root == path && v.workspace.read_only == request.read_only
                }) {
                    continue;
                }
                let options = OpenOptions {
                    path: path.clone(),
                    mode: OpenMode::ProjectExisting,
                    read_only: request.read_only,
                };
                if self.handle.status().phase == ServicePhase::Closed {
                    self.submit(NativeAction::Open(options), Purpose::Open(path));
                } else {
                    self.confirm_project_switch(options);
                }
            } else {
                self.notices.push_back(
                    "ARTEX 창을 활성화했습니다. 새 프로젝트는 프로젝트 메뉴에서 만드세요.".into(),
                );
            }
        }
        self.panes.set_context(
            self.section,
            self.selected.get(&self.section).and_then(Option::as_deref),
        );
        self.power.tick();
        for notice in self.power.drain_notices() {
            self.power_notice(notice);
        }
        for completion in self.handle.drain_completions() {
            let Some(purpose) = self.pending.remove(&completion.ticket) else {
                continue;
            };
            match completion.result {
                Ok(reply) => match purpose {
                    Purpose::ProjectPrepare {action,expected:draft,pinned,scope}=>{
                        if self.handle.scope().as_ref()!=Some(&scope){continue;}
                        let expected=serde_json::from_value::<Vec<Expected>>(reply.value["expected"].clone()).map_err(Error::from).and_then(|required|merge_pinned_expected(draft,required,&pinned.generation.snapshot));
                        match expected {Ok(expected)=>self.submit(NativeAction::ProjectTarget{scope:scope.clone(),command:artex_native_core::NativeProjectCommand{id:artex_core::new_id("command"),expected,action:action.clone()}},Purpose::ProjectCommand{action,scope}),Err(e)=>self.failed(&Purpose::ProjectCommand{action,scope},e)}
                    }
                    Purpose::ProjectCommand {action,scope}=>{
                        if self.handle.scope().as_ref()!=Some(&scope){continue;}
                        if let Some(id)=reply.value["conversation_id"].as_str(){if matches!(action,artex_core::project::Mutation::CreateConversation{..}|artex_core::project::Mutation::RetestFinding{..}){self.section=Section::Chat;self.selected.insert(Section::Chat,Some(id.into()));}}
                        if let Some(id)=reply.value["target_id"].as_str(){self.selected.insert(Section::Targets,Some(id.into()));}
                        if let artex_core::project::Mutation::SendMessage{conversation_id,message,attachments,..}=&action {self.panes.set_command_result_for_params("ui.sendConversationMessage",&json!({"id":conversation_id,"message":message,"attachments":attachments}),Some(conversation_id),reply.value.clone());}
                        if let artex_core::project::Mutation::SetScope{target_id,..}=&action{self.project.scope_saved(target_id);}
                        self.project.pending=false;
                        if reply.value["existing"]==true{self.notices.push_back("이미 등록된 대상입니다. 기존 허용 범위를 유지합니다. 범위를 바꾸려면 대상의 허용 범위 편집을 사용하세요.".into());}else{self.notices.push_back(format!("프로젝트 요청 반영 · {}",action.name()));}
                    }
                    Purpose::ProjectBody {report_id,body,offset,scope}=>{if self.handle.scope().as_ref()==Some(&scope){if let Some(value)=reply.value["text"].as_str(){self.project.body_pages.insert(report_id.clone(),(offset,reply.value["next_offset"].as_str().and_then(|n|n.parse().ok()),reply.value["total_length"].as_str().unwrap_or("0").to_owned()));self.project.report_bodies.insert(report_id,(body,value.into()));}}}
                    Purpose::Prepare {
                        method,
                        params,
                        expected,
                        pinned,
                        scope,
                        then,
                    } => {
                        if self.handle.scope().as_ref() != Some(&scope) {
                            continue;
                        }
                        let result = serde_json::from_value::<Vec<Expected>>(
                            reply.value["expected"].clone(),
                        )
                        .map_err(Error::from)
                        .and_then(|required| {
                            merge_pinned_expected(expected, required, &pinned.generation.snapshot)
                        });
                        match result {
                            Ok(expected) => self.submit(
                                NativeAction::Command {
                                    scope,
                                    command: NativeCommand::new(method, params, expected),
                                },
                                *then,
                            ),
                            Err(error) => self.failed(&then, error),
                        }
                    }
                    Purpose::Open(path) => {
                        // The settings store is not a project: it stays out
                        // of the project list and is not what a resume after
                        // suspension returns to.
                        let settings = path == self.settings_root();
                        let preserve_drafts = !settings
                            && self.suspended
                            && self.last_workspace.as_ref() == Some(&path);
                        if settings {
                            self.settings_store =
                                self.handle.view().map(|v| v.workspace.root.clone());
                            // Opening another store resets the forms below,
                            // so drafts kept for a suspended project are gone
                            // and its later reopening must not claim them.
                            self.suspended = false;
                        } else {
                            self.settings_store = None;
                            self.last_workspace = Some(path.clone());
                            self.last_read_only =
                                self.handle.view().is_some_and(|v| v.workspace.read_only);
                            self.suspended = false;
                            if let Err(error) = crate::project_library::remember(&self.profile, &mut self.recent, &path) {
                                self.notices.push_back(error.message);
                                if !self.recent.contains(&path) { self.recent.insert(0, path.clone()); }
                            }
                            self.refresh_projects();
                            self.notices.push_back("프로젝트를 열었습니다.".into());
                        }
                        self.project_home = false;
                        if preserve_drafts {
                            self.notices.push_back("절전 전 초안을 유지했습니다. 중단된 요청 결과를 확인하고 충돌한 항목은 명시적으로 다시 불러오세요.".into());
                        } else {
                            self.forms = Forms::default();
                            self.forms
                                .set_allowed_operations(Forms::all_known_operations());
                            self.panes = Panes::default();
                            self.source_operations = SourceOperations::default();
                            self.graph = Graph::default();
                            self.project=Default::default();
                            self.selected.clear();
                        }
                        self.skill_catalog.clear();
                        self.command_read = None;
                        if settings {
                            self.section =
                                self.settings_section.take().unwrap_or(Section::Models);
                        }
                    }
                    Purpose::Projection {
                        method,
                        params,
                        section,
                        selected,
                        scope,
                        form_token,
                    } => {
                        if self.handle.scope().as_ref() != Some(&scope) {
                            continue;
                        }
                        if method == "ui.skills" {
                            self.skill_catalog = reply
                                .value
                                .as_array()
                                .or_else(|| reply.value["skills"].as_array())
                                .cloned()
                                .unwrap_or_default();
                        }
                        if let Some(token) = &form_token {
                            let projected = if method == "native.body.read" {
                                json!({"_form_path":params["_form_path"],"text":reply.value})
                            } else if method == "ui.readSkillFile" {
                                json!({"_file_token":params["_file_token"],"content":reply.value["content"],"revision":reply.value["sha256"]})
                            } else {
                                json!({"result":reply.value,"read_versions":reply.read_versions})
                            };
                            self.forms.set_projection_for(token, &method, &projected);
                            continue;
                        }
                        if self.section != section
                            || self.selected.get(&section).cloned().flatten() != selected
                        {
                            if let Some(token) = reply.value["file_capability"].as_str() {
                                self.submit(
                                    NativeAction::ReleaseFile {
                                        scope,
                                        token: token.into(),
                                    },
                                    Purpose::ReleaseFile,
                                );
                            }
                            continue;
                        }
                        let projected = if method == "native.body.read" {
                            json!({"_form_path":params["_form_path"],"text":reply.value})
                        } else if method == "ui.readSkillFile" {
                            json!({"_file_token":params["_file_token"],"content":reply.value["content"],"revision":reply.value["sha256"]})
                        } else {
                            json!({"result":reply.value,"read_versions":reply.read_versions})
                        };
                        if let Some(token) = form_token {
                            self.forms.set_projection_for(&token, &method, &projected);
                        } else if params.get("_pane_token").is_none() {
                            self.forms.set_projection(&method, &projected);
                        }
                        if let Some(token) = params["_pane_token"].as_str() {
                            if method == "ui.report" {
                                self.panes.site_report_read_seq(token, reply.read_seq);
                            }
                            let value = if method == "native.body.read" {
                                json!({"target":params["_pane_target"],"text":reply.value})
                            } else {
                                reply.value
                            };
                            let file_capability =
                                value["file_capability"].as_str().map(str::to_owned);
                            let accepted = self.panes.set_projection_for(
                                &method,
                                token,
                                value,
                                reply.read_versions,
                            );
                            if !accepted {
                                if let Some(token) = file_capability {
                                    self.submit(
                                        NativeAction::ReleaseFile { scope, token },
                                        Purpose::ReleaseFile,
                                    );
                                }
                            }
                        } else {
                            self.panes.set_projection(&method, reply.value);
                        }
                    }
                    Purpose::NativeOperation {
                        token,
                        scope,
                        mutation,
                    } => {
                        if self.handle.scope().as_ref() == Some(&scope)
                            && reply.scope.as_ref() == Some(&scope)
                        {
                            self.panes.set_native_result(&token, &reply.value);
                            if mutation {
                                if let Some(view) = self.handle.view() {
                                    for section in
                                        [Section::Chat, Section::Tasks, Section::Archives]
                                    {
                                        let invalid = self
                                            .selected
                                            .get(&section)
                                            .and_then(Option::as_deref)
                                            .is_some_and(|id| {
                                                selected_record(
                                                    &view.generation.snapshot,
                                                    section,
                                                    Some(id),
                                                )
                                                .is_none()
                                            });
                                        if invalid {
                                            self.selected.insert(section, None);
                                        }
                                    }
                                }
                                self.notices.push_back(
                                    "요청을 처리했습니다. 실행 정리와 삭제 결과를 확인하세요."
                                        .into(),
                                );
                            }
                        }
                    }
                    Purpose::Secret { target, scope } => {
                        if self.handle.scope().as_ref() == Some(&scope) {
                            let reference =
                                reply.value.get("reference").cloned().unwrap_or(reply.value);
                            let persistent = SecretVault::persistent(&reference);
                            let model_secret=serde_json::from_str::<Value>(&target).ok().is_some_and(|v|v["collection"]=="llm_profiles");
                            self.forms.set_secret_reference(&target, reference);
                            self.notices.push_back(if persistent&&model_secret{"API 키를 OS 저장소에 보관했습니다."}else if persistent{"자격 증명을 OS 저장소에 보관했습니다. 설정 저장으로 적용하세요."}else{"자격 증명은 이번 앱 실행 동안만 보관됩니다. 앱을 다시 열면 재입력해야 합니다."}.into());
                        }
                    }
                    Purpose::FormsSave { token, scope } => {
                        if self.handle.scope().as_ref() == Some(&scope) {
                            if let Some(token) = token {
                                let active=self.forms.active_token()==Some(token.as_str());
                                let selected=self.handle.view().and_then(|view|self.forms.acknowledge_model_saved_for(&token,&reply.value,&view.generation,reply.read_seq));
                                match selected {
                                    Some(Some(id))=>{if active&&self.section==Section::Models {self.selected.insert(Section::Models,Some(id));}},
                                    Some(None)=>{}, // LLM conflict is already reported; preserve that draft.
                                    None=>self.forms.acknowledge_saved_for(&token),
                                }
                            }
                        }
                        self.notices.push_back("설정을 저장했습니다.".into());
                    }
                    Purpose::FormsModelTest { token, scope } => {
                        if self.handle.scope().as_ref() == Some(&scope) {
                            if let Some(token) = token {
                                self.forms.set_model_test_result_for(&token, &reply.value);
                            }
                        }
                    }
                    Purpose::SkillFileSave {
                        token,
                        file_token,
                        scope,
                        submitted,
                    } => {
                        if self.handle.scope().as_ref() == Some(&scope) {
                            if let Some(sha) = reply.value["sha256"].as_str() {
                                self.forms.set_skill_file_saved_content(
                                    &token, file_token, sha, &submitted,
                                );
                            }
                        }
                        self.notices.push_back("Skill 파일을 저장했습니다.".into());
                    }
                    Purpose::SourceOperation {
                        method,
                        token,
                        scope,
                    } => {
                        if self.handle.scope().as_ref() == Some(&scope) {
                            let file_capability =
                                reply.value["file_capability"].as_str().map(str::to_owned);
                            if !self
                                .source_operations
                                .result(&scope, &token, &method, reply.value)
                            {
                                if let Some(token) = file_capability {
                                    self.submit(
                                        NativeAction::ReleaseFile { scope, token },
                                        Purpose::ReleaseFile,
                                    );
                                }
                            }
                            if let Some(id)=self.selected.get(&Section::Chat).cloned().flatten().filter(|id|self.handle.view().is_some_and(|v|selected_record(&v.generation,Section::Chat,Some(id)).is_none())) {
                                self.panes.invalidate_history(&[id]);self.selected.insert(Section::Chat,None);
                            }
                        }
                    }
                    Purpose::SourceBody { token, path, scope } => {
                        if self.handle.scope().as_ref() == Some(&scope) {
                            if let Some(text) = reply.value.as_str() {
                                self.source_operations.body_result(
                                    &scope,
                                    &token,
                                    &path,
                                    text.into(),
                                );
                            } else {
                                self.failed(
                                    &Purpose::SourceBody { token, path, scope },
                                    Error::new(
                                        "EXTERNAL_FAILURE",
                                        "본문 조회 결과가 문자열이 아닙니다.",
                                    ),
                                );
                            }
                        }
                    }
                    Purpose::SourceSecret {
                        token,
                        target,
                        scope,
                    } => {
                        if self.handle.scope().as_ref() == Some(&scope)
                            && self.source_operations.owns_token(&token)
                        {
                            let reference =
                                reply.value.get("reference").cloned().unwrap_or(reply.value);
                            let persistent = SecretVault::persistent(&reference);
                            if self
                                .source_operations
                                .secret_result(&scope, &target, reference)
                            {
                                self.notices.push_back(if persistent{"자격 증명을 OS 저장소에 보관했습니다. 변경 실행으로 적용하세요."}else{"자격 증명은 이번 앱 실행 동안만 보관됩니다. 다시 열면 재입력해야 합니다."}.into());
                            }
                        }
                    }
                    Purpose::StageFile { purpose, scope } => {
                        if self.handle.scope().as_ref() == Some(&scope) {
                            self.panes.set_staged_file(&purpose, reply.value);
                        }
                    }
                    Purpose::ExportFile { name, scope } => {
                        if self.handle.scope().as_ref() == Some(&scope) {
                            if let Some(token) = reply.value["file_capability"].as_str() {
                                self.effects(vec![Effect::SaveStagedFile {
                                    token: token.into(),
                                    name,
                                }]);
                            } else {
                                self.error = Some(Error::new(
                                    "EXTERNAL_FAILURE",
                                    "내보내기 파일 참조가 없습니다.",
                                ));
                            }
                        }
                    }
                    Purpose::SaveFile { token, scope } => {
                        self.notices.push_back("내보내기를 완료했습니다.".into());
                        if self.handle.scope().as_ref() == Some(&scope) {
                            self.submit(
                                NativeAction::ReleaseFile { scope, token },
                                Purpose::ReleaseFile,
                            );
                        }
                    }
                    Purpose::ReleaseFile => {}
                    Purpose::Command {
                        method,
                        params,
                        section,
                        selected,
                        scope,
                    } => {
                        // Admission/commit success is not analysis completion.
                        self.notices.push_back(format!("요청 반영: {method}"));
                        if self.handle.scope().as_ref() == Some(&scope) {
                            self.panes.set_command_result_for_params(
                                &method,
                                &params,
                                selected.as_deref(),
                                reply.value.clone(),
                            );
                        }
                        if self.handle.scope().as_ref() == Some(&scope)
                            && self.section == section
                            && self.selected.get(&section).cloned().flatten() == selected
                        {
                            self.panes.set_projection(&method, reply.value.clone());
                            if method == "ui.createConversation" {
                                if let Some(id) = reply.value["id"].as_str() {
                                    self.section = Section::Chat;
                                    self.selected.insert(Section::Chat, Some(id.into()));
                                }
                            }
                            if method == "ui.createTask" {
                                if let Some(id) = reply.value["task_id"]
                                    .as_str()
                                    .or_else(|| reply.value["id"].as_str())
                                {
                                    self.section = Section::Tasks;
                                    self.selected.insert(Section::Tasks, Some(id.into()));
                                }
                            }
                        }
                    }
                    Purpose::Checkpoint => {
                        self.notices.push_back("체크포인트를 저장했습니다.".into())
                    }
                    Purpose::BypassToggle { scope, enabled } => {
                        if self.handle.scope().as_ref() == Some(&scope) {
                            self.notices.push_back(if enabled {
                                "프로젝트 Bypass 켜짐: 앱 내부 도구 실행 승인을 생략합니다.".into()
                            } else {
                                "프로젝트 Bypass 꺼짐: 도구 실행 승인 정책을 적용합니다.".into()
                            });
                        }
                    }
                    Purpose::FileRead { path, scope } => {
                        if self.handle.scope().as_ref() == Some(&scope)
                            && self.panes.file_path == path
                        {
                            self.panes.set_projection("native.file.read", reply.value);
                        }
                    }
                    Purpose::FileWrite {
                        path,
                        scope,
                        submitted,
                    } => {
                        if self.handle.scope().as_ref() == Some(&scope)
                            && self.panes.file_path == path
                        {
                            self.panes.file_dirty = self.panes.file_text != submitted;
                            self.panes.file_revision =
                                reply.value["sha256"].as_str().map(str::to_owned);
                            self.panes.file_loaded = Some(path);
                        }
                        self.notices.push_back("파일을 저장했습니다.".into());
                    }
                    Purpose::Close => {
                        self.project_home = true;
                        self.settings_store = None;
                        self.selected.clear();
                        self.command_read = None;
                        self.skill_catalog.clear();
                        self.forms = Forms::default();
                        self.panes = Panes::default();
                        self.source_operations = SourceOperations::default();
                        self.graph = Graph::default();
                        if self.exit_after_close {
                            self.submit(NativeAction::Shutdown, Purpose::Shutdown);
                        } else if let Some(options) = self.next_workspace.take() {
                            let path = options.path.clone();
                            self.submit(NativeAction::Open(options), Purpose::Open(path));
                        }
                    }
                    Purpose::Suspend => {
                        self.settings_store = None;
                        self.command_read = None;
                        self.forms.retire_async_operations();
                        self.panes.retire_async_operations();
                        self.source_operations.retire_async_operations();
                        self.notices.push_back(
                            "절전 전 실행 정리와 저장이 완료됐습니다. 자동 재실행은 하지 않습니다."
                                .into(),
                        );
                    }
                    Purpose::Shutdown => {
                        self.allow_exit = true;
                        if let Some(service) = self.service.take() {
                            if let Err(error) = service.join() {
                                self.error = Some(error);
                                self.allow_exit = false;
                            }
                        }
                        // The library start screen has no active section list.
                        // Publish its final report only after confirmed shutdown too.
                        if self.smoke_capture || !self.smoke_sections.is_empty() {
                            self.write_smoke_report(self.smoke_capture);
                        }
                        if self.allow_exit {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                },
                Err(error) => {
                    let failure = if let Purpose::Prepare { then, .. } = &purpose {
                        then.as_ref()
                    } else {
                        &purpose
                    };
                    self.failed(failure, error);
                }
            }
        }
        let events = self.handle.drain_events();
        if events.resync_required {
            self.notices
                .push_back("변경 이벤트를 합쳤습니다. 최신 저장 세대를 표시합니다.".into());
        }
        for event in events.events.into_iter().rev().take(10) {
            self.notices.push_back(
                event.record.data["kind"]
                    .as_str()
                    .map_or("객체 변경", event_label)
                    .into(),
            );
        }
        if self.handle.status().phase == ServicePhase::Ready {
            if let Some(view) = self.handle.view() {
                for notice in self.analysis_status.observe(
                    &view.workspace.scope.workspace_id,
                    &view.workspace.scope.engine_epoch,
                    &view.generation.snapshot,
                ) {
                    self.analysis_notice = Some(notice.clone());
                    self.notices.push_back(notice);
                }
            }
        } else {
            self.analysis_status.clear();
            self.analysis_notice = None;
        }
        while self.notices.len() > 40 {
            self.notices.pop_front();
        }
    }
    fn failed(&mut self, purpose: &Purpose, mut error: Error) {
        // A timer lookup queued before a confirmed deletion may finish after
        // it. Retire that history only; genuine query failures remain visible.
        if let Purpose::Projection{method,params,scope,..}=purpose {
            if method=="ui.conversationHistory" && error.code=="NOT_FOUND" && self.handle.scope().as_ref()==Some(scope) {
                if let Some(id)=params["id"].as_str().filter(|id|self.handle.view().is_some_and(|v|v.generation.get("conversations",id).is_none())) {self.panes.invalidate_history(&[id.to_owned()]);return;}
            }
        }
        if let Purpose::ProjectPrepare{action,..}|Purpose::ProjectCommand{action,..}=purpose {self.project.pending=false;if let artex_core::project::Mutation::SendMessage{conversation_id,..}=action{self.panes.set_command_error_for("ui.sendConversationMessage",Some(conversation_id),&error.code,&error.message);}}

        if let Purpose::NativeOperation { token, scope, .. } = purpose {
            if self.handle.scope().as_ref() == Some(scope) {
                self.panes
                    .set_native_error(token, &error.code, &error.message);
            }
            return;
        }
        let failure = if let Purpose::Prepare { then, .. } = purpose {
            then.as_ref()
        } else {
            purpose
        };
        match failure {
            Purpose::SourceOperation {
                method,
                token,
                scope,
            } => {
                #[cfg(all(test,windows))]
                println!("ACCEPT_SOURCE_FAILURE method={method} code={} required={}",error.code,error.details["required"]);
                if self.handle.scope().as_ref() == Some(scope) {
                    self.source_operations
                        .error(scope, token, method, &error.code, &error.message);
                }
            }
            Purpose::SourceBody { token, scope, path } => {
                if self.handle.scope().as_ref() == Some(scope) {
                    self.source_operations.body_error(
                        scope,
                        token,
                        path,
                        &error.code,
                        &error.message,
                    );
                }
            }
            Purpose::SourceSecret {
                scope,
                target,
                token,
            } => {
                if self.handle.scope().as_ref() == Some(scope)
                    && self.source_operations.owns_token(token)
                {
                    self.source_operations
                        .secret_error(scope, target, &error.code, &error.message);
                }
            }
            Purpose::Command {
                method,
                params,
                selected,
                scope,
                ..
            } => {
                if self.handle.scope().as_ref() == Some(scope) {
                    self.panes.set_command_error_for_params(
                        method,
                        params,
                        selected.as_deref(),
                        &error.code,
                        &error.message,
                    );
                }
            }
            Purpose::FormsSave { token, scope } => {
                if self.handle.scope().as_ref() == Some(scope) {
                    if let Some(token) = token {
                        self.forms.set_error_for(token, &error.code, &error.message);
                    }
                }
            }
            Purpose::FormsModelTest { token, scope } => {
                if self.handle.scope().as_ref() == Some(scope) {
                    if let Some(token) = token {
                        self.forms
                            .set_model_test_error_for(token, &error.code, &error.message);
                    }
                }
            }
            Purpose::SkillFileSave { token, scope, .. } => {
                if self.handle.scope().as_ref() == Some(scope) {
                    self.forms.set_error_for(token, &error.code, &error.message);
                }
            }
            Purpose::Secret { target, scope } => {
                if self.handle.scope().as_ref() == Some(scope) {
                    self.forms
                        .set_secret_error(target, &error.code, &error.message);
                }
            }
            Purpose::StageFile { purpose, scope } => {
                if self.handle.scope().as_ref() == Some(scope) {
                    self.panes
                        .set_staged_error(purpose, &error.code, &error.message);
                }
            }
            Purpose::Projection {
                method,
                params,
                form_token,
                scope,
                ..
            } => {
                if self.handle.scope().as_ref() == Some(scope) {
                    if let Some(token) = form_token {
                        self.forms.set_error_for(token, &error.code, &error.message);
                    }
                    if let Some(token) = params["_pane_token"].as_str() {
                        self.panes
                            .set_projection_error(method, token, &error.code, &error.message);
                    }
                }
            }
            Purpose::FileWrite { path, scope, .. } => {
                if error.code == "VERSION_CONFLICT"
                    && self.handle.scope().as_ref() == Some(scope)
                    && self.panes.file_path == *path
                {
                    self.panes.file_locked = true;
                }
            }
            Purpose::Close => {
                self.exit_after_close = false;
                // A failed close must never leave a latent target that opens
                // after an unrelated later close. Retry requires confirmation.
                restore_workspace_confirmation(
                    &mut self.incoming_workspace,
                    &mut self.next_workspace,
                );
            }
            Purpose::Shutdown | Purpose::Suspend => self.exit_after_close = false,
            _ => {}
        }
        if !matches!(error.code.as_str(), "CANCELLED" | "STALE_EPOCH") {
            // Keep the originating operation alongside the exact service error.
            // Do not rewrite validation rules or guess a missing input value.
            if error.details.is_null() { error.details = json!({}); }
            if let Some(details) = error.details.as_object_mut() {
                details.insert("native_operation".into(), json!(purpose_label(failure)));
            }
            self.error = Some(error);
            self.drawer.show(DrawerTab::Activity);
        }
    }
    fn choose(&mut self, create: bool) {
        self.choose_mode(create, false);
    }
    fn workspace_choices_enabled(&self) -> bool {
        workspace_choice_route(
            self.handle.status().phase,
            self.workspace_transition_pending(),
        ) != WorkspaceChoiceRoute::Busy
    }
    fn workspace_transition_pending(&self) -> bool {
        self.incoming_workspace.is_some()
            || self.next_workspace.is_some()
            || self.close_confirmation
            || self.pending.values().any(|purpose| {
                matches!(
                    purpose,
                    Purpose::Open(_) | Purpose::Close | Purpose::Shutdown | Purpose::Suspend
                )
            })
    }
    fn refresh_projects(&mut self) {
        match crate::project_library::load(&self.profile, &self.recent) {
            Ok(projects) => self.projects = projects,
            Err(error) => self.error = Some(error),
        }
    }
    fn choose_mode(&mut self, create: bool, read_only: bool) {
        if !self.workspace_choices_enabled() { self.workspace_choice_busy(); return; }
        // Menu, shortcuts and sidebar share an in-app library; no OS picker.
        self.project_home = true;
        self.project_open_read_only = read_only;
        if create { self.workspace_name.clear(); self.project_name_focus = true; }
        self.refresh_projects();
    }
    fn create_managed_project(&mut self) {
        if !self.workspace_choices_enabled() { self.workspace_choice_busy(); return; }
        let name = self.workspace_name.trim().to_owned();
        if name.is_empty() {
            self.error = Some(Error::new("INVALID_PARAMS", "프로젝트 이름을 입력하세요."));
            return;
        }
        let path = match crate::project_library::managed_path(&self.profile) {
            Ok(path) => path, Err(error) => { self.error = Some(error); return; },
        };
        self.route_project_open(OpenOptions {
            path,
            mode: OpenMode::ProjectCreate { name }, read_only: false,
        });
    }
    fn select_project(&mut self, path: PathBuf) {
        if !self.projects.iter().any(|item| item.path == path && item.unavailable.is_none()) {
            self.error = Some(Error::new("NOT_FOUND", "사용할 수 있는 프로젝트를 선택하세요."));
            return;
        }
        self.route_project_open(OpenOptions { path, mode: OpenMode::ProjectExisting, read_only: self.project_open_read_only });
    }
    fn route_project_open(&mut self, options: OpenOptions) {
        // Preserve the confirmed Close -> cleanup/checkpoint -> Open pipeline.
        // In particular, no project directory is created before confirmation.
        match workspace_choice_route(self.handle.status().phase, self.workspace_transition_pending()) {
            WorkspaceChoiceRoute::OpenNow => {
                let path = options.path.clone();
                self.submit(NativeAction::Open(options), Purpose::Open(path));
            }
            WorkspaceChoiceRoute::Confirm => {
                let already_open = matches!(options.mode, OpenMode::ProjectExisting)
                    && self.handle.view().is_some_and(|view| {
                        std::fs::canonicalize(&options.path).ok().as_ref() == Some(&view.workspace.root)
                            && options.read_only == view.workspace.read_only
                    });
                if already_open { self.project_home = false; }
                else { self.confirm_project_switch(options); }
            }
            WorkspaceChoiceRoute::Busy => self.workspace_choice_busy(),
        }
    }
    /// Asks before leaving the open project for `options`. Leaving the
    /// settings store needs no question: it has no runs to settle, and its
    /// edits are saved by each form's own save button, so it goes through the
    /// same Close -> Open pipeline directly. Unsaved form drafts are dropped
    /// either way, as the confirmation states for a project.
    fn confirm_project_switch(&mut self, options: OpenOptions) {
        if self.settings_only() && !self.workspace_transition_pending() {
            self.next_workspace = Some(options);
            self.close();
        } else {
            self.incoming_workspace = Some(options);
        }
    }
    /// Applies one OS power notice. The suspend ticket is registered before
    /// service completions are drained, so its completion finds its purpose.
    fn power_notice(&mut self, notice: PowerNotice) {
        match notice {
            PowerNotice::Suspend { ticket, fallback } => {
                // `suspended` offers to reopen the interrupted project and
                // keeps its form drafts for that reopening. The settings
                // store is not a project and runs nothing, so its suspension
                // only returns to the project list. The field, not the open
                // view, decides: the service may have closed the store before
                // this notice is drawn.
                if self.settings_store.is_some() {
                    self.project_home = true;
                } else {
                    self.suspended = true;
                }
                self.pending.entry(ticket).or_insert(Purpose::Suspend);
                self.notices.push_back(
                    if fallback {
                        "절전 시간 차이를 감지했습니다. 프로젝트를 저장·종료합니다."
                    } else {
                        "OS 절전 알림을 받았습니다. 실행을 정리하고 저장합니다."
                    }
                    .into(),
                );
            }
            PowerNotice::Resume => {
                self.notices.push_back(
                    "절전에서 복귀했습니다. 프로젝트를 명시적으로 다시 여세요.".into(),
                );
            }
            PowerNotice::Failed(error) => self.error = Some(error),
        }
    }
    fn workspace_choice_busy(&mut self) {
        self.error = Some(Error::new(
            "BUSY",
            "프로젝트 전환이나 저장·정리가 진행 중입니다. 완료 후 다시 시도하세요.",
        ));
        self.drawer.show(DrawerTab::Activity);
    }
    fn request_close(&mut self, exit: bool) {
        self.close_confirmation = true;
        self.exit_after_close = exit;
    }
    // Native OS close requests and the app's titlebar must share the same
    // background/tray and confirmed service shutdown behavior.
    fn native_window_close(&mut self, ctx: &egui::Context) {
        if self.allow_exit {
            return;
        }
        if close_to_background(self.background, self.tray.available(), self.smoke) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        } else {
            self.request_close(true);
        }
    }
    fn close(&mut self) {
        self.close_confirmation = false;
        if let Some(scope) = self.handle.scope() {
            self.submit(NativeAction::Close { scope }, Purpose::Close);
        } else {
            self.submit(NativeAction::Shutdown, Purpose::Shutdown);
        }
    }
    fn project_command(&mut self,action:artex_core::project::Mutation){self.project_command_expected(action,vec![]);}
    fn project_command_expected(&mut self,action:artex_core::project::Mutation,expected:Vec<Expected>){
        let Some(pinned)=self.command_read.clone().or_else(||self.handle.view())else{return};
        let scope=pinned.workspace.scope.clone();self.project.pending=true;self.error=None;
        self.submit(NativeAction::Query{scope:scope.clone(),query:NativeQuery::ProjectTarget(artex_core::project::Query::Prepare{action:action.clone()})},Purpose::ProjectPrepare{action,expected,pinned,scope});
    }
    fn effects(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Project(action)=>self.project_command(action),
                Effect::ProjectPinned {action,expected}=>self.project_command_expected(action,expected),
                Effect::ProjectBody {report_id,body,offset}=>{if let Some(scope)=self.handle.scope(){self.submit(NativeAction::Query{scope:scope.clone(),query:NativeQuery::BodyPage{body:body.clone(),offset}},Purpose::ProjectBody{report_id,body,offset,scope});}},
                Effect::Command {
                    method,
                    params,
                    expected,
                } => {
                    if self.handle.view().is_some_and(|v|v.workspace.project_model_version==artex_core::project::MODEL_VERSION) {
                        if let Some(action)=self.project.chat_action(&method,&params,self.handle.view().unwrap().generation.snapshot.as_ref()) {self.project_command(action);continue;}
                    }
                    if let Some(scope) = self.handle.scope() {
                        self.command(
                            method.clone(),
                            params.clone(),
                            expected,
                            Purpose::Command {
                                method,
                                params,
                                section: self.section,
                                selected: self.selected.get(&self.section).cloned().flatten(),
                                scope,
                            },
                        );
                    }
                }
                Effect::AgentMonitor { target, token } => {
                    self.native_operation(token, false, |scope| NativeAction::Query {
                        scope,
                        query: NativeQuery::AgentMonitor { target },
                    });
                }
                Effect::DeletionPreview {
                    target,
                    options,
                    token,
                } => {
                    self.native_operation(token, false, |scope| NativeAction::Query {
                        scope,
                        query: NativeQuery::DeletionPreview { target, options },
                    });
                }
                Effect::ConversationTrash { token } => {
                    self.native_operation(token, false, |scope| NativeAction::Query {
                        scope,
                        query: NativeQuery::ConversationTrash,
                    });
                }
                Effect::RunControl {
                    target,
                    action,
                    expected,
                    token,
                } => {
                    self.native_operation(token, true, |scope| NativeAction::RunControl {
                        scope,
                        command_id: artex_core::new_id("command"),
                        expected,
                        target,
                        action,
                    });
                }
                Effect::ConversationManage {
                    ids,
                    action,
                    expected,
                    token,
                } => {
                    self.native_operation(token, true, |scope| NativeAction::ConversationManage {
                        scope,
                        command_id: artex_core::new_id("command"),
                        expected,
                        ids,
                        action,
                    });
                }
                Effect::TaskDelete {
                    ids,
                    options,
                    expected,
                    token,
                } => {
                    self.native_operation(token, true, |scope| NativeAction::TaskDelete {
                        scope,
                        command_id: artex_core::new_id("command"),
                        expected,
                        ids,
                        options,
                    });
                }
                Effect::Query { method, params } => self.query(method, params),
                Effect::Select { section, id } => {
                    self.section = section;
                    self.navigation_reveal = true;
                    self.selected.insert(section, Some(id));
                    self.search.clear();
                    self.panes.projection.clear();
                }
                Effect::Download { name, bytes } => match String::from_utf8(bytes) {
                    Ok(text) => self.export_body(name, json!({"text":text,"blob":null})),
                    Err(_) => {
                        self.error = Some(Error::new(
                            "INVALID_PARAMS",
                            "바이너리 내보내기는 Blob 참조가 필요합니다.",
                        ))
                    }
                },
                Effect::ExportBody { name, body } => self.export_body(name, body),
                Effect::ExportBase64Body { name, body } => {
                    if let Some(scope) = self.handle.scope() {
                        self.submit(
                            NativeAction::StageBase64Body {
                                scope: scope.clone(),
                                body,
                                name: name.clone(),
                            },
                            Purpose::ExportFile { name, scope },
                        );
                    }
                }
                Effect::StageFile { purpose } => {
                    if let Some(scope) = self.handle.scope() {
                        if let Some(path) = choose_input_file()
                        {
                            self.submit(
                                NativeAction::StageFile {
                                    scope: scope.clone(),
                                    path,
                                },
                                Purpose::StageFile { purpose, scope },
                            );
                        } else {
                            self.panes.set_staged_error(
                                &purpose,
                                "CANCELLED",
                                "파일 선택을 취소했습니다.",
                            );
                        }
                    }
                }
                Effect::SaveStagedFile { token, name } => {
                    if let Some(scope) = self.handle.scope() {
                        if let Some(destination) = choose_export_destination(&name)
                        {
                            self.submit(
                                NativeAction::SaveFile {
                                    scope: scope.clone(),
                                    token: token.clone(),
                                    destination,
                                    command_id: artex_core::new_id("command"),
                                },
                                Purpose::SaveFile { token, scope },
                            );
                        } else {
                            self.submit(
                                NativeAction::ReleaseFile { scope, token },
                                Purpose::ReleaseFile,
                            );
                        }
                    }
                }
                Effect::ReleaseStagedFile { token } => {
                    if let Some(scope) = self.handle.scope() {
                        self.submit(
                            NativeAction::ReleaseFile { scope, token },
                            Purpose::ReleaseFile,
                        );
                    }
                }
                Effect::FileRead { path } => {
                    if let Some(scope) = self.handle.scope() {
                        self.submit(
                            NativeAction::FileRead {
                                scope: scope.clone(),
                                area: NativeFileArea::Work,
                                path: path.clone(),
                            },
                            Purpose::FileRead { path, scope },
                        );
                    }
                }
                Effect::FileWrite {
                    path,
                    content,
                    expected_sha256,
                    create,
                } => {
                    if let Some(scope) = self.handle.scope() {
                        if !self.pending.values().any(|p|matches!(p,Purpose::FileWrite{path:p,scope:s,..}if *p==path&&*s==scope)){let submitted=content.clone();self.submit(NativeAction::FileWrite{scope:scope.clone(),area:NativeFileArea::Work,path:path.clone(),content,expected_sha256,create,command_id:artex_core::new_id("command")},Purpose::FileWrite{path,scope,submitted});}
                    }
                }
            }
        }
    }
    fn native_operation(
        &mut self,
        token: String,
        mutation: bool,
        action: impl FnOnce(WorkspaceScope) -> NativeAction,
    ) {
        let Some(scope) = self.handle.scope() else {
            self.panes
                .set_native_error(&token, "WORKSPACE_NOT_OPEN", "프로젝트가 닫혀 있습니다.");
            return;
        };
        self.submit(
            action(scope.clone()),
            Purpose::NativeOperation {
                token,
                scope,
                mutation,
            },
        );
    }
    fn export_body(&mut self, name: String, body: Value) {
        if let Some(scope) = self.handle.scope() {
            self.submit(
                NativeAction::StageBody {
                    scope: scope.clone(),
                    body,
                    name: name.clone(),
                },
                Purpose::ExportFile { name, scope },
            );
        }
    }
    fn forms_effects(&mut self, submissions: Vec<crate::forms::FormSubmission>) {
        for submission in submissions {
            if submission.operation == "native.secret.set" {
                if let Some(scope) = self.handle.scope() {
                    let target = if let Some(s) = submission.params["target"].as_str() {
                        s.into()
                    } else {
                        submission.params["target"].to_string()
                    };
                    let field = submission.params["field"]
                        .as_str()
                        .unwrap_or("credential")
                        .into();
                    let value = submission.params["value"].as_str().unwrap_or("").into();
                    self.submit(
                        NativeAction::SetSecret {
                            scope: scope.clone(),
                            command_id: artex_core::new_id("command"),
                            field,
                            value,
                        },
                        Purpose::Secret { target, scope },
                    );
                }
            } else if submission.operation == "ui.testLLM" {
                if let Some(scope) = self.handle.scope() {
                    self.command(
                        submission.operation,
                        submission.params,
                        submission.expected,
                        Purpose::FormsModelTest {
                            token: self.forms.active_token().map(str::to_owned),
                            scope,
                        },
                    );
                }
            } else if submission.operation == "ui.writeSkillFile" {
                if let Some(scope) = self.handle.scope() {
                    let revision = submission.params["_file_revision"]
                        .as_str()
                        .map(str::to_owned);
                    let content = submission.params["content"]
                        .as_str()
                        .or_else(|| submission.params["content"]["text"].as_str())
                        .unwrap_or("")
                        .to_owned();
                    let path = format!(
                        "skills/{}/{}",
                        submission.params["name"].as_str().unwrap_or(""),
                        submission.params["file"].as_str().unwrap_or("")
                    );
                    self.submit(
                        NativeAction::FileWrite {
                            scope: scope.clone(),
                            area: NativeFileArea::Resources,
                            path,
                            content: content.clone(),
                            expected_sha256: revision,
                            create: submission.params["_file_create"].as_bool().unwrap_or(false),
                            command_id: artex_core::new_id("command"),
                        },
                        Purpose::SkillFileSave {
                            token: self.forms.active_token().unwrap_or("").into(),
                            file_token: submission.params["_file_token"].as_u64().unwrap_or(0),
                            scope,
                            submitted: content,
                        },
                    );
                }
            } else if submission.operation == "native.skill.meta.write" {
                if let Some(scope) = self.handle.scope() {
                    self.submit(
                        NativeAction::SkillMetaWrite {
                            scope: scope.clone(),
                            name: submission.params["name"].as_str().unwrap_or("").into(),
                            meta: submission.params["meta"].clone(),
                            expected_sha256: submission.params["expected_sha256"]
                                .as_str()
                                .unwrap_or("")
                                .into(),
                            command_id: artex_core::new_id("command"),
                        },
                        Purpose::FormsSave {
                            token: self.forms.active_token().map(str::to_owned),
                            scope,
                        },
                    );
                }
            } else {
                if let Some(scope) = self.handle.scope() {
                    self.command(
                        submission.operation,
                        submission.params,
                        submission.expected,
                        Purpose::FormsSave {
                            token: self.forms.active_token().map(str::to_owned),
                            scope,
                        },
                    );
                }
            }
        }
    }
    fn source_effects(&mut self, submissions: Vec<OperationSubmission>) {
        for submission in submissions {
            let OperationSubmission {
                method,
                mut params,
                expected,
                pinned,
                scope,
                mutation,
                token,
            } = submission;
            if !self.source_operations.owns_token(&token)
                || self.handle.scope().as_ref() != Some(&scope)
            {
                continue;
            }
            if method == "native.secret.set" {
                let target = params["target"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| params["target"].to_string());
                self.submit(
                    NativeAction::SetSecret {
                        scope: scope.clone(),
                        command_id: artex_core::new_id("command"),
                        field: params["field"].as_str().unwrap_or("credential").into(),
                        value: params["value"].as_str().unwrap_or("").into(),
                    },
                    Purpose::SourceSecret {
                        scope,
                        token,
                        target,
                    },
                );
            } else if method == "native.body.read" {
                let path = params["_form_path"].as_array().and_then(|a| {
                    a.iter()
                        .map(|v| v.as_str().map(str::to_owned))
                        .collect::<Option<Vec<_>>>()
                });
                let Some(path) = path else {
                    self.failed(
                        &Purpose::SourceBody {
                            scope,
                            token,
                            path: vec![],
                        },
                        Error::new("INVALID_PARAMS", "본문 필드 경로가 올바르지 않습니다."),
                    );
                    continue;
                };
                self.submit(
                    NativeAction::Query {
                        scope: scope.clone(),
                        query: NativeQuery::Body {
                            body: params
                                .get("body")
                                .cloned()
                                .unwrap_or_else(|| json!({"text":null,"blob":params["reference"]})),
                        },
                    },
                    Purpose::SourceBody { scope, token, path },
                );
            } else {
                if let Some(object) = params.as_object_mut() {
                    for key in ["_form_token", "_form_path"] {
                        object.remove(key);
                    }
                }
                let purpose = Purpose::SourceOperation {
                    method: method.clone(),
                    token,
                    scope: scope.clone(),
                };
                if mutation {
                    self.submit(
                        NativeAction::Query {
                            scope: scope.clone(),
                            query: NativeQuery::Prepare {
                                method: method.clone(),
                                params: params.clone(),
                            },
                        },
                        Purpose::Prepare {
                            method,
                            params,
                            expected,
                            pinned,
                            scope,
                            then: Box::new(purpose),
                        },
                    );
                } else {
                    self.submit(
                        NativeAction::Query {
                            scope,
                            query: NativeQuery::Feature { method, params },
                        },
                        purpose,
                    );
                }
            }
        }
        for export in self.source_operations.drain_exports() {
            if self.handle.scope().as_ref() != Some(&export.scope) {
                continue;
            }
            let purpose = Purpose::ExportFile {
                name: export.name.clone(),
                scope: export.scope.clone(),
            };
            let action = if export.base64 {
                NativeAction::StageBase64Body {
                    scope: export.scope,
                    body: export.body,
                    name: export.name,
                }
            } else {
                NativeAction::StageBody {
                    scope: export.scope,
                    body: export.body,
                    name: export.name,
                }
            };
            self.submit(action, purpose);
        }
    }
    fn workspace_screen(&mut self, ui: &mut egui::Ui) {
        let phase = self.handle.status().phase;
        let busy = !self.workspace_choices_enabled();
        let active = self.handle.view().map(|view| view.workspace.root.clone());
        let action = crate::workspace_landing::show(ui, &mut self.workspace_name, &mut self.project_name_focus, &self.projects,
            active.as_deref(), &mut self.project_open_read_only, self.suspended,
            phase == ServicePhase::Closed && self.last_workspace.is_some(), busy);
        match action {
            Some(crate::workspace_landing::Action::Create) => self.create_managed_project(),
            Some(crate::workspace_landing::Action::Select(path)) => self.select_project(path),
            Some(crate::workspace_landing::Action::Refresh) => self.refresh_projects(),
            Some(crate::workspace_landing::Action::Resume) => {
                if let Some(path) = self.last_workspace.clone() {
                    self.route_project_open(OpenOptions { path, mode: OpenMode::ProjectExisting, read_only: self.last_read_only });
                }
            }
            None => (),
        }
    }
    pub fn render(&mut self, ctx: &egui::Context) {
        self.poll(ctx);
        if !self.power_warning_recorded && !self.power.available() {
            if let Some(reason) = self.power.registration_error() {
                self.notices.push_back(format!(
                    "OS 절전 알림 등록 상태: {reason}. 시간 차이 감지로 보완합니다."
                ));
                self.power_warning_recorded = true;
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_exit {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.native_window_close(ctx);
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::O)) {
            self.choose(false);
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::N)) {
            self.choose(true);
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Q)) {
            self.request_close(true);
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::J)) {
            self.drawer.toggle(DrawerTab::Activity);
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            self.about_open = true;
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::S)) {
            if let Some(scope) = self.handle.scope() {
                self.submit(
                    NativeAction::Command {
                        scope,
                        command: NativeCommand::checkpoint(),
                    },
                    Purpose::Checkpoint,
                );
            }
        }
        self.panes.set_context(
            self.section,
            self.selected.get(&self.section).and_then(Option::as_deref),
        );
        // The settings store only backs the shared configuration screens.
        // Whatever asked for another screen (menu, shortcut, link) lands on
        // the project list instead of showing project screens over a store
        // that is not a project.
        let settings_only = self.settings_only();
        if settings_only && !workbench::SHARED_SETTINGS_SECTIONS.contains(&self.section) {
            self.project_home = true;
        }
        self.forms.set_shared_only(settings_only);
        let mut source_submissions = self.draw_chrome(ctx);
        self.draw_navigation(ctx);
        let view = self.handle.view();
        if self.project_home || view.is_none() {
            egui::CentralPanel::default().show(ctx, |ui| self.workspace_screen(ui));
            self.close_dialog(ctx);
            crate::window_chrome::resize_edges(ctx, crate::window_chrome::Platform::current());
            return;
        }
        let view = view.expect("Project view checked above");
        let snapshot = &view.generation.snapshot;
        self.forms.set_read_only(view.workspace.read_only);
        self.panes.set_read_only(view.workspace.read_only);
        self.panes.reference_chrome = self.reference_shell();
        self.project.read_only=view.workspace.read_only;
        self.panes.engine_epoch.clone_from(&view.workspace.scope.engine_epoch);
        self.command_read = Some(view.clone());
        let mut effects = Vec::new();
        // Missing entry means the model screen has not been initialized in this
        // workspace. An explicit None belongs to the user's new-model draft.
        if self.section == Section::Models && !self.selected.contains_key(&Section::Models) {
            let models = snapshot.records("llm_profiles");
            let initial = models.iter().find(|r| r.data["is_default"] == true)
                .or_else(|| models.first());
            self.selected.insert(Section::Models, initial.map(|r| r.header.id.clone()));
        }
        if !(view.workspace.project_model_version==artex_core::project::MODEL_VERSION&&self.section==Section::Findings){self.draw_object_list(ctx, snapshot, view.workspace.read_only);}
        let selected = self.selected.get(&self.section).cloned().flatten();
        let item = selected_record(snapshot, self.section, selected.as_deref());
        let inspector_item = workbench::inspector_item(snapshot, self.section, selected.as_deref());
        if !(view.workspace.project_model_version==artex_core::project::MODEL_VERSION&&matches!(self.section,Section::Targets|Section::Findings)){self.draw_inspector(ctx, snapshot, inspector_item);}
        self.panes.set_context(self.section, selected.as_deref());
        let mut submissions = Vec::new();
        egui::CentralPanel::default()
            .frame(
                egui::Frame::central_panel(&ctx.style())
                    .fill(crate::theme::palette(ctx.theme() == egui::Theme::Dark).window)
                    // Chat owns its reading-column padding; leave the viewport
                    // flush with the pane edge for the transcript scrollbar.
                    .inner_margin(if self.section == Section::Chat {
                        egui::Margin::symmetric(0, if self.reference_shell(){0}else{20})
                    } else {
                        egui::Margin::same(if self.reference_shell(){crate::theme::REFERENCE_PADDING}else{20})
                    }),
            )
            .show(ctx, |ui| {
                if self.reference_shell() { crate::theme::reference_content(ui); }
                // Conversation already has its own title and the workspace
                // toolbar always shows read-only mode. Keep this area for
                // messages and the composer, including in the minimum window.
                if !matches!(self.section, Section::Chat | Section::Overview) {
                    let modern_target=self.reference_shell()&&self.section==Section::Targets;
                    if modern_target {ui.spacing_mut().interact_size.y=18.0;}
                    ui.horizontal(|ui| {
                        let item_name = |ui: &mut egui::Ui| {
                            if let Some(item) = item {
                                ui.separator();
                                ui.add(
                                    egui::Label::new(workbench::presentation_name(
                                        snapshot,
                                        self.section,
                                        item,
                                    ))
                                    .truncate(),
                                )
                                .on_hover_text(
                                    workbench::presentation_name(snapshot, self.section, item),
                                );
                            }
                        };
                        if self.section != Section::Chat {
                            crate::theme::strong_label(ui, self.section.label());
                        }
                        if view.workspace.read_only {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    // A neutral chip: this state note sat in body
                                    // color and competed with the page title.
                                    crate::theme::badge(ui, "읽기 전용 · 조회와 내보내기 가능", crate::theme::BadgeTone::Neutral);
                                    // The chip is placed first so a long item
                                    // name truncates before it instead of
                                    // running underneath in a narrow pane.
                                    if self.section != Section::Chat {
                                        ui.with_layout(
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            item_name,
                                        );
                                    }
                                },
                            );
                        } else if self.section != Section::Chat {
                            item_name(ui);
                        }
                    });
                    ui.add_space(if modern_target {6.0}else{16.0});
                    if modern_target {ui.spacing_mut().interact_size.y=34.0;}
                }
                if self.section == Section::Graph {
                    let selection = self.selected.entry(Section::Graph).or_default();
                    self.graph.show(ui, snapshot, selection);
                    return;
                }
                // A short window with both bottom panels expanded falls back to
                // whole-pane scrolling so the composer remains reachable.
                let chat_pane = self.section == Section::Chat && ui.available_height() >= 420.0;
                let model_pane=self.section==Section::Models;
                let mut render_pane = |ui: &mut egui::Ui| {
                    if self.section.configuration() {
                        if self.section == Section::Models && !self.list_preferences.open(Section::Models) {
                            // Compact windows may hide the side list; the saved
                            // model picker must stay reachable in the main pane.
                            ui.horizontal_wrapped(|ui| {
                                let models = snapshot.records("llm_profiles");
                                ui.label(format!("저장된 모델 {}개", models.len()));
                                let mut chosen = selected.clone();
                                egui::ComboBox::from_id_salt("shared-model-picker")
                                    .selected_text(item.map(display_name).unwrap_or_else(|| "새 모델 연결".into()))
                                    .show_ui(ui, |ui| {
                                        for model in models {
                                            ui.selectable_value(&mut chosen, Some(model.header.id.clone()), display_name(model));
                                        }
                                    });
                                if chosen != selected {
                                    self.selected.insert(Section::Models, chosen);
                                }
                                if ui.add_enabled_ui(!view.workspace.read_only,|ui|crate::theme::secondary_button(ui,"모델 추가")).inner.clicked() {
                                    self.selected.insert(Section::Models, None);
                                }
                            });
                        }
                        if self.section == Section::Skills {
                            self.panes
                                .skill_import(ui, selected.as_deref(), &mut effects);
                        }
                        let collection = self.section.collection().unwrap_or("skills");
                        if self.section==Section::Models {
                            let source=&mut self.source_operations;
                            let mut tail=|ui:&mut egui::Ui|source_submissions.extend(source.show(ui,&view,Section::Models,selected.as_deref()));
                            submissions=self.forms.show_with_tail(ui,collection,snapshot,selected.as_deref(),&mut tail);
                        } else {
                            submissions=self.forms.show(ui,collection,snapshot,selected.as_deref());
                        }
                    } else {
                        match self.section {
                            Section::Targets => self.project.targets(ui,snapshot,item,&mut effects),
                            Section::Overview => {if view.workspace.project_model_version==artex_core::project::MODEL_VERSION {let title=self.workspace_title(&view);self.project.overview(ui,snapshot,&title,&view.workspace.scope.engine_epoch,&mut effects);}else{self.panes.overview(ui,snapshot,&mut effects);}},
                            Section::Tasks => self.panes.tasks(ui, snapshot, item, &mut effects),
                            Section::Chat => {
                                let task = selected
                                    .as_deref()
                                    .filter(|id| snapshot.get("tasks", id).is_some());
                                if view.workspace.project_model_version==artex_core::project::MODEL_VERSION {self.reference_chat_header(ui,snapshot,item,&mut effects);}
                                self.panes.chat(ui, snapshot, item, task, &mut effects);
                            }
                            Section::Assets => self.panes.assets(ui, snapshot, item, &mut effects),
                            Section::Findings => {
                                if view.workspace.project_model_version==artex_core::project::MODEL_VERSION{self.project.findings(ui,snapshot,None,&mut effects);}else{self.panes.finding(ui, snapshot, item, &mut effects)}
                            }
                            Section::Graph => {
                                let selection = self.selected.entry(Section::Graph).or_default();
                                self.graph.show(ui, snapshot, selection);
                            }
                            Section::Files => self.panes.files(ui, &mut effects),
                            Section::Approvals => self.panes.approvals(ui, item, &mut effects),
                            Section::Archives => {
                                self.panes.archive(ui, snapshot, item, &mut effects)
                            }
                            Section::Traffic => {
                                self.panes.traffic(ui, snapshot, item, &mut effects)
                            }
                            Section::Sessions => {
                                self.panes.sessions(ui, snapshot, item, &mut effects)
                            }
                            Section::Sync => self.panes.sync(ui, snapshot, item, &mut effects),
                            Section::Logs => self.panes.logs(ui, snapshot, item, &mut effects),
                            _ => self.panes.generic(ui, self.section, item),
                        }
                    }
                    if !self.reference_shell() && self.section != Section::Chat && self.section!=Section::Models && !(view.workspace.project_model_version==artex_core::project::MODEL_VERSION&&matches!(self.section,Section::Targets|Section::Findings)) {
                        ui.separator();
                        source_submissions.extend(self.source_operations.show(
                            ui,
                            &view,
                            self.section,
                            selected.as_deref(),
                        ));
                    }
                };
                if chat_pane || model_pane {
                    render_pane(ui);
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("active_pane")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            render_pane(ui);
                        });
                }
            });
        effects.extend(self.panes.show_operation_dialog(ctx, snapshot));
        effects.extend(self.panes.drain_effects());
        self.forms_effects(submissions);
        self.source_effects(source_submissions);
        self.effects(effects);
        for (method, params) in self.forms.pending_projection_requests() {
            self.query(method, params);
        }
        if self.section == Section::Chat && self.last_query.elapsed() > Duration::from_secs(1) {
            if let Some(id) = selected.filter(|id| snapshot.get("conversations", id).is_some()) {
                self.query(
                    "ui.conversationHistory".into(),
                    json!({"id":id,"limit":100}),
                );
            }
            self.last_query = Instant::now();
        }
        if self.section == Section::Skills && self.last_query.elapsed() > Duration::from_secs(1) {
            self.query("ui.skills".into(), json!({}));
            self.last_query = Instant::now();
        }
        self.close_dialog(ctx);
        crate::window_chrome::resize_edges(ctx, crate::window_chrome::Platform::current());
        ctx.request_repaint_after(Duration::from_millis(200));
    }
    fn close_dialog(&mut self, ctx: &egui::Context) {
        if let Some(options) = self.incoming_workspace.clone() {
            egui::Window::new("프로젝트 전환")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    let title = match &options.mode {
                        OpenMode::ProjectCreate { name } => name.clone(),
                        _ => crate::project_library::entry(&options.path).name,
                    };
                    ui.heading(title);
                    if let OpenMode::ProjectCreate { name } = &options.mode {
                        ui.label(format!("새 프로젝트: {name}"));
                    }
                    if options.read_only {
                        ui.label("요청 모드: 읽기 전용");
                    }
                    ui.label(
                        "현재 공간을 저장하고 실행을 정리한 뒤 전환합니다. 미저장 초안은 버립니다.",
                    );
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                matches!(
                                    self.handle.status().phase,
                                    ServicePhase::Ready | ServicePhase::Closed
                                ),
                                egui::Button::new(RichText::new("저장 후 전환").color(
                                    crate::theme::palette(ui.visuals().dark_mode).selection_text,
                                ))
                                .frame(true)
                                .fill(crate::theme::palette(ui.visuals().dark_mode).selection)
                                .stroke(egui::Stroke::new(1.0_f32, crate::theme::accent(ui))),
                            )
                            .clicked()
                        {
                            self.incoming_workspace = None;
                            self.exit_after_close = false;
                            if self.handle.status().phase == ServicePhase::Closed {
                                let path = options.path.clone();
                                self.submit(
                                    NativeAction::Open(options.clone()),
                                    Purpose::Open(path),
                                );
                            } else {
                                self.next_workspace = Some(options.clone());
                                self.close();
                            }
                        }
                        if crate::theme::secondary_button(ui, "현재 공간 유지").clicked() {
                            self.incoming_workspace = None;
                            self.project_home = self.handle.view().is_none();
                        }
                    });
                });
        }
        if self.close_confirmation {
            egui::Window::new("프로젝트 저장·종료")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label("실행을 정리하고 변경 사항과 체크포인트를 저장합니다.");
                    ui.label("저장하지 않은 편집 내용은 버립니다.");
                    ui.horizontal(|ui| {
                        if ui.button("저장 후 닫기").clicked() {
                            self.close();
                        }
                        if ui.button("계속 작업").clicked() {
                            self.close_confirmation = false;
                            self.exit_after_close = false;
                        }
                    });
                });
        }
    }
}
impl NativeApp {
    fn smoke_tick(&mut self, ctx: &egui::Context) {
        // Check before every early-return path (including About settling and
        // external verifier hold), so diagnostics can never stall indefinitely.
        if smoke_deadline_expired(self.smoke_started) {
            self.error = Some(Error::new("TIMEOUT", "Native window smoke deadline"));
            self.write_smoke_report(false);
            self.exit_after_close = true;
            self.close();
            return;
        }
        // With no workspace argument, smoke captures the actual start screen.
        if self.handle.status().phase == ServicePhase::Closed
            && self.handle.view().is_none()
            && self.pending.is_empty()
        {
            if self.smoke_started.elapsed() < Duration::from_millis(500)
                || !smoke_release_ready(
                    self.smoke_hold_until.as_deref(),
                    &mut self.smoke_hold_released,
                )
            {
                ctx.request_repaint_after(Duration::from_millis(16));
            } else if self.screenshot.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
                self.smoke = false;
            } else {
                self.write_smoke_report(false);
                self.exit_after_close = true;
                self.close();
            }
            return;
        }
        if self.handle.status().phase == ServicePhase::Ready && !self.smoke_final_requested {
            if self.smoke_sections.len() < Section::ALL.len() {
                let section = Section::ALL[self.smoke_sections.len()];
                self.section = section;
                self.smoke_sections.push(section);
                self.smoke_scope = self.handle.scope().map(|scope| scope.workspace_id);
                ctx.request_repaint();
            } else {
                self.section = self.smoke_target;
                if self.smoke_report { self.project.open_report_tab(); }
                self.about_open = self.smoke_about;
                if self.smoke_about {
                    let opened = self.smoke_about_started.get_or_insert_with(Instant::now);
                    let settle =
                        Duration::from_secs_f32(ctx.style().animation_time.max(0.25) + 0.1);
                    if opened.elapsed() < settle {
                        ctx.request_repaint_after(Duration::from_millis(16));
                        return;
                    }
                    self.smoke_about_settled = true;
                }
                self.navigation_reveal = true;
                if let Some(tab) = self.smoke_dock {
                    self.drawer.show(tab);
                }
                if let Some(view) = self.handle.view() {
                    if self.section != Section::Settings
                        && let Some(record) =
                            records(&view.generation.snapshot, self.section, "").first()
                    {
                        self.selected
                            .insert(self.section, Some(record.header.id.clone()));
                    }
                    // QA capture selects actual saved content, not a synthetic
                    // report/message injected into a production fallback.
                    if self.smoke_report {
                        if let Some(id)=view.generation.records("target_reports").into_iter()
                            .filter(|r|r.data["state"]=="published")
                            .max_by_key(|r|r.header.commit_seq.parse::<u64>().unwrap_or(0))
                            .and_then(|r|r.data["target_id"].as_str()) {
                            self.selected.insert(Section::Targets,Some(id.to_owned()));
                        }
                    } else if self.smoke_target==Section::Chat {
                        if let Some(id)=view.generation.records("agent_runs").into_iter()
                            .filter(|r|r.data["conversation_id"].is_string())
                            .max_by_key(|r|r.header.commit_seq.parse::<u64>().unwrap_or(0))
                            .and_then(|r|r.data["conversation_id"].as_str()) {
                            self.selected.insert(Section::Chat,Some(id.to_owned()));
                        }
                    }
                    if self.smoke_trash {
                        self.panes.open_smoke_trash();
                    }
                    if self.smoke_dialog {
                        self.panes.open_smoke_deletion_preview(
                            &view.generation.snapshot,
                            self.section,
                            self.selected.get(&self.section).and_then(Option::as_deref),
                        );
                    }
                }
                self.smoke_final_requested = true;
                self.smoke_final_started = Some(Instant::now());
                ctx.request_repaint();
            }
        } else if self.smoke_final_requested
            && self.handle.status().phase == ServicePhase::Ready
            && self.pending.is_empty()
        {
            // Capture after the final selected item's animated panels have
            // settled; a newly opened floating inspector needs another frame.
            let settle = Duration::from_secs_f32(ctx.style().animation_time.max(0.25) + 0.1);
            if self
                .smoke_final_started
                .is_some_and(|started| started.elapsed() < settle)
            {
                ctx.request_repaint_after(Duration::from_millis(16));
                return;
            }
            if !smoke_release_ready(
                self.smoke_hold_until.as_deref(),
                &mut self.smoke_hold_released,
            ) {
                ctx.request_repaint_after(Duration::from_millis(16));
            } else if self.screenshot.is_some() {
                // Retain the rendered frame's evidence: orderly close retires
                // pane observations before writing the final shutdown report.
                self.smoke_management = Some(self.panes.native_management_diagnostic());
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
                self.smoke_final_requested = false;
                self.smoke = false;
            } else {
                self.write_smoke_report(false);
                self.exit_after_close = true;
                self.close();
            }
        }
    }
    fn screenshot_events(&mut self, ctx: &egui::Context) {
        let captures = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| {
                    if let egui::Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
        });
        for capture in captures {
            if let Some(path) = self.screenshot.take() {
                let bytes: Vec<u8> = capture.pixels.iter().flat_map(|p| p.to_array()).collect();
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let result = image::save_buffer(
                    &path,
                    &bytes,
                    capture.size[0] as u32,
                    capture.size[1] as u32,
                    image::ColorType::Rgba8,
                );
                self.smoke_capture = result.is_ok();
                if let Err(error) = result {
                    self.error = Some(Error::new("IO_FAILURE", &error.to_string()));
                }
                self.write_smoke_report(self.smoke_capture);
                self.exit_after_close = true;
                self.close();
            }
        }
    }
    fn write_smoke_report(&self, captured: bool) {
        let root = self.profile.join("native-window-smoke.json");
        let actions = crate::forms::operations::catalog().iter().map(|action| {
            json!({"key":action.key,"method":action.method,"section":action.section.label(),"mutation":action.mutation})
        }).collect::<Vec<_>>();
        let mut value = json!({"pid":std::process::id(),"rendered_sections":self.smoke_sections.iter().map(|s|s.label()).collect::<Vec<_>>(),"source_management_actions":actions,"rust_ui":true,"single_application_process_design":true,"webview":false,"engine_sidecar":false,"screenshot_received":captured,"orderly_shutdown":self.allow_exit&&self.service.is_none(),"error":self.error.as_ref().map(|e|json!({"code":e.code,"message":e.message})),"scope":self.handle.scope().map(|s|s.workspace_id),"received_launch_requests":self.smoke_launch_requests});
        value["rendered_scope"] = json!(self.smoke_scope);
        value["graphics"] = crate::graphics::current(&self.profile).unwrap_or(Value::Null);
        value["smoke_hold_handshake"] = json!({"requested":self.smoke_hold_until.is_some(),"released":self.smoke_hold_released});
        value["about_dialog"] = json!({"open":self.about_open,"requested_in_smoke":self.smoke_about,"settled_before_capture":self.smoke_about_settled});
        value["drawer"] = json!({"open":self.drawer.open,"tab":match self.drawer.tab { DrawerTab::Activity=>"activity",DrawerTab::Management=>"management" },"logical_rect":self.drawer.last_rect.map(|rect|json!({"x":rect.left(),"y":rect.top(),"width":rect.width(),"height":rect.height()}))});
        value["drawer"]["body_rect"] = json!(self.drawer.body_rect.map(|rect|json!({"x":rect.left(),"y":rect.top(),"width":rect.width(),"height":rect.height()})));
        value["drawer"]["visible_body_height"] =
            json!(self.drawer.body_rect.map(|rect| rect.height()));
        let platform = crate::window_chrome::Platform::current();
        let viewport = crate::window_chrome::viewport(platform, false);
        value["window_chrome"] = json!({
            "integrated_titlebar": true,
            "platform": format!("{platform:?}"),
            "requested_native_decorations": viewport.decorations,
            "macos_native_resize_retained": platform == crate::window_chrome::Platform::Mac,
            "close_uses_application_lifecycle": true,
        });
        value["native_management"] = self
            .smoke_management
            .clone()
            .unwrap_or_else(|| self.panes.native_management_diagnostic());
        value["native_management_evidence"] = json!(if self.smoke_management.is_some() {
            "screenshot_requested_frame"
        } else {
            "current_state"
        });
        let _ = std::fs::write(root, serde_json::to_vec_pretty(&value).unwrap_or_default());
    }
}
impl eframe::App for NativeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.render(ctx);
        if self.smoke {
            self.smoke_tick(ctx);
        }
        self.screenshot_events(ctx);
    }
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(service) = self.service.take() {
            let _ = self.handle.try_submit(NativeAction::Shutdown);
            let deadline = Instant::now() + Duration::from_secs(5);
            while self.handle.status().phase != ServicePhase::Shutdown && Instant::now() < deadline
            {
                self.handle.drain_completions();
                std::thread::sleep(Duration::from_millis(10));
            }
            if self.handle.status().phase == ServicePhase::Shutdown {
                let _ = service.join();
            }
        }
    }
}
#[cfg(test)]
thread_local! {
    // Only the native picker is substituted. Tests still click Export, stage
    // the original Body, and save/release the real service capability.
    static TEST_EXPORT_DESTINATIONS: std::cell::RefCell<VecDeque<Option<PathBuf>>> = Default::default();
    static TEST_INPUT_FILES:std::cell::RefCell<VecDeque<Option<PathBuf>>>=Default::default();
}

fn choose_input_file()->Option<PathBuf> {
    #[cfg(test)]
    if let Some(path)=TEST_INPUT_FILES.with(|q|q.borrow_mut().pop_front()) {return path;}
    rfd::FileDialog::new().set_title("가져올 파일 선택").pick_file()
}

fn choose_export_destination(name: &str) -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(destination) = TEST_EXPORT_DESTINATIONS.with(|queue| queue.borrow_mut().pop_front()) {
        return destination;
    }
    rfd::FileDialog::new().set_file_name(name).save_file()
}

/// Display names for `domain_events.kind` in the activity log (user decision,
/// 2026-12-07). Only the line drawn in the log changes: stored events,
/// subscriptions and trigger matching keep the kind written by the domain
/// (`conversation::push_event` and the runtime callers), and the log shows that
/// kind on hover. A kind that is not listed is shown unchanged, so a new event
/// is never hidden or given a guessed name. `RunFinished` covers every terminal
/// state, so its name does not claim success.
const EVENT_LABELS: &[(&str, &str)] = &[
    ("ConfigurationSeeded", "기본 설정 준비"),
    ("ConfigurationChanged", "설정 변경"),
    ("LLMChanged", "모델 설정 변경"),
    ("LLMProfileChanged", "작업 모델 전환"),
    ("InterceptChanged", "승인·차단 정책 변경"),
    ("InterceptDecision", "실행 승인 판정"),
    ("AssetsChanged", "자산 변경"),
    ("FindingCreated", "발견 사항 생성"),
    ("FindingReported", "발견 사항 보고"),
    ("FindingChanged", "발견 사항 변경"),
    ("TrafficCaptured", "트래픽 기록"),
    ("TrafficDeleted", "트래픽 삭제"),
    ("TaskCreated", "작업 생성"),
    ("TaskChanged", "작업 변경"),
    ("TaskConfigurationChanged", "작업 설정 변경"),
    ("TaskQueued", "작업 대기열 등록"),
    ("TaskStarted", "작업 시작"),
    ("TaskResumed", "작업 재개"),
    ("TaskTimedOut", "작업 시간 초과"),
    ("TaskGoalMet", "작업 목표 달성"),
    ("TaskBudgetRecovered", "작업 실행 시간 기록 복구"),
    ("TaskDeleted", "작업 삭제"),
    ("MainSessionCreated", "새 메인 대화 구간"),
    ("RunQueued", "실행 대기열 등록"),
    ("RunCancelled", "실행 취소"),
    ("RunFinished", "실행 종료"),
    ("ActivityAppended", "활동 기록 추가"),
    ("ActivityReplaced", "활동 기록 갱신"),
    ("ToolInvoked", "도구 호출"),
    ("ToolInvocationCompleted", "도구 호출 완료"),
    ("AgentMessageSent", "에이전트 메시지 전달"),
    ("SideQuestionCreated", "보조 질문 등록"),
    ("SideQuestionUpdated", "보조 질문 갱신"),
    ("ConversationLifecycleChanged", "대화 휴지통 상태 변경"),
];
fn event_label(kind: &str) -> &str {
    EVENT_LABELS
        .iter()
        .find(|(stored, _)| *stored == kind)
        .map_or(kind, |(_, label)| label)
}
/// The stored kind behind an activity-log line, for its hover text. Notices are
/// plain strings shared by every producer, so the log recovers the kind from the
/// same table instead of carrying a second field through all of them.
fn event_kind(label: &str) -> Option<&'static str> {
    EVENT_LABELS
        .iter()
        .find(|(_, shown)| *shown == label)
        .map(|(stored, _)| *stored)
}

fn purpose_label(purpose: &Purpose) -> &str {
    match purpose {
        Purpose::ProjectPrepare {..}=>"프로젝트 변경 검증",
        Purpose::ProjectCommand {..}=>"프로젝트 변경",
        Purpose::ProjectBody {..}=>"대상 보고서 읽기",
        Purpose::Prepare { .. } => "참조 버전 검사",
        Purpose::Open(_) => "프로젝트 열기",
        Purpose::Command { method, .. } => method,
        Purpose::Projection { method, .. } => method,
        Purpose::NativeOperation { mutation, .. } => {
            if *mutation {
                "실행 제어·기록 관리"
            } else {
                "실행 현황·삭제 영향 조회"
            }
        }
        Purpose::FormsSave { .. } | Purpose::SkillFileSave { .. } => "설정 저장",
        Purpose::FormsModelTest { .. } => "저장된 모델 연결 시험",
        Purpose::Secret { .. } => "자격 증명 저장",
        Purpose::SourceOperation { method, .. } => method,
        Purpose::SourceBody { .. } => "추가 관리 본문 조회",
        Purpose::SourceSecret { .. } => "추가 관리 자격 증명 저장",
        Purpose::Checkpoint => "체크포인트",
        Purpose::BypassToggle { .. } => "프로젝트 Bypass 변경",
        Purpose::Close => "프로젝트 정리",
        Purpose::Suspend => "절전·저장",
        Purpose::Shutdown => "앱 종료",
        Purpose::FileRead { .. } => "파일 읽기",
        Purpose::FileWrite { .. } => "파일 저장",
        Purpose::StageFile { .. } => "파일 가져오기 준비",
        Purpose::SaveFile { .. } => "파일 내보내기",
        Purpose::ExportFile { .. } => "내보내기 자료 준비",
        Purpose::ReleaseFile => "파일 토큰 해제",
    }
}

fn merge_pinned_expected(
    mut draft: Vec<Expected>,
    required: Vec<Expected>,
    pinned: &artex_core::Snapshot,
) -> Result<Vec<Expected>> {
    for reference in required {
        if draft
            .iter()
            .any(|old| old.collection == reference.collection && old.id == reference.id)
        {
            continue;
        }
        let row = pinned
            .get(&reference.collection, &reference.id)
            .ok_or_else(|| {
                Error::new(
                    "VERSION_CONFLICT",
                    "참조 객체를 표시할 때 읽은 버전이 없습니다. 내용을 다시 불러오세요.",
                )
            })?;
        draft.push(Expected {
            collection: reference.collection,
            id: reference.id,
            version: row.header.version.clone(),
        });
    }
    Ok(draft)
}
fn smoke_deadline_expired(started: Instant) -> bool {
    started.elapsed() > Duration::from_secs(90)
}
fn smoke_release_ready(path: Option<&std::path::Path>, released: &mut bool) -> bool {
    let Some(path) = path else {
        return true;
    };
    if *released {
        return true;
    }
    let Ok(metadata) = std::fs::symlink_metadata(path) else {
        return false;
    };
    #[cfg(windows)]
    let reparse = {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    };
    #[cfg(not(windows))]
    let reparse = false;
    if metadata.is_file() && !metadata.file_type().is_symlink() && !reparse {
        *released = true;
    }
    *released
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WorkspaceChoiceRoute {
    OpenNow,
    Confirm,
    Busy,
}
fn workspace_choice_route(phase: ServicePhase, transition_pending: bool) -> WorkspaceChoiceRoute {
    if transition_pending {
        return WorkspaceChoiceRoute::Busy;
    }
    match phase {
        ServicePhase::Closed => WorkspaceChoiceRoute::OpenNow,
        ServicePhase::Ready => WorkspaceChoiceRoute::Confirm,
        _ => WorkspaceChoiceRoute::Busy,
    }
}
fn restore_workspace_confirmation(
    incoming: &mut Option<OpenOptions>,
    next: &mut Option<OpenOptions>,
) {
    if let Some(options) = next.take() {
        *incoming = Some(options);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn smoke_hold_waits_for_regular_release_and_remembers_proof_through_shutdown() {
        let dir = tempfile::tempdir().unwrap();
        let release = dir.path().join("release");
        let mut confirmed = false;
        assert!(!smoke_release_ready(Some(&release), &mut confirmed));
        std::fs::create_dir(&release).unwrap();
        assert!(!smoke_release_ready(Some(&release), &mut confirmed));
        std::fs::remove_dir(&release).unwrap();
        std::fs::write(&release, b"release").unwrap();
        assert!(smoke_release_ready(Some(&release), &mut confirmed));
        std::fs::remove_file(&release).unwrap();
        assert!(smoke_release_ready(Some(&release), &mut confirmed));
        assert!(confirmed);
        let mut generic = false;
        assert!(smoke_release_ready(None, &mut generic));
        assert!(!generic);
        assert!(
            smoke_deadline_expired(Instant::now() - Duration::from_secs(91)),
            "hold must not skip the bounded smoke timeout"
        );
    }
    #[test]
    fn reference_preflight_never_rebases_an_existing_draft_or_a_displayed_reference() {
        let row:artex_core::Record=serde_json::from_value(json!({"header":{"id":"company_00000000000000000000000000000001","collection":"companies","version":"4","commit_seq":"4","created_at":"2026-10-13T00:00:00Z","updated_at":"2026-10-13T00:00:00Z","legacy_key":null},"data":{}})).unwrap();
        let company = Expected {
            collection: "companies".into(),
            id: row.header.id.clone(),
            version: "9".into(),
        };
        let task = Expected {
            collection: "tasks".into(),
            id: "task_00000000000000000000000000000001".into(),
            version: "2".into(),
        };
        let snapshot = artex_core::Snapshot {
            workspace_id: "workspace_00000000000000000000000000000001".into(),
            commit_seq: 4,
            collections: BTreeMap::from([(
                "companies".into(),
                BTreeMap::from([(row.header.id.clone(), row)]),
            )]),
        };
        let merged = merge_pinned_expected(
            vec![task.clone()],
            vec![
                Expected {
                    version: "7".into(),
                    ..task.clone()
                },
                company.clone(),
            ],
            &snapshot,
        )
        .unwrap();
        assert_eq!(merged[0].version, "2");
        assert_eq!(merged[1].version, "4");
        let unknown = Expected {
            collection: "assets".into(),
            id: "asset_00000000000000000000000000000001".into(),
            version: "1".into(),
        };
        assert_eq!(
            merge_pinned_expected(vec![], vec![unknown], &snapshot)
                .unwrap_err()
                .code,
            "VERSION_CONFLICT"
        );
    }
    #[test]
    fn attachment_identity_is_checked_against_its_selected_context() {
        let full = artex_core::contracts::read("rpc.v1.schema.json");
        let schema = full["methods"]["ui.chatUpload"].clone();
        let task = "task_00000000000000000000000000000001";
        let conversation = "conversation_00000000000000000000000000000001";
        assert!(
            artex_core::validate_contract(
                &schema,
                &full,
                &json!({"scope":"session","id":conversation,"files":[]})
            )
            .is_ok()
        );
        assert!(
            artex_core::validate_contract(
                &schema,
                &full,
                &json!({"scope":"task","id":task,"files":[]})
            )
            .is_ok()
        );
        assert!(
            artex_core::validate_contract(
                &schema,
                &full,
                &json!({"scope":"session","id":task,"files":[]})
            )
            .is_err()
        );
        assert!(
            artex_core::validate_contract(
                &schema,
                &full,
                &json!({"scope":"task","id":conversation,"files":[]})
            )
            .is_err()
        );
    }
}
fn close_to_background(background: bool, tray_available: bool, smoke: bool) -> bool {
    background && tray_available && !smoke
}

pub fn configure(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    // The theme owns both faces so the regular and title weights cannot be
    // installed from two diverging definitions.
    ctx.set_fonts(crate::theme::fonts());
    crate::theme::apply(ctx);
}

#[cfg(test)]
mod workspace_switch_tests {
    use super::*;

    #[test]
    fn open_workspace_requires_confirmation_and_transitions_reject_reentry() {
        assert_eq!(
            workspace_choice_route(ServicePhase::Closed, false),
            WorkspaceChoiceRoute::OpenNow
        );
        assert_eq!(
            workspace_choice_route(ServicePhase::Ready, false),
            WorkspaceChoiceRoute::Confirm
        );
        for phase in [
            ServicePhase::Closed,
            ServicePhase::Ready,
            ServicePhase::Opening,
            ServicePhase::Closing,
            ServicePhase::Shutdown,
            ServicePhase::RecoveryRequired,
        ] {
            assert_eq!(
                workspace_choice_route(phase, true),
                WorkspaceChoiceRoute::Busy
            );
        }
        for phase in [
            ServicePhase::Opening,
            ServicePhase::Closing,
            ServicePhase::Shutdown,
            ServicePhase::RecoveryRequired,
        ] {
            assert_eq!(
                workspace_choice_route(phase, false),
                WorkspaceChoiceRoute::Busy
            );
        }
    }

    #[test]
    fn failed_close_preserves_options_for_explicit_retry_without_a_latent_auto_open() {
        for options in [
            OpenOptions {
                path: PathBuf::from("existing-target"),
                mode: OpenMode::ProjectExisting,
                read_only: true,
            },
            OpenOptions {
                path: PathBuf::from("new-target"),
                mode: OpenMode::ProjectCreate {
                    name: "New named space".into(),
                },
                read_only: false,
            },
        ] {
            let mut next = Some(options.clone());
            let mut incoming = None;
            restore_workspace_confirmation(&mut incoming, &mut next);
            assert!(
                next.is_none(),
                "An unrelated future close must not open this target"
            );
            let retry = incoming.take().unwrap();
            assert_eq!(retry.path, options.path);
            assert_eq!(retry.read_only, options.read_only);
            match (retry.mode, options.mode) {
                (OpenMode::ProjectExisting, OpenMode::ProjectExisting) => {}
                (OpenMode::ProjectCreate { name: a }, OpenMode::ProjectCreate { name: b }) => assert_eq!(a, b),
                _ => panic!("The user's selected create/existing mode changed"),
            }
            assert!(
                incoming.is_none(),
                "Canceling the confirmation retains no target"
            );
        }
    }

    #[test]
    fn real_service_switch_saves_old_space_and_opens_create_then_existing_modes() {
        let directory = tempfile::tempdir().unwrap();
        let first = directory.path().join("first");
        let second = directory.path().join("second");
        let service = Service::spawn(ServiceConfig::default()).unwrap();
        let handle = service.handle();
        let wait = |ticket: NativeTicket| {
            let deadline = Instant::now() + Duration::from_secs(60);
            loop {
                for completion in handle.drain_completions() {
                    if completion.ticket == ticket {
                        return completion.result.unwrap();
                    }
                }
                assert!(
                    Instant::now() < deadline,
                    "Switch completion deadline: {ticket:?}"
                );
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        let first_scope = wait(
            handle
                .try_submit(NativeAction::Open(OpenOptions {
                    path: first.clone(),
                    mode: OpenMode::ProjectCreate {
                        name: "First space".into(),
                    },
                    read_only: false,
                }))
                .unwrap(),
        )
        .scope
        .unwrap();
        wait(
            handle
                .try_submit(NativeAction::Command {
                    scope: first_scope.clone(),
                    command: NativeCommand::new(
                        "ui.createCompany",
                        json!({"name":"Saved before switching","scope":[]}),
                        vec![],
                    ),
                })
                .unwrap(),
        );
        let target = OpenOptions {
            path: second.clone(),
            mode: OpenMode::ProjectCreate {
                name: "Second space".into(),
            },
            read_only: false,
        };
        assert_eq!(
            workspace_choice_route(handle.status().phase, false),
            WorkspaceChoiceRoute::Confirm
        );
        assert_eq!(handle.scope().unwrap(), first_scope);
        assert!(
            !second.exists(),
            "Selecting a new destination must not create or switch early"
        );
        let mut next = Some(target);
        wait(
            handle
                .try_submit(NativeAction::Close {
                    scope: first_scope.clone(),
                })
                .unwrap(),
        );
        assert_eq!(handle.status().phase, ServicePhase::Closed);
        let second_scope = wait(
            handle
                .try_submit(NativeAction::Open(next.take().unwrap()))
                .unwrap(),
        )
        .scope
        .unwrap();
        assert_ne!(second_scope.workspace_id, first_scope.workspace_id);
        assert_eq!(
            handle
                .try_submit(NativeAction::Query {
                    scope: first_scope,
                    query: NativeQuery::WorkspaceInfo
                })
                .unwrap_err()
                .code,
            "STALE_EPOCH"
        );
        wait(
            handle
                .try_submit(NativeAction::Close {
                    scope: second_scope,
                })
                .unwrap(),
        );
        let restored = wait(
            handle
                .try_submit(NativeAction::Open(OpenOptions {
                    path: first,
                    mode: OpenMode::ProjectExisting,
                    read_only: true,
                }))
                .unwrap(),
        )
        .scope
        .unwrap();
        let snapshot = handle.snapshot().unwrap();
        assert_eq!(snapshot.records("companies").len(), 1);
        assert_eq!(
            snapshot.records("companies")[0].data["name"],
            "Saved before switching"
        );
        assert!(handle.view().unwrap().workspace.read_only);
        wait(
            handle
                .try_submit(NativeAction::Close { scope: restored })
                .unwrap(),
        );
        wait(handle.try_submit(NativeAction::Shutdown).unwrap());
        service.join().unwrap();
    }
}

#[cfg(all(test, windows))]
#[path = "app_workflow_e2e_tests.rs"]
mod app_workflow_e2e_tests;

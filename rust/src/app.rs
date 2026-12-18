use crate::jira::JiraClient;
use crate::model::*;
use chrono::Local;
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontId, Frame, Id, Layout, Margin, Rect, Response,
    RichText, ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

// ---------- 颜色 ----------
const BG: Color32 = Color32::from_rgb(244, 246, 250);
const WHITE: Color32 = Color32::from_rgb(255, 255, 255);
const BORDER: Color32 = Color32::from_rgb(232, 235, 241);
const TEXT: Color32 = Color32::from_rgb(31, 41, 55);
const TEXT2: Color32 = Color32::from_rgb(71, 84, 103);
const MUTED: Color32 = Color32::from_rgb(124, 135, 154);
const FAINT: Color32 = Color32::from_rgb(152, 162, 179);
const BLUE: Color32 = Color32::from_rgb(37, 99, 235);
const BLUE_DARK: Color32 = Color32::from_rgb(29, 78, 216);
const BLUE_BG: Color32 = Color32::from_rgb(234, 241, 255);
const GREEN: Color32 = Color32::from_rgb(22, 163, 74);
const GREEN_BG: Color32 = Color32::from_rgb(231, 247, 239);
const RED: Color32 = Color32::from_rgb(220, 38, 38);
const RED_BG: Color32 = Color32::from_rgb(254, 236, 236);
const AMBER: Color32 = Color32::from_rgb(217, 119, 6);
const AMBER_BG: Color32 = Color32::from_rgb(255, 243, 220);
const PURPLE: Color32 = Color32::from_rgb(124, 58, 237);
const PURPLE_BG: Color32 = Color32::from_rgb(241, 234, 255);
const HOVER: Color32 = Color32::from_rgb(248, 250, 252);

const ROW_H: f32 = 54.0;
const HEADER_H: f32 = 36.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Todo,
    Epics,
    Projects,
    Done,
    Settings,
}

const NAV: [(Page, &str, &str); 5] = [
    (Page::Todo, "待办", "指派给我且尚未完成的任务"),
    (Page::Epics, "Epic", "Epic 概览与子任务进度"),
    (Page::Projects, "项目", "项目分布与我参与的情况"),
    (Page::Done, "已完成", "我最近完成的任务记录"),
    (Page::Settings, "配置", "Jira 连接、数据范围与查询设置"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum EpicMode {
    Mine,
    All,
}

#[derive(Default)]
struct AppData {
    todo: Vec<Issue>,
    done: Vec<Issue>,
    epics: Vec<Issue>,
    projects: Vec<JiraProject>,
    project_issues: Vec<Issue>,
    sprints: Vec<JiraSprint>,
    epic_progress: EpicProgress,
    total_todo: i64,
    total_done: i64,
    total_epics: i64,
}

struct LoadedData {
    me: Option<JiraUser>,
    data: AppData,
}

enum Msg {
    Loaded { seq: u64, result: Result<LoadedData, String> },
    Completed { key: String, result: Result<(String, String), String> },
    EditAux { key: String, transitions: Vec<JiraTransition>, sprints: Vec<JiraSprint>, epics: Vec<EpicOption> },
    EditSaved { key: String, result: Result<(), String> },
    CreateAux { project_key: String, epics: Vec<EpicOption>, sprints: Vec<JiraSprint> },
    Created { result: Result<String, String> },
    Users { target: UserTarget, query: String, result: Result<Vec<JiraUser>, String> },
    Tested { result: Result<String, String> },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum UserTarget {
    EditAssignee,
    EditReporter,
    CreateAssignee,
    CreateReporter,
    SettingsReporter,
}

#[derive(Clone, Default)]
struct UserField {
    selected: JiraUser,
    text: String,
    options: Vec<JiraUser>,
    open: bool,
    loading: bool,
    searched: bool,
    last_query: String,
}

impl UserField {
    fn from_user(u: JiraUser) -> Self {
        let text = if u.display_name.trim().is_empty() && u.name.trim().is_empty() {
            String::new()
        } else {
            u.label_inline()
        };
        Self { selected: u, text, ..Default::default() }
    }
}

struct EditState {
    issue: Issue,
    is_epic: bool,
    summary: String,
    type_id: String,
    epic_name: String,
    assignee: UserField,
    reporter: UserField,
    original_hours: String,
    remaining_hours: String,
    sprint_id: String,
    epic_key: String,
    status_id: String,
    transitions: Vec<JiraTransition>,
    sprints: Vec<JiraSprint>,
    epics: Vec<EpicOption>,
    saving: bool,
    error: Option<String>,
}

struct CreateState {
    projects: Vec<JiraProject>,
    preset: Option<EpicOption>,
    preset_project: Option<String>,
    project_key: String,
    type_id: String,
    summary: String,
    epic_key: String,
    sprint_id: String,
    assignee: UserField,
    reporter: UserField,
    original_hours: String,
    remaining_hours: String,
    epics: Vec<EpicOption>,
    sprints: Vec<JiraSprint>,
    saving: bool,
    error: Option<String>,
}

#[derive(Clone)]
enum TableAction {
    Edit(Issue),
    Complete(Issue),
    AddTask(Issue),
}

pub struct App {
    config: JiraConfig,
    draft: JiraConfig,
    me: Option<JiraUser>,
    data: AppData,
    page: Page,
    epic_mode: EpicMode,
    loading: bool,
    error: Option<String>,
    last_sync: Option<String>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    load_seq: u64,
    last_load: Instant,
    ready_signal: Option<std::path::PathBuf>,
    ready_frames: u32,

    // 筛选
    search: String,
    project_filter: String,
    status_filter: String,
    priority_filter: String,
    only_this_week: bool,
    project_search: String,

    // 弹窗
    edit: Option<EditState>,
    create: Option<CreateState>,
    completing_key: Option<String>,

    // 配置页
    settings_reporter: UserField,
    show_token: bool,
    test_result: Option<Result<String, String>>,
    testing: bool,
    saving_settings: bool,

    toast: Option<(String, bool, Instant)>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, cfg: JiraConfig) -> Self {
        setup_fonts(&cc.egui_ctx);
        setup_style(&cc.egui_ctx);
        let (tx, rx) = channel();
        let mut app = Self {
            draft: cfg.clone(),
            settings_reporter: UserField::from_user(cfg.default_reporter.clone()),
            config: cfg,
            me: None,
            data: AppData::default(),
            page: Page::Todo,
            epic_mode: EpicMode::Mine,
            loading: false,
            error: None,
            last_sync: None,
            tx,
            rx,
            load_seq: 0,
            last_load: Instant::now(),
            ready_signal: std::env::var_os("MYTASKS_READY_FILE").map(std::path::PathBuf::from),
            ready_frames: 0,
            search: String::new(),
            project_filter: "all".into(),
            status_filter: "all".into(),
            priority_filter: "all".into(),
            only_this_week: false,
            project_search: String::new(),
            edit: None,
            create: None,
            completing_key: None,
            show_token: false,
            test_result: None,
            testing: false,
            saving_settings: false,
            toast: None,
        };
        app.start_load(&cc.egui_ctx);
        app
    }

    fn toast_ok(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), true, Instant::now()));
    }
    fn toast_err(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), false, Instant::now()));
    }

    fn start_load(&mut self, ctx: &egui::Context) {
        self.loading = true;
        self.error = None;
        self.load_seq += 1;
        let seq = self.load_seq;
        self.last_load = Instant::now();
        let cfg = self.config.clone();
        let mode = self.epic_mode;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = load_all(&cfg, mode);
            let _ = tx.send(Msg::Loaded { seq, result });
            ctx.request_repaint();
        });
    }

    fn set_epic_mode(&mut self, mode: EpicMode, ctx: &egui::Context) {
        if self.epic_mode != mode {
            self.epic_mode = mode;
            self.start_load(ctx);
        }
    }

    fn set_page(&mut self, page: Page, ctx: &egui::Context) {
        if self.page != page {
            self.page = page;
            if page == Page::Settings {
                self.draft = self.config.clone();
                self.settings_reporter = UserField::from_user(self.config.default_reporter.clone());
                self.test_result = None;
                self.show_token = false;
            }
        }
        let _ = ctx;
    }

    fn handle_msg(&mut self, msg: Msg, ctx: &egui::Context) {
        match msg {
            Msg::Loaded { seq, result } => {
                if seq != self.load_seq {
                    return;
                }
                self.loading = false;
                match result {
                    Ok(loaded) => {
                        self.data = loaded.data;
                        if loaded.me.is_some() {
                            self.me = loaded.me;
                        }
                        self.error = None;
                        self.last_sync = Some(Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
                    }
                    Err(e) => {
                        self.error = Some(e);
                        self.loading = false;
                    }
                }
            }
            Msg::Completed { key, result } => {
                if self.completing_key.as_deref() == Some(key.as_str()) {
                    self.completing_key = None;
                }
                match result {
                    Ok((transition, status)) => {
                        if !status.is_empty() {
                            self.toast_ok(format!("{} 已完成 → {}", key, status));
                        } else {
                            self.toast_ok(format!("{} 已完成（{}）", key, transition));
                        }
                        self.start_load(ctx);
                    }
                    Err(e) => {
                        self.toast_err(format!("完成 {} 失败：{}", key, e));
                    }
                }
            }
            Msg::EditAux { key, transitions, sprints, epics } => {
                if let Some(e) = self.edit.as_mut() {
                    if e.issue.key == key {
                        e.transitions = transitions;
                        e.sprints = sprints;
                        e.epics = epics;
                    }
                }
            }
            Msg::EditSaved { key, result } => {
                if let Some(e) = self.edit.as_mut() {
                    if e.issue.key == key {
                        e.saving = false;
                        match &result {
                            Ok(()) => {}
                            Err(err) => e.error = Some(err.clone()),
                        }
                    }
                }
                if result.is_ok() {
                    self.edit = None;
                    self.toast_ok(format!("{} 已保存并同步 Jira", key));
                    self.start_load(ctx);
                }
            }
            Msg::CreateAux { project_key, epics, sprints } => {
                if let Some(c) = self.create.as_mut() {
                    if c.project_key == project_key {
                        let mut list = epics;
                        if c.preset_project.as_deref() == Some(project_key.as_str()) {
                            if let Some(p) = &c.preset {
                                if !list.iter().any(|e| e.key == p.key) {
                                    list.insert(0, p.clone());
                                }
                            }
                        }
                        c.epics = list;
                        c.sprints = sprints;
                        if c.sprint_id.is_empty() {
                            if let Some(s) = sprint_for_today(&c.sprints) {
                                c.sprint_id = s.id.to_string();
                            }
                        }
                    }
                }
            }
            Msg::Created { result } => {
                match result {
                    Ok(key) => {
                        self.create = None;
                        self.toast_ok(format!("已创建 {} 并同步 Jira", key));
                        self.start_load(ctx);
                    }
                    Err(e) => {
                        if let Some(c) = self.create.as_mut() {
                            c.saving = false;
                            c.error = Some(e);
                        }
                    }
                }
            }
            Msg::Users { target, query, result } => {
                if let Some(uf) = self.user_field_mut(target) {
                    if uf.last_query == query {
                        uf.loading = false;
                        uf.searched = true;
                        match result {
                            Ok(list) => uf.options = list,
                            Err(_) => uf.options = Vec::new(),
                        }
                    }
                }
            }
            Msg::Tested { result } => {
                self.testing = false;
                self.test_result = Some(result);
            }
        }
    }

    fn user_field_mut(&mut self, target: UserTarget) -> Option<&mut UserField> {
        match target {
            UserTarget::EditAssignee => self.edit.as_mut().map(|e| &mut e.assignee),
            UserTarget::EditReporter => self.edit.as_mut().map(|e| &mut e.reporter),
            UserTarget::CreateAssignee => self.create.as_mut().map(|c| &mut c.assignee),
            UserTarget::CreateReporter => self.create.as_mut().map(|c| &mut c.reporter),
            UserTarget::SettingsReporter => Some(&mut self.settings_reporter),
        }
    }

    // ---------- 操作 ----------
    fn start_complete(&mut self, issue: Issue, ctx: &egui::Context) {
        if self.completing_key.is_some() {
            return;
        }
        self.completing_key = Some(issue.key.clone());
        let cfg = self.config.clone();
        let key = issue.key.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = JiraClient::new(&cfg).and_then(|c| c.complete(&key));
            let _ = tx.send(Msg::Completed { key, result });
            ctx.request_repaint();
        });
    }

    fn open_edit(&mut self, issue: Issue, ctx: &egui::Context) {
        let is_epic = issue.is_epic();
        let assignee = JiraUser {
            name: issue.assignee_name.clone(),
            display_name: issue.assignee.clone(),
            email_address: String::new(),
            active: None,
        };
        let reporter = JiraUser {
            name: issue.reporter_name.clone(),
            display_name: issue.reporter.clone(),
            email_address: String::new(),
            active: None,
        };
        let state = EditState {
            summary: issue.summary.clone(),
            type_id: if issue.type_id.is_empty() { "10100".into() } else { issue.type_id.clone() },
            epic_name: issue.epic_name.clone().unwrap_or_default(),
            assignee: UserField::from_user(assignee),
            reporter: UserField::from_user(reporter),
            original_hours: seconds_to_hours(issue.original_estimate),
            remaining_hours: seconds_to_hours(issue.remaining_estimate),
            sprint_id: issue.sprint_id.clone().unwrap_or_default(),
            epic_key: issue.epic_key.clone().unwrap_or_default(),
            status_id: String::new(),
            transitions: Vec::new(),
            sprints: Vec::new(),
            epics: Vec::new(),
            saving: false,
            error: None,
            issue: issue.clone(),
            is_epic,
        };
        self.edit = Some(state);

        let cfg = self.config.clone();
        let key = issue.key.clone();
        let project_key = issue.project_key.clone();
        let board_id = issue
            .sprint_board_id
            .as_ref()
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(BOARD_ID);
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = JiraClient::new(&cfg).map(|c| {
                let transitions = c.transitions(&key).unwrap_or_default();
                let sprints = c.sprints(board_id).unwrap_or_default();
                let jql = format!(
                    "issuetype = Epic AND project = {} AND statusCategory != Done ORDER BY updated DESC",
                    project_key
                );
                let epics = fetch_epic_options(&c, &jql);
                (transitions, sprints, epics)
            });
            if let Ok((transitions, sprints, epics)) = result {
                let _ = tx.send(Msg::EditAux { key, transitions, sprints, epics });
            }
            ctx.request_repaint();
        });
    }

    fn start_edit_save(&mut self, ctx: &egui::Context) {
        let Some(e) = self.edit.as_mut() else { return };
        if e.saving {
            return;
        }
        if e.summary.trim().is_empty() {
            e.error = Some("标题不能为空".into());
            return;
        }
        e.saving = true;
        e.error = None;
        let key = e.issue.key.clone();
        let mut fields = serde_json::Map::new();
        fields.insert("summary".into(), json!(e.summary.trim()));
        fields.insert(
            "assignee".into(),
            if e.assignee.selected.name.trim().is_empty() {
                Value::Null
            } else {
                json!({ "name": e.assignee.selected.name.trim() })
            },
        );
        fields.insert(
            "reporter".into(),
            if e.reporter.selected.name.trim().is_empty() {
                Value::Null
            } else {
                json!({ "name": e.reporter.selected.name.trim() })
            },
        );
        if e.is_epic {
            let epic_name = if e.epic_name.trim().is_empty() {
                e.summary.trim().to_string()
            } else {
                e.epic_name.trim().to_string()
            };
            fields.insert("customfield_10105".into(), json!(epic_name));
        } else {
            fields.insert("issuetype".into(), json!({ "id": e.type_id }));
            fields.insert(
                "customfield_10109".into(),
                if e.sprint_id.is_empty() {
                    Value::Null
                } else {
                    json!(e.sprint_id.parse::<i64>().unwrap_or(0))
                },
            );
            fields.insert(
                "customfield_10110".into(),
                if e.epic_key.trim().is_empty() {
                    Value::Null
                } else {
                    json!(e.epic_key.trim())
                },
            );
            fields.insert(
                "timetracking".into(),
                json!({
                    "originalEstimate": hours_text(&e.original_hours),
                    "remainingEstimate": hours_text(&e.remaining_hours)
                }),
            );
        }
        let status_id = e.status_id.clone();
        let cfg = self.config.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = JiraClient::new(&cfg).and_then(|c| {
                c.update_issue(&key, Value::Object(fields))?;
                if !status_id.is_empty() {
                    c.transition(&key, &status_id)?;
                }
                Ok(())
            });
            let _ = tx.send(Msg::EditSaved { key, result });
            ctx.request_repaint();
        });
    }

    fn open_create(&mut self, preset: Option<EpicOption>, preset_project: Option<String>, ctx: &egui::Context) {
        let preferred: Vec<String> = self.data.todo.iter().map(|i| i.project_key.clone()).collect();
        let mut projects = self.data.projects.clone();
        projects.sort_by_key(|p| !preferred.contains(&p.key));
        let project_key = preset_project
            .clone()
            .or_else(|| projects.first().map(|p| p.key.clone()))
            .unwrap_or_default();
        let assignee = self
            .me
            .clone()
            .map(|m| JiraUser {
                active: None,
                ..m
            })
            .unwrap_or_default();
        let reporter = self.config.default_reporter.clone();
        let preset_name = preset.as_ref().map(|p| p.name.clone()).unwrap_or_default();
        let preset_key = preset.as_ref().map(|p| p.key.clone()).unwrap_or_default();
        let state = CreateState {
            projects,
            preset: preset.clone(),
            preset_project: preset_project.clone(),
            project_key: project_key.clone(),
            type_id: "10100".into(),
            summary: preset_name,
            epic_key: preset_key,
            sprint_id: String::new(),
            assignee: UserField::from_user(assignee),
            reporter: UserField::from_user(reporter),
            original_hours: String::new(),
            remaining_hours: String::new(),
            epics: preset.into_iter().collect(),
            sprints: Vec::new(),
            saving: false,
            error: None,
        };
        self.create = Some(state);
        self.start_create_aux(&project_key, ctx);
    }

    fn start_create_aux(&mut self, project_key: &str, ctx: &egui::Context) {
        if project_key.is_empty() {
            return;
        }
        let pk = project_key.to_string();
        let cfg = self.config.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            if let Ok(c) = JiraClient::new(&cfg) {
                let jql = format!(
                    "issuetype = Epic AND project = {} AND statusCategory != Done ORDER BY updated DESC",
                    pk
                );
                let epics = fetch_epic_options(&c, &jql);
                let sprints = c.sprints(BOARD_ID).unwrap_or_default();
                let _ = tx.send(Msg::CreateAux { project_key: pk, epics, sprints });
            }
            ctx.request_repaint();
        });
    }

    fn start_create_save(&mut self, ctx: &egui::Context) {
        let Some(c) = self.create.as_mut() else { return };
        if c.saving {
            return;
        }
        if c.summary.trim().is_empty() {
            c.error = Some("标题不能为空".into());
            return;
        }
        if c.project_key.is_empty() {
            c.error = Some("请选择项目".into());
            return;
        }
        if c.epic_key.trim().is_empty() {
            c.error = Some("请选择 Epic（该 Jira 创建任务时 Epic 为必填）".into());
            return;
        }
        c.saving = true;
        c.error = None;
        let mut fields = serde_json::Map::new();
        fields.insert("project".into(), json!({ "key": c.project_key }));
        fields.insert("issuetype".into(), json!({ "id": c.type_id }));
        fields.insert("summary".into(), json!(c.summary.trim()));
        if !c.reporter.selected.name.trim().is_empty() {
            fields.insert("reporter".into(), json!({ "name": c.reporter.selected.name.trim() }));
        }
        fields.insert("customfield_10110".into(), json!(c.epic_key.trim()));
        if !c.assignee.selected.name.trim().is_empty() {
            fields.insert("assignee".into(), json!({ "name": c.assignee.selected.name.trim() }));
        }
        if !c.sprint_id.is_empty() {
            fields.insert("customfield_10109".into(), json!(c.sprint_id.parse::<i64>().unwrap_or(0)));
        }
        let original = hours_text(&c.original_hours);
        let remaining = hours_text(&c.remaining_hours);
        if !original.is_empty() || !remaining.is_empty() {
            fields.insert(
                "timetracking".into(),
                json!({ "originalEstimate": original, "remainingEstimate": remaining }),
            );
        }
        let cfg = self.config.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = JiraClient::new(&cfg).and_then(|cl| cl.create_issue(Value::Object(fields)));
            let _ = tx.send(Msg::Created { result });
            ctx.request_repaint();
        });
    }

    fn handle_save_settings(&mut self, ctx: &egui::Context) {
        if self.saving_settings {
            return;
        }
        self.draft.default_reporter = self.settings_reporter.selected.clone();
        match save_config(&self.draft) {
            Ok(()) => {
                self.config = self.draft.clone();
                self.toast_ok("配置已保存，正在刷新数据");
                self.start_load(ctx);
            }
            Err(e) => self.toast_err(e),
        }
    }

    fn handle_test(&mut self, ctx: &egui::Context) {
        if self.testing {
            return;
        }
        self.testing = true;
        self.test_result = None;
        let cfg = self.draft.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = JiraClient::new(&cfg).and_then(|c| c.test());
            let _ = tx.send(Msg::Tested { result });
            ctx.request_repaint();
        });
    }

    // ---------- 筛选计算 ----------
    fn current_sprint(&self) -> Option<String> {
        sprint_for_today(&self.data.sprints).map(|s| s.name.clone())
    }

    fn matches_search(&self, i: &Issue) -> bool {
        if self.project_filter != "all" && i.project_key != self.project_filter {
            return false;
        }
        let q = self.search.trim().to_lowercase();
        if q.is_empty() {
            return true;
        }
        let fields = [
            i.key.as_str(),
            i.summary.as_str(),
            i.assignee.as_str(),
            i.epic_name.as_deref().unwrap_or(""),
            i.project_name.as_str(),
        ];
        fields.iter().any(|f| f.to_lowercase().contains(&q))
    }

    fn matches_done(&self, i: &Issue) -> bool {
        if !self.matches_search(i) {
            return false;
        }
        if self.status_filter != "all" && i.status != self.status_filter {
            return false;
        }
        if self.priority_filter != "all"
            && priority_tone(&i.priority, &i.priority_id) != self.priority_filter
        {
            return false;
        }
        true
    }

    fn filtered_todo(&self) -> Vec<Issue> {
        let current = self.current_sprint();
        let mut list: Vec<Issue> = self
            .data
            .todo
            .iter()
            .filter(|i| self.matches_search(i))
            .filter(|i| {
                !self.only_this_week
                    || current.is_none()
                    || i.sprint.as_deref() == current.as_deref()
            })
            .cloned()
            .collect();
        list.sort_by(|a, b| {
            let ai = a.sprint_id.as_ref().and_then(|s| s.parse::<u64>().ok());
            let bi = b.sprint_id.as_ref().and_then(|s| s.parse::<u64>().ok());
            match (ai, bi) {
                (Some(x), Some(y)) => x.cmp(&y).then_with(|| a.sprint.cmp(&b.sprint)),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            }
        });
        list
    }

    fn filtered_done(&self) -> Vec<Issue> {
        self.data.done.iter().filter(|i| self.matches_done(i)).cloned().collect()
    }

    fn filtered_epics(&self) -> Vec<Issue> {
        self.data
            .epics
            .iter()
            .filter(|i| {
                if self.project_filter != "all" && i.project_key != self.project_filter {
                    return false;
                }
                let q = self.search.trim().to_lowercase();
                if q.is_empty() {
                    return true;
                }
                [
                    i.key.as_str(),
                    i.summary.as_str(),
                    i.epic_name.as_deref().unwrap_or(""),
                    i.assignee.as_str(),
                    i.project_name.as_str(),
                ]
                .iter()
                .any(|f| f.to_lowercase().contains(&q))
            })
            .cloned()
            .collect()
    }

    fn done_statuses(&self) -> Vec<String> {
        let mut set: Vec<String> = Vec::new();
        for i in &self.data.done {
            if !set.contains(&i.status) {
                set.push(i.status.clone());
            }
        }
        set
    }

    // ---------- 渲染：整体 ----------
    fn sidebar_ui(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            Frame::none()
                .fill(BLUE)
                .rounding(10.0)
                .inner_margin(Margin::symmetric(10.0, 6.0))
                .show(ui, |ui| {
                    ui.label(RichText::new("任").color(WHITE).size(17.0).strong());
                });
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.add_space(1.0);
                ui.label(RichText::new("我的任务").size(16.0).strong().color(TEXT));
                ui.label(RichText::new("Jira 桌面工作台").size(11.0).color(FAINT));
            });
        });
        ui.add_space(14.0);
        for (p, label, _) in NAV {
            let active = self.page == p;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width() - 20.0, 40.0), Sense::click());
            let rect = rect.translate(Vec2::new(10.0, 0.0));
            let bg = if active {
                BLUE_BG
            } else if resp.hovered() {
                HOVER
            } else {
                WHITE
            };
            if bg != WHITE {
                ui.painter().rect_filled(rect, egui::Rounding::same(9.0), bg);
            }
            let color = if active { BLUE_DARK } else { TEXT2 };
            ui.painter().text(
                rect.left_center() + Vec2::new(14.0, 0.0),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(14.0),
                color,
            );
            if active {
                ui.painter().circle_filled(rect.right_center() - Vec2::new(12.0, 0.0), 2.5, BLUE);
            }
            if resp.hovered() {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() {
                self.set_page(p, ctx);
            }
            ui.add_space(2.0);
        }
        let remain = ui.available_height();
        if remain > 68.0 {
            ui.add_space(remain - 68.0);
        }
        ui.separator();
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            Frame::none()
                .fill(Color32::from_rgb(232, 238, 251))
                .rounding(17.0)
                .inner_margin(Margin::symmetric(8.0, 6.0))
                .show(ui, |ui| {
                    let name = self.me.as_ref().map(|m| m.display_name.clone()).unwrap_or_default();
                    let text = if name.is_empty() { "我".to_string() } else { tail_chars(&name, 2) };
                    ui.label(RichText::new(text).size(12.0).strong().color(BLUE_DARK));
                });
            ui.add_space(4.0);
            ui.vertical(|ui| {
                let name = self
                    .me
                    .as_ref()
                    .map(|m| m.display_name.clone())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Jira 用户".into());
                let sub = self
                    .me
                    .as_ref()
                    .map(|m| m.email_address.clone())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| self.config.base_url.clone());
                ui.label(RichText::new(fit_text(&name, 108.0, 12.0)).size(12.0).strong().color(TEXT));
                ui.label(RichText::new(fit_text(&sub, 108.0, 10.0)).size(10.0).color(FAINT));
            });
            let dot_color = if self.error.is_some() { RED } else { GREEN };
            let (r, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 3.5, dot_color);
        });
        ui.add_space(10.0);
    }

    fn topbar_ui(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let (_, label, desc) = NAV.iter().find(|(p, _, _)| *p == self.page).copied().unwrap_or(NAV[0]);
        ui.set_min_height(54.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(label).size(20.0).strong().color(TEXT));
                ui.add_space(1.0);
                ui.label(RichText::new(desc).size(12.0).color(MUTED));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let refresh_text = if self.loading { "刷新中…" } else { "刷新" };
                let refresh = egui::Button::new(RichText::new(refresh_text).size(13.0).color(TEXT2))
                    .fill(WHITE)
                    .stroke(Stroke::new(1.0, Color32::from_rgb(223, 228, 236)))
                    .rounding(egui::Rounding::same(8.0))
                    .min_size(Vec2::new(72.0, 32.0));
                if ui.add_enabled(!self.loading, refresh).clicked() {
                    self.start_load(ctx);
                }
                if self.page == Page::Todo {
                    let add = egui::Button::new(RichText::new("＋ 新增待办").size(13.0).strong().color(WHITE))
                        .fill(BLUE)
                        .stroke(Stroke::NONE)
                        .rounding(egui::Rounding::same(8.0))
                        .min_size(Vec2::new(100.0, 32.0));
                    if ui.add_enabled(!self.loading, add).clicked() {
                        self.open_create(None, None, ctx);
                    }
                }
                let sync = self
                    .last_sync
                    .clone()
                    .unwrap_or_else(|| "--".into());
                ui.label(RichText::new(format!("上次同步：{}", sync)).size(11.0).color(FAINT));
                ui.add_space(4.0);
            });
        });
    }

    fn content_ui(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        if let Some(err) = self.error.clone() {
            Frame::none()
                .fill(Color32::from_rgb(254, 242, 242))
                .stroke(Stroke::new(1.0, Color32::from_rgb(254, 202, 202)))
                .rounding(egui::Rounding::same(10.0))
                .inner_margin(Margin::symmetric(14.0, 10.0))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("连接异常").strong().color(RED).size(13.0));
                        ui.label(RichText::new(fit_text(&err, ui.available_width() - 130.0, 13.0)).color(RED).size(13.0));
                        if ui.button("重试").clicked() {
                            self.start_load(ctx);
                        }
                    });
                });
            ui.add_space(12.0);
        }
        match self.page {
            Page::Todo => self.todo_page_ui(ui, ctx),
            Page::Epics => self.epics_page_ui(ui, ctx),
            Page::Projects => self.projects_page_ui(ui, ctx),
            Page::Done => self.done_page_ui(ui, ctx),
            Page::Settings => self.settings_page_ui(ui, ctx),
        }
    }

    fn todo_page_ui(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let current = self.current_sprint();
        let current_sprint_obj = sprint_for_today(&self.data.sprints).cloned();
        let week_open: Vec<&Issue> = match current.as_deref() {
            Some(c) => self.data.todo.iter().filter(|i| i.sprint.as_deref() == Some(c)).collect(),
            None => Vec::new(),
        };
        let week_done: Vec<&Issue> = self
            .data
            .done
            .iter()
            .filter(|i| current.as_deref().map(|c| i.sprint.as_deref() == Some(c)).unwrap_or(true))
            .collect();
        let cur_id = current_sprint_obj.as_ref().map(|s| s.id).unwrap_or(0);
        let next_sprint = self
            .data
            .sprints
            .iter()
            .filter(|s| s.id > cur_id)
            .min_by_key(|s| s.id)
            .cloned();
        let next_issues: Vec<&Issue> = match &next_sprint {
            Some(ns) => self.data.todo.iter().filter(|i| i.sprint.as_deref() == Some(ns.name.as_str())).collect(),
            None => Vec::new(),
        };
        let week_hours = hours_iter(week_open.iter().copied().chain(week_done.iter().copied()));
        let done_hours = hours_iter(week_done.iter().copied());
        let open_hours = hours_iter(week_open.iter().copied());
        let next_hours = hours_iter(next_issues.iter().copied());

        stats_row(
            ui,
            &[
                ("本周工时", format!("{}h", week_hours), format!("{} 预估合计", current.clone().unwrap_or_else(|| "本周".into())), BLUE),
                ("本周已完成", format!("{}h", done_hours), format!("{} 个任务", week_done.len()), GREEN),
                ("待完成", format!("{}h", open_hours), format!("{} 个任务", week_open.len()), AMBER),
                ("下周工时", format!("{}h", next_hours), format!("{} 预估", next_sprint.as_ref().map(|s| s.name.clone()).unwrap_or_else(|| "下周".into())), PURPLE),
            ],
        );
        ui.add_space(12.0);

        ui.horizontal(|ui| {
            let on = self.only_this_week;
            let btn = egui::Button::new(
                RichText::new(if on { "● 只看本周" } else { "○ 只看本周" })
                    .size(13.0)
                    .color(if on { BLUE_DARK } else { TEXT2 })
                    .strong(),
            )
            .fill(if on { Color32::from_rgb(245, 248, 255) } else { WHITE })
            .stroke(Stroke::new(1.0, if on { Color32::from_rgb(147, 180, 255) } else { Color32::from_rgb(223, 228, 236) }))
            .rounding(egui::Rounding::same(8.0))
            .min_size(Vec2::new(104.0, 32.0));
            if ui.add(btn).clicked() {
                self.only_this_week = !self.only_this_week;
            }
            if let Some(c) = &current {
                Frame::none()
                    .fill(BLUE_BG)
                    .rounding(egui::Rounding::same(5.0))
                    .inner_margin(Margin::symmetric(7.0, 3.0))
                    .show(ui, |ui| {
                        ui.label(RichText::new(c).size(11.0).strong().color(BLUE_DARK));
                    });
            }
        });
        ui.add_space(12.0);

        if self.loading && self.data.todo.is_empty() {
            loading_state(ui, "正在加载 Jira 数据…");
            return;
        }
        let issues = self.filtered_todo();
        if issues.is_empty() {
            empty_state(ui, "没有符合条件的任务");
            return;
        }
        if let Some(action) = draw_todo_table(ui, &issues, self.completing_key.as_deref(), ctx) {
            match action {
                TableAction::Complete(i) => self.start_complete(i, ctx),
                TableAction::Edit(i) => self.open_edit(i, ctx),
                TableAction::AddTask(_) => {}
            }
        }
    }

    fn done_page_ui(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let done_stats = &self.data.done;
        let projects_count = done_stats.iter().map(|i| i.project_key.clone()).collect::<std::collections::HashSet<_>>().len();
        let points: f64 = done_stats.iter().map(|i| i.points.unwrap_or(0.0)).sum();
        let high = done_stats
            .iter()
            .filter(|i| matches!(priority_tone(&i.priority, &i.priority_id), "critical" | "high"))
            .count();
        let sprint_label = done_stats
            .first()
            .and_then(|i| i.sprint.clone())
            .unwrap_or_else(|| "当前".into());
        let points_text = if (points.fract()).abs() < 0.001 {
            format!("{}", points as i64)
        } else {
            format!("{}", points)
        };
        stats_row(
            ui,
            &[
                ("本周完成", format!("{}", self.data.total_done), format!("{} Sprint", sprint_label), GREEN),
                ("涉及项目", format!("{}", projects_count), "本周完成的项目数".into(), AMBER),
                ("故事点", points_text, "本周完成合计".into(), PURPLE),
                ("高优先级", format!("{}", high), "最高 / 高优先级".into(), RED),
            ],
        );
        ui.add_space(12.0);

        // 工具栏
        let statuses = self.done_statuses();
        let mut reset = false;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.search)
                    .hint_text("搜索编号、标题、负责人或 Epic")
                    .desired_width(250.0),
            );
            let mut project_opts = vec![("all".to_string(), "全部项目".to_string())];
            for p in &self.data.projects {
                project_opts.push((p.key.clone(), p.name.clone()));
            }
            combo_value(ui, "done_project", &mut self.project_filter, &project_opts);
            let mut status_opts = vec![("all".to_string(), "全部状态".to_string())];
            for s in statuses {
                status_opts.push((s.clone(), s));
            }
            combo_value(ui, "done_status", &mut self.status_filter, &status_opts);
            let prio = [
                ("all", "全部优先级"),
                ("critical", "最高"),
                ("high", "高"),
                ("medium", "中"),
                ("low", "低"),
            ];
            let prio_opts: Vec<(String, String)> = prio.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
            combo_value(ui, "done_priority", &mut self.priority_filter, &prio_opts);
            if ui.button("重置").clicked() {
                reset = true;
            }
        });
        if reset {
            self.search.clear();
            self.project_filter = "all".into();
            self.status_filter = "all".into();
            self.priority_filter = "all".into();
        }
        ui.add_space(12.0);

        if self.loading && self.data.done.is_empty() {
            loading_state(ui, "正在加载 Jira 数据…");
            return;
        }
        let issues = self.filtered_done();
        if issues.is_empty() {
            empty_state(ui, "没有符合条件的任务");
            return;
        }
        if let Some(TableAction::Edit(i)) = draw_done_table(ui, &issues, ctx) {
            self.open_edit(i, ctx);
        }
    }

    fn epics_page_ui(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let children: Vec<(u32, u32)> = self.data.epic_progress.values().copied().collect();
        let active_count = self.data.epics.iter().filter(|e| e.status_category != "done").count();
        let total_children: u32 = children.iter().map(|(_, total)| *total).sum();
        let avg_rate = if children.is_empty() {
            "-".to_string()
        } else {
            let sum: f64 = children
                .iter()
                .map(|(done, total)| if *total > 0 { *done as f64 / *total as f64 } else { 0.0 })
                .sum();
            format!("{}%", (sum / children.len() as f64 * 100.0).round() as i64)
        };
        let (mode_label, mode_hint) = if self.epic_mode == EpicMode::Mine {
            ("我的 Epic", "我经办 + 待办关联")
        } else {
            ("活跃 Epic", "全部未完成")
        };
        stats_row(
            ui,
            &[
                (mode_label, format!("{}", self.data.total_epics), mode_hint.into(), PURPLE),
                ("进行中", format!("{}", active_count), "尚未完成".into(), BLUE),
                ("关联子任务", format!("{}", total_children), "已加载 Epic 的统计".into(), AMBER),
                ("平均完成率", avg_rate, "按关联子任务计算".into(), GREEN),
            ],
        );
        ui.add_space(12.0);

        let mut new_mode: Option<EpicMode> = None;
        let mut reset = false;
        ui.horizontal_wrapped(|ui| {
            // segmented
            Frame::none()
                .fill(Color32::from_rgb(233, 237, 245))
                .rounding(egui::Rounding::same(9.0))
                .inner_margin(Margin::symmetric(3.0, 3.0))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (mode, label) in [(EpicMode::Mine, "我的 Epic"), (EpicMode::All, "全部活跃")] {
                        let active = self.epic_mode == mode;
                        let b = egui::Button::new(
                            RichText::new(label)
                                .size(12.0)
                                .color(if active { BLUE_DARK } else { Color32::from_rgb(102, 112, 133) })
                                .strong(),
                        )
                        .fill(if active { WHITE } else { Color32::TRANSPARENT })
                        .stroke(Stroke::NONE)
                        .rounding(egui::Rounding::same(7.0))
                        .min_size(Vec2::new(88.0, 29.0));
                        if ui.add(b).clicked() && !active {
                            new_mode = Some(mode);
                        }
                    }
                });
            ui.add(
                TextEdit::singleline(&mut self.search)
                    .hint_text("搜索 Epic 名称、编号或负责人")
                    .desired_width(260.0),
            );
            let mut project_opts = vec![("all".to_string(), "全部项目".to_string())];
            for p in &self.data.projects {
                project_opts.push((p.key.clone(), p.name.clone()));
            }
            combo_value(ui, "epic_project", &mut self.project_filter, &project_opts);
            if ui.button("重置").clicked() {
                reset = true;
            }
        });
        if let Some(m) = new_mode {
            self.set_epic_mode(m, ctx);
        }
        if reset {
            self.search.clear();
            self.project_filter = "all".into();
        }
        ui.add_space(12.0);

        if self.loading && self.data.epics.is_empty() {
            loading_state(ui, "正在加载 Jira 数据…");
            return;
        }
        let epics = self.filtered_epics();
        if epics.is_empty() {
            empty_state(ui, "没有符合条件的 Epic");
            return;
        }
        if let Some(action) = draw_epic_table(ui, &epics, &self.data.epic_progress, ctx) {
            match action {
                TableAction::Edit(i) => self.open_edit(i, ctx),
                TableAction::AddTask(i) => {
                    let preset = EpicOption {
                        key: i.key.clone(),
                        name: i.epic_name.clone().unwrap_or_else(|| i.summary.clone()),
                    };
                    self.open_create(Some(preset), Some(i.project_key.clone()), ctx);
                }
                TableAction::Complete(_) => {}
            }
        }
    }

    fn projects_page_ui(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        // 待办关联项目
        let mut todo_projects: std::collections::HashSet<String> = std::collections::HashSet::new();
        for i in &self.data.todo {
            if let Some(ek) = &i.epic_key {
                if let Some(prefix) = ek.split('-').next() {
                    todo_projects.insert(prefix.to_string());
                }
            }
        }
        let mut summary: HashMap<String, (u32, u32)> = HashMap::new();
        for i in &self.data.project_issues {
            let entry = summary.entry(i.project_key.clone()).or_insert((0, 0));
            if i.status_category == "done" {
                entry.1 += 1;
            } else {
                entry.0 += 1;
            }
        }
        let q = self.project_search.trim().to_lowercase();
        let filtered: Vec<JiraProject> = self
            .data
            .projects
            .iter()
            .filter(|p| todo_projects.contains(&p.key))
            .filter(|p| {
                q.is_empty()
                    || p.key.to_lowercase().contains(&q)
                    || p.name.to_lowercase().contains(&q)
            })
            .cloned()
            .collect();
        let with_open = filtered
            .iter()
            .filter(|p| summary.get(&p.key).map(|(o, _)| *o > 0).unwrap_or(false))
            .count();
        let total_open: u32 = filtered
            .iter()
            .map(|p| summary.get(&p.key).map(|(o, _)| *o).unwrap_or(0))
            .sum();
        let total_done: u32 = filtered
            .iter()
            .map(|p| summary.get(&p.key).map(|(_, d)| *d).unwrap_or(0))
            .sum();

        stats_row(
            ui,
            &[
                ("待办关联项目", format!("{}", filtered.len()), "待办 Epic 所在项目".into(), BLUE),
                ("有待办的项目", format!("{}", with_open), "我有未完成任务".into(), PURPLE),
                ("我的待办", format!("{}", total_open), "这些项目合计".into(), AMBER),
                ("我的已完成", format!("{}", total_done), "这些项目合计".into(), GREEN),
            ],
        );
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.project_search)
                    .hint_text("搜索项目名称或 Key")
                    .desired_width(280.0),
            );
        });
        ui.add_space(12.0);

        if self.loading && self.data.projects.is_empty() {
            loading_state(ui, "正在加载 Jira 数据…");
            return;
        }
        if filtered.is_empty() {
            empty_state(ui, "没有匹配的项目");
            return;
        }
        let mut clicked: Option<String> = None;
        let gap = 14.0;
        let avail = ui.available_width();
        let cols = if avail >= 1020.0 { 3 } else { 2 };
        let card_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).floor();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
            for p in &filtered {
                let (open, done) = summary.get(&p.key).copied().unwrap_or((0, 0));
                let total = open + done;
                let percent = if total > 0 { (done as f32 / total as f32 * 100.0).round() as i32 } else { 0 };
                Frame::none()
                    .fill(WHITE)
                    .stroke(Stroke::new(1.0, BORDER))
                    .rounding(egui::Rounding::same(12.0))
                    .inner_margin(Margin::symmetric(16.0, 14.0))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                        ui.set_min_width(card_w - 32.0);
                        ui.set_max_width(card_w - 32.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&p.key).size(12.0).strong().color(BLUE));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(RichText::new(p.category_label()).size(11.0).color(FAINT));
                            });
                        });
                        ui.add_space(4.0);
                        ui.label(RichText::new(fit_text(&p.name, card_w - 34.0, 15.0)).size(15.0).strong().color(TEXT));
                        ui.add_space(8.0);
                        ui.columns(3, |cols| {
                            for (idx, (num, label)) in [
                                (format!("{}", open), "我的待办"),
                                (format!("{}", done), "我的已完成"),
                                (format!("{}%", percent), "完成率"),
                            ]
                            .iter()
                            .enumerate()
                            {
                                cols[idx].vertical(|ui| {
                                    ui.label(RichText::new(num).size(18.0).strong().color(TEXT));
                                    ui.label(RichText::new(*label).size(10.5).color(MUTED));
                                });
                            }
                        });
                        ui.add_space(8.0);
                        let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), Sense::hover());
                        ui.painter().rect_filled(bar, egui::Rounding::same(3.0), Color32::from_rgb(233, 237, 245));
                        if percent > 0 {
                            let fill = Rect::from_min_size(bar.min, Vec2::new(bar.width() * percent as f32 / 100.0, bar.height()));
                            ui.painter().rect_filled(fill, egui::Rounding::same(3.0), GREEN);
                        }
                        ui.add_space(8.0);
                        if ui
                            .add(
                                egui::Button::new(RichText::new("查看该项目待办 ›").size(12.0).color(BLUE))
                                    .frame(false),
                            )
                            .clicked()
                        {
                            clicked = Some(p.key.clone());
                        }
                        });
                    });
            }
        });
        if let Some(key) = clicked {
            self.project_filter = key;
            self.set_page(Page::Todo, ctx);
        }
    }

    fn settings_page_ui(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let tx = self.tx.clone();
        ui.columns(2, |cols| {
            Frame::none()
                .fill(WHITE)
                .stroke(Stroke::new(1.0, BORDER))
                .rounding(egui::Rounding::same(12.0))
                .inner_margin(Margin::symmetric(18.0, 16.0))
                .show(&mut cols[0], |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Jira 连接").size(15.0).strong().color(TEXT));
                        ui.label(RichText::new("修改后请点击测试连接").size(11.0).color(FAINT));
                    });
                    ui.add_space(10.0);
                    field_label(ui, "Jira 地址");
                    ui.add(TextEdit::singleline(&mut self.draft.base_url).desired_width(f32::INFINITY));
                    ui.add_space(8.0);
                    field_label(ui, "访问 Token");
                    ui.horizontal(|ui| {
                        let toggle_w = 56.0;
                        let w = (ui.available_width() - toggle_w - 8.0).max(120.0);
                        ui.add(
                            TextEdit::singleline(&mut self.draft.token)
                                .password(!self.show_token)
                                .hint_text("Bearer Token")
                                .desired_width(w),
                        );
                        if ui
                            .add(egui::Button::new(RichText::new(if self.show_token { "隐藏" } else { "显示" }).size(12.0)))
                            .clicked()
                        {
                            self.show_token = !self.show_token;
                        }
                    });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        let test_label = if self.testing { "测试中…" } else { "测试连接" };
                        if ui
                            .add_enabled(
                                !self.testing,
                                egui::Button::new(RichText::new(test_label).size(12.0).strong().color(TEXT2))
                                    .fill(WHITE)
                                    .stroke(Stroke::new(1.0, Color32::from_rgb(223, 228, 236)))
                                    .rounding(egui::Rounding::same(8.0))
                                    .min_size(Vec2::new(88.0, 30.0)),
                            )
                            .clicked()
                        {
                            self.handle_test(ctx);
                        }
                        if let Some(res) = &self.test_result {
                            match res {
                                Ok(msg) => ui.label(RichText::new(fit_text(msg, 200.0, 12.0)).color(GREEN).size(12.0)),
                                Err(msg) => ui.label(RichText::new(fit_text(msg, 200.0, 12.0)).color(RED).size(12.0)),
                            };
                        }
                    });
                });
            Frame::none()
                .fill(WHITE)
                .stroke(Stroke::new(1.0, BORDER))
                .rounding(egui::Rounding::same(12.0))
                .inner_margin(Margin::symmetric(18.0, 16.0))
                .show(&mut cols[1], |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("数据范围").size(15.0).strong().color(TEXT));
                        ui.label(RichText::new("控制每次拉取的数据量").size(11.0).color(FAINT));
                    });
                    ui.add_space(10.0);
                    let half = ((ui.available_width() - 14.0) / 2.0).max(120.0);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(half);
                            field_label(ui, "待办数量上限");
                            ui.add(egui::DragValue::new(&mut self.draft.page_size.todo).clamp_range(10..=1000).speed(5.0));
                        });
                        ui.vertical(|ui| {
                            ui.set_width(half);
                            field_label(ui, "已完成数量上限");
                            ui.add(egui::DragValue::new(&mut self.draft.page_size.done).clamp_range(10..=1000).speed(5.0));
                        });
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(half);
                            field_label(ui, "Epic 数量上限");
                            ui.add(egui::DragValue::new(&mut self.draft.page_size.epic).clamp_range(10..=1000).speed(5.0));
                        });
                        ui.vertical(|ui| {
                            ui.set_width(half);
                            field_label(ui, "自动刷新（分钟，0 关闭）");
                            ui.add(egui::DragValue::new(&mut self.draft.refresh_minutes).clamp_range(0..=1440).speed(1.0));
                        });
                    });
                    ui.add_space(10.0);
                    field_label(ui, "默认报告人（新增待办时自动填入，可搜索）");
                    user_picker_ui(ui, "settings_reporter", &mut self.settings_reporter, UserTarget::SettingsReporter, &tx, &self.config, ctx);
                    ui.add_space(10.0);
                    Frame::none()
                        .fill(Color32::from_rgb(248, 250, 252))
                        .rounding(egui::Rounding::same(8.0))
                        .inner_margin(Margin::symmetric(10.0, 8.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("Token 与配置只保存在本机用户目录，不会上传到任何服务；查询条件（JQL）已固化在代码中，需改源码并重新构建后生效。")
                                    .size(11.0)
                                    .color(MUTED),
                            );
                        });
                });
        });
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            let save = egui::Button::new(RichText::new(if self.saving_settings { "保存中…" } else { "保存并刷新数据" }).size(13.0).strong().color(WHITE))
                .fill(BLUE)
                .stroke(Stroke::NONE)
                .rounding(egui::Rounding::same(8.0))
                .min_size(Vec2::new(130.0, 34.0));
            if ui.add(save).clicked() {
                self.handle_save_settings(ctx);
            }
            ui.add_space(6.0);
            ui.label(RichText::new(format!("当前默认站点：{}", "https://jira.leadintelligent.com")).size(11.0).color(FAINT));
        });
    }

    // ---------- 渲染：弹窗 ----------
    fn edit_modal_ui(&mut self, ctx: &egui::Context) {
        if self.edit.is_none() {
            return;
        }
        let tx = self.tx.clone();
        let cfg = self.config.clone();
        let mut close = false;
        let mut do_save = false;
        let mut open_url: Option<String> = None;

        egui::Window::new("edit_modal")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(720.0)
            .frame(Frame::window(&ctx.style()).inner_margin(Margin::symmetric(20.0, 16.0)).fill(WHITE).rounding(egui::Rounding::same(12.0)))
            .show(ctx, |ui| {
                ui.set_width(680.0);
                let e = self.edit.as_mut().unwrap();
                // 标题行
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&e.issue.key).size(12.0).strong().color(BLUE));
                    ui.label(RichText::new("编辑明细").size(18.0).strong().color(TEXT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(egui::Button::new(RichText::new("×").size(18.0).color(MUTED)).frame(false))
                            .clicked()
                        {
                            close = true;
                        }
                    });
                });
                ui.add_space(8.0);
                if let Some(err) = &e.error {
                    error_box(ui, err);
                    ui.add_space(6.0);
                }
                // 标题
                field_label(ui, "标题");
                ui.add(
                    TextEdit::singleline(&mut e.summary)
                        .font(FontId::proportional(17.0))
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(10.0);

                let avail = ui.available_width();
                let col_w = ((avail - 14.0) / 2.0).max(120.0);
                let status_display = format!("{}（不修改）", e.issue.status);
                let project_display = format!("{} · {}", e.issue.project_key, e.issue.project_name);
                let transitions = e.transitions.clone();
                let mut opts = e.epics.clone();
                if !e.epic_key.is_empty() && !opts.iter().any(|o| o.key == e.epic_key) {
                    opts.insert(
                        0,
                        EpicOption {
                            key: e.epic_key.clone(),
                            name: e.issue.epic_name.clone().unwrap_or_else(|| e.epic_key.clone()),
                        },
                    );
                }
                let sprints = e.sprints.clone();
                let issue_sprint_id = e.issue.sprint_id.clone();
                let issue_sprint_name = e.issue.sprint.clone();
                let is_epic = e.is_epic;

                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        field_label(ui, "项目");
                        ui.add_enabled(
                            false,
                            TextEdit::singleline(&mut project_display.clone()).desired_width(f32::INFINITY),
                        );
                    });
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        field_label(ui, "状态");
                        let mut options = vec![(String::new(), status_display)];
                        for t in &transitions {
                            options.push((t.id.clone(), format!("→ {}", t.to.as_ref().map(|x| x.name.clone()).unwrap_or_else(|| t.name.clone()))));
                        }
                        combo_value(ui, "edit_status", &mut e.status_id, &options);
                    });
                });
                ui.add_space(10.0);

                if is_epic {
                    field_label(ui, "Epic 名称");
                    ui.add(TextEdit::singleline(&mut e.epic_name).desired_width(f32::INFINITY));
                    ui.add_space(10.0);
                } else {
                    field_label(ui, "Epic");
                    let mut epic_opts = vec![(String::new(), "无 Epic".to_string())];
                    for o in &opts {
                        epic_opts.push((o.key.clone(), o.label()));
                    }
                    search_combo_value(ui, "edit_epic", &mut e.epic_key, &epic_opts);
                    ui.add_space(10.0);

                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(col_w);
                            field_label(ui, "初始预估（小时）");
                            ui.add(TextEdit::singleline(&mut e.original_hours).hint_text("如 8").desired_width(f32::INFINITY));
                        });
                        ui.vertical(|ui| {
                            ui.set_width(col_w);
                            field_label(ui, "剩余估计量（小时）");
                            ui.add(TextEdit::singleline(&mut e.remaining_hours).hint_text("如 4").desired_width(f32::INFINITY));
                        });
                    });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(col_w);
                            field_label(ui, "类型");
                            let type_opts = vec![
                                ("10100".to_string(), "任务".to_string()),
                                ("10001".to_string(), "故事".to_string()),
                                ("10102".to_string(), "故障".to_string()),
                            ];
                            combo_value(ui, "edit_type", &mut e.type_id, &type_opts);
                        });
                        ui.vertical(|ui| {
                            ui.set_width(col_w);
                            field_label(ui, "Sprint");
                            let mut sprint_opts = vec![(String::new(), "未排期".to_string())];
                            let mut list: Vec<JiraSprint> = sprints;
                            let sid = e.sprint_id.clone();
                            if !issue_sprint_id.as_deref().unwrap_or("").is_empty()
                                && !list.iter().any(|s| s.id.to_string() == issue_sprint_id.clone().unwrap_or_default())
                            {
                                list.insert(
                                    0,
                                    JiraSprint {
                                        id: issue_sprint_id.as_deref().unwrap_or("0").parse().unwrap_or(0),
                                        name: issue_sprint_name.clone().unwrap_or_else(|| issue_sprint_id.clone().unwrap_or_default()),
                                        state: e.issue.sprint_state.clone().unwrap_or_default(),
                                        start_date: None,
                                        end_date: None,
                                    },
                                );
                            }
                            for s in &list {
                                let suffix = if s.state.eq_ignore_ascii_case("active") {
                                    "（进行中）"
                                } else if s.state.eq_ignore_ascii_case("future") {
                                    "（未开始）"
                                } else {
                                    ""
                                };
                                sprint_opts.push((s.id.to_string(), format!("{}{}", s.name, suffix)));
                            }
                            let _ = sid;
                            combo_value(ui, "edit_sprint", &mut e.sprint_id, &sprint_opts);
                        });
                    });
                    ui.add_space(10.0);
                }

                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        field_label(ui, "经办人");
                        user_picker_ui(ui, "edit_assignee", &mut e.assignee, UserTarget::EditAssignee, &tx, &cfg, ctx);
                    });
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        field_label(ui, "报告人");
                        user_picker_ui(ui, "edit_reporter", &mut e.reporter, UserTarget::EditReporter, &tx, &cfg, ctx);
                    });
                });

                ui.add_space(14.0);
                ui.separator();
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(egui::Button::new(RichText::new("在 Jira 中打开 ↗").size(12.0).color(MUTED)).frame(false))
                        .clicked()
                    {
                        open_url = Some(e.issue.url.clone());
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let save_label = if e.saving { "保存中…" } else { "保存并刷新数据" };
                        let save = egui::Button::new(RichText::new(save_label).size(13.0).strong().color(WHITE))
                            .fill(BLUE)
                            .stroke(Stroke::NONE)
                            .rounding(egui::Rounding::same(8.0))
                            .min_size(Vec2::new(128.0, 34.0));
                        if ui.add_enabled(!e.saving, save).clicked() {
                            do_save = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(RichText::new("取消").size(13.0).color(TEXT2))
                                    .fill(WHITE)
                                    .stroke(Stroke::new(1.0, Color32::from_rgb(223, 228, 236)))
                                    .rounding(egui::Rounding::same(8.0))
                                    .min_size(Vec2::new(64.0, 34.0)),
                            )
                            .clicked()
                        {
                            close = true;
                        }
                    });
                });
            });

        if let Some(url) = open_url {
            let _ = open::that(url);
        }
        if close {
            self.edit = None;
        }
        if do_save {
            self.start_edit_save(ctx);
        }
    }

    fn create_modal_ui(&mut self, ctx: &egui::Context) {
        if self.create.is_none() {
            return;
        }
        let tx = self.tx.clone();
        let cfg = self.config.clone();
        let mut close = false;
        let mut do_create = false;
        let mut project_changed = false;

        egui::Window::new("create_modal")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(720.0)
            .frame(Frame::window(&ctx.style()).inner_margin(Margin::symmetric(20.0, 16.0)).fill(WHITE).rounding(egui::Rounding::same(12.0)))
            .show(ctx, |ui| {
                ui.set_width(680.0);
                let c = self.create.as_mut().unwrap();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("新增待办").size(18.0).strong().color(TEXT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(egui::Button::new(RichText::new("×").size(18.0).color(MUTED)).frame(false))
                            .clicked()
                        {
                            close = true;
                        }
                    });
                });
                ui.add_space(8.0);
                if let Some(err) = &c.error {
                    error_box(ui, err);
                    ui.add_space(6.0);
                }
                field_label(ui, "标题");
                ui.add(
                    TextEdit::singleline(&mut c.summary)
                        .font(FontId::proportional(17.0))
                        .hint_text("简要描述要做什么")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(10.0);

                let avail = ui.available_width();
                let col_w = ((avail - 14.0) / 2.0).max(120.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        field_label(ui, "项目");
                        let mut project_opts: Vec<(String, String)> = c
                            .projects
                            .iter()
                            .map(|p| (p.key.clone(), format!("{} · {}", p.key, p.name)))
                            .collect();
                        if project_opts.is_empty() && !c.project_key.is_empty() {
                            project_opts.push((c.project_key.clone(), c.project_key.clone()));
                        }
                        let before = c.project_key.clone();
                        search_combo_value(ui, "create_project", &mut c.project_key, &project_opts);
                        if c.project_key != before {
                            project_changed = true;
                        }
                    });
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        field_label(ui, "类型");
                        let type_opts = vec![
                            ("10100".to_string(), "任务".to_string()),
                            ("10001".to_string(), "故事".to_string()),
                            ("10102".to_string(), "故障".to_string()),
                        ];
                        combo_value(ui, "create_type", &mut c.type_id, &type_opts);
                    });
                });
                ui.add_space(10.0);
                field_label(ui, "Epic（必填）");
                let mut epic_opts = vec![(String::new(), "搜索并选择 Epic".to_string())];
                for o in &c.epics {
                    epic_opts.push((o.key.clone(), o.label()));
                }
                search_combo_value(ui, "create_epic", &mut c.epic_key, &epic_opts);
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        field_label(ui, "初始预估（小时）");
                        ui.add(TextEdit::singleline(&mut c.original_hours).hint_text("如 8").desired_width(f32::INFINITY));
                    });
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        field_label(ui, "剩余估计量（小时）");
                        ui.add(TextEdit::singleline(&mut c.remaining_hours).hint_text("如 4").desired_width(f32::INFINITY));
                    });
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        field_label(ui, "Sprint");
                        let mut sprint_opts = vec![(String::new(), "不排期".to_string())];
                        for s in &c.sprints {
                            let suffix = if s.state.eq_ignore_ascii_case("active") { "（进行中）" } else { "" };
                            sprint_opts.push((s.id.to_string(), format!("{}{}", s.name, suffix)));
                        }
                        combo_value(ui, "create_sprint", &mut c.sprint_id, &sprint_opts);
                    });
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        let _ = &c.preset_project;
                        if let Some(p) = &c.preset {
                            field_label(ui, "预选 Epic");
                            Frame::none()
                                .fill(Color32::from_rgb(245, 248, 255))
                                .rounding(egui::Rounding::same(6.0))
                                .inner_margin(Margin::symmetric(8.0, 6.0))
                                .show(ui, |ui| {
                                    ui.label(RichText::new(format!("{} · {}", p.key, fit_text(&p.name, col_w - 100.0, 12.0))).size(12.0).color(BLUE_DARK));
                                });
                        }
                    });
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        field_label(ui, "经办人");
                        user_picker_ui(ui, "create_assignee", &mut c.assignee, UserTarget::CreateAssignee, &tx, &cfg, ctx);
                    });
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        field_label(ui, "报告人");
                        user_picker_ui(ui, "create_reporter", &mut c.reporter, UserTarget::CreateReporter, &tx, &cfg, ctx);
                    });
                });
                ui.add_space(14.0);
                ui.separator();
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let label = if c.saving { "创建中…" } else { "创建到 Jira" };
                        let save = egui::Button::new(RichText::new(label).size(13.0).strong().color(WHITE))
                            .fill(BLUE)
                            .stroke(Stroke::NONE)
                            .rounding(egui::Rounding::same(8.0))
                            .min_size(Vec2::new(112.0, 34.0));
                        if ui.add_enabled(!c.saving, save).clicked() {
                            do_create = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(RichText::new("取消").size(13.0).color(TEXT2))
                                    .fill(WHITE)
                                    .stroke(Stroke::new(1.0, Color32::from_rgb(223, 228, 236)))
                                    .rounding(egui::Rounding::same(8.0))
                                    .min_size(Vec2::new(64.0, 34.0)),
                            )
                            .clicked()
                        {
                            close = true;
                        }
                    });
                });
            });

        if close {
            self.create = None;
        }
        if project_changed {
            let mut pk = String::new();
            if let Some(c) = self.create.as_mut() {
                c.epic_key.clear();
                c.sprint_id.clear();
                c.epics.clear();
                if c.preset_project.as_deref() == Some(c.project_key.as_str()) {
                    if let Some(p) = &c.preset {
                        c.epic_key = p.key.clone();
                        c.epics = vec![p.clone()];
                    }
                }
                pk = c.project_key.clone();
            }
            self.start_create_aux(&pk, ctx);
        }
        if do_create {
            self.start_create_save(ctx);
        }
    }

    fn toast_ui(&mut self, ctx: &egui::Context) {
        let Some((text, ok, at)) = self.toast.clone() else { return };
        if at.elapsed() > Duration::from_secs(4) {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(250));
        let color = if ok { Color32::from_rgb(22, 163, 74) } else { RED };
        egui::Area::new(Id::new("toast"))
            .anchor(Align2::CENTER_BOTTOM, [0.0, -28.0])
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| {
                Frame::none()
                    .fill(WHITE)
                    .stroke(Stroke::new(1.0, BORDER))
                    .rounding(egui::Rounding::same(10.0))
                    .inner_margin(Margin::symmetric(16.0, 10.0))
                    .show(ui, |ui| {
                        ui.label(RichText::new(text).size(13.0).strong().color(color));
                    });
            });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 前两帧成功跑完（中间至少完成一次绘制）后通知父进程“渲染正常”
        if self.ready_signal.is_some() {
            self.ready_frames += 1;
            if self.ready_frames == 1 {
                ctx.request_repaint();
            } else if self.ready_frames == 2 {
                if let Some(p) = self.ready_signal.take() {
                    let _ = std::fs::write(&p, "ok");
                    crate::log("first frames rendered");
                }
            }
        }
        while let Ok(msg) = self.rx.try_recv() {
            self.handle_msg(msg, ctx);
        }
        // 自动刷新
        if self.config.refresh_minutes > 0 && !self.loading {
            let interval = Duration::from_secs(self.config.refresh_minutes as u64 * 60);
            if self.last_load.elapsed() >= interval {
                self.start_load(ctx);
            }
        }
        if self.config.refresh_minutes > 0 {
            ctx.request_repaint_after(Duration::from_secs(30));
        }

        egui::SidePanel::left("sidebar")
            .exact_width(218.0)
            .resizable(false)
            .frame(Frame::none().fill(WHITE).stroke(Stroke::new(1.0, BORDER)))
            .show(ctx, |ui| self.sidebar_ui(ui, ctx));

        egui::TopBottomPanel::top("topbar")
            .frame(Frame::none().fill(WHITE).stroke(Stroke::new(1.0, BORDER)).inner_margin(Margin::symmetric(24.0, 10.0)))
            .show(ctx, |ui| self.topbar_ui(ui, ctx));

        egui::CentralPanel::default()
            .frame(Frame::none().fill(BG).inner_margin(Margin::symmetric(24.0, 16.0)))
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.content_ui(ui, ctx);
                        ui.add_space(20.0);
                    });
            });

        self.edit_modal_ui(ctx);
        self.create_modal_ui(ctx);
        self.toast_ui(ctx);
    }
}

// =================== 异步加载 ===================
fn load_all(cfg: &JiraConfig, mode: EpicMode) -> Result<LoadedData, String> {
    let c = JiraClient::new(cfg)?;
    let me = c.myself().ok();

    let (total_todo, todo_raw) = c.search(JQL_TODO, cfg.page_size.todo, ISSUE_FIELDS)?;
    let todo: Vec<Issue> = todo_raw.iter().map(|r| parse_issue(r, &cfg.base_url)).collect();

    let (total_done, done_raw) = match c.search(JQL_DONE, cfg.page_size.done, ISSUE_FIELDS) {
        Ok(v) => v,
        Err(_) => (0, Vec::new()),
    };
    let done: Vec<Issue> = done_raw.iter().map(|r| parse_issue(r, &cfg.base_url)).collect();

    let projects = c.projects().unwrap_or_default();
    let project_issues = c.search_issues(JQL_PROJECT_ISSUES, 1000, "project,status").unwrap_or_default();
    let sprints = c.sprints(BOARD_ID).unwrap_or_default();

    let (total_epics, epic_raw) = match mode {
        EpicMode::Mine => {
            let mut keys: Vec<String> = Vec::new();
            for i in &todo {
                if let Some(k) = &i.epic_key {
                    if !k.is_empty() && !keys.contains(k) {
                        keys.push(k.clone());
                    }
                }
            }
            let jql = if keys.is_empty() {
                JQL_EPIC_MINE.to_string()
            } else {
                format!(
                    "issuetype = Epic AND statusCategory != Done AND (assignee = currentUser() OR key IN ({})) ORDER BY updated DESC",
                    keys.join(",")
                )
            };
            c.search(&jql, cfg.page_size.epic, ISSUE_FIELDS).unwrap_or((0, Vec::new()))
        }
        EpicMode::All => c
            .search(JQL_EPIC_ALL, cfg.page_size.epic, ISSUE_FIELDS)
            .unwrap_or((0, Vec::new())),
    };
    let epics: Vec<Issue> = epic_raw.iter().map(|r| parse_issue(r, &cfg.base_url)).collect();

    let mut epic_progress = EpicProgress::new();
    if !epics.is_empty() {
        let keys: Vec<String> = epics.iter().take(60).map(|e| e.key.clone()).collect();
        let jql = format!("\"Epic Link\" in ({})", keys.join(","));
        if let Ok((_, raw)) = c.search(&jql, 1000, "status,customfield_10110") {
            for item in raw {
                let f = item.get("fields").cloned().unwrap_or(Value::Null);
                let Some(key) = f.get("customfield_10110").and_then(|v| v.as_str()) else { continue };
                if !keys.iter().any(|k| k == key) {
                    continue;
                }
                let entry = epic_progress.entry(key.to_string()).or_insert((0, 0));
                entry.1 += 1;
                let cat = f
                    .get("status")
                    .and_then(|s| s.get("statusCategory"))
                    .and_then(|s| s.get("key"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if cat.eq_ignore_ascii_case("done") {
                    entry.0 += 1;
                }
            }
        }
    }

    Ok(LoadedData {
        me,
        data: AppData {
            todo,
            done,
            epics,
            projects,
            project_issues,
            sprints,
            epic_progress,
            total_todo,
            total_done,
            total_epics,
        },
    })
}

fn fetch_epic_options(c: &JiraClient, jql: &str) -> Vec<EpicOption> {
    let mut out = Vec::new();
    if let Ok((_, raw)) = c.search(jql, 100, "summary,customfield_10105") {
        for item in raw {
            let key = item.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if key.is_empty() {
                continue;
            }
            let f = item.get("fields").cloned().unwrap_or(Value::Null);
            let name = f
                .get("customfield_10105")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .or_else(|| f.get("summary").and_then(|v| v.as_str()).map(|s| s.to_string()))
                .unwrap_or_else(|| key.clone());
            out.push(EpicOption { key, name });
        }
    }
    out
}

// =================== 字体与样式 ===================
fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let candidates = [
        "C:\\Windows\\Fonts\\simhei.ttf",
        "C:\\Windows\\Fonts\\Deng.ttf",
        "C:\\Windows\\Fonts\\msyh.ttc",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert("cjk".to_owned(), egui::FontData::from_owned(bytes));
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "cjk".to_owned());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .push("cjk".to_owned());
            break;
        }
    }
    ctx.set_fonts(fonts);
}

fn setup_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::light();
    style.visuals.window_fill = WHITE;
    style.visuals.panel_fill = BG;
    style.visuals.override_text_color = Some(TEXT);
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    style.visuals.widgets.inactive.bg_fill = WHITE;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(223, 228, 236));
    style.visuals.widgets.inactive.rounding = egui::Rounding::same(6.0);
    style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(247, 249, 252);
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(203, 213, 225));
    style.visuals.widgets.hovered.rounding = egui::Rounding::same(6.0);
    style.visuals.widgets.active.bg_fill = BLUE_BG;
    style.visuals.widgets.active.rounding = egui::Rounding::same(6.0);
    style.visuals.selection.bg_fill = BLUE_BG;
    style.visuals.selection.stroke = Stroke::new(1.0, BLUE);
    style.visuals.window_rounding = egui::Rounding::same(12.0);
    style.visuals.window_shadow = egui::epaint::Shadow {
        offset: Vec2::new(0.0, 8.0),
        blur: 24.0,
        spread: 0.0,
        color: Color32::from_black_alpha(40),
    };
    style.visuals.popup_shadow = style.visuals.window_shadow;
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(10.0, 5.0);
    style.spacing.window_margin = Margin::symmetric(18.0, 14.0);
    style.spacing.interact_size = Vec2::new(36.0, 30.0);
    style.text_styles.insert(egui::TextStyle::Body, FontId::proportional(13.5));
    style.text_styles.insert(egui::TextStyle::Button, FontId::proportional(13.0));
    style.text_styles.insert(egui::TextStyle::Small, FontId::proportional(11.0));
    style.text_styles.insert(egui::TextStyle::Heading, FontId::proportional(19.0));
    style.text_styles.insert(egui::TextStyle::Monospace, FontId::proportional(12.5));
    ctx.set_style(style);
}

// =================== UI 通用小工具 ===================
fn tail_chars(s: &str, n: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    let start = chars.len().saturating_sub(n);
    chars[start..].iter().collect()
}

fn text_width(text: &str, size: f32) -> f32 {
    text.chars()
        .map(|c| {
            if c.is_ascii() {
                if c == ' ' {
                    size * 0.32
                } else {
                    size * 0.58
                }
            } else {
                size * 1.0
            }
        })
        .sum()
}

fn fit_text(text: &str, max_width: f32, font_size: f32) -> String {
    if text_width(text, font_size) <= max_width {
        return text.to_string();
    }
    let limit = (max_width - font_size).max(0.0);
    let mut out = String::new();
    let mut w = 0.0;
    for ch in text.chars() {
        let cw = if ch.is_ascii() { font_size * 0.58 } else { font_size };
        if w + cw > limit {
            break;
        }
        out.push(ch);
        w += cw;
    }
    out.push('…');
    out
}

fn hours_iter<'a>(iter: impl Iterator<Item = &'a Issue>) -> f64 {
    let total: f64 = iter.map(|i| i.original_estimate.unwrap_or(0.0)).sum();
    (total / 3600.0 * 10.0).round() / 10.0
}

fn field_label(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(11.5).color(MUTED));
    ui.add_space(2.0);
}

fn error_box(ui: &mut Ui, text: &str) {
    Frame::none()
        .fill(Color32::from_rgb(254, 242, 242))
        .stroke(Stroke::new(1.0, Color32::from_rgb(254, 202, 202)))
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(Margin::symmetric(10.0, 8.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new(format!("⚠ {}", text)).size(12.0).color(RED));
        });
}

fn loading_state(ui: &mut Ui, text: &str) {
    ui.add_space(36.0);
    ui.vertical_centered(|ui| {
        ui.spinner();
        ui.add_space(6.0);
        ui.label(RichText::new(text).size(13.0).color(MUTED));
    });
    ui.add_space(36.0);
}

fn empty_state(ui: &mut Ui, text: &str) {
    Frame::none()
        .fill(WHITE)
        .stroke(Stroke::new(1.0, BORDER))
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(Margin::symmetric(16.0, 34.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(text).size(13.0).color(MUTED));
            });
        });
}

fn stats_row(ui: &mut Ui, items: &[(&str, String, String, Color32)]) {
    let avail = ui.available_width();
    let gap = 12.0;
    let n = items.len() as f32;
    let card_w = ((avail - gap * (n - 1.0)) / n).floor();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (label, value, hint, color) in items {
            Frame::none()
                .fill(WHITE)
                .stroke(Stroke::new(1.0, BORDER))
                .rounding(egui::Rounding::same(12.0))
                .inner_margin(Margin::symmetric(14.0, 12.0))
                .show(ui, |ui| {
                    ui.set_min_width(card_w - 28.0);
                    ui.set_max_width(card_w - 28.0);
                    ui.horizontal(|ui| {
                        let (bar, _) = ui.allocate_exact_size(Vec2::new(4.0, 12.0), Sense::hover());
                        ui.painter().rect_filled(bar, egui::Rounding::same(2.0), *color);
                        ui.label(RichText::new(*label).size(12.0).color(Color32::from_rgb(124, 135, 154)));
                    });
                    ui.label(RichText::new(value).size(22.0).strong().color(Color32::from_rgb(23, 32, 51)));
                    ui.label(RichText::new(fit_text(hint, card_w - 32.0, 10.5)).size(10.5).color(Color32::from_rgb(163, 172, 187)));
                });
        }
    });
}

fn combo_value(ui: &mut Ui, id: &str, selected: &mut String, options: &[(String, String)]) {
    let current = options
        .iter()
        .find(|(v, _)| v == selected)
        .map(|(_, l)| l.clone())
        .unwrap_or_else(|| selected.clone());
    egui::ComboBox::from_id_source(id)
        .selected_text(fit_text(&current, 170.0, 12.5))
        .width(180.0)
        .show_ui(ui, |ui| {
            for (value, label) in options {
                ui.selectable_value(selected, value.clone(), label);
            }
        });
}

fn search_combo_value(ui: &mut Ui, id: &str, selected: &mut String, options: &[(String, String)]) {
    let current = options
        .iter()
        .find(|(v, _)| v == selected)
        .map(|(_, l)| l.clone())
        .unwrap_or_else(|| selected.clone());
    let before = selected.clone();
    egui::ComboBox::from_id_source(id)
        .selected_text(fit_text(&current, 190.0, 12.5))
        .width(220.0)
        .show_ui(ui, |ui| {
            let fid = ui.id().with((id, "filter"));
            let mut filter: String = ui.memory(|m| m.data.get_temp(fid).unwrap_or_default());
            let resp = ui.add(
                TextEdit::singleline(&mut filter)
                    .hint_text("输入关键字搜索")
                    .desired_width(210.0),
            );
            if resp.changed() {
                ui.memory_mut(|m| m.data.insert_temp(fid, filter.clone()));
            }
            let q = filter.trim().to_lowercase();
            ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                let mut count = 0;
                for (value, label) in options {
                    if !q.is_empty() && !label.to_lowercase().contains(&q) {
                        continue;
                    }
                    if ui.selectable_value(selected, value.clone(), label).clicked() {
                        ui.close_menu();
                    }
                    count += 1;
                }
                if count == 0 {
                    ui.label(RichText::new("无匹配项").size(12.0).color(FAINT));
                }
            });
        });
    if before != *selected {
        let fid = ui.id().with((id, "filter"));
        ui.memory_mut(|m| m.data.insert_temp::<String>(fid, String::new()));
    }
}

fn chip_colors(tone: &str) -> (Color32, Color32) {
    match tone {
        "bug" => (RED_BG, RED),
        "story" => (GREEN_BG, Color32::from_rgb(21, 128, 61)),
        "epic" => (PURPLE_BG, PURPLE),
        "subtask" => (Color32::from_rgb(242, 244, 247), MUTED),
        "done" => (GREEN_BG, Color32::from_rgb(21, 128, 61)),
        "blocked" => (RED_BG, RED),
        "new" => (Color32::from_rgb(240, 244, 250), Color32::from_rgb(71, 84, 103)),
        "progress" => (BLUE_BG, BLUE_DARK),
        "critical" | "high" => (RED_BG, RED),
        _ => (BLUE_BG, BLUE_DARK),
    }
}

fn draw_badge(painter: &egui::Painter, x: f32, cy: f32, text: &str, bg: Color32, fg: Color32, size: f32, max_w: f32) -> f32 {
    let text = fit_text(text, (max_w - 16.0).max(10.0), size);
    let w = (text_width(&text, size) + 16.0).max(30.0);
    let rect = Rect::from_min_size(egui::pos2(x, cy - 11.0), Vec2::new(w, 22.0));
    painter.rect_filled(rect, egui::Rounding::same(6.0), bg);
    painter.text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(size), fg);
    w
}

fn draw_table_head(painter: &egui::Painter, outer: Rect, cols: &[(f32, &str)]) {
    let header = Rect::from_min_max(
        outer.min + Vec2::new(1.0, 1.0),
        egui::pos2(outer.max.x - 1.0, outer.min.y + HEADER_H),
    );
    painter.rect_filled(header, egui::Rounding::ZERO, Color32::from_rgb(248, 250, 252));
    let mut x = header.left();
    for (w, label) in cols {
        painter.text(
            egui::pos2(x + 12.0, header.center().y),
            Align2::LEFT_CENTER,
            *label,
            FontId::proportional(12.0),
            Color32::from_rgb(102, 112, 133),
        );
        x += *w;
    }
    painter.line_segment(
        [egui::pos2(outer.left() + 1.0, outer.min.y + HEADER_H), egui::pos2(outer.right() - 1.0, outer.min.y + HEADER_H)],
        Stroke::new(1.0, BORDER),
    );
}

fn outer_table(ui: &mut Ui, height: f32, cols: &[(f32, &str)]) -> Rect {
    let total = ui.available_width();
    let (outer, _) = ui.allocate_exact_size(Vec2::new(total, height), Sense::hover());
    let painter = ui.painter();
    painter.rect(outer, egui::Rounding::same(10.0), WHITE, Stroke::new(1.0, BORDER));
    draw_table_head(painter, outer, cols);
    outer
}

fn draw_todo_table(ui: &mut Ui, issues: &[Issue], completing: Option<&str>, ctx: &egui::Context) -> Option<TableAction> {
    let total_w = ui.available_width();
    let op_w = 56.0;
    let type_w = 86.0;
    let sprint_w = 122.0;
    let status_w = 100.0;
    let project_w = 150.0;
    let est_w = 86.0;
    let title_w = (total_w - 2.0 - op_w - type_w - sprint_w - status_w - project_w - est_w).max(180.0);
    let cols = [
        (op_w, "操作"),
        (title_w, "标题"),
        (type_w, "类型"),
        (sprint_w, "Sprint"),
        (status_w, "状态"),
        (project_w, "项目"),
        (est_w, "初始预估"),
    ];
    let height = HEADER_H + issues.len() as f32 * ROW_H + 2.0;
    let outer = outer_table(ui, height, &cols);
    let painter = ui.painter().clone();
    let mut action = None;
    let rows_top = outer.min.y + HEADER_H + 1.0;

    let mut x = outer.left() + 1.0;
    let x_op = x;
    x += op_w;
    let x_title = x;
    x += title_w;
    let x_type = x;
    x += type_w;
    let x_sprint = x;
    x += sprint_w;
    let x_status = x;
    x += status_w;
    let x_project = x;
    x += project_w;
    x += 0.0;
    let x_est = x;
    let _ = x_est;

    for (idx, issue) in issues.iter().enumerate() {
        let row = Rect::from_min_size(
            egui::pos2(outer.left() + 1.0, rows_top + idx as f32 * ROW_H),
            Vec2::new(outer.width() - 2.0, ROW_H),
        );
        let resp = ui.interact(row, ui.id().with(("todo_row", idx, &issue.key)), Sense::click());
        if resp.hovered() {
            painter.rect_filled(row, egui::Rounding::ZERO, HOVER);
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        if idx + 1 < issues.len() {
            painter.line_segment(
                [egui::pos2(row.left(), row.max.y), egui::pos2(row.right(), row.max.y)],
                Stroke::new(1.0, Color32::from_rgb(238, 241, 245)),
            );
        }
        let cy = row.center().y;
        // 完成按钮
        let btn = Rect::from_min_size(egui::pos2(x_op + 12.0, cy - 13.0), Vec2::new(28.0, 26.0));
        let is_comp = completing == Some(issue.key.as_str());
        let hover_btn = resp.hovered() && ui.ctx().pointer_hover_pos().map(|p| btn.contains(p)).unwrap_or(false);
        painter.rect_filled(btn, egui::Rounding::same(7.0), if hover_btn { Color32::from_rgb(209, 242, 224) } else { GREEN_BG });
        if is_comp {
            painter.text(btn.center(), Align2::CENTER_CENTER, "…", FontId::proportional(16.0), GREEN);
        } else {
            painter.text(btn.center(), Align2::CENTER_CENTER, "✓", FontId::proportional(17.0), GREEN);
        }

        let text_color = if issue.epic_key.is_none() { FAINT } else { TEXT };
        let summary = fit_text(&issue.summary, title_w - 18.0, 14.0);
        painter.text(
            egui::pos2(x_title + 12.0, row.top() + 18.0),
            Align2::LEFT_CENTER,
            summary,
            FontId::proportional(14.0),
            text_color,
        );
        let mut meta = issue.key.clone();
        if let Some(p) = issue.points {
            let pts = if (p.fract()).abs() < 0.001 { format!("{} 点", p as i64) } else { format!("{} 点", p) };
            meta.push_str(&format!("   {}", pts));
        }
        painter.text(
            egui::pos2(x_title + 12.0, row.top() + 38.0),
            Align2::LEFT_CENTER,
            metadata_fit(&meta, title_w - 18.0),
            FontId::proportional(11.0),
            FAINT,
        );

        let (tbg, tfg) = chip_colors(type_tone(&issue.issue_type));
        draw_badge(&painter, x_type + 12.0, cy, &issue.issue_type, tbg, tfg, 11.5, type_w - 16.0);

        match &issue.sprint {
            Some(s) => {
                draw_badge(&painter, x_sprint + 12.0, cy, s, BLUE_BG, BLUE_DARK, 11.5, sprint_w - 16.0);
            }
            None => {
                draw_badge(&painter, x_sprint + 12.0, cy, "未排期", Color32::from_rgb(242, 244, 247), FAINT, 11.5, sprint_w - 16.0);
            }
        }

        let (sbg, sfg) = chip_colors(status_tone(issue));
        draw_badge(&painter, x_status + 12.0, cy, &issue.status, sbg, sfg, 11.5, status_w - 16.0);

        painter.text(
            egui::pos2(x_project + 12.0, cy),
            Align2::LEFT_CENTER,
            fit_text(&issue.project_name, project_w - 16.0, 12.5),
            FontId::proportional(12.5),
            TEXT2,
        );
        let est = format_hours(issue.original_estimate);
        painter.text(
            egui::pos2(x_est + 12.0, cy),
            Align2::LEFT_CENTER,
            if est == "-" { "-".to_string() } else { est },
            FontId::proportional(13.0),
            if issue.original_estimate.is_some() { TEXT2 } else { FAINT },
        );

        if resp.clicked() {
            if let Some(pos) = ui.ctx().pointer_interact_pos() {
                if btn.contains(pos) {
                    if !is_comp && completing.is_none() {
                        action = Some(TableAction::Complete(issue.clone()));
                    }
                } else {
                    action = Some(TableAction::Edit(issue.clone()));
                }
            }
        }
    }
    action
}

fn metadata_fit(text: &str, max_w: f32) -> String {
    fit_text(text, max_w, 11.0)
}

fn draw_done_table(ui: &mut Ui, issues: &[Issue], ctx: &egui::Context) -> Option<TableAction> {
    let total_w = ui.available_width();
    let type_w = 86.0;
    let sprint_w = 122.0;
    let status_w = 100.0;
    let project_w = 150.0;
    let est_w = 86.0;
    let title_w = (total_w - 2.0 - type_w - sprint_w - status_w - project_w - est_w).max(180.0);
    let cols = [
        (title_w, "标题"),
        (type_w, "类型"),
        (sprint_w, "Sprint"),
        (status_w, "状态"),
        (project_w, "项目"),
        (est_w, "初始预估"),
    ];
    let height = HEADER_H + issues.len() as f32 * ROW_H + 2.0;
    let outer = outer_table(ui, height, &cols);
    let painter = ui.painter().clone();
    let mut action = None;
    let rows_top = outer.min.y + HEADER_H + 1.0;
    let mut x = outer.left() + 1.0;
    let x_title = x;
    x += title_w;
    let x_type = x;
    x += type_w;
    let x_sprint = x;
    x += sprint_w;
    let x_status = x;
    x += status_w;
    let x_project = x;
    x += project_w;
    let x_est = x;

    for (idx, issue) in issues.iter().enumerate() {
        let row = Rect::from_min_size(
            egui::pos2(outer.left() + 1.0, rows_top + idx as f32 * ROW_H),
            Vec2::new(outer.width() - 2.0, ROW_H),
        );
        let resp = ui.interact(row, ui.id().with(("done_row", idx, &issue.key)), Sense::click());
        if resp.hovered() {
            painter.rect_filled(row, egui::Rounding::ZERO, HOVER);
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        if idx + 1 < issues.len() {
            painter.line_segment(
                [egui::pos2(row.left(), row.max.y), egui::pos2(row.right(), row.max.y)],
                Stroke::new(1.0, Color32::from_rgb(238, 241, 245)),
            );
        }
        let cy = row.center().y;
        painter.text(
            egui::pos2(x_title + 12.0, row.top() + 18.0),
            Align2::LEFT_CENTER,
            fit_text(&issue.summary, title_w - 18.0, 14.0),
            FontId::proportional(14.0),
            TEXT,
        );
        let mut meta = issue.key.clone();
        if let Some(p) = issue.points {
            let pts = if (p.fract()).abs() < 0.001 { format!("{} 点", p as i64) } else { format!("{} 点", p) };
            meta.push_str(&format!("   {}", pts));
        }
        if let Some(r) = &issue.resolved {
            meta.push_str(&format!("   完成于 {}", format_date(Some(r), false)));
        }
        painter.text(
            egui::pos2(x_title + 12.0, row.top() + 38.0),
            Align2::LEFT_CENTER,
            fit_text(&meta, title_w - 18.0, 11.0),
            FontId::proportional(11.0),
            FAINT,
        );
        let (tbg, tfg) = chip_colors(type_tone(&issue.issue_type));
        draw_badge(&painter, x_type + 12.0, cy, &issue.issue_type, tbg, tfg, 11.5, type_w - 16.0);
        match &issue.sprint {
            Some(s) => {
                draw_badge(&painter, x_sprint + 12.0, cy, s, BLUE_BG, BLUE_DARK, 11.5, sprint_w - 16.0);
            }
            None => {
                draw_badge(&painter, x_sprint + 12.0, cy, "未排期", Color32::from_rgb(242, 244, 247), FAINT, 11.5, sprint_w - 16.0);
            }
        }
        let (sbg, sfg) = chip_colors(status_tone(issue));
        draw_badge(&painter, x_status + 12.0, cy, &issue.status, sbg, sfg, 11.5, status_w - 16.0);
        painter.text(
            egui::pos2(x_project + 12.0, cy),
            Align2::LEFT_CENTER,
            fit_text(&issue.project_name, project_w - 16.0, 12.5),
            FontId::proportional(12.5),
            TEXT2,
        );
        let est = format_hours(issue.original_estimate);
        painter.text(
            egui::pos2(x_est + 12.0, cy),
            Align2::LEFT_CENTER,
            est,
            FontId::proportional(13.0),
            if issue.original_estimate.is_some() { TEXT2 } else { FAINT },
        );
        if resp.clicked() {
            action = Some(TableAction::Edit(issue.clone()));
        }
    }
    action
}

fn draw_epic_table(ui: &mut Ui, epics: &[Issue], progress: &EpicProgress, ctx: &egui::Context) -> Option<TableAction> {
    let total_w = ui.available_width();
    let key_w = 126.0;
    let status_w = 100.0;
    let assignee_w = 100.0;
    let team_w = 76.0;
    let points_w = 64.0;
    let progress_w = 168.0;
    let target_w = 100.0;
    let action_w = 66.0;
    let name_w = (total_w - 2.0 - key_w - status_w - assignee_w - team_w - points_w - progress_w - target_w - action_w).max(180.0);
    let cols = [
        (key_w, "Epic"),
        (name_w, "名称"),
        (status_w, "状态"),
        (assignee_w, "负责人"),
        (team_w, "团队"),
        (points_w, "故事点"),
        (progress_w, "子任务进度"),
        (target_w, "目标日期"),
        (action_w, "操作"),
    ];
    let row_h = 56.0;
    let height = HEADER_H + epics.len() as f32 * row_h + 2.0;
    let outer = outer_table(ui, height, &cols);
    let painter = ui.painter().clone();
    let mut action = None;
    let rows_top = outer.min.y + HEADER_H + 1.0;
    let mut x = outer.left() + 1.0;
    let x_key = x;
    x += key_w;
    let x_name = x;
    x += name_w;
    let x_status = x;
    x += status_w;
    let x_assignee = x;
    x += assignee_w;
    let x_team = x;
    x += team_w;
    let x_points = x;
    x += points_w;
    let x_progress = x;
    x += progress_w;
    let x_target = x;
    x += target_w;
    let x_action = x;

    for (idx, epic) in epics.iter().enumerate() {
        let row = Rect::from_min_size(
            egui::pos2(outer.left() + 1.0, rows_top + idx as f32 * row_h),
            Vec2::new(outer.width() - 2.0, row_h),
        );
        let resp = ui.interact(row, ui.id().with(("epic_row", idx, &epic.key)), Sense::click());
        if resp.hovered() {
            painter.rect_filled(row, egui::Rounding::ZERO, HOVER);
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        if idx + 1 < epics.len() {
            painter.line_segment(
                [egui::pos2(row.left(), row.max.y), egui::pos2(row.right(), row.max.y)],
                Stroke::new(1.0, Color32::from_rgb(238, 241, 245)),
            );
        }
        let cy = row.center().y;
        painter.text(
            egui::pos2(x_key + 12.0, row.top() + 20.0),
            Align2::LEFT_CENTER,
            fit_text(&epic.key, key_w - 16.0, 12.5),
            FontId::proportional(12.5),
            BLUE_DARK,
        );
        painter.text(
            egui::pos2(x_key + 12.0, row.top() + 39.0),
            Align2::LEFT_CENTER,
            fit_text(&epic.project_key, key_w - 16.0, 10.5),
            FontId::proportional(10.5),
            FAINT,
        );
        let title = epic.epic_name.clone().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| epic.summary.clone());
        painter.text(
            egui::pos2(x_name + 12.0, row.top() + 20.0),
            Align2::LEFT_CENTER,
            fit_text(&title, name_w - 18.0, 14.0),
            FontId::proportional(14.0),
            TEXT,
        );
        painter.text(
            egui::pos2(x_name + 12.0, row.top() + 39.0),
            Align2::LEFT_CENTER,
            format!("更新于 {}", relative_time(epic.updated.as_deref())),
            FontId::proportional(10.5),
            FAINT,
        );
        let (sbg, sfg) = chip_colors(status_tone(epic));
        draw_badge(&painter, x_status + 12.0, cy, &epic.status, sbg, sfg, 11.5, status_w - 16.0);
        painter.text(
            egui::pos2(x_assignee + 12.0, cy),
            Align2::LEFT_CENTER,
            fit_text(&epic.assignee, assignee_w - 16.0, 12.5),
            FontId::proportional(12.5),
            TEXT2,
        );
        let team = epic.team.clone().unwrap_or_else(|| "-".into());
        painter.text(
            egui::pos2(x_team + 12.0, cy),
            Align2::LEFT_CENTER,
            fit_text(&team, team_w - 14.0, 12.0),
            FontId::proportional(12.0),
            MUTED,
        );
        let pts = epic.points.map(|p| if (p.fract()).abs() < 0.001 { format!("{}", p as i64) } else { format!("{}", p) }).unwrap_or_else(|| "-".into());
        painter.text(
            egui::pos2(x_points + 12.0, cy),
            Align2::LEFT_CENTER,
            pts,
            FontId::proportional(12.5),
            MUTED,
        );
        // 子任务进度
        if let Some((done, total)) = progress.get(&epic.key).copied() {
            let percent = if total > 0 { (done as f32 / total as f32 * 100.0).round() as i32 } else { 0 };
            let track = Rect::from_min_size(egui::pos2(x_progress + 12.0, cy - 4.0), Vec2::new(96.0, 8.0));
            painter.rect_filled(track, egui::Rounding::same(4.0), Color32::from_rgb(233, 237, 245));
            if percent > 0 {
                let fill = Rect::from_min_size(track.min, Vec2::new(track.width() * percent as f32 / 100.0, track.height()));
                painter.rect_filled(fill, egui::Rounding::same(4.0), GREEN);
            }
            painter.text(
                egui::pos2(track.right() + 8.0, cy),
                Align2::LEFT_CENTER,
                format!("{}/{}", done, total),
                FontId::proportional(12.0),
                TEXT2,
            );
        } else {
            painter.text(
                egui::pos2(x_progress + 12.0, cy),
                Align2::LEFT_CENTER,
                "-",
                FontId::proportional(12.5),
                FAINT,
            );
        }
        painter.text(
            egui::pos2(x_target + 12.0, cy),
            Align2::LEFT_CENTER,
            format_date(epic.target_end.as_deref(), false),
            FontId::proportional(12.0),
            MUTED,
        );
        // 新增 Task 按钮
        let btn = Rect::from_min_size(egui::pos2(x_action + 12.0, cy - 13.0), Vec2::new(28.0, 26.0));
        let hover_btn = resp.hovered() && ui.ctx().pointer_hover_pos().map(|p| btn.contains(p)).unwrap_or(false);
        painter.rect_filled(btn, egui::Rounding::same(7.0), if hover_btn { Color32::from_rgb(209, 242, 224) } else { GREEN_BG });
        painter.text(btn.center(), Align2::CENTER_CENTER, "＋", FontId::proportional(16.0), GREEN);

        if resp.clicked() {
            if let Some(pos) = ui.ctx().pointer_interact_pos() {
                if btn.contains(pos) {
                    action = Some(TableAction::AddTask(epic.clone()));
                } else {
                    action = Some(TableAction::Edit(epic.clone()));
                }
            }
        }
    }
    action
}

fn user_picker_ui(
    ui: &mut Ui,
    id: &str,
    uf: &mut UserField,
    target: UserTarget,
    tx: &Sender<Msg>,
    cfg: &JiraConfig,
    ctx: &egui::Context,
) {
    let resp = ui.add(
        TextEdit::singleline(&mut uf.text)
            .id(ui.id().with(id))
            .hint_text("搜索姓名或账号")
            .desired_width(f32::INFINITY),
    );
    if resp.changed() {
        uf.selected = JiraUser::default();
        let q = uf.text.trim().to_string();
        uf.options.clear();
        uf.loading = !q.is_empty();
        uf.searched = false;
        uf.open = !q.is_empty();
        uf.last_query = q.clone();
        if !q.is_empty() {
            let tx = tx.clone();
            let cfg = cfg.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let result = JiraClient::new(&cfg).and_then(|c| c.users(&q));
                let _ = tx.send(Msg::Users { target, query: q, result });
                ctx.request_repaint();
            });
        }
    }
    if uf.open {
        let mut picked: Option<JiraUser> = None;
        Frame::none()
            .fill(WHITE)
            .stroke(Stroke::new(1.0, Color32::from_rgb(223, 228, 236)))
            .rounding(egui::Rounding::same(8.0))
            .inner_margin(Margin::symmetric(6.0, 5.0))
            .show(ui, |ui| {
                ui.set_min_width((ui.available_width() - 2.0).max(100.0));
                if uf.loading && uf.options.is_empty() {
                    ui.label(RichText::new("搜索中…").size(12.0).color(FAINT));
                } else if uf.options.is_empty() {
                    if uf.searched {
                        ui.label(RichText::new("无匹配用户").size(12.0).color(FAINT));
                    }
                }
                for u in uf.options.clone() {
                    let label = u.label_inline();
                    if ui
                        .add(
                            egui::Button::new(RichText::new(label).size(13.0).color(TEXT))
                                .frame(false)
                                .min_size(Vec2::new(ui.available_width(), 26.0)),
                        )
                        .clicked()
                    {
                        picked = Some(u);
                    }
                }
                if picked.is_none() && !uf.options.is_empty() {
                    if ui
                        .add(egui::Button::new(RichText::new("收起").size(11.0).color(FAINT)).frame(false))
                        .clicked()
                    {
                        uf.open = false;
                    }
                }
            });
        if let Some(u) = picked {
            uf.text = u.label_inline();
            uf.selected = u;
            uf.open = false;
            uf.options.clear();
            uf.loading = false;
            uf.searched = false;
        }
    }
}

// 避免未使用告警（保留供后续扩展）
#[allow(dead_code)]
fn _unused(_r: Response) {}

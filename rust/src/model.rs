use chrono::{DateTime, Datelike, Local, NaiveDate, Timelike, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ---------- 常量（JQL 固化在代码中，口径与 Electron 版保持一致） ----------
pub const JQL_TODO: &str = "assignee = currentUser() AND statusCategory != Done AND issuetype IN (10100, 10001, 10102) ORDER BY updated DESC";
pub const JQL_DONE: &str = "assignee = currentUser() AND statusCategory = Done AND issuetype IN (10100, 10001, 10102) AND Sprint in openSprints() ORDER BY resolutiondate DESC";
pub const JQL_EPIC_MINE: &str = "issuetype = Epic AND assignee = currentUser() AND statusCategory != Done ORDER BY updated DESC";
pub const JQL_EPIC_ALL: &str = "issuetype = Epic AND statusCategory != Done ORDER BY updated DESC";
pub const JQL_PROJECT_ISSUES: &str = "assignee = currentUser() AND issuetype IN (10100, 10001, 10102) ORDER BY updated DESC";

pub const ISSUE_FIELDS: &str = "key,summary,description,status,priority,issuetype,project,assignee,reporter,duedate,created,updated,resolutiondate,timeoriginalestimate,timeestimate,timespent,customfield_10105,customfield_10109,customfield_10110,customfield_10111,customfield_10100,customfield_10102,customfield_10103";

pub const BOARD_ID: u32 = 16;

// ---------- 配置 ----------
fn default_base() -> String {
    "https://jira.leadintelligent.com".to_string()
}
fn default_refresh() -> u32 {
    5
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageSize {
    #[serde(default = "default_page")]
    pub todo: u32,
    #[serde(default = "default_page")]
    pub done: u32,
    #[serde(default = "default_page")]
    pub epic: u32,
}
fn default_page() -> u32 {
    100
}
impl Default for PageSize {
    fn default() -> Self {
        Self { todo: 100, done: 100, epic: 100 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraConfig {
    #[serde(default = "default_base")]
    pub base_url: String,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub page_size: PageSize,
    #[serde(default = "default_refresh")]
    pub refresh_minutes: u32,
    #[serde(default)]
    pub default_reporter: JiraUser,
}
impl Default for JiraConfig {
    fn default() -> Self {
        Self {
            base_url: default_base(),
            token: String::new(),
            page_size: PageSize::default(),
            refresh_minutes: 5,
            default_reporter: JiraUser::default(),
        }
    }
}

// ---------- 用户 / Sprint / 项目 ----------
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraUser {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub email_address: String,
    #[serde(default)]
    pub active: Option<bool>,
}
impl JiraUser {
    pub fn label(&self) -> String {
        let dn = self.display_name.trim();
        let n = self.name.trim();
        if dn.is_empty() {
            n.to_string()
        } else if n.is_empty() || dn.eq_ignore_ascii_case(n) {
            dn.to_string()
        } else {
            format!("{} ({})", dn, n)
        }
    }
    pub fn label_inline(&self) -> String {
        let dn = self.display_name.trim();
        let n = self.name.trim();
        if !dn.is_empty() && !n.is_empty() {
            format!("{} ({})", dn, n)
        } else if !dn.is_empty() {
            dn.to_string()
        } else {
            n.to_string()
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JiraSprint {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub start_date: Option<String>,
    #[serde(default)]
    pub end_date: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProjectCategory {
    #[serde(default)]
    pub name: String,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct JiraProject {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub project_type_key: String,
    #[serde(default)]
    pub project_category: Option<ProjectCategory>,
}
impl JiraProject {
    pub fn category_label(&self) -> String {
        self.project_category
            .as_ref()
            .map(|c| c.name.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| self.project_type_key.clone())
    }
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TransitionTo {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub status_category: Option<StatusCategory>,
}
#[derive(Clone, Debug, Deserialize, Default)]
pub struct StatusCategory {
    #[serde(default)]
    pub key: String,
}
#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct JiraTransition {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub to: Option<TransitionTo>,
}

// ---------- Issue ----------
#[derive(Clone, Debug, Default)]
pub struct Issue {
    pub key: String,
    pub summary: String,
    pub issue_type: String,
    pub type_id: String,
    pub status: String,
    pub status_id: String,
    pub status_category: String,
    pub priority: String,
    pub priority_id: String,
    pub project_key: String,
    pub project_name: String,
    pub assignee: String,
    pub assignee_name: String,
    pub reporter: String,
    pub reporter_name: String,
    pub updated: Option<String>,
    pub created: Option<String>,
    pub due: Option<String>,
    pub resolved: Option<String>,
    pub epic_key: Option<String>,
    pub epic_name: Option<String>,
    pub points: Option<f64>,
    pub original_estimate: Option<f64>,
    pub remaining_estimate: Option<f64>,
    pub sprint: Option<String>,
    pub sprint_id: Option<String>,
    pub sprint_state: Option<String>,
    pub sprint_board_id: Option<String>,
    pub team: Option<String>,
    pub target_end: Option<String>,
    pub url: String,
}

impl Issue {
    pub fn is_epic(&self) -> bool {
        self.type_id == "10000" || self.issue_type.to_lowercase().contains("epic")
    }
}

fn get<'a>(v: &'a serde_json::Value, path: &[&str]) -> Option<&'a serde_json::Value> {
    let mut cur = v;
    for p in path {
        cur = cur.get(*p)?;
    }
    if cur.is_null() {
        None
    } else {
        Some(cur)
    }
}
fn get_str(v: &serde_json::Value, path: &[&str]) -> Option<String> {
    match get(v, path) {
        Some(serde_json::Value::String(s)) => Some(s.clone()),
        Some(serde_json::Value::Number(n)) => Some(n.to_string()),
        _ => None,
    }
}
fn get_num(v: &serde_json::Value, path: &[&str]) -> Option<f64> {
    get(v, path).and_then(|x| match x {
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::String(s) => s.parse::<f64>().ok(),
        _ => None,
    })
}

#[derive(Default)]
struct SprintInfo {
    name: String,
    id: String,
    state: String,
    board_id: String,
}

fn parse_sprint(raw: &serde_json::Value) -> Option<SprintInfo> {
    let text = match raw {
        serde_json::Value::String(s) => s.as_str(),
        serde_json::Value::Array(a) => a.last()?.as_str()?,
        _ => return None,
    };
    // com.atlassian...:Sprint@1[id=87,rapidViewId=16,state=ACTIVE,name=2026W47,...]
    let body = text.trim_end_matches(']');
    let body = body.rsplit('[').next()?;
    let mut info = SprintInfo::default();
    for seg in body.split(',') {
        let mut kv = seg.splitn(2, '=');
        let k = kv.next().unwrap_or("").trim();
        let val = kv.next().unwrap_or("").trim();
        match k {
            "id" => info.id = val.to_string(),
            "state" => info.state = val.to_string(),
            "rapidViewId" => info.board_id = val.to_string(),
            "name" => info.name = val.to_string(),
            _ => {}
        }
    }
    if info.name.is_empty() {
        None
    } else {
        Some(info)
    }
}

pub fn parse_issue(raw: &serde_json::Value, base_url: &str) -> Issue {
    let key = raw.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let f = raw.get("fields").cloned().unwrap_or(serde_json::Value::Null);
    let base = base_url.trim_end_matches('/');
    let sprint = f.get("customfield_10109").and_then(parse_sprint);
    let team = match f.get("customfield_10100") {
        Some(serde_json::Value::String(s)) => Some(s.clone()),
        Some(v) => get_str(v, &["value"]),
        None => None,
    };
    let project_key = get_str(&f, &["project", "key"]).unwrap_or_else(|| {
        key.split('-').next().unwrap_or("").to_string()
    });
    Issue {
        summary: get_str(&f, &["summary"]).unwrap_or_else(|| "(无标题)".into()),
        issue_type: get_str(&f, &["issuetype", "name"]).unwrap_or_else(|| "任务".into()),
        type_id: get_str(&f, &["issuetype", "id"]).unwrap_or_default(),
        status: get_str(&f, &["status", "name"]).unwrap_or_else(|| "未知".into()),
        status_id: get_str(&f, &["status", "id"]).unwrap_or_default(),
        status_category: get_str(&f, &["status", "statusCategory", "key"]).unwrap_or_else(|| "indeterminate".into()),
        priority: get_str(&f, &["priority", "name"]).unwrap_or_else(|| "无".into()),
        priority_id: get_str(&f, &["priority", "id"]).unwrap_or_else(|| "0".into()),
        project_name: get_str(&f, &["project", "name"]).unwrap_or_else(|| project_key.clone()),
        project_key,
        assignee: get_str(&f, &["assignee", "displayName"]).unwrap_or_else(|| "未指派".into()),
        assignee_name: get_str(&f, &["assignee", "name"]).unwrap_or_default(),
        reporter: get_str(&f, &["reporter", "displayName"]).unwrap_or_default(),
        reporter_name: get_str(&f, &["reporter", "name"]).unwrap_or_default(),
        updated: get_str(&f, &["updated"]),
        created: get_str(&f, &["created"]),
        due: get_str(&f, &["duedate"]),
        resolved: get_str(&f, &["resolutiondate"]),
        epic_key: get_str(&f, &["customfield_10110"]),
        epic_name: get_str(&f, &["customfield_10105"]),
        points: get_num(&f, &["customfield_10111"]),
        original_estimate: get_num(&f, &["timeoriginalestimate"]),
        remaining_estimate: get_num(&f, &["timeestimate"]),
        sprint: sprint.as_ref().map(|s| s.name.clone()),
        sprint_id: sprint.as_ref().map(|s| s.id.clone()),
        sprint_state: sprint.as_ref().map(|s| s.state.clone()),
        sprint_board_id: sprint.as_ref().map(|s| s.board_id.clone()),
        team,
        target_end: get_str(&f, &["customfield_10103"]),
        url: format!("{}/browse/{}", base, key),
        key,
    }
}

// ---------- 日期 / 时间 ----------
fn parse_dt(s: &str) -> Option<DateTime<Utc>> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Some(dt.with_timezone(&Utc));
    }
    if let Ok(dt) = DateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f%z") {
        return Some(dt.with_timezone(&Utc));
    }
    if let Ok(nd) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        if let Some(dt) = nd.and_hms_opt(0, 0, 0) {
            return Some(DateTime::<Utc>::from_naive_utc_and_offset(dt, Utc));
        }
    }
    None
}

pub fn format_date(value: Option<&str>, with_time: bool) -> String {
    let Some(v) = value.filter(|s| !s.is_empty()) else {
        return "-".into();
    };
    let Some(dt) = parse_dt(v) else {
        return "-".into();
    };
    let local: DateTime<Local> = dt.with_timezone(&Local);
    if with_time {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            local.year(),
            local.month(),
            local.day(),
            local.hour(),
            local.minute()
        )
    } else {
        format!("{:04}-{:02}-{:02}", local.year(), local.month(), local.day())
    }
}

pub fn relative_time(value: Option<&str>) -> String {
    let Some(v) = value.filter(|s| !s.is_empty()) else {
        return "-".into();
    };
    let Some(dt) = parse_dt(v) else {
        return "-".into();
    };
    let diff = Utc::now().signed_duration_since(dt);
    let mins = diff.num_minutes();
    if mins < 1 {
        "刚刚".into()
    } else if mins < 60 {
        format!("{} 分钟前", mins)
    } else if mins < 60 * 24 {
        format!("{} 小时前", diff.num_hours())
    } else if diff.num_hours() < 60 * 24 * 30 {
        format!("{} 天前", diff.num_days())
    } else {
        format_date(Some(v), false)
    }
}

pub fn seconds_to_hours(v: Option<f64>) -> String {
    match v {
        Some(sec) if sec > 0.0 => {
            let h = (sec / 3600.0 * 100.0).round() / 100.0;
            if (h.fract()).abs() < 0.0001 {
                format!("{}", h as i64)
            } else {
                format!("{}", h)
            }
        }
        _ => String::new(),
    }
}

pub fn format_hours(v: Option<f64>) -> String {
    match v {
        Some(sec) => {
            let h = (sec / 3600.0 * 10.0).round() / 10.0;
            if (h.fract()).abs() < 0.001 {
                format!("{}h", h as i64)
            } else {
                format!("{}h", h)
            }
        }
        None => "-".into(),
    }
}

pub fn hours_sum(issues: &[Issue]) -> f64 {
    let total: f64 = issues.iter().map(|i| i.original_estimate.unwrap_or(0.0)).sum();
    (total / 3600.0 * 10.0).round() / 10.0
}

/// 按 Sprint 起止日期判定“本周”，避免 Jira 未及时切状态时仍停留在上周 Sprint
pub fn sprint_for_today(sprints: &[JiraSprint]) -> Option<&JiraSprint> {
    let now = Utc::now();
    for s in sprints {
        if let (Some(a), Some(b)) = (s.start_date.as_deref(), s.end_date.as_deref()) {
            if let (Some(sd), Some(ed)) = (parse_dt(a), parse_dt(b)) {
                if now >= sd && now < ed {
                    return Some(s);
                }
            }
        }
    }
    sprints.iter().find(|s| s.state.eq_ignore_ascii_case("active"))
}

pub fn priority_tone(priority: &str, id: &str) -> &'static str {
    let name = priority.to_lowercase();
    if name.contains("highest") || name.contains("最高") || id == "1" {
        "critical"
    } else if name.contains("high") || name.contains("高") || id == "2" {
        "high"
    } else if name.contains("lowest") || name.contains("最低") || id == "5" {
        "low"
    } else if name.contains("low") || name.contains("低") || id == "4" {
        "low"
    } else {
        "medium"
    }
}

pub fn type_tone(t: &str) -> &'static str {
    let low = t.to_lowercase();
    if t.contains("Epic") || low.contains("epic") {
        "epic"
    } else if t.contains("故障") || low.contains("bug") {
        "bug"
    } else if t.contains("故事") || low.contains("story") {
        "story"
    } else if t.contains("子任务") || low.contains("subtask") {
        "subtask"
    } else {
        "task"
    }
}

pub fn status_tone(i: &Issue) -> &'static str {
    if ["阻塞", "拒绝", "失败", "作废"].iter().any(|w| i.status.contains(w)) {
        return "blocked";
    }
    if i.status_category == "done" {
        "done"
    } else if i.status_category == "new" {
        "new"
    } else {
        "progress"
    }
}

pub fn hours_text(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let Ok(n) = trimmed.parse::<f64>() else {
        return String::new();
    };
    if n < 0.0 {
        return String::new();
    }
    if (n.fract()).abs() < 1e-9 {
        format!("{}h", n as i64)
    } else {
        format!("{}h", (n * 100.0).round() / 100.0)
    }
}

pub fn load_config() -> JiraConfig {
    let path = config_path();
    match std::fs::read_to_string(&path) {
        Ok(text) => match serde_json::from_str::<JiraConfig>(&text) {
            Ok(mut cfg) => {
                if cfg.base_url.trim().is_empty() {
                    cfg.base_url = default_base();
                }
                cfg
            }
            Err(_) => JiraConfig::default(),
        },
        Err(_) => JiraConfig::default(),
    }
}

pub fn save_config(cfg: &JiraConfig) -> Result<(), String> {
    let path = config_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("创建配置目录失败：{}", e))?;
    }
    let text = serde_json::to_string_pretty(cfg).map_err(|e| format!("序列化配置失败：{}", e))?;
    std::fs::write(&path, text).map_err(|e| format!("写入配置失败：{}", e))
}

pub fn config_path() -> std::path::PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        std::path::PathBuf::from(appdata)
            .join("my-jira-tasks")
            .join("my-jira-tasks-config.json")
    } else {
        std::path::PathBuf::from("my-jira-tasks-config.json")
    }
}

#[derive(Clone, Debug, Default)]
pub struct EpicOption {
    pub key: String,
    pub name: String,
}
impl EpicOption {
    pub fn label(&self) -> String {
        format!("{} · {}", self.key, self.name)
    }
}

pub type EpicProgress = HashMap<String, (u32, u32)>;

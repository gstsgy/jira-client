use crate::model::*;
use reqwest::blocking::Client;
use reqwest::{Method, Proxy};
use serde_json::{json, Value};
use std::time::Duration;

pub struct JiraClient {
    base: String,
    token: String,
    http: Client,
}

fn env_proxy() -> Option<String> {
    for k in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"] {
        if let Ok(v) = std::env::var(k) {
            let v = v.trim().to_string();
            if !v.is_empty() {
                return Some(v);
            }
        }
    }
    None
}

impl JiraClient {
    pub fn new(cfg: &JiraConfig) -> Result<Self, String> {
        let mut builder = Client::builder()
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(12));
        if let Some(p) = env_proxy() {
            if let Ok(proxy) = Proxy::all(&p) {
                builder = builder.proxy(proxy);
            }
        }
        let http = builder.build().map_err(|e| format!("初始化 HTTP 客户端失败：{}", e))?;
        let base = cfg.base_url.trim().trim_end_matches('/').to_string();
        if base.is_empty() {
            return Err("Jira 地址不能为空".into());
        }
        Ok(Self { base, token: cfg.token.trim().to_string(), http })
    }

    fn send(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<Value>,
    ) -> Result<Value, String> {
        let url = format!("{}{}", self.base, path);
        let mut req = self
            .http
            .request(method, &url)
            .header("Authorization", format!("Bearer {}", self.token))
            .header("Accept", "application/json");
        if !query.is_empty() {
            req = req.query(query);
        }
        if let Some(b) = body {
            req = req.header("Content-Type", "application/json").json(&b);
        }
        let resp = req.send().map_err(|e| {
            if e.is_timeout() {
                "请求 Jira 超时，请检查网络或代理".to_string()
            } else if e.is_connect() {
                format!("无法连接 Jira：{}", e)
            } else {
                format!("请求 Jira 失败：{}", e)
            }
        })?;
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        if !status.is_success() {
            let mut detail = text.chars().take(300).collect::<String>();
            if let Ok(v) = serde_json::from_str::<Value>(&text) {
                if let Some(arr) = v.get("errorMessages").and_then(|x| x.as_array()) {
                    let joined = arr
                        .iter()
                        .filter_map(|x| x.as_str())
                        .collect::<Vec<_>>()
                        .join("；");
                    if !joined.is_empty() {
                        detail = joined;
                    }
                } else if let Some(err) = v.get("error").and_then(|x| x.as_str()) {
                    detail = err.to_string();
                }
            }
            return Err(format!("Jira 请求失败（{}）：{}", status.as_u16(), detail));
        }
        if text.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(&text).map_err(|e| format!("解析 Jira 响应失败：{}", e))
    }

    fn get(&self, path: &str, query: &[(&str, String)]) -> Result<Value, String> {
        self.send(Method::GET, path, query, None)
    }

    pub fn myself(&self) -> Result<JiraUser, String> {
        let v = self.get("/rest/api/2/myself", &[])?;
        serde_json::from_value(v).map_err(|e| format!("解析用户信息失败：{}", e))
    }

    pub fn search(&self, jql: &str, max_results: u32, fields: &str) -> Result<(i64, Vec<Value>), String> {
        let v = self.get(
            "/rest/api/2/search",
            &[
                ("jql", jql.to_string()),
                ("maxResults", max_results.to_string()),
                ("fields", fields.to_string()),
            ],
        )?;
        let total = v.get("total").and_then(|x| x.as_i64()).unwrap_or(0);
        let issues = v
            .get("issues")
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        Ok((total, issues))
    }

    pub fn search_issues(&self, jql: &str, max_results: u32, fields: &str) -> Result<Vec<Issue>, String> {
        let (_, raw) = self.search(jql, max_results, fields)?;
        Ok(raw.iter().map(|r| parse_issue(r, &self.base)).collect())
    }

    pub fn projects(&self) -> Result<Vec<JiraProject>, String> {
        let v = self.get("/rest/api/2/project", &[])?;
        let arr = v.as_array().cloned().unwrap_or_default();
        let mut out = Vec::new();
        for item in arr {
            if let Ok(p) = serde_json::from_value::<JiraProject>(item) {
                if !p.archived {
                    out.push(p);
                }
            }
        }
        Ok(out)
    }

    pub fn users(&self, query: &str) -> Result<Vec<JiraUser>, String> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let v = self.get(
            "/rest/api/2/user/search",
            &[("username", q.to_string()), ("maxResults", "20".to_string())],
        )?;
        let arr = v.as_array().cloned().unwrap_or_default();
        let mut out = Vec::new();
        for item in arr {
            if let Ok(u) = serde_json::from_value::<JiraUser>(item) {
                if u.active != Some(false) {
                    out.push(u);
                }
            }
        }
        Ok(out)
    }

    pub fn sprints(&self, board_id: u32) -> Result<Vec<JiraSprint>, String> {
        let v = self.get(
            &format!("/rest/agile/1.0/board/{}/sprint", board_id),
            &[
                ("state", "active,future".to_string()),
                ("maxResults", "50".to_string()),
            ],
        )?;
        let arr = v
            .get("values")
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        let mut out = Vec::new();
        for item in arr {
            if let Ok(s) = serde_json::from_value::<JiraSprint>(item) {
                out.push(s);
            }
        }
        Ok(out)
    }

    pub fn transitions(&self, key: &str) -> Result<Vec<JiraTransition>, String> {
        let v = self.get(&format!("/rest/api/2/issue/{}/transitions", key), &[])?;
        let arr = v
            .get("transitions")
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default();
        let mut out = Vec::new();
        for item in arr {
            if let Ok(t) = serde_json::from_value::<JiraTransition>(item) {
                out.push(t);
            }
        }
        Ok(out)
    }

    pub fn transition(&self, key: &str, transition_id: &str) -> Result<(String, String), String> {
        let list = self.transitions(key)?;
        let target = list
            .iter()
            .find(|t| t.id == transition_id)
            .ok_or_else(|| format!("流转 {} 不可用，请重新打开编辑窗口", transition_id))?;
        let name = target.name.clone();
        let status_name = target.to.as_ref().map(|t| t.name.clone()).unwrap_or_default();
        self.send(
            Method::POST,
            &format!("/rest/api/2/issue/{}/transitions", key),
            &[],
            Some(json!({ "transition": { "id": transition_id } })),
        )?;
        Ok((name, status_name))
    }

    pub fn complete(&self, key: &str) -> Result<(String, String), String> {
        let list = self.transitions(key)?;
        let done: Vec<&JiraTransition> = list
            .iter()
            .filter(|t| {
                t.to.as_ref()
                    .and_then(|x| x.status_category.as_ref())
                    .map(|c| c.key == "done")
                    .unwrap_or(false)
            })
            .collect();
        if done.is_empty() {
            return Err("该问题没有可用的完成流转，请在 Jira 中检查工作流配置".into());
        }
        let name_matches = |t: &&JiraTransition, needles: &[&str]| {
            let n = t.to.as_ref().map(|x| x.name.as_str()).unwrap_or("");
            needles.iter().any(|needle| {
                if needle.is_ascii() {
                    n.to_lowercase().contains(needle)
                } else {
                    n.contains(needle)
                }
            })
        };
        let target = done
            .iter()
            .find(|t| name_matches(t, &["完成", "done"]))
            .or_else(|| done.iter().find(|t| name_matches(t, &["关闭", "closed"])))
            .copied()
            .unwrap_or(done[0]);
        let status_name = target.to.as_ref().map(|x| x.name.clone()).unwrap_or_default();
        self.send(
            Method::POST,
            &format!("/rest/api/2/issue/{}/transitions", key),
            &[],
            Some(json!({ "transition": { "id": target.id } })),
        )?;
        Ok((target.name.clone(), status_name))
    }

    pub fn update_issue(&self, key: &str, fields: Value) -> Result<(), String> {
        self.send(
            Method::PUT,
            &format!("/rest/api/2/issue/{}", key),
            &[],
            Some(json!({ "fields": fields })),
        )?;
        Ok(())
    }

    pub fn create_issue(&self, fields: Value) -> Result<String, String> {
        let v = self.send(Method::POST, "/rest/api/2/issue", &[], Some(json!({ "fields": fields })))?;
        v.get("key")
            .and_then(|x| x.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| "创建成功但未返回 issue key".to_string())
    }

    pub fn test(&self) -> Result<String, String> {
        let me = self.myself()?;
        let name = if me.display_name.trim().is_empty() {
            me.name
        } else {
            me.display_name
        };
        Ok(format!("连接成功：{}", name))
    }
}

import { useCallback, useEffect, useMemo, useState } from 'react'
import {
  AlertTriangle, CalendarClock, Check, CheckCircle2, ChevronRight, CircleCheck, Clock3,
  Eye, EyeOff, Flame, FolderKanban, FolderOpen, Layers3, ListTodo, LoaderCircle,
  Pencil, PlugZap, RefreshCw, RotateCcw, Save, Search, Settings, ShieldCheck, Target,
  ExternalLink, X, type LucideIcon
} from 'lucide-react'
import type { JiraConfig, JiraPriority, JiraProjectRaw, JiraSearchResult, JiraSprint, JiraTransition, JiraUser } from '../shared/types'
import { DEFAULT_CONFIG } from '../shared/defaults'
import {
  ISSUE_FIELDS, daysUntil, formatDate, isOverdue, normalizeIssue, priorityTone,
  relativeTime, secondsToHours, typeTone, type Issue
} from './lib'

type PageKey = 'todo' | 'epics' | 'projects' | 'done' | 'settings'
type EpicMode = 'mine' | 'all'

const NAV_ITEMS: { key: PageKey; label: string; desc: string; icon: LucideIcon }[] = [
  { key: 'todo', label: '待办', desc: '指派给我且尚未完成的任务', icon: ListTodo },
  { key: 'epics', label: 'Epic', desc: 'Epic 概览与子任务进度', icon: Layers3 },
  { key: 'projects', label: '项目', desc: '项目分布与我参与的情况', icon: FolderKanban },
  { key: 'done', label: '已完成', desc: '我最近完成的任务记录', icon: CircleCheck },
  { key: 'settings', label: '配置', desc: 'Jira 连接、数据范围与查询设置', icon: Settings }
]

interface AppData {
  todo: Issue[]
  done: Issue[]
  epics: Issue[]
  projects: JiraProjectRaw[]
  projectIssues: Issue[]
  totals: { todo: number; done: number; epics: number }
}

const EMPTY_DATA: AppData = {
  todo: [], done: [], epics: [], projects: [], projectIssues: [],
  totals: { todo: 0, done: 0, epics: 0 }
}

function settledValue<T>(result: PromiseSettledResult<T>, fallback: T): T {
  return result.status === 'fulfilled' ? result.value : fallback
}

function errorText(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason)
}

function statusTone(issue: Issue): string {
  if (/阻塞|拒绝|失败|作废/.test(issue.status)) return 'blocked'
  if (issue.statusCategory === 'done') return 'done'
  if (issue.statusCategory === 'new') return 'new'
  return 'progress'
}

interface StatItem {
  label: string
  value: string | number
  hint: string
  icon: LucideIcon
  tone: string
}

function StatsRow({ items }: { items: StatItem[] }) {
  return (
    <div className="stats-row">
      {items.map((item) => {
        const Icon = item.icon
        return (
          <div className="stat-card" key={item.label}>
            <div className={`stat-icon ${item.tone}`}><Icon size={18} strokeWidth={2.2} /></div>
            <div className="stat-body">
              <span className="stat-label">{item.label}</span>
              <strong className="stat-value">{item.value}</strong>
              <span className="stat-hint">{item.hint}</span>
            </div>
          </div>
        )
      })}
    </div>
  )
}

interface ToolbarProps {
  search: string
  onSearch: (value: string) => void
  projectFilter: string
  onProject: (value: string) => void
  projects: JiraProjectRaw[]
  statusFilter: string
  onStatus: (value: string) => void
  statuses: string[]
  priorityFilter: string
  onPriority: (value: string) => void
  showStatus?: boolean
}

function Toolbar(props: ToolbarProps) {
  const priorityOptions = [
    { value: 'critical', label: '最高' },
    { value: 'high', label: '高' },
    { value: 'medium', label: '中' },
    { value: 'low', label: '低' }
  ]
  return (
    <div className="toolbar">
      <div className="search-box">
        <Search size={16} />
        <input value={props.search} onChange={(e) => props.onSearch(e.target.value)} placeholder="搜索编号、标题、负责人或 Epic" />
      </div>
      <select value={props.projectFilter} onChange={(e) => props.onProject(e.target.value)} aria-label="项目筛选">
        <option value="all">全部项目</option>
        {props.projects.map((p) => <option value={p.key} key={p.key}>{p.name}</option>)}
      </select>
      {props.showStatus !== false && (
        <select value={props.statusFilter} onChange={(e) => props.onStatus(e.target.value)} aria-label="状态筛选">
          <option value="all">全部状态</option>
          {props.statuses.map((s) => <option value={s} key={s}>{s}</option>)}
        </select>
      )}
      <select value={props.priorityFilter} onChange={(e) => props.onPriority(e.target.value)} aria-label="优先级筛选">
        <option value="all">全部优先级</option>
        {priorityOptions.map((p) => <option value={p.value} key={p.value}>{p.label}</option>)}
      </select>
      <button
        className="btn ghost"
        onClick={() => {
          props.onSearch(''); props.onProject('all'); props.onStatus('all'); props.onPriority('all')
        }}
      >
        <RotateCcw size={14} /> 重置
      </button>
    </div>
  )
}

function WeekToggle({ checked, onChange, sprint }: { checked: boolean; onChange: (v: boolean) => void; sprint: string | null }) {
  return (
    <div className="toolbar todo-toolbar">
      <button
        className={`week-toggle ${checked ? 'on' : ''}`}
        onClick={() => onChange(!checked)}
        aria-pressed={checked}
      >
        <span className="week-track"><span className="week-thumb" /></span>
        <span>只看本周</span>
        {sprint && <span className="week-sprint">{sprint}</span>}
      </button>
    </div>
  )
}

function PriorityBadge({ issue }: { issue: Issue }) {
  const tone = priorityTone(issue.priority, issue.priorityId)
  return <span className={`priority-badge ${tone}`}><i />{issue.priority}</span>
}

function IssueTable({
  issues, variant, onOpen, onComplete, completingKey
}: {
  issues: Issue[]
  variant: 'todo' | 'done'
  onOpen: (issue: Issue) => void
  onComplete?: (issue: Issue) => void
  completingKey?: string | null
}) {
  if (issues.length === 0) return <div className="empty-state">没有符合条件的任务</div>

  if (variant === 'todo') {
    return (
      <div className="table-wrap">
        <table className="issue-table todo-table">
          <thead>
            <tr>
              <th style={{ width: '34%' }}>标题</th>
              <th style={{ width: 92 }}>类型</th>
              <th style={{ width: 142 }}>Sprint</th>
              <th style={{ width: 108 }}>状态</th>
              <th style={{ width: 150 }}>项目</th>
              <th style={{ width: 104 }}>初始预估</th>
              <th style={{ width: 88 }}>操作</th>
            </tr>
          </thead>
          <tbody>
            {issues.map((issue) => {
              return (
                <tr key={issue.key} className={issue.epicKey ? '' : 'unlinked'} onClick={() => onOpen(issue)}>
                  <td>
                    <div className="issue-title">{issue.summary}</div>
                    <div className="issue-meta">
                      <span className="todo-key">{issue.key}</span>
                      {issue.epicKey
                        ? <span className="epic-link">Epic · {issue.epicName || issue.epicKey}</span>
                        : <span className="no-epic">未关联 Epic</span>}
                      {issue.points !== null && <span>{issue.points} 点</span>}
                    </div>
                  </td>
                  <td><span className={`type-chip ${typeTone(issue.type)}`}>{issue.type}</span></td>
                  <td><span className={`sprint-chip ${issue.sprint ? 'active' : ''}`}>{issue.sprint || '未排期'}</span></td>
                  <td><span className={`status-badge ${statusTone(issue)}`}>{issue.status}</span></td>
                  <td><span className="project-name" title={issue.projectName}>{issue.projectName}</span></td>
                  <td>
                    {issue.originalEstimate !== null
                      ? <span className="estimate">{Math.round(issue.originalEstimate / 3600 * 10) / 10}h</span>
                      : <span className="muted">-</span>}
                  </td>
                  <td>
                    <div className="row-actions">
                      <button
                        className="icon-btn done"
                        title="标记完成并同步 Jira"
                        disabled={completingKey === issue.key}
                        onClick={(e) => { e.stopPropagation(); onComplete?.(issue) }}
                      >
                        {completingKey === issue.key ? <LoaderCircle size={14} className="spin" /> : <Check size={15} />}
                      </button>
                      <button className="icon-btn" title="编辑明细" onClick={(e) => { e.stopPropagation(); onOpen(issue) }}>
                        <Pencil size={14} />
                      </button>
                    </div>
                  </td>
                </tr>
              )
            })}
          </tbody>
        </table>
      </div>
    )
  }

  return (
    <div className="table-wrap">
      <table className="issue-table">
        <thead>
          <tr>
            <th style={{ width: 130 }}>编号 / 类型</th>
            <th>标题</th>
            <th style={{ width: 150 }}>项目</th>
            <th style={{ width: 104 }}>状态</th>
            <th style={{ width: 96 }}>优先级</th>
            <th style={{ width: 92 }}>负责人</th>
            <th style={{ width: 118 }}>{variant === 'done' ? '完成时间' : '更新时间'}</th>
            <th style={{ width: 102 }}>到期</th>
            <th style={{ width: 34 }} />
          </tr>
        </thead>
        <tbody>
          {issues.map((issue) => {
            const days = daysUntil(issue.due)
            const overdue = isOverdue(issue)
            return (
              <tr key={issue.key} onClick={() => onOpen(issue)}>
                <td>
                  <div className="key-cell">
                    <span className={`type-dot ${issue.type.toLowerCase().includes('epic') ? 'epic' : issue.type.includes('故障') ? 'bug' : 'task'}`} />
                    <div><span className="issue-key">{issue.key}</span><small>{issue.type}</small></div>
                  </div>
                </td>
                <td>
                  <div className="issue-title">{issue.summary}</div>
                  <div className="issue-meta">
                    {issue.epicName && <span>Epic · {issue.epicName}</span>}
                    {issue.sprint && <span>Sprint · {issue.sprint}</span>}
                    {issue.points !== null && <span>{issue.points} 点</span>}
                  </div>
                </td>
                <td><span className="project-name" title={issue.projectName}>{issue.projectName}</span></td>
                <td><span className={`status-badge ${statusTone(issue)}`}>{issue.status}</span></td>
                <td><PriorityBadge issue={issue} /></td>
                <td>{issue.assignee}</td>
                <td className="muted">
                  {variant === 'done' ? formatDate(issue.resolved, false) : relativeTime(issue.updated)}
                </td>
                <td>
                  {issue.due ? (
                    <span className={`due ${overdue ? 'overdue' : days !== null && days <= 3 ? 'soon' : ''}`}>
                      {overdue ? `逾期 ${Math.abs(days!)} 天` : days === 0 ? '今天到期' : formatDate(issue.due, false)}
                    </span>
                  ) : <span className="muted">-</span>}
                </td>
                <td><ExternalLink size={14} className="row-link" /></td>
              </tr>
            )
          })}
        </tbody>
      </table>
    </div>
  )
}

function EpicTable({
  epics, progress, onOpen
}: {
  epics: Issue[]
  progress: Record<string, { total: number; done: number }>
  onOpen: (issue: Issue) => void
}) {
  if (epics.length === 0) return <div className="empty-state">没有符合条件的 Epic</div>
  return (
    <div className="table-wrap">
      <table className="issue-table epic-table">
        <thead>
          <tr>
            <th style={{ width: 140 }}>Epic</th>
            <th>名称</th>
            <th style={{ width: 104 }}>状态</th>
            <th style={{ width: 92 }}>负责人</th>
            <th style={{ width: 90 }}>团队</th>
            <th style={{ width: 74 }}>故事点</th>
            <th style={{ width: 170 }}>子任务进度</th>
            <th style={{ width: 106 }}>目标日期</th>
            <th style={{ width: 34 }} />
          </tr>
        </thead>
        <tbody>
          {epics.map((epic) => {
            const p = progress[epic.key]
            const percent = p && p.total > 0 ? Math.round((p.done / p.total) * 100) : 0
            return (
              <tr key={epic.key} onClick={() => onOpen(epic)}>
                <td><div className="epic-key-cell"><span className="issue-key">{epic.key}</span><small className="key-sub">{epic.projectKey}</small></div></td>
                <td>
                  <div className="issue-title">{epic.epicName || epic.summary}</div>
                  <div className="issue-meta"><span>更新于 {relativeTime(epic.updated)}</span></div>
                </td>
                <td><span className={`status-badge ${statusTone(epic)}`}>{epic.status}</span></td>
                <td>{epic.assignee}</td>
                <td className="muted">{epic.team && typeof epic.team === 'string' ? epic.team : '-'}</td>
                <td className="muted">{epic.points ?? '-'}</td>
                <td>
                  {p ? (
                    <div className="progress-cell">
                      <div className="progress-track"><div style={{ width: `${percent}%` }} /></div>
                      <span>{p.done}/{p.total}</span>
                    </div>
                  ) : <span className="muted">-</span>}
                </td>
                <td className="muted">{formatDate(epic.targetEnd, false)}</td>
                <td><ExternalLink size={14} className="row-link" /></td>
              </tr>
            )
          })}
        </tbody>
      </table>
    </div>
  )
}

function ProjectGrid({
  projects, summary, onOpenProject
}: {
  projects: JiraProjectRaw[]
  summary: Map<string, { open: number; done: number }>
  onOpenProject: (key: string) => void
}) {
  if (projects.length === 0) return <div className="empty-state">没有匹配的项目</div>
  return (
    <div className="project-grid">
      {projects.map((project) => {
        const stat = summary.get(project.key) || { open: 0, done: 0 }
        const total = stat.open + stat.done
        const percent = total > 0 ? Math.round((stat.done / total) * 100) : 0
        return (
          <div className="project-card" key={project.key}>
            <div className="project-card-top">
              <span className="project-key">{project.key}</span>
              <span className="project-category">{project.projectCategory?.name || project.projectTypeKey}</span>
            </div>
            <h3 title={project.name}>{project.name}</h3>
            <div className="project-numbers">
              <div><strong>{stat.open}</strong><span>我的待办</span></div>
              <div><strong>{stat.done}</strong><span>我的已完成</span></div>
              <div><strong>{percent}%</strong><span>完成率</span></div>
            </div>
            <div className="progress-track project-progress"><div style={{ width: `${percent}%` }} /></div>
            <button className="project-link" onClick={() => onOpenProject(project.key)}>
              查看该项目待办 <ChevronRight size={14} />
            </button>
          </div>
        )
      })}
    </div>
  )
}

interface SettingsProps {
  draft: JiraConfig
  onChange: (config: JiraConfig) => void
  onSave: () => void
  onResetJql: () => void
  onTest: () => void
  testResult: { ok: boolean; message: string } | null
  saving: boolean
  testing: boolean
}

function SettingsPage(props: SettingsProps) {
  const [showToken, setShowToken] = useState(false)
  const { draft, onChange } = props
  const setBaseUrl = (baseUrl: string) => onChange({ ...draft, baseUrl })
  const setToken = (token: string) => onChange({ ...draft, token })
  const setPageSize = (key: keyof JiraConfig['pageSize'], value: number) =>
    onChange({ ...draft, pageSize: { ...draft.pageSize, [key]: value } })
  const setJql = (key: keyof JiraConfig['jql'], value: string) =>
    onChange({ ...draft, jql: { ...draft.jql, [key]: value } })

  const jqlFields: { key: keyof JiraConfig['jql']; label: string; hint: string }[] = [
    { key: 'todo', label: '待办任务', hint: '默认：10100 任务 / 10001 故事 / 10102 故障' },
    { key: 'done', label: '已完成任务', hint: '默认：任务 / 故事 / 故障，且当前活跃 Sprint 完成' },
    { key: 'epicMine', label: '我负责的 Epic', hint: '默认：分派给我且未完成的 Epic' },
    { key: 'epicAll', label: '全部活跃 Epic', hint: '默认：所有未完成的 Epic' },
    { key: 'projectIssues', label: '项目统计任务', hint: '默认：任务 / 故事 / 故障的 ID' }
  ]

  return (
    <div className="settings-layout">
      <div className="settings-grid">
        <section className="panel">
          <div className="panel-head"><h3>Jira 连接</h3><span>修改后请点击测试连接</span></div>
          <label className="field">
            <span>Jira 地址</span>
            <input value={draft.baseUrl} onChange={(e) => setBaseUrl(e.target.value)} placeholder="https://jira.example.com" />
          </label>
          <label className="field">
            <span>访问 Token</span>
            <div className="input-with-action">
              <input type={showToken ? 'text' : 'password'} value={draft.token} onChange={(e) => setToken(e.target.value)} placeholder="Bearer Token" />
              <button onClick={() => setShowToken(!showToken)} aria-label={showToken ? '隐藏 Token' : '显示 Token'}>
                {showToken ? <EyeOff size={16} /> : <Eye size={16} />}
              </button>
            </div>
          </label>
          <div className="form-actions">
            <button className="btn secondary" onClick={props.onTest} disabled={props.testing}>
              {props.testing ? <LoaderCircle size={15} className="spin" /> : <PlugZap size={15} />} 测试连接
            </button>
            {props.testResult && (
              <span className={`test-result ${props.testResult.ok ? 'ok' : 'fail'}`}>
                {props.testResult.ok ? <CheckCircle2 size={15} /> : <AlertTriangle size={15} />}
                {props.testResult.message}
              </span>
            )}
          </div>
        </section>

        <section className="panel">
          <div className="panel-head"><h3>数据范围</h3><span>控制每次拉取的数据量</span></div>
          <div className="field-grid">
            <label className="field"><span>待办数量上限</span><input type="number" min={10} max={1000} value={draft.pageSize.todo} onChange={(e) => setPageSize('todo', Number(e.target.value))} /></label>
            <label className="field"><span>已完成数量上限</span><input type="number" min={10} max={1000} value={draft.pageSize.done} onChange={(e) => setPageSize('done', Number(e.target.value))} /></label>
            <label className="field"><span>Epic 数量上限</span><input type="number" min={10} max={1000} value={draft.pageSize.epic} onChange={(e) => setPageSize('epic', Number(e.target.value))} /></label>
            <label className="field"><span>自动刷新（分钟，0 关闭）</span><input type="number" min={0} max={1440} value={draft.refreshMinutes} onChange={(e) => onChange({ ...draft, refreshMinutes: Number(e.target.value) })} /></label>
          </div>
          <div className="panel-note"><ShieldCheck size={15} /> Token 与配置只保存在本机用户目录，不会上传到任何服务。</div>
        </section>

        <section className="panel wide">
          <div className="panel-head">
            <h3>高级查询（JQL）</h3>
            <button className="btn ghost" onClick={props.onResetJql}><RotateCcw size={14} /> 恢复默认</button>
          </div>
          <div className="jql-grid">
            {jqlFields.map((field) => (
              <label className="field" key={field.key}>
                <span>{field.label} <small>{field.hint}</small></span>
                <textarea rows={2} value={draft.jql[field.key]} onChange={(e) => setJql(field.key, e.target.value)} spellCheck={false} />
              </label>
            ))}
          </div>
        </section>
      </div>
      <div className="settings-footer">
        <button className="btn primary" onClick={props.onSave} disabled={props.saving}>
          {props.saving ? <LoaderCircle size={16} className="spin" /> : <Save size={16} />} 保存并刷新数据
        </button>
        <span>当前默认站点：{DEFAULT_CONFIG.baseUrl}</span>
      </div>
    </div>
  )
}

interface IssueEditModalProps {
  issue: Issue
  priorities: JiraPriority[]
  onClose: () => void
  onSaved: () => void
}

function IssueEditModal({ issue, priorities, onClose, onSaved }: IssueEditModalProps) {
  const [summary, setSummary] = useState(issue.summary)
  const [typeId, setTypeId] = useState(issue.typeId || '10100')
  const [description, setDescription] = useState(issue.description || '')
  const [priorityId, setPriorityId] = useState(issue.priorityId || '3')
  const [assigneeName, setAssigneeName] = useState(issue.assigneeName)
  const [due, setDue] = useState(issue.due ? issue.due.slice(0, 10) : '')
  const [points, setPoints] = useState(issue.points === null ? '' : String(issue.points))
  const [originalHours, setOriginalHours] = useState(secondsToHours(issue.originalEstimate))
  const [remainingHours, setRemainingHours] = useState(secondsToHours(issue.remainingEstimate))
  const [sprintId, setSprintId] = useState(issue.sprintId || '')
  const [epicKey, setEpicKey] = useState(issue.epicKey || '')
  const [epics, setEpics] = useState<{ key: string; name: string }[]>([])
  const [statusId, setStatusId] = useState('') // 空=不改状态；否则为流转 id
  const [transitions, setTransitions] = useState<JiraTransition[]>([])
  const [sprints, setSprints] = useState<JiraSprint[]>([])
  const [saving, setSaving] = useState(false)

  useEffect(() => {
    let cancelled = false
    const boardId = Number(issue.sprintBoardId) || 16
    window.jiraApi.sprints(boardId)
      .then((list) => { if (!cancelled) setSprints(list) })
      .catch(() => { /* 拉不到看板时仍保留当前 Sprint 选项 */ })
    window.jiraApi.transitions(issue.key)
      .then((list) => { if (!cancelled) setTransitions(list) })
      .catch(() => { /* 拉不到流转时保留状态只读 */ })
    // 同项目下未完成的 Epic，作为关联下拉选项（避免全站几千条）
    const jql = `issuetype = Epic AND project = ${issue.projectKey} AND statusCategory != Done ORDER BY updated DESC`
    window.jiraApi.search({ jql, maxResults: 100, fields: 'summary,customfield_10105' })
      .then((res) => {
        if (cancelled) return
        setEpics((res.issues || []).map((i) => ({
          key: i.key,
          name: typeof i.fields.customfield_10105 === 'string' && i.fields.customfield_10105.trim()
            ? i.fields.customfield_10105 : (i.fields.summary || i.key)
        })))
      })
      .catch(() => { /* 拉不到 Epic 时仍保留当前关联项 */ })
    return () => { cancelled = true }
  }, [issue.sprintBoardId, issue.key, issue.projectKey])

  const sprintOptions = [...sprints]
  if (issue.sprintId && !sprintOptions.some((s) => String(s.id) === issue.sprintId)) {
    sprintOptions.unshift({ id: Number(issue.sprintId), name: issue.sprint || issue.sprintId, state: issue.sprintState || '' })
  }
  const epicOptions = [...epics]
  if (epicKey && !epicOptions.some((e) => e.key === epicKey)) {
    epicOptions.unshift({ key: epicKey, name: issue.epicName || epicKey })
  }
  const [error, setError] = useState<string | null>(null)

  const save = async () => {
    if (!summary.trim()) {
      setError('标题不能为空')
      return
    }
    setSaving(true)
    setError(null)
    // Jira 的 timeoriginalestimate/timeestimate 为只读，须通过 timetracking 复合字段写入，
    // 且值用时间字符串（如 16h / 1.5h），传秒数会被当成分钟；空字符串表示清空。
    const hoursText = (value: string) => {
      const trimmed = value.trim()
      if (!trimmed || !Number.isFinite(Number(trimmed))) return ''
      const n = Number(trimmed)
      return `${Number.isInteger(n) ? n : Math.round(n * 100) / 100}h`
    }
    try {
      await window.jiraApi.updateIssue(issue.key, {
        summary: summary.trim(),
        issuetype: { id: typeId },
        description,
        priority: { id: priorityId },
        assignee: assigneeName.trim() ? { name: assigneeName.trim() } : null,
        duedate: due || null,
        customfield_10111: points === '' ? null : Number(points),
        customfield_10109: sprintId ? Number(sprintId) : null,
        customfield_10110: epicKey || null,
        timetracking: {
          originalEstimate: hoursText(originalHours),
          remainingEstimate: hoursText(remainingHours)
        }
      })
      // 状态只能通过工作流流转修改，不能作为普通字段写入
      if (statusId) {
        await window.jiraApi.transition(issue.key, statusId)
      }
      onSaved()
    } catch (err) {
      setError(errorText(err))
    } finally {
      setSaving(false)
    }
  }

  return (
    <div className="modal-overlay" onMouseDown={(e) => { if (e.target === e.currentTarget) onClose() }}>
      <div className="modal">
        <div className="modal-head">
          <div className="modal-title">
            <span className="issue-key">{issue.key}</span>
            <h2>编辑明细</h2>
          </div>
          <button className="icon-btn" onClick={onClose} aria-label="关闭"><X size={17} /></button>
        </div>
        <div className="modal-body">
          {error && <div className="modal-error"><AlertTriangle size={14} />{error}</div>}
          <div className="modal-grid">
            <label className="field full"><span>标题</span><input value={summary} onChange={(e) => setSummary(e.target.value)} /></label>
            <label className="field">
              <span>状态</span>
              <select value={statusId} onChange={(e) => setStatusId(e.target.value)}>
                <option value="">{issue.status}（不修改）</option>
                {transitions.map((t) => (
                  <option value={t.id} key={t.id}>→ {t.to?.name || t.name}</option>
                ))}
              </select>
            </label>
            <label className="field">
              <span>类型</span>
              <select value={typeId} onChange={(e) => setTypeId(e.target.value)}>
                <option value="10100">任务</option>
                <option value="10001">故事</option>
                <option value="10102">故障</option>
              </select>
            </label>
            <label className="field">
              <span>Sprint</span>
              <select value={sprintId} onChange={(e) => setSprintId(e.target.value)}>
                <option value="">未排期</option>
                {sprintOptions.map((s) => (
                  <option value={s.id} key={s.id}>
                    {s.name}{s.state === 'active' ? '（进行中）' : s.state === 'future' ? '（未开始）' : ''}
                  </option>
                ))}
              </select>
            </label>
            <label className="field">
              <span>Epic</span>
              <select value={epicKey} onChange={(e) => setEpicKey(e.target.value)}>
                <option value="">无 Epic</option>
                {epicOptions.map((e) => (
                  <option value={e.key} key={e.key}>{e.key} · {e.name}</option>
                ))}
              </select>
            </label>
            <label className="field">
              <span>优先级</span>
              <select value={priorityId} onChange={(e) => setPriorityId(e.target.value)}>
                {priorities.map((p) => <option value={p.id} key={p.id}>{p.name}</option>)}
              </select>
            </label>
            <label className="field"><span>负责人（Jira 账号）</span><input value={assigneeName} onChange={(e) => setAssigneeName(e.target.value)} /></label>
            <label className="field"><span>到期日</span><input type="date" value={due} onChange={(e) => setDue(e.target.value)} /></label>
            <label className="field"><span>故事点</span><input type="number" min={0} value={points} onChange={(e) => setPoints(e.target.value)} /></label>
            <label className="field"><span>初始预估（小时）</span><input type="number" min={0} step="0.5" value={originalHours} onChange={(e) => setOriginalHours(e.target.value)} /></label>
            <label className="field"><span>剩余估计量（小时）</span><input type="number" min={0} step="0.5" value={remainingHours} onChange={(e) => setRemainingHours(e.target.value)} /></label>
            <label className="field full"><span>描述</span><textarea rows={5} value={description} onChange={(e) => setDescription(e.target.value)} /></label>
          </div>
        </div>
        <div className="modal-footer">
          <button className="btn ghost" onClick={() => void window.jiraApi.openExternal(issue.url)}><ExternalLink size={14} />在 Jira 中打开</button>
          <div className="modal-footer-right">
            <button className="btn secondary" onClick={onClose}>取消</button>
            <button className="btn primary" onClick={() => void save()} disabled={saving}>
              {saving ? <LoaderCircle size={15} className="spin" /> : <Save size={15} />} 保存修改
            </button>
          </div>
        </div>
      </div>
    </div>
  )
}

export default function App() {
  const [page, setPage] = useState<PageKey>('todo')
  const [config, setConfig] = useState<JiraConfig | null>(null)
  const [user, setUser] = useState<JiraUser | null>(null)
  const [data, setData] = useState<AppData>(EMPTY_DATA)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [lastSync, setLastSync] = useState<Date | null>(null)
  const [epicMode, setEpicMode] = useState<EpicMode>('mine')
  const [epicProgress, setEpicProgress] = useState<Record<string, { total: number; done: number }>>({})
  const [search, setSearch] = useState('')
  const [projectFilter, setProjectFilter] = useState('all')
  const [statusFilter, setStatusFilter] = useState('all')
  const [priorityFilter, setPriorityFilter] = useState('all')
  const [onlyThisWeek, setOnlyThisWeek] = useState(false)
  const [projectSearch, setProjectSearch] = useState('')
  const [toast, setToast] = useState<string | null>(null)
  const [draft, setDraft] = useState<JiraConfig | null>(null)
  const [testResult, setTestResult] = useState<{ ok: boolean; message: string } | null>(null)
  const [saving, setSaving] = useState(false)
  const [testing, setTesting] = useState(false)
  const [editing, setEditing] = useState<Issue | null>(null)
  const [priorities, setPriorities] = useState<JiraPriority[]>([])
  const [completingKey, setCompletingKey] = useState<string | null>(null)

  const loadData = useCallback(async (cfg: JiraConfig, mode: EpicMode) => {
    setLoading(true)
    setError(null)
    try {
      const epicJql = mode === 'mine' ? cfg.jql.epicMine : cfg.jql.epicAll
      const [todoRes, doneRes, epicRes, projectsRes, myRes] = await Promise.allSettled([
        window.jiraApi.search({ jql: cfg.jql.todo, maxResults: cfg.pageSize.todo, fields: ISSUE_FIELDS }),
        window.jiraApi.search({ jql: cfg.jql.done, maxResults: cfg.pageSize.done, fields: ISSUE_FIELDS }),
        window.jiraApi.search({ jql: epicJql, maxResults: cfg.pageSize.epic, fields: ISSUE_FIELDS }),
        window.jiraApi.projects(),
        window.jiraApi.search({ jql: cfg.jql.projectIssues, maxResults: 1000, fields: 'project,status' })
      ])

      const failures = [todoRes, doneRes, epicRes, projectsRes, myRes].filter((r) => r.status === 'rejected')
      if (failures.length === 5) {
        setError(`无法连接 Jira：${errorText((failures[0] as PromiseRejectedResult).reason)}`)
        return
      }

      const emptyResult: JiraSearchResult = { total: 0, issues: [] }
      const normalize = (raw: JiraSearchResult) => raw.issues.map((i) => normalizeIssue(i, cfg.baseUrl))
      const todo = normalize(settledValue(todoRes, emptyResult))
      const done = normalize(settledValue(doneRes, emptyResult))
      const epics = normalize(settledValue(epicRes, emptyResult))
      const projects = settledValue(projectsRes, [] as JiraProjectRaw[]).filter((p) => !p.archived)
      const projectIssues = normalize(settledValue(myRes, emptyResult))

      setData({
        todo, done, epics, projects, projectIssues,
        totals: {
          todo: settledValue(todoRes, emptyResult).total,
          done: settledValue(doneRes, emptyResult).total,
          epics: settledValue(epicRes, emptyResult).total
        }
      })
      setLastSync(new Date())

      if (epics.length > 0) {
        const keys = epics.slice(0, 60).map((e) => e.key)
        try {
          const children = await window.jiraApi.search({
            jql: `"Epic Link" in (${keys.join(',')})`,
            maxResults: 1000,
            fields: 'status,customfield_10110'
          })
          const counts: Record<string, { total: number; done: number }> = {}
          children.issues.forEach((issue) => {
            const key = issue.fields?.customfield_10110
            if (!key || !keys.includes(key)) return
            if (!counts[key]) counts[key] = { total: 0, done: 0 }
            counts[key].total += 1
            if (issue.fields?.status?.statusCategory?.key === 'done') counts[key].done += 1
          })
          setEpicProgress(counts)
        } catch {
          setEpicProgress({})
        }
      } else {
        setEpicProgress({})
      }
    } catch (err) {
      setError(errorText(err))
    } finally {
      setLoading(false)
    }
  }, [])

  useEffect(() => {
    let cancelled = false
    window.jiraApi.getConfig().then(async (cfg) => {
      if (cancelled) return
      setConfig(cfg)
      setDraft(cfg)
      await loadData(cfg, 'mine')
      if (cancelled) return
      try { setUser(await window.jiraApi.myself()) } catch { /* 用户头像失败不影响主流程 */ }
    }).catch((err) => {
      setError(errorText(err))
      setLoading(false)
    })
    window.jiraApi.priorities().then(setPriorities).catch(() => {
      setPriorities([
        { id: '1', name: 'Highest' }, { id: '2', name: 'High' }, { id: '3', name: 'Medium' },
        { id: '4', name: 'Low' }, { id: '5', name: 'Lowest' }
      ])
    })
    return () => { cancelled = true }
  }, [loadData])

  useEffect(() => {
    if (!config || config.refreshMinutes <= 0) return
    const timer = setInterval(() => { void loadData(config, epicMode) }, config.refreshMinutes * 60000)
    return () => clearInterval(timer)
  }, [config, epicMode, loadData])

  useEffect(() => {
    if (!toast) return
    const timer = setTimeout(() => setToast(null), 3200)
    return () => clearTimeout(timer)
  }, [toast])

  const handleRefresh = () => { if (config) void loadData(config, epicMode) }

  const handleEpicMode = (mode: EpicMode) => {
    setEpicMode(mode)
    if (config) void loadData(config, mode)
  }

  const handleOpen = (issue: Issue) => { void window.jiraApi.openExternal(issue.url) }

  const handleComplete = async (issue: Issue) => {
    if (!config) return
    setCompletingKey(issue.key)
    try {
      const result = await window.jiraApi.complete(issue.key)
      setToast(`${issue.key} 已完成（${result.statusName}），已同步 Jira`)
      await loadData(config, epicMode)
    } catch (err) {
      setToast(`完成失败：${errorText(err)}`)
    } finally {
      setCompletingKey(null)
    }
  }

  const handleIssueSaved = async () => {
    setEditing(null)
    setToast('明细已保存并同步 Jira')
    if (config) await loadData(config, epicMode)
  }

  const handleSave = async () => {
    if (!draft) return
    if (!/^https?:\/\/\S+/.test(draft.baseUrl) || !draft.token.trim()) {
      setToast('请填写有效的 Jira 地址和 Token')
      return
    }
    setSaving(true)
    try {
      const saved = await window.jiraApi.saveConfig(draft)
      setConfig(saved)
      setDraft(saved)
      setTestResult(null)
      setToast('配置已保存，正在刷新数据')
      await loadData(saved, epicMode)
    } catch (err) {
      setToast(`保存失败：${errorText(err)}`)
    } finally {
      setSaving(false)
    }
  }

  const handleTest = async () => {
    if (!draft) return
    setTesting(true)
    setTestResult(null)
    try {
      const me = await window.jiraApi.test(draft)
      setTestResult({ ok: true, message: `连接成功：${me.displayName}（${me.emailAddress}）` })
    } catch (err) {
      setTestResult({ ok: false, message: errorText(err) })
    } finally {
      setTesting(false)
    }
  }

  const statuses = useMemo(
    () => Array.from(new Set([...data.todo, ...data.done].map((i) => i.status))).sort(),
    [data]
  )

  // 当前活跃 Sprint：优先取待办里 state=ACTIVE 的，回退到已完成页命中的 openSprints
  const currentSprint = useMemo(() => {
    const active = data.todo.find((i) => i.sprint && i.sprintState?.toUpperCase() === 'ACTIVE')
    return active?.sprint || data.done[0]?.sprint || null
  }, [data.todo, data.done])

  const [filteredTodo, filteredDone, filteredEpics] = useMemo(() => {
    const match = (issue: Issue) => {
      if (projectFilter !== 'all' && issue.projectKey !== projectFilter) return false
      if (statusFilter !== 'all' && issue.status !== statusFilter) return false
      if (priorityFilter !== 'all' && priorityTone(issue.priority, issue.priorityId) !== priorityFilter) return false
      if (!search.trim()) return true
      const q = search.trim().toLowerCase()
      return [issue.key, issue.summary, issue.assignee, issue.epicName || '', issue.projectName]
        .some((v) => v.toLowerCase().includes(q))
    }
    const sortBySprint = (a: Issue, b: Issue) => {
      // 未排期排最后；同 Sprint 内按 sprintId 数值升序（越早的 Sprint 越靠前）
      if (!a.sprint && !b.sprint) return 0
      if (!a.sprint) return 1
      if (!b.sprint) return -1
      const ai = Number(a.sprintId) || 0
      const bi = Number(b.sprintId) || 0
      return ai - bi || String(a.sprint).localeCompare(String(b.sprint))
    }
    const todo = data.todo.filter(match).filter((i) => !onlyThisWeek || !currentSprint || i.sprint === currentSprint)
    return [todo.sort(sortBySprint), data.done.filter(match), data.epics.filter(match)]
  }, [data, search, projectFilter, statusFilter, priorityFilter, onlyThisWeek, currentSprint])

  const projectSummary = useMemo(() => {
    const map = new Map<string, { open: number; done: number }>()
    data.projectIssues.forEach((issue) => {
      const current = map.get(issue.projectKey) || { open: 0, done: 0 }
      if (issue.statusCategory === 'done') current.done += 1
      else current.open += 1
      map.set(issue.projectKey, current)
    })
    return map
  }, [data.projectIssues])

  const todoEpicProjects = useMemo(() => {
    const keys = new Set<string>()
    data.todo.forEach((i) => {
      if (i.epicKey) keys.add(i.epicKey.split('-')[0])
    })
    return keys
  }, [data.todo])

  const filteredProjects = useMemo(() => {
    const q = projectSearch.trim().toLowerCase()
    return data.projects
      .filter((p) => todoEpicProjects.has(p.key))
      .filter((p) => !q || p.key.toLowerCase().includes(q) || p.name.toLowerCase().includes(q))
      .sort((a, b) => (projectSummary.get(b.key)?.open || 0) - (projectSummary.get(a.key)?.open || 0))
  }, [data.projects, projectSearch, projectSummary, todoEpicProjects])

  // 工时（小时）：Jira 以秒存储，按初始预估合计
  const hoursOf = useCallback((issues: Issue[]) =>
    Math.round(issues.reduce((sum, i) => sum + (i.originalEstimate || 0), 0) / 3600 * 10) / 10, [])

  const weekStats = useMemo(() => {
    // 当前 Sprint 的待办（未完成）与已完成
    const weekOpen = currentSprint ? data.todo.filter((i) => i.sprint === currentSprint) : []
    const weekDone = data.done.filter((i) => !currentSprint || i.sprint === currentSprint)
    // 下周 Sprint：待办里 FUTURE 状态、sprintId 大于当前的最近一个
    const currentId = Number(data.todo.find((i) => i.sprint === currentSprint)?.sprintId) || 0
    const sprints = new Map<string, number>()
    data.todo.forEach((i) => {
      if (i.sprint && Number(i.sprintId) > currentId) sprints.set(i.sprint, Number(i.sprintId))
    })
    const nextSprint = Array.from(sprints.entries()).sort((a, b) => a[1] - b[1])[0]?.[0] || null
    const nextIssues = nextSprint ? data.todo.filter((i) => i.sprint === nextSprint) : []
    return {
      weekHours: hoursOf([...weekOpen, ...weekDone]),
      weekDone: weekDone.length,
      weekOpen: weekOpen.length,
      doneHours: hoursOf(weekDone),
      openHours: hoursOf(weekOpen),
      nextHours: hoursOf(nextIssues),
      nextSprint
    }
  }, [data.todo, data.done, currentSprint, hoursOf])

  const todoStats: StatItem[] = [
    { label: '本周工时', value: `${weekStats.weekHours}h`, hint: `${currentSprint || '本周'} 预估合计`, icon: Clock3, tone: 'blue' },
    { label: '本周已完成', value: `${weekStats.doneHours}h`, hint: `${weekStats.weekDone} 个任务`, icon: CircleCheck, tone: 'green' },
    { label: '待完成', value: `${weekStats.openHours}h`, hint: `${weekStats.weekOpen} 个任务`, icon: ListTodo, tone: 'amber' },
    { label: '下周工时', value: `${weekStats.nextHours}h`, hint: `${weekStats.nextSprint || '下周'} 预估`, icon: CalendarClock, tone: 'purple' }
  ]

  const doneStats: StatItem[] = [
    { label: '本周完成', value: data.totals.done, hint: `${data.done[0]?.sprint || '当前'} Sprint`, icon: CircleCheck, tone: 'green' },
    { label: '涉及项目', value: new Set(data.done.map((i) => i.projectKey)).size, hint: '本周完成的项目数', icon: FolderOpen, tone: 'amber' },
    { label: '故事点', value: data.done.reduce((s, i) => s + (i.points || 0), 0), hint: '本周完成合计', icon: Target, tone: 'purple' },
    { label: '高优先级', value: data.done.filter((i) => ['critical', 'high'].includes(priorityTone(i.priority, i.priorityId))).length, hint: '最高 / 高优先级', icon: Flame, tone: 'red' }
  ]

  const epicChildren = Object.values(epicProgress)
  const epicStats: StatItem[] = [
    { label: epicMode === 'mine' ? '我负责的 Epic' : '活跃 Epic', value: data.totals.epics, hint: epicMode === 'mine' ? '当前分派给我' : '全部未完成', icon: Layers3, tone: 'purple' },
    { label: '进行中', value: data.epics.filter((e) => e.statusCategory !== 'done').length, hint: '尚未完成', icon: Target, tone: 'blue' },
    { label: '关联子任务', value: epicChildren.reduce((sum, p) => sum + p.total, 0), hint: '已加载 Epic 的统计', icon: ListTodo, tone: 'amber' },
    { label: '平均完成率', value: epicChildren.length ? `${Math.round(epicChildren.reduce((sum, p) => sum + (p.total ? p.done / p.total : 0), 0) / epicChildren.length * 100)}%` : '-', hint: '按关联子任务计算', icon: CheckCircle2, tone: 'green' }
  ]

  const active = NAV_ITEMS.find((item) => item.key === page) || NAV_ITEMS[0]

  const toolbar = (
    <Toolbar
      search={search} onSearch={setSearch}
      projectFilter={projectFilter} onProject={setProjectFilter}
      projects={data.projects}
      statusFilter={statusFilter} onStatus={setStatusFilter}
      statuses={statuses}
      priorityFilter={priorityFilter} onPriority={setPriorityFilter}
    />
  )

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-mark">任</div>
          <div className="brand-text"><strong>我的任务</strong><span>Jira 桌面工作台</span></div>
        </div>
        <nav className="nav">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon
            return (
              <button key={item.key} className={`nav-item ${page === item.key ? 'active' : ''}`} onClick={() => setPage(item.key)}>
                <Icon size={18} strokeWidth={2} />
                <span>{item.label}</span>
                {page === item.key && <i className="nav-indicator" />}
              </button>
            )
          })}
        </nav>
        <div className="sidebar-foot">
          <div className="avatar">{(user?.displayName || '我').slice(-2)}</div>
          <div className="user-info"><strong>{user?.displayName || 'Jira 用户'}</strong><span>{user?.emailAddress || config?.baseUrl || ''}</span></div>
          <span className={`conn-dot ${error ? 'offline' : ''}`} title={error ? '连接异常' : '已连接'} />
        </div>
      </aside>

      <main className="main">
        <header className="topbar">
          <div><h1>{active.label}</h1><p>{active.desc}</p></div>
          <div className="topbar-actions">
            <span className="sync-time">上次同步：{lastSync ? formatDate(lastSync.toISOString()) : '--'}</span>
            <button className="btn secondary" onClick={handleRefresh} disabled={loading}>
              {loading ? <LoaderCircle size={15} className="spin" /> : <RefreshCw size={15} />} 刷新
            </button>
          </div>
        </header>

        <div className="content">
          {error && (
            <div className="error-banner">
              <AlertTriangle size={17} />
              <span>{error}</span>
              <button onClick={handleRefresh}>重试</button>
            </div>
          )}

          {page === 'todo' && (
            <>
              <StatsRow items={todoStats} />
              <WeekToggle checked={onlyThisWeek} onChange={setOnlyThisWeek} sprint={currentSprint} />
              {loading && !data.todo.length ? <div className="loading-state"><LoaderCircle size={22} className="spin" /> 正在加载 Jira 数据…</div> : (
                <IssueTable
                  issues={filteredTodo}
                  variant="todo"
                  onOpen={setEditing}
                  onComplete={(issue) => void handleComplete(issue)}
                  completingKey={completingKey}
                />
              )}
            </>
          )}

          {page === 'done' && (
            <>
              <StatsRow items={doneStats} />
              {toolbar}
              {loading && !data.done.length ? <div className="loading-state"><LoaderCircle size={22} className="spin" /> 正在加载 Jira 数据…</div> : (
                <IssueTable issues={filteredDone} variant="done" onOpen={setEditing} />
              )}
            </>
          )}

          {page === 'epics' && (
            <>
              <StatsRow items={epicStats} />
              <div className="toolbar epic-toolbar">
                <div className="segmented">
                  <button className={epicMode === 'mine' ? 'active' : ''} onClick={() => handleEpicMode('mine')}>我负责的</button>
                  <button className={epicMode === 'all' ? 'active' : ''} onClick={() => handleEpicMode('all')}>全部活跃</button>
                </div>
                <div className="search-box">
                  <Search size={16} />
                  <input value={search} onChange={(e) => setSearch(e.target.value)} placeholder="搜索 Epic 名称、编号或负责人" />
                </div>
                <select value={projectFilter} onChange={(e) => setProjectFilter(e.target.value)} aria-label="项目筛选">
                  <option value="all">全部项目</option>
                  {data.projects.map((p) => <option value={p.key} key={p.key}>{p.name}</option>)}
                </select>
                <button className="btn ghost" onClick={() => { setSearch(''); setProjectFilter('all') }}><RotateCcw size={14} /> 重置</button>
              </div>
              {loading && !data.epics.length ? <div className="loading-state"><LoaderCircle size={22} className="spin" /> 正在加载 Jira 数据…</div> : (
                <EpicTable epics={filteredEpics} progress={epicProgress} onOpen={handleOpen} />
              )}
            </>
          )}

          {page === 'projects' && (
            <>
              <StatsRow items={[
                { label: '待办关联项目', value: filteredProjects.length, hint: '待办 Epic 所在项目', icon: FolderKanban, tone: 'blue' },
                { label: '有待办的项目', value: filteredProjects.filter((p) => (projectSummary.get(p.key)?.open || 0) > 0).length, hint: '我有未完成任务', icon: Target, tone: 'purple' },
                { label: '我的待办', value: filteredProjects.reduce((s, p) => s + (projectSummary.get(p.key)?.open || 0), 0), hint: '这些项目合计', icon: ListTodo, tone: 'amber' },
                { label: '我的已完成', value: filteredProjects.reduce((s, p) => s + (projectSummary.get(p.key)?.done || 0), 0), hint: '这些项目合计', icon: CircleCheck, tone: 'green' }
              ]} />
              <div className="toolbar">
                <div className="search-box">
                  <Search size={16} />
                  <input value={projectSearch} onChange={(e) => setProjectSearch(e.target.value)} placeholder="搜索项目名称或 Key" />
                </div>
              </div>
              {loading && !data.projects.length ? <div className="loading-state"><LoaderCircle size={22} className="spin" /> 正在加载 Jira 数据…</div> : (
                <ProjectGrid
                  projects={filteredProjects}
                  summary={projectSummary}
                  onOpenProject={(key) => { setProjectFilter(key); setPage('todo') }}
                />
              )}
            </>
          )}

          {page === 'settings' && draft && (
            <SettingsPage
              draft={draft}
              onChange={setDraft}
              onSave={() => void handleSave()}
              onResetJql={() => setDraft({ ...draft, jql: { ...DEFAULT_CONFIG.jql } })}
              onTest={() => void handleTest()}
              testResult={testResult}
              saving={saving}
              testing={testing}
            />
          )}
        </div>
      </main>

      {editing && (
        <IssueEditModal
          issue={editing}
          priorities={priorities}
          onClose={() => setEditing(null)}
          onSaved={() => void handleIssueSaved()}
        />
      )}

      {toast && <div className="toast"><CheckCircle2 size={16} />{toast}</div>}
    </div>
  )
}

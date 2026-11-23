import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import {
  AlertTriangle, CalendarClock, Check, CheckCircle2, ChevronDown, ChevronRight, CircleCheck, Clock3,
  Eye, EyeOff, Flame, FolderKanban, FolderOpen, Layers3, ListTodo, LoaderCircle,
  Plus, PlugZap, RefreshCw, RotateCcw, Save, Search, Settings, ShieldCheck, Target,
  ExternalLink, X, type LucideIcon
} from 'lucide-react'
import type { JiraConfig, JiraProjectRaw, JiraSearchResult, JiraSprint, JiraTransition, JiraUser } from '../shared/types'
import { DEFAULT_CONFIG, JQL } from '../shared/defaults'
import {
  ISSUE_FIELDS, formatDate, normalizeIssue, priorityTone,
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

const BOARD_ID = 16

// "本周"按 Sprint 起止日期判定，避免 Jira 未及时关闭上一周期时一直停在旧 Sprint
function sprintForToday(sprints: JiraSprint[]): JiraSprint | undefined {
  const now = Date.now()
  const byDate = sprints.find((s) => {
    const start = s.startDate ? new Date(s.startDate).getTime() : NaN
    const end = s.endDate ? new Date(s.endDate).getTime() : NaN
    return Number.isFinite(start) && Number.isFinite(end) && now >= start && now < end
  })
  return byDate || sprints.find((s) => s.state?.toLowerCase() === 'active')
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
              <th style={{ width: 88 }}>操作</th>
              <th style={{ width: '34%' }}>标题</th>
              <th style={{ width: 92 }}>类型</th>
              <th style={{ width: 142 }}>Sprint</th>
              <th style={{ width: 108 }}>状态</th>
              <th style={{ width: 150 }}>项目</th>
              <th style={{ width: 104 }}>初始预估</th>
            </tr>
          </thead>
          <tbody>
            {issues.map((issue) => {
              return (
                <tr key={issue.key} className={issue.epicKey ? '' : 'unlinked'} onClick={() => onOpen(issue)}>
                  <td>
                    <div className="row-actions">
                      <button
                        className="icon-btn done"
                        title="标记完成并同步 Jira"
                        disabled={completingKey === issue.key}
                        onClick={(e) => { e.stopPropagation(); onComplete?.(issue) }}
                      >
                        {completingKey === issue.key ? <LoaderCircle size={16} className="spin" /> : <Check size={18} />}
                      </button>
                    </div>
                  </td>
                  <td>
                    <div className="issue-title">{issue.summary}</div>
                    <div className="issue-meta">
                      <span className="todo-key">{issue.key}</span>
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
      <table className="issue-table todo-table">
        <thead>
          <tr>
            <th style={{ width: '34%' }}>标题</th>
            <th style={{ width: 92 }}>类型</th>
            <th style={{ width: 142 }}>Sprint</th>
            <th style={{ width: 108 }}>状态</th>
            <th style={{ width: 150 }}>项目</th>
            <th style={{ width: 104 }}>初始预估</th>
          </tr>
        </thead>
        <tbody>
          {issues.map((issue) => (
            <tr
              key={issue.key}
              onClick={() => onOpen(issue)}
              title={issue.resolved ? `完成时间：${formatDate(issue.resolved, false)}` : undefined}
            >
              <td>
                <div className="issue-title">{issue.summary}</div>
                <div className="issue-meta">
                  <span className="todo-key">{issue.key}</span>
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
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

function EpicTable({
  epics, progress, onOpen, onAddTask
}: {
  epics: Issue[]
  progress: Record<string, { total: number; done: number }>
  onOpen: (issue: Issue) => void
  onAddTask: (epic: Issue) => void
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
            <th style={{ width: 74 }}>操作</th>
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
                <td>
                  <div className="row-actions">
                    <button
                      className="icon-btn add-task"
                      title="新增 Task（预填此 Epic）"
                      onClick={(e) => { e.stopPropagation(); onAddTask(epic) }}
                    >
                      <Plus size={16} />
                    </button>
                    <ExternalLink size={14} className="row-link" />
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
  const setDefaultReporter = (user: JiraUser) =>
    onChange({ ...draft, defaultReporter: { name: user.name, displayName: user.displayName, emailAddress: user.emailAddress || '' } })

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
          <label className="field" style={{ marginTop: 12 }}>
            <span>默认报告人 <small>新增待办时自动填入，可搜索</small></span>
            <UserSelect
              value={draft.defaultReporter?.name || ''}
              defaultLabel={draft.defaultReporter?.displayName || draft.defaultReporter?.name}
              onChange={setDefaultReporter}
              placeholder="搜索 Jira 用户"
            />
          </label>
          <div className="panel-note"><ShieldCheck size={15} /> Token 与配置只保存在本机用户目录，不会上传到任何服务；查询条件（JQL）已固化在代码中，需改源码并重新构建后生效。</div>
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
  onClose: () => void
  onSaved: () => void
}

function IssueEditModal({ issue, onClose, onSaved }: IssueEditModalProps) {
  const isEpic = issue.typeId === '10000' || issue.type.toLowerCase().includes('epic')
  const [summary, setSummary] = useState(issue.summary)
  const [typeId, setTypeId] = useState(issue.typeId || '10100')
  const [epicName, setEpicName] = useState(issue.epicName || '')
  const [assignee, setAssignee] = useState<JiraUser>({
    name: issue.assigneeName, displayName: issue.assignee || issue.assigneeName, emailAddress: ''
  })
  const [reporter, setReporter] = useState<JiraUser>({
    name: issue.reporterName, displayName: issue.reporter || issue.reporterName, emailAddress: ''
  })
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
      const fields: Record<string, unknown> = {
        summary: summary.trim(),
        assignee: assignee.name ? { name: assignee.name } : null,
        reporter: reporter.name ? { name: reporter.name } : null
      }
      if (isEpic) {
        // Epic 没有 Sprint / Epic Link / 工时 / 故事点，只改通用字段 + Epic 名称
        fields.customfield_10105 = epicName.trim() || summary.trim()
      } else {
        fields.issuetype = { id: typeId }
        fields.customfield_10109 = sprintId ? Number(sprintId) : null
        fields.customfield_10110 = epicKey || null
        fields.timetracking = {
          originalEstimate: hoursText(originalHours),
          remainingEstimate: hoursText(remainingHours)
        }
      }
      await window.jiraApi.updateIssue(issue.key, fields)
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
            <label className="field full"><span>标题</span><input className="title-input" value={summary} onChange={(e) => setSummary(e.target.value)} /></label>
            <label className="field">
              <span>项目</span>
              <div className="readonly">{issue.projectKey} · {issue.projectName}</div>
            </label>
            <label className="field">
              <span>状态</span>
              <select value={statusId} onChange={(e) => setStatusId(e.target.value)}>
                <option value="">{issue.status}（不修改）</option>
                {transitions.map((t) => (
                  <option value={t.id} key={t.id}>→ {t.to?.name || t.name}</option>
                ))}
              </select>
            </label>
            <label className="field full">
              <span>{isEpic ? 'Epic 名称' : 'Epic'}</span>
              {isEpic ? (
                <input value={epicName} onChange={(e) => setEpicName(e.target.value)} />
              ) : (
                <select value={epicKey} onChange={(e) => setEpicKey(e.target.value)}>
                  <option value="">无 Epic</option>
                  {epicOptions.map((e) => (
                    <option value={e.key} key={e.key}>{e.key} · {e.name}</option>
                  ))}
                </select>
              )}
            </label>
            {!isEpic && <>
              <label className="field"><span>初始预估（小时）</span><input type="number" min={0} step="0.5" value={originalHours} onChange={(e) => setOriginalHours(e.target.value)} /></label>
              <label className="field"><span>剩余估计量（小时）</span><input type="number" min={0} step="0.5" value={remainingHours} onChange={(e) => setRemainingHours(e.target.value)} /></label>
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
            </>}
            <label className="field"><span>经办人</span>
              <UserSelect
                value={assignee.name}
                defaultLabel={assignee.displayName || assignee.name}
                onChange={setAssignee}
                placeholder="搜索经办人"
              />
            </label>
            <label className="field"><span>报告人</span>
              <UserSelect
                value={reporter.name}
                defaultLabel={reporter.displayName || reporter.name}
                onChange={setReporter}
                placeholder="搜索报告人"
              />
            </label>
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

interface SearchOption { value: string; label: string }

// 可搜索下拉：输入即过滤，点击选项选中；value 为 '' 时显示 placeholder
function SearchableSelect({ value, options, onChange, placeholder, disabled }: {
  value: string
  options: SearchOption[]
  onChange: (value: string) => void
  placeholder?: string
  disabled?: boolean
}) {
  const [open, setOpen] = useState(false)
  const [query, setQuery] = useState('')
  const rootRef = useRef<HTMLDivElement>(null)
  const selected = options.find((o) => o.value === value)
  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase()
    return q ? options.filter((o) => o.label.toLowerCase().includes(q) || o.value.toLowerCase().includes(q)) : options
  }, [options, query])

  useEffect(() => {
    if (!open) return
    const onDown = (e: MouseEvent) => {
      if (rootRef.current && !rootRef.current.contains(e.target as Node)) setOpen(false)
    }
    document.addEventListener('mousedown', onDown)
    return () => document.removeEventListener('mousedown', onDown)
  }, [open])

  return (
    <div className={`combo${disabled ? ' disabled' : ''}`} ref={rootRef}>
      <input
        value={open ? query : (selected?.label || '')}
        placeholder={placeholder || '请选择'}
        disabled={disabled}
        onFocus={() => { setQuery(''); setOpen(true) }}
        onChange={(e) => { setQuery(e.target.value); if (!open) setOpen(true) }}
        onKeyDown={(e) => {
          if (e.key === 'Escape') setOpen(false)
          if (e.key === 'Enter' && filtered.length) { onChange(filtered[0].value); setOpen(false); setQuery('') }
        }}
      />
      <span className="combo-caret"><ChevronDown size={14} /></span>
      {open && (
        <div className="combo-menu">
          {filtered.length === 0 && <div className="combo-empty">无匹配项</div>}
          {filtered.map((o) => (
            <div
              key={o.value}
              className={`combo-option${o.value === value ? ' active' : ''}`}
              onMouseDown={(e) => { e.preventDefault(); onChange(o.value); setOpen(false); setQuery('') }}
            >{o.label}</div>
          ))}
        </div>
      )}
    </div>
  )
}

// 用户搜索下拉：输入关键词远程搜索 Jira 用户，value 为账号(name)，显示 displayName
function UserSelect({ value, defaultLabel, onChange, placeholder }: {
  value: string
  defaultLabel?: string
  onChange: (user: JiraUser) => void
  placeholder?: string
}) {
  const [open, setOpen] = useState(false)
  const [query, setQuery] = useState('')
  const [users, setUsers] = useState<JiraUser[]>([])
  const [loading, setLoading] = useState(false)
  const rootRef = useRef<HTMLDivElement>(null)
  const [label, setLabel] = useState(defaultLabel || '')

  useEffect(() => { setLabel(defaultLabel || '') }, [defaultLabel])

  useEffect(() => {
    if (!open) return
    const onDown = (e: MouseEvent) => {
      if (rootRef.current && !rootRef.current.contains(e.target as Node)) setOpen(false)
    }
    document.addEventListener('mousedown', onDown)
    return () => document.removeEventListener('mousedown', onDown)
  }, [open])

  useEffect(() => {
    const q = query.trim()
    if (!q) { setUsers([]); setLoading(false); return }
    let cancelled = false
    setLoading(true)
    const timer = setTimeout(() => {
      window.jiraApi.users(q).then((list) => {
        if (!cancelled) { setUsers(list); setLoading(false) }
      }).catch(() => { if (!cancelled) { setUsers([]); setLoading(false) } })
    }, 250)
    return () => { cancelled = true; clearTimeout(timer) }
  }, [query])

  const pick = (u: JiraUser) => { setLabel(u.displayName || u.name); onChange(u); setOpen(false); setQuery(''); setUsers([]) }

  return (
    <div className="combo" ref={rootRef}>
      <input
        value={open ? query : label}
        placeholder={placeholder || '输入姓名搜索'}
        onFocus={() => { setQuery(''); setOpen(true) }}
        onChange={(e) => { setQuery(e.target.value); if (!open) setOpen(true) }}
        onKeyDown={(e) => {
          if (e.key === 'Escape') setOpen(false)
          if (e.key === 'Enter' && users.length) { e.preventDefault(); pick(users[0]) }
        }}
      />
      <span className="combo-caret"><ChevronDown size={14} /></span>
      {open && (
        <div className="combo-menu">
          {query.trim() === '' && <div className="combo-empty">输入姓名或账号搜索</div>}
          {query.trim() !== '' && loading && <div className="combo-empty">搜索中…</div>}
          {query.trim() !== '' && !loading && users.length === 0 && <div className="combo-empty">无匹配用户</div>}
          {users.map((u) => (
            <div
              key={u.name}
              className={`combo-option${u.name === value ? ' active' : ''}`}
              onMouseDown={(e) => { e.preventDefault(); pick(u) }}
            >{u.displayName} <small style={{ color: '#98a2b3' }}>({u.name})</small></div>
          ))}
        </div>
      )}
    </div>
  )
}

interface CreateIssueModalProps {
  projects: JiraProjectRaw[]
  currentUser: JiraUser | null
  defaultReporter?: JiraUser
  preferredProjectKeys?: string[]
  presetEpic?: { key: string; name: string; projectKey: string }
  onClose: () => void
  onCreated: (key: string) => void
}

function CreateIssueModal({ projects, currentUser, defaultReporter, preferredProjectKeys = [], presetEpic, onClose, onCreated }: CreateIssueModalProps) {
  const orderedProjects = useMemo(() => {
    const pref = new Set(preferredProjectKeys)
    return [...projects].sort((a, b) => Number(pref.has(b.key)) - Number(pref.has(a.key)))
  }, [projects, preferredProjectKeys])
  const [projectKey, setProjectKey] = useState(presetEpic?.projectKey || orderedProjects[0]?.key || '')
  const [typeId, setTypeId] = useState('10100')
  const [summary, setSummary] = useState(presetEpic?.name || '')
  const [epicKey, setEpicKey] = useState(presetEpic?.key || '')
  const [sprintId, setSprintId] = useState('')
  const [assignee, setAssignee] = useState<JiraUser | null>(currentUser)
  // 报告人默认取配置里的 defaultReporter
  const [reporter, setReporter] = useState<JiraUser>(
    defaultReporter || { name: '', displayName: '', emailAddress: '' }
  )
  const [originalHours, setOriginalHours] = useState('')
  const [remainingHours, setRemainingHours] = useState('')
  const [epics, setEpics] = useState<{ key: string; name: string }[]>(
    presetEpic ? [{ key: presetEpic.key, name: presetEpic.name }] : []
  )
  const [sprints, setSprints] = useState<JiraSprint[]>([])
  const [saving, setSaving] = useState(false)
  const [error, setError] = useState<string | null>(null)

  // 项目变化时加载该项目的未完成 Epic 与活跃 Sprint
  // 从 Epic 行跳转过来时，首次挂载保留预选 Epic，不清空
  const presetProjectRef = useRef(presetEpic?.projectKey || '')
  useEffect(() => {
    let cancelled = false
    // 用户手动切换项目时清空 Epic 重选（首次挂载 projectKey 与 preset 相同，不清）
    if (projectKey !== presetProjectRef.current) {
      setEpicKey('')
      presetProjectRef.current = projectKey
    }
    setSprintId('')
    if (!projectKey) return
    window.jiraApi.search({
      jql: `issuetype = Epic AND project = ${projectKey} AND statusCategory != Done ORDER BY updated DESC`,
      maxResults: 100,
      fields: 'summary,customfield_10105'
    }).then((res) => {
      if (!cancelled) {
        const loaded = (res.issues || []).map((i) => ({
          key: i.key,
          name: typeof i.fields.customfield_10105 === 'string' && i.fields.customfield_10105.trim()
            ? i.fields.customfield_10105 : (i.fields.summary || i.key)
        }))
        // 预选 Epic 合并进列表，保证下拉能显示 label
        if (presetEpic && projectKey === presetEpic.projectKey && !loaded.some((e) => e.key === presetEpic.key)) {
          loaded.unshift({ key: presetEpic.key, name: presetEpic.name })
        }
        setEpics(loaded)
      }
    }).catch(() => { /* 拉不到 Epic 时保留空列表 */ })
    // Sprint 用当前活跃看板（默认 16），flt 与项目强相关时可调整
    window.jiraApi.sprints(BOARD_ID).then((list) => {
      if (!cancelled) {
        setSprints(list)
        const current = sprintForToday(list)
        if (current) setSprintId(String(current.id))
      }
    }).catch(() => { /* 拉不到 Sprint 时保留空列表 */ })
    return () => { cancelled = true }
  }, [projectKey])

  const hoursText = (value: string) => {
    const trimmed = value.trim()
    if (!trimmed || !Number.isFinite(Number(trimmed))) return ''
    const n = Number(trimmed)
    return `${Number.isInteger(n) ? n : Math.round(n * 100) / 100}h`
  }

  const create = async () => {
    if (!summary.trim()) { setError('标题不能为空'); return }
    if (!projectKey) { setError('请选择项目'); return }
    if (!epicKey) { setError('请选择 Epic（该 Jira 创建任务时 Epic 为必填）'); return }
    setSaving(true)
    setError(null)
    const fields: Record<string, unknown> = {
      project: { key: projectKey },
      issuetype: { id: typeId },
      summary: summary.trim(),
      reporter: reporter.name ? { name: reporter.name } : undefined,
      customfield_10110: epicKey,
      assignee: assignee?.name ? { name: assignee.name } : undefined
    }
    if (sprintId) fields.customfield_10109 = Number(sprintId)
    const tt = { originalEstimate: hoursText(originalHours), remainingEstimate: hoursText(remainingHours) }
    if (tt.originalEstimate || tt.remainingEstimate) fields.timetracking = tt
    try {
      const created = await window.jiraApi.createIssue(fields)
      onCreated(created.key)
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
          <div className="modal-title"><h2>新增待办</h2></div>
          <button className="icon-btn" onClick={onClose} aria-label="关闭"><X size={17} /></button>
        </div>
        <div className="modal-body">
          {error && <div className="modal-error"><AlertTriangle size={14} />{error}</div>}
          <div className="modal-grid">
            <label className="field full"><span>标题</span><input className="title-input" value={summary} onChange={(e) => setSummary(e.target.value)} placeholder="简要描述要做什么" /></label>
            <label className="field">
              <span>项目</span>
              <SearchableSelect
                value={projectKey}
                options={orderedProjects.map((p) => ({ value: p.key, label: `${p.key} · ${p.name}` }))}
                onChange={setProjectKey}
                placeholder="搜索项目"
              />
            </label>
            <label className="field full">
              <span>Epic（必填）</span>
              <SearchableSelect
                value={epicKey}
                options={epics.map((e) => ({ value: e.key, label: `${e.key} · ${e.name}` }))}
                onChange={setEpicKey}
                placeholder="搜索 Epic"
              />
            </label>
            <label className="field"><span>初始预估（小时）</span><input type="number" min={0} step="0.5" value={originalHours} onChange={(e) => setOriginalHours(e.target.value)} /></label>
            <label className="field"><span>剩余估计量（小时）</span><input type="number" min={0} step="0.5" value={remainingHours} onChange={(e) => setRemainingHours(e.target.value)} /></label>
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
                <option value="">不排期</option>
                {sprints.map((s) => <option value={s.id} key={s.id}>{s.name}{s.state === 'active' ? '（进行中）' : ''}</option>)}
              </select>
            </label>
            <label className="field"><span>经办人</span>
              <UserSelect
                value={assignee?.name || ''}
                defaultLabel={assignee?.displayName || assignee?.name}
                onChange={setAssignee}
                placeholder="搜索经办人"
              />
            </label>
            <label className="field"><span>报告人</span>
              <UserSelect
                value={reporter.name}
                defaultLabel={reporter.displayName || reporter.name}
                onChange={setReporter}
                placeholder="搜索报告人"
              />
            </label>
          </div>
        </div>
        <div className="modal-footer">
          <div className="modal-footer-right">
            <button className="btn secondary" onClick={onClose}>取消</button>
            <button className="btn primary" onClick={() => void create()} disabled={saving}>
              {saving ? <LoaderCircle size={15} className="spin" /> : <Plus size={15} />} 创建到 Jira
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
  const [boardSprints, setBoardSprints] = useState<JiraSprint[]>([])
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
  const [creating, setCreating] = useState(false)
  const [createPreset, setCreatePreset] = useState<{ key: string; name: string; projectKey: string } | null>(null)
  const [completingKey, setCompletingKey] = useState<string | null>(null)

  const loadData = useCallback(async (cfg: JiraConfig, mode: EpicMode) => {
    setLoading(true)
    setError(null)
    try {
      const emptyResult: JiraSearchResult = { total: 0, issues: [] }
      const normalize = (raw: JiraSearchResult) => raw.issues.map((i) => normalizeIssue(i, cfg.baseUrl))

      // 先取待办等基础数据（Epic 在 mine 模式依赖待办关联，故放第二步）
      const [todoRes, doneRes, projectsRes, myRes, sprintsRes] = await Promise.allSettled([
        window.jiraApi.search({ jql: JQL.todo, maxResults: cfg.pageSize.todo, fields: ISSUE_FIELDS }),
        window.jiraApi.search({ jql: JQL.done, maxResults: cfg.pageSize.done, fields: ISSUE_FIELDS }),
        window.jiraApi.projects(),
        window.jiraApi.search({ jql: JQL.projectIssues, maxResults: 1000, fields: 'project,status' }),
        window.jiraApi.sprints(BOARD_ID)
      ])

      const basics = [todoRes, doneRes, projectsRes, myRes, sprintsRes]
      if (basics.every((r) => r.status === 'rejected')) {
        setError(`无法连接 Jira：${errorText((basics[0] as PromiseRejectedResult).reason)}`)
        return
      }

      const todoRaw = settledValue(todoRes, emptyResult)
      const todo = normalize(todoRaw)
      const done = normalize(settledValue(doneRes, emptyResult))
      const projects = settledValue(projectsRes, [] as JiraProjectRaw[]).filter((p) => !p.archived)
      const projectIssues = normalize(settledValue(myRes, emptyResult))
      const sprints = settledValue(sprintsRes, [] as JiraSprint[])
      setBoardSprints(sprints)

      // Epic：mine 模式 = 我经办的 Epic OR 我的待办所关联的 Epic；all 模式 = 全部未完成
      let epicRaw: JiraSearchResult = emptyResult
      try {
        if (mode === 'mine') {
          const keys = [...new Set(todo.map((i) => i.epicKey).filter(Boolean))] as string[]
          const linked = keys.length ? ` OR key IN (${keys.join(',')})` : ''
          epicRaw = await window.jiraApi.search({
            jql: `issuetype = Epic AND statusCategory != Done AND (assignee = currentUser()${linked}) ORDER BY updated DESC`,
            maxResults: cfg.pageSize.epic,
            fields: ISSUE_FIELDS
          })
        } else {
          epicRaw = await window.jiraApi.search({ jql: JQL.epicAll, maxResults: cfg.pageSize.epic, fields: ISSUE_FIELDS })
        }
      } catch { /* Epic 拉取失败时保留空列表 */ }
      const epics = normalize(epicRaw)

      setData({
        todo, done, epics, projects, projectIssues,
        totals: {
          todo: settledValue(todoRes, emptyResult).total,
          done: settledValue(doneRes, emptyResult).total,
          epics: epicRaw.total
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

  const handleCreated = async (key: string) => {
    setCreating(false)
    setToast(`${key} 已创建并同步 Jira`)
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

  // 当前 Sprint：按看板 Sprint 起止日期定位本周，Jira 状态滞后时回退到 ACTIVE / 最近完成项
  const currentSprint = useMemo(() => {
    const byDate = sprintForToday(boardSprints)
    if (byDate) return byDate.name
    const active = data.todo.find((i) => i.sprint && i.sprintState?.toUpperCase() === 'ACTIVE')
    return active?.sprint || data.done[0]?.sprint || null
  }, [boardSprints, data.todo, data.done])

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

  // 新增待办时优先展示用户待办涉及的项目，避免默认落到全量第一个陌生项目
  const preferredProjectKeys = useMemo(
    () => Array.from(new Set(data.todo.map((i) => i.projectKey))),
    [data.todo]
  )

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
    const currentId = sprintForToday(boardSprints)?.id
      || Number(data.todo.find((i) => i.sprint === currentSprint)?.sprintId) || 0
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
  }, [data.todo, data.done, currentSprint, boardSprints, hoursOf])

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
    { label: epicMode === 'mine' ? '我的 Epic' : '活跃 Epic', value: data.totals.epics, hint: epicMode === 'mine' ? '我经办 + 待办关联' : '全部未完成', icon: Layers3, tone: 'purple' },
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
            {page === 'todo' && (
              <button className="btn primary" onClick={() => { setCreatePreset(null); setCreating(true) }} disabled={loading}>
                <Plus size={15} /> 新增待办
              </button>
            )}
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
                  <button className={epicMode === 'mine' ? 'active' : ''} onClick={() => handleEpicMode('mine')}>我的 Epic</button>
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
                <EpicTable
                  epics={filteredEpics}
                  progress={epicProgress}
                  onOpen={setEditing}
                  onAddTask={(epic) => {
                    setCreatePreset({ key: epic.key, name: epic.epicName || epic.summary, projectKey: epic.projectKey })
                    setCreating(true)
                  }}
                />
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
          onClose={() => setEditing(null)}
          onSaved={() => void handleIssueSaved()}
        />
      )}

      {creating && (
        <CreateIssueModal
          projects={data.projects}
          currentUser={user}
          defaultReporter={config?.defaultReporter}
          preferredProjectKeys={preferredProjectKeys}
          presetEpic={createPreset || undefined}
          onClose={() => { setCreating(false); setCreatePreset(null) }}
          onCreated={(key) => void handleCreated(key)}
        />
      )}

      {toast && <div className="toast"><CheckCircle2 size={16} />{toast}</div>}
    </div>
  )
}

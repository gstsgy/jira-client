import type { JiraIssueRaw } from '../shared/types'

export const ISSUE_FIELDS = [
  'key', 'summary', 'description', 'status', 'priority', 'issuetype', 'project', 'assignee', 'reporter',
  'duedate', 'created', 'updated', 'resolutiondate',
  'timeoriginalestimate', 'timeestimate', 'timespent',
  'customfield_10105', 'customfield_10109', 'customfield_10110', 'customfield_10111',
  'customfield_10100', 'customfield_10102', 'customfield_10103'
].join(',')

export interface Issue {
  key: string
  summary: string
  description: string | null
  type: string
  typeId: string
  status: string
  statusId: string
  statusCategory: string
  priority: string
  priorityId: string
  projectKey: string
  projectName: string
  assignee: string
  assigneeName: string
  reporter: string
  reporterName: string
  updated: string
  created: string
  due: string | null
  resolved: string | null
  epicKey: string | null
  epicName: string | null
  points: number | null
  originalEstimate: number | null
  remainingEstimate: number | null
  sprint: string | null
  sprintId: string | null
  sprintState: string | null
  sprintBoardId: string | null
  team: string | null
  targetEnd: string | null
  url: string
}

interface SprintInfo {
  name: string
  id: string
  state: string
  boardId: string
}

function parseSprint(value: unknown): SprintInfo | null {
  const raw = Array.isArray(value) ? value[value.length - 1] : value
  if (typeof raw !== 'string') return null
  const name = raw.match(/name=([^,\]]+)/)?.[1]?.trim()
  if (!name) return null
  return {
    name,
    id: raw.match(/id=(\d+)/)?.[1] || '',
    state: raw.match(/state=([^,\]]+)/)?.[1]?.trim() || '',
    boardId: raw.match(/rapidViewId=(\d+)/)?.[1] || ''
  }
}

export function normalizeIssue(raw: JiraIssueRaw, baseUrl: string): Issue {
  const f = raw.fields || {}
  const base = (baseUrl || 'https://jira.leadintelligent.com').replace(/\/+$/, '')
  const sprint = parseSprint(f.customfield_10109)
  return {
    key: raw.key,
    summary: f.summary || '(无标题)',
    description: typeof f.description === 'string' ? f.description : '',
    type: f.issuetype?.name || '任务',
    typeId: f.issuetype?.id || '',
    status: f.status?.name || '未知',
    statusId: f.status?.id || '',
    statusCategory: f.status?.statusCategory?.key || 'indeterminate',
    priority: f.priority?.name || '无',
    priorityId: f.priority?.id || '0',
    projectKey: f.project?.key || raw.key.split('-')[0],
    projectName: f.project?.name || f.project?.key || '-',
    assignee: f.assignee?.displayName || '未指派',
    assigneeName: f.assignee?.name || '',
    reporter: f.reporter?.displayName || '',
    reporterName: f.reporter?.name || '',
    updated: f.updated || '',
    created: f.created || '',
    due: f.duedate || null,
    resolved: f.resolutiondate || null,
    epicKey: f.customfield_10110 || null,
    epicName: f.customfield_10105 || null,
    points: typeof f.customfield_10111 === 'number' ? f.customfield_10111 : null,
    originalEstimate: typeof f.timeoriginalestimate === 'number' ? f.timeoriginalestimate : null,
    remainingEstimate: typeof f.timeestimate === 'number' ? f.timeestimate : null,
    sprint: sprint?.name || null,
    sprintId: sprint?.id || null,
    sprintState: sprint?.state || null,
    sprintBoardId: sprint?.boardId || null,
    team: f.customfield_10100?.value || f.customfield_10100 || null,
    targetEnd: f.customfield_10103 || null,
    url: `${base}/browse/${raw.key}`
  }
}

export function secondsToHours(value: number | null): string {
  if (value === null || value === undefined) return ''
  return String(Math.round((value / 3600) * 100) / 100)
}

export function formatDate(value: string | null, withTime = true): string {
  if (!value) return '-'
  const d = new Date(value)
  if (Number.isNaN(d.getTime())) return '-'
  const pad = (n: number) => String(n).padStart(2, '0')
  const date = `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
  return withTime ? `${date} ${pad(d.getHours())}:${pad(d.getMinutes())}` : date
}

export function daysUntil(value: string | null): number | null {
  if (!value) return null
  const target = new Date(value)
  if (Number.isNaN(target.getTime())) return null
  const today = new Date()
  today.setHours(0, 0, 0, 0)
  target.setHours(0, 0, 0, 0)
  return Math.round((target.getTime() - today.getTime()) / 86400000)
}

export function relativeTime(value: string | null): string {
  if (!value) return '-'
  const diff = Date.now() - new Date(value).getTime()
  if (Number.isNaN(diff)) return '-'
  const minutes = Math.floor(diff / 60000)
  if (minutes < 1) return '刚刚'
  if (minutes < 60) return `${minutes} 分钟前`
  const hours = Math.floor(minutes / 60)
  if (hours < 24) return `${hours} 小时前`
  const days = Math.floor(hours / 24)
  if (days < 30) return `${days} 天前`
  return formatDate(value, false)
}

export function priorityTone(priority: string, id: string): string {
  const name = priority.toLowerCase()
  if (name.includes('highest') || name.includes('最高') || id === '1') return 'critical'
  if (name.includes('high') || name.includes('高') || id === '2') return 'high'
  if (name.includes('lowest') || name.includes('最低') || id === '5') return 'low'
  if (name.includes('low') || name.includes('低') || id === '4') return 'low'
  return 'medium'
}

export function typeTone(type: string): string {
  if (type.includes('Epic')) return 'epic'
  if (type.includes('故障') || type.toLowerCase().includes('bug')) return 'bug'
  if (type.includes('故事') || type.toLowerCase().includes('story')) return 'story'
  if (type.includes('子任务') || type.toLowerCase().includes('subtask')) return 'subtask'
  return 'task'
}

export function isOverdue(issue: Issue): boolean {
  const days = daysUntil(issue.due)
  return days !== null && days < 0 && issue.statusCategory !== 'done'
}

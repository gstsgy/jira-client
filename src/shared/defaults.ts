import type { JiraConfig } from './types'

/**
 * 高级查询（JQL）配置项 —— 固化在代码中。
 * 修改后需重新构建并重启应用才生效，不再从本机配置文件读取。
 * 问题类型 ID：10100 任务 / 10001 故事 / 10102 故障 / 10000 Epic / 10101 子任务
 */
export const JQL = {
  todo: 'assignee = currentUser() AND statusCategory != Done AND issuetype IN (10100, 10001, 10102) ORDER BY updated DESC',
  done: 'assignee = currentUser() AND statusCategory = Done AND issuetype IN (10100, 10001, 10102) AND Sprint in openSprints() ORDER BY resolutiondate DESC',
  epicMine: 'issuetype = Epic AND assignee = currentUser() AND statusCategory != Done ORDER BY updated DESC',
  epicAll: 'issuetype = Epic AND statusCategory != Done ORDER BY updated DESC',
  projectIssues: 'assignee = currentUser() AND issuetype IN (10100, 10001, 10102) ORDER BY updated DESC'
}

export const DEFAULT_CONFIG: JiraConfig = {
  baseUrl: 'https://jira.leadintelligent.com',
  token: '',
  jql: { ...JQL },
  pageSize: {
    todo: 100,
    done: 100,
    epic: 100
  },
  refreshMinutes: 5,
  defaultReporter: { name: '20091', displayName: '陈杰', emailAddress: '' }
}

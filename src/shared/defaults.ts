import type { JiraConfig } from './types'

export const DEFAULT_CONFIG: JiraConfig = {
  baseUrl: 'https://jira.leadintelligent.com',
  token: '',
  jql: {
    todo: 'assignee = currentUser() AND statusCategory != Done AND issuetype IN (10100, 10001, 10102) ORDER BY updated DESC',
    done: 'assignee = currentUser() AND statusCategory = Done AND issuetype IN (10100, 10001, 10102) AND Sprint in openSprints() ORDER BY resolutiondate DESC',
    epicMine: 'issuetype = Epic AND assignee = currentUser() AND statusCategory != Done ORDER BY updated DESC',
    epicAll: 'issuetype = Epic AND statusCategory != Done ORDER BY updated DESC',
    projectIssues: 'assignee = currentUser() AND issuetype IN (10100, 10001, 10102) ORDER BY updated DESC'
  },
  pageSize: {
    todo: 100,
    done: 100,
    epic: 100
  },
  refreshMinutes: 5
}

export interface JiraConfig {
  baseUrl: string
  token: string
  jql: {
    todo: string
    done: string
    epicMine: string
    epicAll: string
    projectIssues: string
  }
  pageSize: {
    todo: number
    done: number
    epic: number
  }
  refreshMinutes: number
  defaultReporter?: JiraUser
}

export interface JiraUser {
  name: string
  displayName: string
  emailAddress: string
  active?: boolean
}

export interface JiraIssueRaw {
  id: string
  key: string
  fields: Record<string, any>
}

export interface JiraSearchResult {
  total: number
  issues: JiraIssueRaw[]
}

export interface JiraProjectRaw {
  id: string
  key: string
  name: string
  projectTypeKey: string
  archived?: boolean
  avatarUrls?: Record<string, string>
  projectCategory?: { name: string }
}

export interface JiraPriority {
  id: string
  name: string
}

export interface JiraSprint {
  id: number
  name: string
  state: string
  startDate?: string
  endDate?: string
}

export interface JiraTransition {
  id: string
  name: string
  to: { name: string; statusCategory: { key: string } }
}

export interface JiraApi {
  getConfig(): Promise<JiraConfig>
  saveConfig(config: JiraConfig): Promise<JiraConfig>
  search(params: { jql: string; maxResults?: number; fields?: string }): Promise<JiraSearchResult>
  projects(): Promise<JiraProjectRaw[]>
  myself(): Promise<JiraUser>
  users(query: string): Promise<JiraUser[]>
  test(config: JiraConfig): Promise<JiraUser>
  priorities(): Promise<JiraPriority[]>
  sprints(boardId: number): Promise<JiraSprint[]>
  complete(key: string): Promise<{ transitionName: string; statusName: string }>
  transitions(key: string): Promise<JiraTransition[]>
  transition(key: string, transitionId: string): Promise<{ transitionName: string; statusName: string }>
  updateIssue(key: string, fields: Record<string, unknown>): Promise<void>
  createIssue(fields: Record<string, unknown>): Promise<{ key: string; url: string }>
  openExternal(url: string): Promise<void>
}

declare global {
  interface Window {
    jiraApi: JiraApi
  }
}

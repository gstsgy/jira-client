import { contextBridge, ipcRenderer } from 'electron'
import type { JiraApi } from './shared/types'

const api: JiraApi = {
  getConfig: () => ipcRenderer.invoke('config:get'),
  saveConfig: (config) => ipcRenderer.invoke('config:save', config),
  search: (params) => ipcRenderer.invoke('jira:search', params),
  projects: () => ipcRenderer.invoke('jira:projects'),
  myself: () => ipcRenderer.invoke('jira:me'),
  users: (query) => ipcRenderer.invoke('jira:users', query),
  test: (config) => ipcRenderer.invoke('jira:test', config),
  priorities: () => ipcRenderer.invoke('jira:priorities'),
  sprints: (boardId) => ipcRenderer.invoke('jira:sprints', boardId),
  complete: (key) => ipcRenderer.invoke('jira:complete', key),
  transitions: (key) => ipcRenderer.invoke('jira:transitions', key),
  transition: (key, transitionId) => ipcRenderer.invoke('jira:transition', key, transitionId),
  updateIssue: (key, fields) => ipcRenderer.invoke('jira:updateIssue', key, fields),
  createIssue: (fields) => ipcRenderer.invoke('jira:createIssue', fields),
  openExternal: (url) => ipcRenderer.invoke('shell:openExternal', url)
}

contextBridge.exposeInMainWorld('jiraApi', api)

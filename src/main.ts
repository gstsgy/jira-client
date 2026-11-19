import { app, BrowserWindow, ipcMain, Menu, shell } from 'electron'
import * as fs from 'node:fs'
import * as path from 'node:path'
import { ProxyAgent, setGlobalDispatcher } from 'undici'
import type { JiraConfig, JiraPriority, JiraProjectRaw, JiraSearchResult, JiraSprint, JiraTransition, JiraUser } from './shared/types'
import { DEFAULT_CONFIG } from './shared/defaults'

const proxyUrl = process.env.HTTPS_PROXY || process.env.https_proxy || process.env.HTTP_PROXY || process.env.http_proxy
if (proxyUrl) setGlobalDispatcher(new ProxyAgent(proxyUrl))

const configPath = () => path.join(app.getPath('userData'), 'my-jira-tasks-config.json')

function readConfig(): JiraConfig {
  try {
    if (!fs.existsSync(configPath())) return { ...DEFAULT_CONFIG }
    const saved = JSON.parse(fs.readFileSync(configPath(), 'utf8')) as Partial<JiraConfig>
    return {
      ...DEFAULT_CONFIG,
      ...saved,
      jql: { ...DEFAULT_CONFIG.jql, ...(saved.jql || {}) },
      pageSize: { ...DEFAULT_CONFIG.pageSize, ...(saved.pageSize || {}) }
    }
  } catch {
    return { ...DEFAULT_CONFIG }
  }
}

function writeConfig(config: JiraConfig): JiraConfig {
  const dir = path.dirname(configPath())
  fs.mkdirSync(dir, { recursive: true })
  fs.writeFileSync(configPath(), JSON.stringify(config, null, 2), 'utf8')
  return config
}

interface RequestOptions {
  method?: 'GET' | 'POST' | 'PUT'
  body?: unknown
}

async function jiraFetch<T>(
  config: JiraConfig,
  apiPath: string,
  params?: Record<string, string | number>,
  options?: RequestOptions
): Promise<T> {
  const base = (config.baseUrl || DEFAULT_CONFIG.baseUrl).replace(/\/+$/, '')
  const url = new URL(`${base}${apiPath}`)
  if (params) {
    Object.entries(params).forEach(([key, value]) => url.searchParams.set(key, String(value)))
  }
  const response = await fetch(url, {
    method: options?.method || 'GET',
    headers: {
      Authorization: `Bearer ${config.token}`,
      Accept: 'application/json',
      'Content-Type': 'application/json'
    },
    body: options?.body === undefined ? undefined : JSON.stringify(options.body),
    signal: AbortSignal.timeout(25000)
  })
  const text = await response.text()
  if (!response.ok) {
    let detail = text.slice(0, 300)
    try {
      const parsed = JSON.parse(text)
      detail = parsed?.errorMessages?.join('；') || parsed?.error || detail
    } catch {
      // keep raw text
    }
    throw new Error(`Jira 请求失败（${response.status}）：${detail}`)
  }
  if (!text) return undefined as T
  return JSON.parse(text) as T
}

function createWindow() {
  const win = new BrowserWindow({
    width: 1480,
    height: 920,
    minWidth: 1080,
    minHeight: 700,
    title: '我的任务',
    backgroundColor: '#f5f7fb',
    show: false,
    webPreferences: {
      preload: path.join(__dirname, 'preload.js'),
      contextIsolation: true,
      nodeIntegration: false
    }
  })

  const devUrl = process.env.VITE_DEV_SERVER_URL
  if (devUrl) {
    void win.loadURL(devUrl)
  } else {
    void win.loadFile(path.join(__dirname, '..', 'dist', 'index.html'))
  }
  win.once('ready-to-show', () => win.show())
}

app.whenReady().then(() => {
  Menu.setApplicationMenu(null)

  ipcMain.handle('config:get', () => readConfig())
  ipcMain.handle('config:save', (_event, config: JiraConfig) => writeConfig(config))

  ipcMain.handle('jira:search', async (_event, params: { jql: string; maxResults?: number; fields?: string }) => {
    const config = readConfig()
    return jiraFetch<JiraSearchResult>(config, '/rest/api/2/search', {
      jql: params.jql,
      maxResults: params.maxResults ?? 100,
      fields: params.fields ?? '*all'
    })
  })

  ipcMain.handle('jira:projects', async () => {
    const config = readConfig()
    return jiraFetch<JiraProjectRaw[]>(config, '/rest/api/2/project')
  })

  ipcMain.handle('jira:me', async () => {
    const config = readConfig()
    return jiraFetch<JiraUser>(config, '/rest/api/2/myself')
  })

  ipcMain.handle('jira:test', async (_event, config: JiraConfig) => {
    return jiraFetch<JiraUser>(config, '/rest/api/2/myself')
  })

  ipcMain.handle('jira:priorities', async () => {
    const config = readConfig()
    return jiraFetch<JiraPriority[]>(config, '/rest/api/2/priority')
  })

  ipcMain.handle('jira:sprints', async (_event, boardId: number) => {
    const config = readConfig()
    const data = await jiraFetch<{ values: JiraSprint[] }>(
      config,
      `/rest/agile/1.0/board/${encodeURIComponent(String(boardId))}/sprint`,
      { state: 'active,future', maxResults: 50 }
    )
    return data.values || []
  })

  ipcMain.handle('jira:complete', async (_event, key: string) => {
    const config = readConfig()
    const safeKey = encodeURIComponent(key)
    const data = await jiraFetch<{ transitions: JiraTransition[] }>(config, `/rest/api/2/issue/${safeKey}/transitions`)
    const doneTransitions = (data.transitions || []).filter((t) => t.to?.statusCategory?.key === 'done')
    if (doneTransitions.length === 0) throw new Error('该问题没有可用的完成流转，请在 Jira 中检查工作流配置')
    const target = doneTransitions.find((t) => /完成|done/i.test(t.to.name))
      || doneTransitions.find((t) => /关闭|closed/i.test(t.to.name))
      || doneTransitions[0]
    await jiraFetch<void>(
      config,
      `/rest/api/2/issue/${safeKey}/transitions`,
      undefined,
      { method: 'POST', body: { transition: { id: target.id } } }
    )
    return { transitionName: target.name, statusName: target.to.name }
  })

  ipcMain.handle('jira:updateIssue', async (_event, key: string, fields: Record<string, unknown>) => {
    const config = readConfig()
    await jiraFetch<void>(
      config,
      `/rest/api/2/issue/${encodeURIComponent(key)}`,
      undefined,
      { method: 'PUT', body: { fields } }
    )
  })

  ipcMain.handle('jira:transitions', async (_event, key: string) => {
    const config = readConfig()
    const data = await jiraFetch<{ transitions: JiraTransition[] }>(
      config,
      `/rest/api/2/issue/${encodeURIComponent(key)}/transitions`
    )
    return data.transitions || []
  })

  ipcMain.handle('jira:transition', async (_event, key: string, transitionId: string) => {
    const config = readConfig()
    const data = await jiraFetch<{ transitions: JiraTransition[] }>(
      config,
      `/rest/api/2/issue/${encodeURIComponent(key)}/transitions`
    )
    const target = (data.transitions || []).find((t) => t.id === transitionId)
    if (!target) throw new Error(`流转 ${transitionId} 不可用，请重新打开编辑窗口`)
    await jiraFetch<void>(
      config,
      `/rest/api/2/issue/${encodeURIComponent(key)}/transitions`,
      undefined,
      { method: 'POST', body: { transition: { id: transitionId } } }
    )
    return { transitionName: target.name, statusName: target.to?.name || '' }
  })

  ipcMain.handle('shell:openExternal', async (_event, url: string) => {
    const parsed = new URL(url)
    if (!['http:', 'https:'].includes(parsed.protocol)) throw new Error('只允许打开 http/https 链接')
    await shell.openExternal(url)
  })

  createWindow()

  app.on('activate', () => {
    if (BrowserWindow.getAllWindows().length === 0) createWindow()
  })
})

app.on('window-all-closed', () => {
  if (process.platform !== 'darwin') app.quit()
})

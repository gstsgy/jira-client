const { spawn } = require('node:child_process')

const electronPath = require('electron')
const env = { ...process.env }
delete env.ELECTRON_RUN_AS_NODE
delete env.ELECTRON_NO_ATTACH_CONSOLE

const userArgs = process.argv.slice(2)
const args = userArgs.length && !userArgs[0].startsWith('-') ? userArgs : ['.', ...userArgs]
const child = spawn(electronPath, args, {
  stdio: 'inherit',
  env,
  windowsHide: false
})

child.on('close', (code) => process.exit(code ?? 0))
child.on('error', (error) => {
  console.error('启动失败：', error)
  process.exit(1)
})

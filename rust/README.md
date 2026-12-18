# 我的任务 · Rust 原生版

用 Rust + egui 重写的桌面客户端，编译产物是**单个 exe**（约 6MB），不需要安装 Node、Electron、WebView2 或任何运行库，双击即可运行。

## 功能

- 待办 / Epic / 项目 / 已完成 / 配置 五个页面
- 与 Electron 版共用同一份本机配置：`%APPDATA%\my-jira-tasks\my-jira-tasks-config.json`（已有 Token 直接生效）
- 待办：本周工时统计、只看本周、Sprint 排序、无 Epic 行置灰、一键完成并同步 Jira、编辑明细
- Epic：我的 Epic = 我经办 + 待办关联；全部活跃；子任务进度；一键新增 Task（预填 Epic）
- 项目：待办关联项目卡片、搜索、查看该项目待办
- 已完成：本周完成统计、搜索/项目/状态/优先级筛选
- 新增待办 / 编辑明细：标题、项目、Epic、初始预估、剩余估计量、类型、Sprint、经办人、报告人（用户可搜索下拉），工时写入 `timetracking`，状态变更走 `transitions`
- 配置：Jira 地址、Token、数据量上限、自动刷新、默认报告人、测试连接
- 本周按看板 Sprint 起止日期判定，Jira 状态滞后时仍能定位到当前周
- JQL 固化在 `src/model.rs` 常量中

## 运行

直接运行仓库根目录下的 `release\我的任务.exe`（构建产物）。

## 打不开 / 没反应时排查

- 启动过程写入日志：`%APPDATA%\my-jira-tasks\startup.log`（系统、配置、渲染器选择、每步结果、异常）。
- 应用采用「守护进程 + 渲染子进程」结构：
  - 父进程先试 wgpu（DX12），超过 12 秒未画出前两帧、或子进程提前退出/崩溃，就结束它并自动改试 OpenGL（Glow）。
  - 成功的渲染器会记到 `%APPDATA%\my-jira-tasks\renderer.txt`，之后优先使用，不再等待。
  - 两种都失败会弹窗提示，并把原因写入日志。
- 如果**连 startup.log 都没有生成**：说明 exe 根本没被执行（被杀毒/SmartScreen/企业管控拦截、或系统位数/版本不支持），检查安全软件拦截记录，右键 exe → 属性 → 解除锁定。
- 新机器没有配置文件时会以空 Token 启动，界面照常打开，到「配置」页填 Token 即可。
- 已知在个别机器上 DX12 初始化会卡住不返回（日志停在 `init renderer=wgpu`）；新版的守护进程会在 12 秒后自动切到 OpenGL。

## 构建

```powershell
cd rust
cargo build --release
# 产物：target\release\my-jira-tasks.exe
```

环境要求（仅构建时，最终用户不需要）：

- Rust 工具链：`stable-x86_64-pc-windows-gnu`（当前使用 Rust 1.100.1）
- 该 GNU 工具链的 `self-contained` 目录需要放入 `as.exe`（供 `dlltool.exe` 汇编导入库）以及 `libshlwapi.a`（eframe 依赖的 `webbrowser` 链接 `AssocQueryStringW` 时需要）
  - `as.exe` 可取自 MSYS2 `mingw-w64-x86_64-binutils`
  - `libshlwapi.a` 可用 `dlltool -d shlwapi.def -D shlwapi.dll -l libshlwapi.a -m i386:x86-64 -f --64 --no-leading-underscore` 生成，def 中导出 `AssocQueryStringW`
- `.cargo/config.toml` 配置了 `rsproxy.cn` 镜像，加速依赖下载
- 渲染后端默认 wgpu DX12（`Cargo.toml` 显式启用 `wgpu` 的 `dx12` feature），避开部分远程桌面/虚拟机只有 OpenGL 1.1 的问题；启动失败自动回退 OpenGL（Glow）

## 目录

- `src/main.rs` 入口、守护/渲染器选择、启动日志
- `src/model.rs` 数据模型、JQL 常量、配置读写、日期/工时等工具
- `src/jira.rs` Jira REST / Agile API 客户端
- `src/app.rs` egui 界面与交互

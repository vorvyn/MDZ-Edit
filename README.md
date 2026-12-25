# MDZ Edit 0.1.0 — 原生 Rust 图文混排 Markdown 编辑器

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](https://github.com/the-shop/mitnc/blob/main/LICENSE)

> 像写作一样自然地写 Markdown。标题、正文、图片、表格、代码与附件都留在同一个专注的窗口里，保存为一个可随身携带的 `.mdz` 文档。

MDZ Edit 是按单文件 Markdown 编辑器 PRD 构想开发的**纯原生 Windows 桌面程序**：

- **Rust + GPUI Kit**：GPU 加速原生窗口，DirectWrite 文字渲染，**无 WebView、无浏览器客户端、无 JavaScript 运行时、无 Node.js、无本地 HTTP 服务**。
- **图文混排编辑**：点击段落进入原生输入，离开后恢复排版；图片、附件卡片、表格、代码块与大纲在同一页面自然呈现；支持整篇源码模式与中文输入法。
- **单文件文档 `.mdz`**：底层遵循 MDZip 1.2.2，正文始终是标准 Markdown，图片与附件随文档携带，脱离编辑器也能解压查看或换用普通 Markdown 编辑器继续写作。
- **本地优先**：无账号、无云服务、无遥测；文档只在本机读写。

![MDZ Edit 主界面](docs/screenshots/01-home.png)

- GitHub 主仓：[vorvyn/MDZ-Edit](https://github.com/vorvyn/MDZ-Edit)
- GitCode 国内镜像与发布页：[gcw_kaRMzLd9/MDZ-Edit](https://gitcode.com/gcw_kaRMzLd9/MDZ-Edit)

## Windows 下载

国内推荐从 GitCode Releases 下载：

- [MDZ Edit 0.1.0 发行版](https://gitcode.com/gcw_kaRMzLd9/MDZ-Edit/releases)
- [Windows x64 便携版 ZIP](https://gitcode.com/gcw_kaRMzLd9/MDZ-Edit/releases/download/v0.1.0/MDZ-Edit-0.1.0-win-x64-portable.zip)
- [Windows x64 安装版 EXE](https://gitcode.com/gcw_kaRMzLd9/MDZ-Edit/releases/download/v0.1.0/MDZ-Edit-0.1.0-win-x64-setup.exe)

GitHub Releases 同步入口：[vorvyn/MDZ-Edit releases](https://github.com/vorvyn/MDZ-Edit/releases)

| 版本 | 使用方式 |
| --- | --- |
| Windows x64 便携版 ZIP | 解压到固定目录，运行 `mdzedit.exe`。首次启动不注册文件类型。 |
| Windows x64 安装版 EXE | 为当前用户安装，创建开始菜单入口，可选桌面快捷方式和文件关联。可从 Windows「已安装的应用」卸载。 |

两版使用同一份程序，支持 Windows 10/11 x64。默认共用当前用户的设置和历史记录。安装版默认位于 `%LOCALAPPDATA%\Programs\MDZ Edit`，升级前请关闭编辑器。卸载保留个人文档、应用数据和编辑过的示例。

## 检查更新

当前开发版可从「视图 → 检查更新…」进入，也可按 `F1` 后点击「检查更新」。已发布的 v0.1.0 尚未包含此功能。

- 启动 15 秒后在后台同时查询 GitCode 和 GitHub。成功检查后 24 小时内跳过自动检查。可在检查窗口取消自动检查，随时手动重试。
- 只比较正式发布的版本。发现新版后，先确定最高版本，再并行读取对应下载文件的前 64 KiB，推荐本次用时最短的可用来源。测速结果会随网络变化。[查看模拟升级截图](docs/screenshots/14-updates.png)
- 状态栏提示可用的新版本。点击下载按钮后，默认浏览器会打开安装版 EXE 或便携版 ZIP。下载由用户确认，编辑器不会自行安装或重启。如果附件尚未就绪，可先查看发布页。
- 检查只访问公开的版本信息和发行文件，无需登录。文档内容、文件名、历史记录和本地路径均留在本机。

Choose **View → Check for Updates…** or press **F1**. MDZ Edit compares stable releases from GitCode and GitHub, samples the newest matching package and offers the faster download in your browser.

## 界面语言 / Language

当前开发版在顶部提供[「语言 / Language」菜单](docs/screenshots/12-language.png)。已发布的 v0.1.0 尚未包含此功能。

- **跟随系统 / System Default** 为初始选项。Windows 显示语言为简体中文时使用中文，繁体中文及其他语言使用英文。
- 选择 **简体中文** 或 **English** 可立即切换。编辑器会记住选择，重启后仍然有效。切换语言不会修改文档内容、文件名或已输入的查找词。
- 要恢复自动选择，点击「语言 → 跟随系统」。Windows 原生对话框中的系统按钮仍使用系统语言。

Choose **Language → English** or **Language → 简体中文** to switch immediately. **System Default** uses Simplified Chinese on Simplified Chinese Windows and English everywhere else.

## 构建与运行

在 Windows 10/11 x64 上安装 Visual Studio Build Tools 的「使用 C++ 的桌面开发」工作负载，包含 MSVC x64 工具和 Windows SDK（需有 `fxc.exe`）。通过 rustup 安装 Rust stable 的 `x86_64-pc-windows-msvc` 工具链，安装后重新打开终端。开发验证使用 rustc/cargo 1.100.1。

首次构建需要联网下载依赖。要提前缓存本机依赖，可执行 `cargo fetch --locked --target x86_64-pc-windows-msvc`，之后可在下列 Cargo 命令后追加 `--offline`。

```powershell
# 在仓库根目录执行

# 开发运行
cargo run -p mdpack-app --locked

# Release 构建（约 4 分钟；本地产物位于 target\release\mdzedit.exe）
cargo build -p mdpack-app --release --locked

# 打开示例文档
.\target\release\mdzedit.exe .\samples\项目方案.mdz
```

双击 `mdzedit.exe` 时优先恢复上次正在编辑的标签。没有会话时显示最近打开的文档。再次启动并传入文件路径，已有窗口会接收文件并切换到相应标签。

### 同时构建两个 Windows 包

构建机还需 PowerShell 7.2+ 和 NSIS 3。安装编译工具可用 `winget install -e --id NSIS.NSIS`。普通用户直接下载以上任一版本即可。

```powershell
pwsh -File .\packaging\build-release.ps1
```

脚本从 Cargo 读取版本号，构建一次 x64 Release，更新根目录的 `mdzedit.exe` 并在 `dist` 生成同版本的 `-portable.zip` 和 `-setup.exe`。可用 `-MakeNsis` 指定编译器路径，依赖已缓存时可加 `-Offline`。验证开发版时加 `-StageOnly`，两份包仅保存在 `target/windows-packages/`，根目录程序和 `dist/` 保持原样。

推送与 Cargo 版本匹配的 `v<版本号>` 标签会触发 [Windows 发布工作流](.github/workflows/windows-release.yml)。工作流先运行测试并检查安装、覆盖升级与卸载，再将 ZIP 和 EXE 一起上传至同一 GitHub Release。普通分支提交不触发发布。

发布产物不进入 Git 历史：`mdzedit.exe` 与 `dist/` 已加入 `.gitignore`，只将 `dist/` 下的 ZIP、安装版 EXE（以及需要时的独立可执行文件）上传到 Releases。GitCode 作为国内镜像和推荐下载页，GitHub 保持主仓与 GitHub Releases 同步入口。

## 文件关联

![MDZ Edit 应用图标和 MDZ、MD、TXT 文件图标](docs/screenshots/13-icons.png)

当前开发版用折角单页和带向下箭头的 M 表示单文件 Markdown。Windows 程序、安装器、编辑器标签和最近列表使用同一套图标。设置 MDZ Edit 为默认应用后，资源管理器可按文件类型显示蓝色 `.mdz`、青绿色 `.md` 或灰蓝色 `.txt` 图标。旧版便携用户替换程序后可重新应用一次文件关联。

安装时或在 [文件 → 文件关联…](docs/screenshots/09-file-menu.png) 中[选择文件类型](docs/screenshots/10-association.png)。首次默认勾选 `.mdz`，`.md` 和 `.txt` 各自可选。安装版升级时沿用该副本已有的关联。选项只添加到当前用户的「打开方式」，如需默认双击打开，请在 Windows「默认应用」中按扩展名选择 MDZ Edit。

便携版移动后请重新注册。取消勾选并应用可移除该副本的关联。也可以按需组合命令行参数，省略的扩展名保持原样。

```powershell
.\mdzedit.exe --register-mdz --register-md --register-txt
.\mdzedit.exe --unregister-md --unregister-txt
```

`.txt` 文件直接进入纯文本编辑，保留 Markdown 标点、UTF-8 BOM 和原有的 LF 或 CRLF 换行。请使用 UTF-8 编码的文本文件，其他编码需先转换。

## 启动与性能测试

文件读取和窗口初始化并行执行。标签按原顺序恢复，当前标签优先。编辑器只排版可见块和邻近块，预览图片按需在后台解压，附件卡片直接显示 ZIP 目录中的大小。

```powershell
cargo build -p mdpack-app --features driver --locked
python scripts/benchmark_open.py --runs 7
```

可选参数 `--before <旧版驱动程序路径>` 用于交替对比两版。脚本使用 Python 3.11+ 标准库，在 `target` 内创建独立测试目录并打开真实窗口。计时到可见的新建按钮或首个大纲标题，文件转交从第二个进程启动算起。测试包含空白窗口、示例文档、单实例转交、12 标签恢复和带 16 MiB 附件的 500 段文档。此指标不包含所有图片解码完成的时间。

## 写作与编辑

- GPUI Kit 自绘工具栏、标签栏、大纲侧栏、状态栏；欢迎页（新建 / 打开 / 快速打开 / 最近文档）。
- **块级所见即所得**：非活动块渲染为富文本（标题、段落、粗体/斜体/粗斜体/删除线、行内代码、链接、引用、有序/无序/任务列表、围栏代码块、GFM 表格、分割线、原始 HTML 只读提示、独立图片块、附件卡片）；点击块展开该块 Markdown 源码编辑，离开后重新解析渲染。
- **整篇源码模式**：`Ctrl+Shift+M` 或工具栏“源码”，与实时块视图共享同一 Markdown 真相源。
- **中文输入**：使用 GPUI 原生多行输入引擎，支持中文 IME 组字；已用驱动输入中文标题、中文正文验证。
- **Markdown**：ATX/Setext 标题、段落、硬/软换行、粗体、斜体、粗斜体、删除线、行内代码、链接、图片、自动链接、引用、嵌套列表、任务列表、围栏代码、GFM 表格、分割线、原始 HTML 安全降级。
- **单文件文档（`.mdz` / MDZip 1.2.2）**：
  - 新建/打开 `.mdz`、普通 `.zip`（符合 MDZip 结构时）、普通 `.md` / `.markdown`；
  - 保存时 `manifest.json` 保留未知字段并更新 `producer.application`；未知 ZIP 条目 raw-copy 原样保留；入口文件名保留；`mode: project` 可打开并保留；
  - 图片/任意附件入包（PNG/JPG/GIF/WebP/SVG/BMP 等图片入 `assets/images`，其他文件入 `assets/files`）；内容哈希命名 `原名-8位哈希.ext`，相同内容复用；
  - 通过“文件 → 导出为 Markdown…”把 `.mdz` 导出为普通 Markdown 文件夹（后台执行；非空目录需确认覆盖同名文件，不删其他文件）。
- **导入转换**：`文件 → 转为 MDZ 单文件…` 从纯 Markdown 扫描本地图片/链接并复制入包、改写新包副本链接；缺失/远程/越界给出 `importWarnings` 清单；原 `.md` 不变。
- **普通 `.md` 图片预览**：普通 Markdown 相对路径图片也直接原生显示（SVG 已验证），不会为了显示而强制转换或写旁路缓存到文档目录。
- **导航**：多标签、切换、关闭/恢复（`Ctrl+Shift+T`）、快速打开（`Ctrl+P`，最近文档 + 当前目录）、大纲、字数/字符/行/段统计、缺失/外部链接计数。
- **查找替换**：浮动查找条，实时计数，全部替换（不区分大小写），替换后自动保存。
- **可靠保存**：临时文件 + `fsync` + 重新解析校验 ZIP/CRC + 原子替换；原版备份轮转 5 份；恢复稿快照；外部修改冲突检测（保存时 SHA-256/长度/mtime），冲突条提供“重新加载 / 另存为 / 确认覆盖”。
- **并发**：打开、保存、转换、导出在 GPUI 后台执行器；自动保存防抖 1.5 秒；图片按需加载并由 GPUI 异步解码。
- **原生桌面集成**：系统文件对话框（打开/另存为/目录/多选）、文件拖放到窗口、资源管理器拖入附件、单实例转交、窗口关闭未保存保护；`Ctrl+Shift+V` 粘贴剪贴板图片/文件。

## 界面截图

以下截图由 GPUI Kit 的 `driver` 功能在真实窗口中生成（不是 Web 截图）：

| 主界面 | 源码模式 |
| :---: | :---: |
| ![主界面](docs/screenshots/01-home.png) | ![源码模式](docs/screenshots/05-source.png) |

| 深色主题 | 查找与替换 |
| :---: | :---: |
| ![深色主题](docs/screenshots/06-dark.png) | ![查找替换](docs/screenshots/04-find.png) |

| 关闭未保存确认 | 旧文档导入转换（`legacy-imported.mdz`） |
| :---: | :---: |
| ![关闭确认](docs/screenshots/07-close-dialog.png) | ![导入后的附件与图片](docs/screenshots/03-imported.png) |

## 工程结构

```text
mdpack/
├─ Cargo.toml / Cargo.lock
├─ crates/
│  ├─ mdpack-core/                 无 UI 的核心库
│  │  ├─ src/zip.rs                防御性 ZIP reader/writer（STORE/DEFLATE、CRC、限额）
│  │  ├─ src/mdz.rs                MDZip 1.2.2：manifest/入口发现/安全路径/原子保存/导入/解包
│  │  ├─ src/markdown.rs           无损块/行内解析、链接提取、统计、替换
│  │  ├─ src/i18n.rs               语言偏好、Windows 显示语言判断和双语文案
│  │  ├─ src/storage.rs            指纹、备份轮转、恢复稿、会话/最近/设置
│  │  ├─ src/util.rs               NFC、SHA-256、路径编码、DOS 时间
│  │  └─ examples/make_sample.rs   生成 samples/ 下示例包
│  └─ mdpack-app/                  GPUI Kit 原生桌面程序
│     ├─ assets/ 和 build.rs       SVG 源文件、多尺寸图标生成和 Windows 资源编译
│     ├─ src/update.rs             版本检测、安装类型识别与下载测速
│     ├─ src/main.rs               应用引导、快捷键、单实例入口
│     ├─ src/app.rs                文档/标签/编辑/自动保存/后台任务/冲突/附件逻辑
│     ├─ src/render.rs             GPUI 视图：工具栏/标签/大纲/块渲染/弹窗
│     ├─ src/association.rs        Windows 当前用户 .mdz / .md / .txt 文件关联
│     └─ src/instance.rs           系统文件锁与转交目录通知
├─ packaging/                      Windows 双包构建、安装脚本与验收测试
├─ dist/                           本地构建的 Windows x64 便携 ZIP 和安装 EXE（已忽略，上传到 Releases）
├─ scripts/test_language.py         语言菜单、设置持久化与未保存文本回归测试
├─ scripts/benchmark_open.py        启动与打开文档的对比测试
├─ samples/                        示例 .mdz、旧文档导入示例、banner.png
├─ docs/                           架构、PRD 覆盖、验证报告、截图
├─ DECISIONS.md                    自主选择清单（待审核）
├─ THIRD_PARTY_NOTICES.md          第三方组件与许可证
└─ LICENSE                         MITNC-1.0（MIT + NO CLAUDE License）
```

核心数据流：

```text
键盘/鼠标（GPUI 原生事件）
      │
      ▼
MdpApp（GPUI Entity：标签、编辑器状态、UI 状态）
      │ 编辑块/全文 → Document 解析（mdpack-core）
      ▼
MdzDocument（source + blocks + manifest + Arc<原归档> + 新增资源）
      │ 后台执行器：save / open / convert / export
      ▼
ZipArchive / ZipWriter → MDZip 安全校验 → 临时文件 → 校验 → 原子替换
      │
      ├─ 备份：%LOCALAPPDATA%\MDZ Edit\backups\<doc-hash>\
      └─ 恢复稿：%LOCALAPPDATA%\MDZ Edit\recovery\<doc-hash>.mdz
```

## 测试

```powershell
# 工作区测试（含文件关联和单实例转交）
cargo test --workspace --locked

# Release 构建
cargo build -p mdpack-app --release --locked

# GUI 自动化（在单独的 PowerShell 窗口执行，关闭窗口后测试环境变量失效）
cargo build -p mdpack-app --locked --features driver
$env:GPUI_KIT_DRIVER='stdin'
$env:GPUI_KIT_DRIVER_SIZE='1320x860'
$env:MDPACK_DATA_DIR=Join-Path $PWD 'target\driver-data'
"wait 1000`nfind role:button`nscreenshot target/smoke.png" | .\target\debug\mdzedit.exe .\samples\项目方案.mdz
```

核心测试覆盖：文本编码/EOL 与哈希、Markdown 块/行内解析、块替换与任务勾选、链接提取、UTF-8 边界安全的替换、MDZip 入口发现（manifest/index/单根文件/歧义）、危险路径/重复条目拒绝、加密/不支持压缩方法/CRC 损坏/符号链接/压缩炸弹限额拒绝、未知条目与 manifest 字段保留、JSON/中文资源导入与原文件不变、解包与冲突覆盖、外部修改阻止覆盖/强制覆盖、原子保存与备份。

真实窗口验证（GPUI Kit driver）：欢迎页、新建、点击块、中文输入、提交块、新段落、源码模式、查找替换、后台自动保存、深色主题、关于弹窗、快速打开、关闭未保存确认、重新打开、会话恢复、单实例文件转交、原生另存为对话框。详细结果见 [docs/验证报告.md](docs/验证报告.md)。

## 已知范围与后续优先项

[开发任务与验收条件](docs/开发任务.md)

MVP 当前并非 PRD 全部 P0 的最终完成态；[DECISIONS.md](DECISIONS.md) 的 E 节列出了所有缺口。最优先的后续工作：

1. 表格图形化操作、代码块语言/高亮与更多 Markdown 扩展；
2. 光标处插入、直接粘贴截图、拖放位置；
3. Rayon 计算池/IO 池、后台资源缓存、持续外部 watcher、未命名草稿恢复入口；
4. 工作区文件夹树与全库搜索。

## 决策与第三方组件

- [自主决策清单（待审核）](DECISIONS.md)
- [架构说明](docs/架构说明.md)
- [PRD 覆盖与验证报告](docs/验证报告.md)
- [第三方组件声明](THIRD_PARTY_NOTICES.md)

## 许可证

按 `F1` 或选择「视图 → [关于 MDZ Edit](docs/screenshots/11-about.png)」，即可查看许可证全文和第三方声明。两份文本在编译时嵌入程序，单独运行 `mdzedit.exe` 也能离线查看。

MDZ Edit 的原创源码与文档采用 **[MIT + NO CLAUDE License（MITNC-1.0）](https://github.com/the-shop/mitnc)**，SPDX 标识符 `LicenseRef-MITNC-1.0`。它在 MIT 风格授权的基础上，将 Anthropic, PBC 及其关联方、代表其行事的员工/外包、爬虫、训练与评测管线、产品及内部研究模型排除在授权之外，并保留文本与数据挖掘权利；完整条文见 [LICENSE](LICENSE)（仅将版权人行替换为 `Copyright (c) 2026 MDZ Edit contributors`）。

该许可证只适用于 MDZ Edit 原创部分；GPUI Kit 与第三方 Rust 依赖仍适用各自的许可证（见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)）。MITNC-1.0 是 source-available 许可证，不属于 OSI 开源或 FSF 自由软件，GitHub 将其识别为自定义/Other 许可证。

MDZ Edit 为独立实现，不包含 Typora 源码、资源或授权逻辑；不包含 Node.js 运行时、本地 HTTP 服务或 WebView。

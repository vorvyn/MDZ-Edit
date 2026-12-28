# MDZ Edit 自主决策清单（待审核）

版本：0.1.0 · 2026-12-24  
说明：以下为本轮开发中我自行做出的选择。每项都写明备选方案、当前选择和原因，方便你逐项审核；标有 **需重点审核** 的项目最可能影响后续体验或工作量。

## A. 技术与架构选择

| # | 决策点 | 备选 | 当前选择 | 理由 / 影响 |
| :--- | :--- | :--- | :--- | :--- |
| A1 | 界面框架 **需重点审核** | GPUI Kit 1.1（Rust + GPUI）/ Tauri 2 + Web 前端 / WinUI 3 / 纯 Win32 自绘 | **GPUI Kit 1.1.0（默认 `gpui-pre` 0.3.0 后端）** | 符合“纯 Rust、无 WebView、无 Node.js、无 HTTP 服务”的要求；Argus 同路线；本机离线缓存可直接构建。没有采用 PRD 原先推荐的 Tauri + Milkdown，因为它违背新方向。 |
| A2 | 与 Argus 的关系 | 移植 Argus 代码 / 仅参考设计 | **仅参考分层、线程纪律与原生 Windows 集成思路，不复制代码** | Argus 为 AGPL-3.0-or-later；MDZ Edit 为独立实现。 |
| A3 | 工程布局 | 单 crate / workspace | **Cargo workspace：`crates/mdpack-core`（无 UI 依赖）+ `crates/mdpack-app`（GPUI 界面）** | 归档、文档模型、存储层可独立测试；后续可继续拆出 `mdpack-render`、`mdpack-platform` 等 crate。 |
| A4 | 产品名 / 标识 | Markora 2.x / mdzedit / MDZ Edit | **MDZ Edit 0.1.0，可执行文件 `mdzedit.exe`，便携包 `MDZ-Edit-0.1.0-win-x64-portable.zip`** | 用户已审核确认：显示名用标题式 `MDZ Edit`（格式 `.mdz` + 编辑器）；可执行文件保持小写 slug，便于命令行与文件关联。GitHub 仓库名 `MDZ-Edit`。 |
| A5 | 许可证 | 自拟 MIT+附加条款 / 社区协议 | **MIT + NO CLAUDE License（MITNC-1.0）**，SPDX `LicenseRef-MITNC-1.0`（已放 `LICENSE`） | 按用户要求采用近期反 Anthropic 社区协议中星标最多的 [the-shop/mitnc](https://github.com/the-shop/mitnc)：截至 2026-12-24 约 23,707 stars、667 forks，2026-12-19 创建。仅替换版权行为 `Copyright (c) 2026 MDZ Edit contributors`；Cargo 使用 `license-file = "LICENSE"`。属于 source-available，不是 OSI/FSF 自由软件，GitHub 标记 NOASSERTION；仅约束 MDZ Edit 原创代码，第三方 Rust 依赖仍按各自许可证。 |
| A6 | 编辑器实现路线 **需重点审核** | A. 自研 GPUI 自定义文本 Element，做完整的行内标记隐藏 / B. 块级“富渲染 + 当前块源码编辑”混合 / C. 仅源码模式 | **B：非活动块由原生 GPUI 绘制富文本、图片、表格、附件卡片；点击某块后该块变成 GPUI `Textarea` 编辑其 Markdown 源码，离开后重新解析并恢复富渲染** | GPUI 自带成熟的中文 IME、选区、撤销栈；在可接受周期内先交付可用的类 Typora 块级体验。代价：焦点块显示 Markdown 标记（不是 Typora 的行内局部展开），不是逐字符行内富编辑。若要求完全 Typora 级行内隐藏，需要后续专门做自定义 Element 引擎。 |
| A7 | 表格 / 代码块 WYSIWYG 深度 **需重点审核** | 完整表格网格工具栏 / 源码编辑 | **表格富渲染 + 源码编辑整块；不提供行列按钮或单元格 contenteditable**；代码块隐藏围栏显示原文，编辑时改整块源码 | PRD FR-15 的“单元格直接改、增删行列”目前只达到“可编辑、往返不丢”的部分，未达到完整图形化操作；计划优先补表格命令栏。 |
| A8 | 数学 / Mermaid（PRD P1） | 内嵌 MathJax/Mermaid JS / Rust 原生排版 / 暂不做 | **MVP 暂不做** | MathJax/Mermaid 是 JS，引入它们会重新带回浏览器 JS 引擎，违背本次方向；Rust 原生数学/图表引擎另行 Spike。 |
| A9 | ZIP 库 **需重点审核** | 标准 `zip` crate / 自写 ZIP 层 | **自写防御性 ZIP reader/writer**（`flate2` 解压缩、`crc32fast` 校验） | 本机离线缓存没有 `zip` crate。支持 STORE/DEFLATE、UTF-8 名称、CRC、大小校验；拒绝加密、其他压缩方法、符号链接/特殊文件、ZIP64、分卷。限制：条目数 4096、单条目 512 MiB、解压总量 1 GiB、压缩比 >300:1（解压后 >4 MiB 时）拒绝。未实现 ZIP64 写入（>4 GiB 包不支持）。 |
| A10 | 路径与规范 | 跳过 NFC / 使用 ICU | **使用 `icu_normalizer` 做 NFC 规范化；严格按 MDZip 1.2.2 路径约束** | 支持中文、空格和 Unicode 名称；路径只允许正斜杠，拒绝绝对路径、`..`、空段、`.`、控制字符、Windows 保留字符；同名条目和文件/目录冲突拒绝；大小写冲突给出警告但仍可打开。 |
| A11 | Manifest 策略 | 严格原样保留字段顺序 / 更新标准字段并保留未知值 | **保留未知字段值；更新 `spec`、`producer.application`、`mode`、`entryPoint`；未知条目按原压缩字节 raw-copy** | 符合 FR-07。JSON 键顺序会被重排（值不丢）；原始 ZIP 中的未知条目内容和顺序保留，但重写后的 manifest/index 统一放到归档尾部。 |
| A12 | 编辑器 UI 框架 / 主题 | 只浅色 / 浅色+深色+跟随系统 | **提供浅色/深色切换（`深浅色` 按钮，Ctrl+Shift+D），默认浅色；未实现跟随系统** | GPUI 组件主题随切换即时更新；主题文件名与颜色值来自 GPUI Component 默认主题，未自定义品牌配色。 |

## B. 保存、可靠性与并发

| # | 决策点 | 当前选择 | 说明 / 风险 |
| :--- | :--- | :--- | :--- |
| B1 | 原子保存 | 写同目录临时文件 → `flush` + `sync_all` → 重新用本归档读取器打开、校验入口正文与 ZIP CRC → 才原子替换；替换前把原文件复制到应用数据目录备份 | 备份目录 `%LOCALAPPDATA%\MDZ Edit\backups\<文档路径哈希>\`，保留最近 5 份；临时文件在保存目录内只存在很短时间，正常/失败都会清理。 |
| B2 | 恢复稿 | 每次成功保存后，把最新完整归档复制到 `%LOCALAPPDATA%\MDZ Edit\recovery\<文档哈希>.mdz`；打开损坏文件失败时尝试恢复稿并提示 | 未命名文档自动保存会写 `recovery/untitled-<id>.mdz` 草稿，但**重启时不扫描未命名草稿**（待补）。没有保留多版本历史浏览 UI。 |
| B3 | 外部修改冲突 **需重点审核** | 保存前比较路径身份、长度、mtime 与 SHA-256；不一致则拒绝覆盖，界面显示冲突条：重新加载 / 另存为 / 确认覆盖 | 属于“保存时检测”；没有后台持续 watcher 在空闲时立即弹出提示。连续监控是后续工作。 |
| B4 | 并发模型 **需重点审核** | GPUI 主线程只做渲染/输入；打开、保存、转换、导出用 GPUI 后台执行器；自动保存用定时任务 + 后台写；图片解码由 GPUI 图片管线异步完成 | 还没有独立 Rayon 计算池/IO 池/优先级队列；多个大文件导入目前仍同步读盘（待优化）。当前并发是“多线程可用”，不是最终的高利用率调度器。 |
| B5 | 单实例 | 持有系统文件锁，第二进程将绝对路径写入临时文件，完成后重命名为 `inbox/*.json` | 监听目录变更并在后台读取，仅在无法监听时每 120 ms 检查一次。进程退出自动释放锁。 |
| B6 | 文档写锁 | 同一应用内同一路径只打开一个标签；保存单飞（`saving` 标志阻止并发保存） | 没有跨进程文件锁；两个不同应用副本同时写同一文件仍可能冲突，保存时会通过冲突检测提示。 |

## C. 文件、资源与导出

| # | 决策点 | 当前选择 | 说明 |
| :--- | :--- | :--- | :--- |
| C1 | 资源命名 | `<可读原名去非法字符>-<SHA-256 前 8 位>.<小写扩展名>`，图片进 `assets/images/`，其他附件进 `assets/files/` | 内容相同且同名时复用；冲突时自动加长哈希。可读原名会保留中文与连字符；空格转 `-`。 |
| C2 | 图片预览 | 把包内图片按内容哈希物化到 `%LOCALAPPDATA%\MDZ Edit\cache\assets\<文档哈希>\`，再用 GPUI `img()` 异步加载；读取图片尺寸后按 760 px 等比缩放。普通 `.md` 的相对路径图片直接按原路径显示，不写缓存 | 仅在应用缓存目录落盘，不在用户文档旁生成目录；PNG 与 SVG 均已由真实窗口截图验证；其他图片格式尚未逐一视觉测试。 |
| C3 | 插入资源位置 **需重点审核** | 通过“插入图片/附件”按钮、拖放文件、`Ctrl+Shift+V` 剪贴板图片或文件，资源加入包后在**文档末尾追加独立段落**（图片 `![alt](path)`，附件 `[name](path)`） | 尚未实现“在当前光标处精确插入”；剪贴板需显式快捷键/操作触发，没有拦截普通 `Ctrl+V` 的图片粘贴。 |
| C4 | 附件打开 | 点击附件卡片“打开”时把资源物化到 `cache/files/`，调用系统默认程序 | 对 `.md/.markdown` 附件在当前应用打开；PDF/Office 等交给系统关联程序；没有应用内 PDF 预览（PRD P1）。 |
| C5 | 导入旧 `.md` | `MdzDocument::from_plain_import` / 应用的“转为单文件”：扫描 Markdown 图片/链接，本地相对/绝对存在资源复制入包并改写仅新包副本链接；远程与缺失资源保留原链接并写入 `manifest.importWarnings` 提示 | 支持相对、绝对本地文件、URL 编码中文/空格；`../` 越出 Markdown 所在目录的相对路径会被警告且不导入；纯 `.md` 打开/保存不会自动转换。文件夹作为输入、`.zip` 重打包入口尚未做 UI。 |
| C6 | 导出 | 工具栏“导出为普通文档”选择文件夹，后台调用 `export_to_folder`；非空目录第一次拒绝，确认后覆盖同名文件、不删除其他文件；无“导出 .zip 副本”按钮 | 导出在后台执行；文件夹选择使用 GPUI 原生路径提示。HTML 导出（PRD P2）未实现。 |
| C7 | 普通 ZIP / 项目包 | `.zip` 若结构符合 MDZip 可直接作为 `.mdz` 打开；`mode: project` 会被读取并保留，但界面只编辑入口文档 | 多 Markdown 文件项目模式是 PRD P1，未实现项目树与逐篇编辑。 |
| C8 | Office 文档互转 | 通过 Craft 读写 DOC、DOCX。WPS 文字采用二进制兼容子集，正文范围依据单段 Unicode 文本位置生成。打开时仅导入新草稿，避免有损转换覆盖原件。导出从实时文本构建副本，按需调用本机 Word 或 WPS 输出 PDF。 |

## D. 交互、文案与桌面集成

| # | 决策点 | 当前选择 | 说明 |
| :--- | :--- | :--- | :--- |
| D1 | 主界面布局 | 顶部工具栏 + 自绘标签栏（GPUI `TabBar`）+ 左侧可收起大纲/文档信息栏 + 中央文稿区 + 底部状态栏 | 欢迎页居中提供新建/打开/快速打开与最近文档；工具栏把常用命令全部直接露出，没有隐藏到菜单。 |
| D2 | 快捷键 **需重点审核** | `Ctrl+N/O/S/Shift+S/W/Q/F/P/Shift+O/Shift+M/Shift+T/Shift+I/Shift+V/Z/Y/Shift+D`、`F1`、`Esc`；`Ctrl+Shift+M` 切源码模式、`Ctrl+Shift+O` 大纲、`Ctrl+Shift+D` 深浅色 | 没有自定义键位界面；没有完整原生菜单栏/右键上下文菜单；部分键（如 Esc 关闭浮层）在输入框聚焦时可能先被输入框处理。 |
| D3 | 快速打开 **需重点审核** | 仅索引“最近文档 + 当前活动文档同目录的 .mdz/.md/.markdown/.zip” | 不递归扫描工作区（PRD P1）；列表可用鼠标点击或 Enter 打开首项；没有 ↑↓ 高亮选择；候选上限 80 条。 |
| D4 | 查找替换 | 浮动查找条，不区分大小写计数与“全部替换” | 不支持大小写敏感/全词/正则选项，也没有逐个查找高亮/跳转；替换后更新内存并触发自动保存。 |
| D5 | 大纲 | 左侧显示标题按钮；点击进入对应块的源码编辑 | 不是只读跳转/滚动定位；源码模式下大纲暂时为空。 |
| D6 | 原生对话框 | 打开文件、插入资源和导出目录使用 GPUI 原生对话框。Windows 另存为用 IFileSaveDialog 提供格式菜单及覆盖确认 | 已实测“另存为”出现系统对话框，默认 `未命名.mdz`，保存生成合法 MDZ。文件夹选择与多选对话框遵循同一平台机制。 |
| D7 | 窗口关闭保护 | 点击系统关闭按钮时，如存在未保存标签则拦截关闭并弹出应用内“关闭未保存的文档”对话框（保存并关闭 / 不保存并关闭 / 取消） | 多标签时一次处理一个未保存标签，逐个确认。工具栏“关闭”/`Ctrl+W` 同样走该确认。 |
| D7b | 程序名称与产品形象 | 产品显示名 **MDZ Edit**，可执行文件 `mdzedit.exe`；界面副标题、欢迎页、关于与状态栏以图文混排 Markdown 编辑器呈现；工具栏使用“导出为普通文档”等编辑语义 | 内核仍遵循 MDZip 1.2.2 单文件文档格式，但不再用“解包导出/单文件 Markdown 工具”作为主视觉。内部 crate 名 `mdpack-core`/`mdpack-app` 与项目目录 `mdpack/` 暂留作工程标识。 |
| D7c | Windows 子系统与 Argus 对照 | Release 及普通调试构建使用 Windows GUI 子系统（`windows_subsystem = "windows"`）；仅 `driver` 自动化特性保留控制台 | 与 Argus `src-gpui/src/main.rs` 的 `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` 同一 Rust 机制；差异仅在条件按 `driver` 特性划分。修复旧版 console 子系统导致每次双击弹出终端窗口的问题；程序从未启动 cmd.exe。libpng 警告经复现确认来自 GPUI 原生库启动阶段（`gpui.lib` 含警告字符串），不是文档损坏；Release 无控制台不显示，仅调试 driver 终端可见；示例源图也已清理颜色辅助块。 |
| D8 | 明暗主题与材质 | 默认 GPUI Component 浅色；`深浅色` 按钮切换 `ThemeMode::Light/Dark` 并持久化到 `settings.json` | 未设置 Mica 材质、未实现跟随系统、未自定义字体/行宽/专注/打字机模式（PRD P1 之外的部分）。 |
| D9 | 托管、镜像与发布物 **需重点审核** | 仅 GitHub / 仅国内平台 / GitHub 主仓 + GitCode 国内镜像 | **GitHub（vorvyn/MDZ-Edit）主仓 + GitCode（gcw_kaRMzLd9/MDZ-Edit）国内镜像与发布页；双远端推送 main** | GitCode 国内访问稳定；v0.1.0 的 `mdzedit.exe`、便携包（`-portable.zip`）与安装包（`-setup.exe`）上传到 GitCode Releases 作为附件。`mdzedit.exe`、`dist/` 加入 `.gitignore` 并从后续 HEAD 移除跟踪，Git 历史只保留源码、文档、截图、示例与小脚本；旧提交历史不重写。v0.1.1 和 v0.2.0 由 GitHub Actions 发布便携版和安装版。自 v0.2.1 起，GitHub Actions 另提供独立的 `mdzedit.exe`，GitCode 逐字节镜像三份附件。 |

## Windows 发布

**每次功能更新都必须在同一提交中提升版本号，并在本次开发任务内完成 GitHub 和 GitCode 三份附件的发布及下载核验。** 无需等待额外的发布指令。纯文档修改仍需双端提交和核对，无需升版。开发前请阅读仓库中的 `docs/项目交接说明.md`。

1. 发布前同步更新 Cargo 版本、锁文件和中英文 README，将同一提交和版本标签推送至两端。GitHub Actions 使用同一份 Windows x64 程序制作便携版和安装版，将 `mdzedit.exe`、`MDZ-Edit-X.Y.Z-win-x64-portable.zip` 和 `MDZ-Edit-X.Y.Z-win-x64-setup.exe` 暂存在 `target/windows-packages/`，测试通过后一起发布到 GitHub Releases。
2. 等待 GitHub Release 就绪后，使用 `python packaging/sync-release.py vX.Y.Z` 同步三份附件。脚本校验 GitHub 附件的 SHA-256，并确认 ZIP 内的 `mdzedit.exe` 与独立程序逐字节一致。只用系统凭据管理器中的凭据。不得上传本机重新构建、重新压缩或改名的副本。
3. 正式发布物只放在 GitHub Releases 和 GitCode Releases，两个平台的文件必须逐字节一致。同步只在内存中进行。构建和测试使用 `target/` 下的临时产物，禁止向仓库根目录或 `dist/` 复制成品。以 GitHub 最新稳定版为准，同步后核对 GitCode 的 `release_status=latest` 及最新版本接口。任一端失败时保留已发布的 GitHub 文件，修复后重跑同步脚本，不重建、不移动标签。用 `--verify-only` 复核。
4. 本地 `packaging/build-release.ps1` 供开发验证及 Actions 构建使用。安装版按用户安装，首次仅勾选 `.mdz`，另可单选 `.md` 与 `.txt`。每类文件有独立的 ProgID，卸载时只移除当前副本拥有的注册。测试结果见[验证报告](docs/验证报告.md)。

## E. 尚未达到 PRD P0 的项目（如实列出）

以下条目当前仍未完成，需在后续迭代补齐；它们不影响已实现主链路编译和运行：

1. 完整图形化表格操作（增删行列、改单元格不改源码）、代码块语言下拉与高亮样式。
2. 在光标处精确插入图片/附件；直接 `Ctrl+V` 图片粘贴与拖放到光标位置。
3. 工作区文件夹树、全库搜索（P1），以及 `.zip` 重打包入口、从文件夹导入。
4. 持续外部修改监控（目前保存时检测）、未命名草稿重启恢复入口、历史版本浏览。
5. 真正的多核任务调度（Rayon 计算池/优先级/取消/背压）、后台图片缓存准备与后台导入。
6. 数学公式、Mermaid、脚注、front matter、提示块、YAML 扩展、富文本粘贴、HTML 导出、多窗口、拖出标签、项目模式等 P1/P2 功能。

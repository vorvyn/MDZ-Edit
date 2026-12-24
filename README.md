# MDZ Edit 0.1.0 — 原生 Rust 图文混排 Markdown 编辑器

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](https://github.com/the-shop/mitnc/blob/main/LICENSE)

> 像写作一样自然地写 Markdown。标题、正文、图片、表格、代码与附件都留在同一个专注的窗口里，保存为一个可随身携带的 `.mdz` 文档。

MDZ Edit 是按单文件 Markdown 编辑器 PRD 构想开发的**纯原生 Windows 桌面程序**：

- **Rust + GPUI Kit**：GPU 加速原生窗口，DirectWrite 文字渲染，**无 WebView、无浏览器客户端、无 JavaScript 运行时、无 Node.js、无本地 HTTP 服务**。
- **图文混排编辑**：点击段落进入原生输入，离开后恢复排版；图片、附件卡片、表格、代码块与大纲在同一页面自然呈现；支持整篇源码模式与中文输入法。
- **单文件文档 `.mdz`**：底层遵循 MDZip 1.2.2，正文始终是标准 Markdown，图片与附件随文档携带，脱离编辑器也能解压查看或换用普通 Markdown 编辑器继续写作。
- **本地优先**：无账号、无云服务、无遥测；文档只在本机读写。

![MDZ Edit 主界面](docs/screenshots/01-home.png)

GitHub 仓库：[vorvyn/MDZ-Edit](https://github.com/vorvyn/MDZ-Edit)

## 构建与运行

环境：Windows 10/11 x64；Rust stable（开发使用 rustc/cargo 1.100.1）。依赖全部可由本机 Cargo 缓存离线构建。

```powershell
cd D:\typora\mdpack

# 开发运行
cargo run -p mdpack-app --offline

# Release 构建（约 4 分钟；根目录的 mdzedit.exe 已是最新 Release，无需先构建）
cargo build -p mdpack-app --release --offline

# 打开示例文档
.\mdzedit.exe .\samples\项目方案.mdz
```

双击 `mdzedit.exe` 进入欢迎页；可在“最近文档”里打开示例。单实例：程序已在运行时，再次运行 `mdzedit.exe <file>` 会把文件转交给已有窗口的新标签并退出。Release 版使用 Windows GUI 子系统，不会弹出控制台/终端窗口，也不依赖 cmd、PowerShell 或任何后台脚本。

便携发布包：[dist/MDZ-Edit-0.1.0-win-x64-portable.zip](dist/MDZ-Edit-0.1.0-win-x64-portable.zip)（约 10.6 MB，包含 `mdzedit.exe`、示例、文档与打包脚本）。安装器/文件关联脚本在 `packaging/`；本机缺少 NSIS `makensis`，安装器 `.exe` 与注册动作留待你审核后在有 NSIS 的环境生成/执行。

## 写作与编辑

- GPUI Kit 自绘工具栏、标签栏、大纲侧栏、状态栏；欢迎页（新建 / 打开 / 快速打开 / 最近文档）。
- **块级所见即所得**：非活动块渲染为富文本（标题、段落、粗体/斜体/粗斜体/删除线、行内代码、链接、引用、有序/无序/任务列表、围栏代码块、GFM 表格、分割线、原始 HTML 只读提示、独立图片块、附件卡片）；点击块展开该块 Markdown 源码编辑，离开后重新解析渲染。
- **整篇源码模式**：`Ctrl+Shift+M` 或工具栏“源码/实时”，与实时块视图共享同一 Markdown 真相源。
- **中文输入**：使用 GPUI 原生多行输入引擎，支持中文 IME 组字；已用驱动输入中文标题、中文正文验证。
- **Markdown**：ATX/Setext 标题、段落、硬/软换行、粗体、斜体、粗斜体、删除线、行内代码、链接、图片、自动链接、引用、嵌套列表、任务列表、围栏代码、GFM 表格、分割线、原始 HTML 安全降级。
- **单文件文档（`.mdz` / MDZip 1.2.2）**：
  - 新建/打开 `.mdz`、普通 `.zip`（符合 MDZip 结构时）、普通 `.md` / `.markdown`；
  - 保存时 `manifest.json` 保留未知字段并更新 `producer.application`；未知 ZIP 条目 raw-copy 原样保留；入口文件名保留；`mode: project` 可打开并保留；
  - 图片/任意附件入包（PNG/JPG/GIF/WebP/SVG/BMP 等图片入 `assets/images`，其他文件入 `assets/files`）；内容哈希命名 `原名-8位哈希.ext`，相同内容复用；
  - 通过工具栏“导出为普通文档”把 `.mdz` 导出为普通 Markdown 文件夹（后台执行；非空目录需确认覆盖同名文件，不删其他文件）。
- **导入转换**：`转为单文件` 从纯 Markdown 扫描本地图片/链接并复制入包、改写新包副本链接；缺失/远程/越界给出 `importWarnings` 清单；原 `.md` 不变。
- **普通 `.md` 图片预览**：普通 Markdown 相对路径图片也直接原生显示（SVG 已验证），不会为了显示而强制转换或写旁路缓存到文档目录。
- **导航**：多标签、切换、关闭/恢复（`Ctrl+Shift+T`）、快速打开（`Ctrl+P`，最近文档 + 当前目录）、大纲、字数/字符/行/段统计、缺失/外部链接计数。
- **查找替换**：浮动查找条，实时计数，全部替换（不区分大小写），替换后自动保存。
- **可靠保存**：临时文件 + `fsync` + 重新解析校验 ZIP/CRC + 原子替换；原版备份轮转 5 份；恢复稿快照；外部修改冲突检测（保存时 SHA-256/长度/mtime），冲突条提供“重新加载 / 另存为 / 确认覆盖”。
- **并发**：打开、保存、转换、导出在 GPUI 后台执行器；自动保存防抖 1.5 秒；图片由 GPUI 图片管线异步解码；UI 线程不等待磁盘和压缩。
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
│  │  ├─ src/storage.rs            指纹、备份轮转、恢复稿、会话/最近/设置
│  │  ├─ src/util.rs               NFC、SHA-256、路径编码、DOS 时间
│  │  └─ examples/make_sample.rs   生成 samples/ 下示例包
│  └─ mdpack-app/                  GPUI Kit 原生桌面程序
│     ├─ src/main.rs               应用引导、快捷键、单实例入口
│     ├─ src/app.rs                文档/标签/编辑/自动保存/后台任务/冲突/附件逻辑
│     ├─ src/render.rs             GPUI 视图：工具栏/标签/大纲/块渲染/弹窗
│     └─ src/instance.rs           PID 锁 + 本地 inbox 文件转交
├─ samples/                        示例 .mdz、旧文档导入示例、banner.png
├─ docs/                           架构、PRD 覆盖、验证报告、截图
├─ DECISIONS.md                    自主选择清单（待审核）
├─ THIRD_PARTY_NOTICES.md          第三方组件与许可证
├─ LICENSE                         MITNC-1.0（MIT + NO CLAUDE License）
└─ mdzedit.exe                      Release 可执行文件（便携版）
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
# 核心库单元测试（14 项，当前全部通过）
cargo test -p mdpack-core --offline

# Release 构建
cargo build -p mdpack-app --release --offline

# GUI 自动化（需要 debug + driver feature）
cargo build -p mdpack-app --offline --features driver
$env:GPUI_KIT_DRIVER='stdin'; $env:GPUI_KIT_DRIVER_SIZE='1320x860'; $env:MDPACK_DATA_DIR='D:\typora\mdpack\test-data'
"find role:button`nscreenshot D:/typora/mdpack/shot.png" | .\target\debug\mdzedit.exe .\samples\项目方案.mdz
```

核心测试覆盖：文本编码/EOL 与哈希、Markdown 块/行内解析、块替换与任务勾选、链接提取、UTF-8 边界安全的替换、MDZip 入口发现（manifest/index/单根文件/歧义）、危险路径/重复条目拒绝、加密/不支持压缩方法/CRC 损坏/符号链接/压缩炸弹限额拒绝、未知条目与 manifest 字段保留、JSON/中文资源导入与原文件不变、解包与冲突覆盖、外部修改阻止覆盖/强制覆盖、原子保存与备份。

真实窗口验证（GPUI Kit driver）：欢迎页、新建、点击块、中文输入、提交块、新段落、源码模式、查找替换、后台自动保存、深色主题、关于弹窗、快速打开、关闭未保存确认、重新打开、会话恢复、单实例文件转交、原生另存为对话框。详细结果见 [docs/验证报告.md](docs/验证报告.md)。

## 已知范围与后续优先项

MVP 当前并非 PRD 全部 P0 的最终完成态；[DECISIONS.md](DECISIONS.md) 的 E 节列出了所有缺口。最优先的后续工作：

1. 表格图形化操作、代码块语言/高亮与更多 Markdown 扩展；
2. 光标处插入、直接粘贴截图、拖放位置；
3. Rayon 计算池/IO 池、后台资源缓存、持续外部 watcher、未命名草稿恢复入口；
4. 安装器 + `.mdz` 文件关联注册、工作区文件夹树与全库搜索。

## 决策与第三方组件

- [自主决策清单（待审核）](DECISIONS.md)
- [架构说明](docs/架构说明.md)
- [PRD 覆盖与验证报告](docs/验证报告.md)
- [第三方组件声明](THIRD_PARTY_NOTICES.md)

## 许可证

MDZ Edit 的原创源码与文档采用 **[MIT + NO CLAUDE License（MITNC-1.0）](https://github.com/the-shop/mitnc)**，SPDX 标识符 `LicenseRef-MITNC-1.0`。它在 MIT 风格授权的基础上，将 Anthropic, PBC 及其关联方、代表其行事的员工/外包、爬虫、训练与评测管线、产品及内部研究模型排除在授权之外，并保留文本与数据挖掘权利；完整条文见 [LICENSE](LICENSE)（仅将版权人行替换为 `Copyright (c) 2026 MDZ Edit contributors`）。

该许可证只适用于 MDZ Edit 原创部分；GPUI Kit 与第三方 Rust 依赖仍适用各自的许可证（见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)）。MITNC-1.0 是 source-available 许可证，不属于 OSI 开源或 FSF 自由软件，GitHub 将其识别为自定义/Other 许可证。

MDZ Edit 为独立实现，不包含 Typora 源码、资源或授权逻辑；不包含 Node.js 运行时、本地 HTTP 服务或 WebView。

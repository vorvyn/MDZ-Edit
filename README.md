# MDZ Edit · 单文件 Markdown 编辑器

**简体中文** · [English](README.en.md)　|　[Windows 下载](#windows-下载) · [示例文档](samples/湖畔手记.mdz) · [MITNC-1.0](LICENSE)

**MDZ Edit** 是一款原生 Windows 编辑器。用 Markdown 写正文，将插图和附件一起存进一个 `.mdz` 文件。分享文档时，只需发这一个文件。

MDZ Edit is a native Windows editor that keeps Markdown, images and attachments together in one portable file. [Read the English guide →](README.en.md)

![MDZ Edit 中文界面，左侧为大纲，正文中嵌有湖景插图](docs/screenshots/01-home.png)

**试一试**　打开[《湖畔手记》](samples/湖畔手记.mdz)，在左侧大纲选择「渡湖记录」，就能看到表格、任务清单和 CSV 附件。按 `Ctrl+Shift+M` 可以查看整篇 Markdown 源码。

- **边写边看**　点击段落编辑 Markdown，移开焦点后恢复排版。图片、表格、代码和附件都在正文里。
- **普通文本也能用**　直接编辑 `.md`、`.markdown` 和 UTF-8 `.txt`，也能将已有 Markdown 及本地资源另存成 `.mdz`。
- **文档留在本机**　无需登录，离线也能读写。Rust 和 GPUI Kit 驱动原生窗口，使用 DirectWrite 排版，无需 WebView、JavaScript 运行时或本地 HTTP 服务。

[GitHub 主仓](https://github.com/vorvyn/MDZ-Edit) · [GitCode 国内镜像](https://gitcode.com/gcw_kaRMzLd9/MDZ-Edit) · [第三方声明](THIRD_PARTY_NOTICES.md)

## Windows 下载

**v0.2.1** 会按每列最宽的表头或单元格调整表格列宽。在文档区按住 `Ctrl` 滚动鼠标滚轮可缩放文字，按 `Ctrl+0` 恢复默认字号。

国内推荐从 [GitCode Releases](https://gitcode.com/gcw_kaRMzLd9/MDZ-Edit/releases) 下载。[GitHub Releases](https://github.com/vorvyn/MDZ-Edit/releases) 提供相同文件。

| Windows 10/11 x64 | GitCode | GitHub | 使用方式 |
| --- | --- | --- | --- |
| 独立程序 | [下载 EXE](https://gitcode.com/gcw_kaRMzLd9/MDZ-Edit/releases/download/v0.2.1/mdzedit.exe) | [下载 EXE](https://github.com/vorvyn/MDZ-Edit/releases/download/v0.2.1/mdzedit.exe) | 直接运行 `mdzedit.exe`，无需安装。 |
| 便携版 | [下载 ZIP](https://gitcode.com/gcw_kaRMzLd9/MDZ-Edit/releases/download/v0.2.1/MDZ-Edit-0.2.1-win-x64-portable.zip) | [下载 ZIP](https://github.com/vorvyn/MDZ-Edit/releases/download/v0.2.1/MDZ-Edit-0.2.1-win-x64-portable.zip) | 解压到固定目录，运行 `mdzedit.exe`。包含示例和使用说明，首次启动不注册文件类型。 |
| 安装版 | [下载安装包](https://gitcode.com/gcw_kaRMzLd9/MDZ-Edit/releases/download/v0.2.1/MDZ-Edit-0.2.1-win-x64-setup.exe) | [下载安装包](https://github.com/vorvyn/MDZ-Edit/releases/download/v0.2.1/MDZ-Edit-0.2.1-win-x64-setup.exe) | 为当前用户安装，创建开始菜单入口，可选桌面快捷方式和文件关联。 |

三种下载方式使用同一份程序，默认共用当前用户的设置和历史记录。安装版默认位于 `%LOCALAPPDATA%\Programs\MDZ Edit`，升级前请关闭编辑器。从 Windows「已安装的应用」卸载时会保留个人文档、应用数据和编辑过的示例。

## 界面语言

在顶部打开[「语言 / Language」菜单](docs/screenshots/12-language.png)。

- **跟随系统 / System Default** 为初始选项。Windows 显示语言为简体中文时使用中文，繁体中文及其他语言使用英文。
- 选择 **简体中文** 或 **English** 可立即切换。编辑器会记住选择，重启后仍然有效。切换语言不会修改文档内容、文件名或已输入的查找词。
- 要恢复自动选择，点击「语言 → 跟随系统」。Windows 原生对话框中的系统按钮仍使用系统语言。

## 写作与编辑

- GPUI Kit 自绘工具栏、标签栏、大纲侧栏、状态栏；欢迎页（新建 / 打开 / 快速打开 / 最近文档）。
- **块级所见即所得**：非活动块渲染为富文本（标题、段落、粗体/斜体/粗斜体/删除线、行内代码、链接、引用、有序/无序/任务列表、围栏代码块、GFM 表格、分割线、原始 HTML 只读提示、独立图片块、附件卡片）；点击块展开该块 Markdown 源码编辑，离开后重新解析渲染。
- **整篇源码模式**：`Ctrl+Shift+M` 或工具栏“源码”，与排版视图编辑同一份 Markdown 文本。
- **缩放文字**　在文档区按住 `Ctrl`，滚轮向上放大、向下缩小，`Ctrl+0` 恢复默认字号。排版、源码和纯文本共用缩放设置，重启后保留。缩放不会修改文档内容。
- **表格列宽**　排版视图按每列最宽的表头或单元格分配空间。窗口变窄或字号放大时，较长的内容会自动换行。如果仍然放不下，可在表格上按住 `Shift` 滚动鼠标滚轮横向查看。超过一万行（含表头）或一万列的表格采用等宽列。
- **中文输入**：使用 GPUI 原生多行输入引擎，支持中文 IME 组字；已用驱动输入中文标题、中文正文验证。
- **Markdown**：ATX/Setext 标题、段落、硬/软换行、粗体、斜体、粗斜体、删除线、行内代码、链接、图片、自动链接、引用、嵌套列表、任务列表、围栏代码、GFM 表格、分割线、原始 HTML 安全降级。
- **单文件文档（`.mdz`）**：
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

## Word、WPS 与 PDF

选择 **文件 → 另存为 Word / WPS / PDF…**，或按 `Ctrl+Shift+S` 后选择保存类型。导出包含当前编辑内容，原标签仍编辑原文档。导出副本不会清除未保存标记。

| 保存类型 | 本机要求与范围 |
| --- | --- |
| Word 文档 `.docx` | 内置转换。推荐给需要继续排版的 Word 和 WPS 用户。 |
| Word 97–2003 `.doc` | 内置二进制写入，无需安装 Office。 |
| WPS 文字 `.wps` | 内置二进制兼容模式，支持与 Word 共用的图文结构。金山专有扩展不保证保留，尚未在 WPS 桌面端验证。 |
| PDF `.pdf` | 通过 Windows PowerShell 调用本机支持自动化的 Microsoft Word 或 WPS 文字。仅在导出 PDF 时调用，使用临时生成的无宏 DOCX。 |

标题、行内样式、列表、代码、表格和常见插图会随副本导出。图片来自 MDZ 包内或 Markdown 文件所在目录及其子目录。远程、缺失或无法转换的图片显示替代文字。普通附件保留链接文字，附件原件请随 MDZ 分享。

**导入**时，通过“打开”或拖放选择 `.doc`、`.docx` 或兼容的金山 `.wps` 文档。编辑器将正文、标题、常用格式、简单表格和支持的图片转为新的 MDZ 草稿。按 `Ctrl+S` 选择保存位置。原文件不会被自动保存改写。导入上限为 64 MiB，不支持加密文档或 Microsoft Works 文件。复杂版式、页眉页脚、批注、宏和嵌入对象可能丢失，请保留原件。

## 界面截图

以下画面均来自 MDZ Edit 的原生窗口。从[欢迎页](docs/screenshots/00-welcome.png)打开文档后，点击大纲标题可以跳转到相应位置。

| 表格、任务和附件 | 源码模式 |
| :---: | :---: |
| ![渡湖记录、任务清单和 CSV 附件](docs/screenshots/02-sample.png) | ![整篇 Markdown 源码](docs/screenshots/05-source.png) |
| **深色主题** | **查找与替换** |
| ![深色主题下的湖畔手记](docs/screenshots/06-dark.png) | ![查找北岸并显示匹配数](docs/screenshots/04-find.png) |
| **普通 Markdown 的相对路径图片** | **转为单文件后的图片与附件** |
| ![从相邻文件夹加载 SVG](docs/screenshots/08-plain-md.png) | ![导入到 MDZ 的图片和 PDF](docs/screenshots/03-imported.png) |

编辑后关闭未保存的标签时，可以[保存、放弃或取消关闭](docs/screenshots/07-close-dialog.png)。

## 文件关联

![MDZ Edit 应用图标和 MDZ、MD、TXT 文件图标](docs/screenshots/13-icons.png)

MDZ Edit 用折角单页和带向下箭头的 M 表示单文件 Markdown。Windows 程序、安装器、编辑器标签和最近列表使用同一套图标。设置 MDZ Edit 为默认应用后，资源管理器可按文件类型显示蓝色 `.mdz`、青绿色 `.md` 或灰蓝色 `.txt` 图标。旧版便携用户替换程序后可重新应用一次文件关联。

安装时或在 [文件 → 文件关联…](docs/screenshots/09-file-menu.png) 中[选择文件类型](docs/screenshots/10-association.png)。首次默认勾选 `.mdz`，`.md` 和 `.txt` 各自可选。安装版升级时沿用该副本已有的关联。选项只添加到当前用户的「打开方式」，如需默认双击打开，请在 Windows「默认应用」中按扩展名选择 MDZ Edit。

便携版移动后请重新注册。取消勾选并应用可移除该副本的关联。也可以按需组合命令行参数，省略的扩展名保持原样。

```powershell
.\mdzedit.exe --register-mdz --register-md --register-txt
.\mdzedit.exe --unregister-md --unregister-txt
```

`.txt` 文件直接进入纯文本编辑，保留 Markdown 标点、UTF-8 BOM 和原有的 LF 或 CRLF 换行。请使用 UTF-8 编码的文本文件，其他编码需先转换。

## 检查更新

从「视图 → 检查更新…」进入，也可按 `F1` 后点击「检查更新」。

- 启动 15 秒后在后台同时查询 GitCode 和 GitHub。成功检查后 24 小时内跳过自动检查。可在检查窗口取消自动检查，随时手动重试。
- 只比较正式发布的版本。发现新版后，先确定最高版本，再并行读取对应下载文件的前 64 KiB，推荐本次用时最短的可用来源。测速结果会随网络变化。[查看模拟升级截图](docs/screenshots/14-updates.png)
- 状态栏提示可用的新版本。点击下载按钮后，默认浏览器会打开安装版 EXE 或便携版 ZIP。下载由用户确认，编辑器不会自行安装或重启。如果附件尚未就绪，可先查看发布页。
- 检查只访问公开的版本信息和发行文件，无需登录。文档内容、文件名、历史记录和本地路径均留在本机。

## 文件格式与规范来源

MDZ Edit 参考 [MDZip 1.2.2 文件格式规范](https://github.com/mdzip-project/mdzip-spec/blob/v1.2.2/SPEC.md)，用 Rust 独立实现 `.mdz` 的读写。文档把正文 `index.md`、清单 `manifest.json` 和引用的资源放进同一个 ZIP。用常见解压工具即可取出正文和资源。

当前重点支持单文档。打开 `project` 模式的文档包时，只编辑入口文件。当前读取器还要求已有清单中的 `spec.name` 为 `mdzip-spec`，上游规范允许省略该字段。

规范文档版权归 MDZip contributors 所有，采用 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/deed.zh-hans)。MDZ Edit 的原创代码和文档采用 [MITNC-1.0](LICENSE)。两者各自适用，详见[第三方声明](THIRD_PARTY_NOTICES.md)。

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
.\target\release\mdzedit.exe .\samples\湖畔手记.mdz
```

双击 `mdzedit.exe` 时优先恢复上次正在编辑的标签。没有会话时显示最近打开的文档。再次启动并传入文件路径，已有窗口会接收文件并切换到相应标签。

### 构建与发布 Windows 版本

构建机还需 PowerShell 7.2+ 和 NSIS 3。安装编译工具可用 `winget install -e --id NSIS.NSIS`。普通用户直接下载以上任一版本即可。

```powershell
pwsh -File .\packaging\build-release.ps1
```

独立程序、便携版 ZIP 和安装包暂存在 `target/windows-packages/`。可用 `-MakeNsis` 指定编译器路径，依赖已缓存时可加 `-Offline`。

推送与 Cargo 版本匹配的 `v<版本号>` 标签会触发 [Windows 发布工作流](https://github.com/vorvyn/MDZ-Edit/blob/main/.github/workflows/windows-release.yml)。自 v0.2.1 起，工作流用同一份 `mdzedit.exe` 制作便携版和安装版，运行测试并检查安装、覆盖升级与卸载，再将三份附件上传至同一 GitHub Release。普通分支提交不触发发布。

**正式发布只用 GitHub Actions 构建一次。** 向两个仓库推送同一版本标签，等待 GitHub Release 发布完成后，在已配置 Git Credential Manager 的电脑上运行以下命令（Python 3.11+ 和 requests，把标签换成实际版本）。

```powershell
python -m pip install requests
python packaging/sync-release.py v0.2.1
```

脚本核对两端标签和 GitHub 附件的 SHA-256，确认便携 ZIP 中的 `mdzedit.exe` 与独立程序完全一致，再将原文件上传至 GitCode。相同附件会跳过，冲突时停止。脚本从两端公开链接下载三份附件，在内存中逐字节比对，并核对 GitCode 最新版标记。追加 `--verify-only` 可只读核对。正式下载仅通过 GitHub Releases 和 GitCode Releases 提供，项目根目录和 `dist/` 不存放发布副本。

## 启动与性能测试

文件读取和窗口初始化并行执行。标签按原顺序恢复，当前标签优先。编辑器只排版可见块和邻近块，预览图片按需在后台解压，附件卡片直接显示 ZIP 目录中的大小。

```powershell
cargo build -p mdpack-app --features driver --locked
python scripts/benchmark_open.py --runs 7
```

可选参数 `--before <旧版驱动程序路径>` 用于交替对比两版。脚本使用 Python 3.11+ 标准库，在 `target` 内创建独立测试目录并打开真实窗口。计时到可见的新建按钮或首个大纲标题，文件转交从第二个进程启动算起。测试包含空白窗口、示例文档、单实例转交、12 标签恢复和带 16 MiB 附件的 500 段文档。此指标不包含所有图片解码完成的时间。

## 工程结构

```text
MDZ-Edit/
├─ README.md / README.en.md       中英文使用说明与截图
├─ Cargo.toml / Cargo.lock
├─ crates/
│  ├─ mdpack-core/                 无 UI 的核心库
│  │  ├─ src/zip.rs                防御性 ZIP reader/writer（STORE/DEFLATE、CRC、限额）
│  │  ├─ src/mdz.rs                MDZip 1.2.2：manifest/入口发现/安全路径/原子保存/导入/解包
│  │  ├─ src/markdown.rs           无损块/行内解析、链接提取、统计、替换
│  │  ├─ src/i18n.rs               语言偏好、Windows 显示语言判断和双语文案
│  │  ├─ src/storage.rs            指纹、备份轮转、恢复稿、会话/最近/设置
│  │  ├─ src/util.rs               NFC、SHA-256、路径编码、DOS 时间
│  │  └─ examples/make_sample.rs   生成项目方案与旧文档导入示例
│  └─ mdpack-app/                  GPUI Kit 原生桌面程序
│     ├─ assets/ 和 build.rs       SVG 源文件、多尺寸图标生成和 Windows 资源编译
│     ├─ src/update.rs             版本检测、安装类型识别与下载测速
│     ├─ src/main.rs               应用引导、快捷键、单实例入口
│     ├─ src/app.rs                文档/标签/编辑/自动保存/后台任务/冲突/附件逻辑
│     ├─ src/render.rs             GPUI 视图：工具栏/标签/大纲/块渲染/弹窗
│     ├─ src/association.rs        Windows 当前用户 .mdz / .md / .txt 文件关联
│     └─ src/instance.rs           系统文件锁与转交目录通知
├─ packaging/                      Windows 构建、安装、发布同步与验收测试
├─ target/windows-packages/        三份发布附件的临时目录（已忽略）
├─ scripts/test_language.py         语言菜单、设置持久化与未保存文本回归测试
├─ scripts/test_editor.py           表格列宽、换行、滚轮缩放与恢复测试
├─ scripts/benchmark_open.py        启动与打开文档的对比测试
├─ samples/                        中英文湖畔手记、项目方案和导入示例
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
python scripts/test_language.py
python scripts/test_editor.py
$env:GPUI_KIT_DRIVER='stdin'
$env:GPUI_KIT_DRIVER_SIZE='1320x860'
$env:MDPACK_DATA_DIR=Join-Path $PWD 'target\driver-data'
"wait 1000`nfind role:button`nscreenshot target/smoke.png" | .\target\debug\mdzedit.exe .\samples\湖畔手记.mdz
```

核心测试覆盖：文本编码/EOL 与哈希、Markdown 块/行内解析、块替换与任务勾选、链接提取、UTF-8 边界安全的替换、MDZip 入口发现（manifest/index/单根文件/歧义）、危险路径/重复条目拒绝、加密/不支持压缩方法/CRC 损坏/符号链接/压缩炸弹限额拒绝、未知条目与 manifest 字段保留、JSON/中文资源导入与原文件不变、解包与冲突覆盖、外部修改阻止覆盖/强制覆盖、原子保存与备份。

真实窗口验证（GPUI Kit driver）：欢迎页、新建、点击块、中文输入、提交块、新段落、源码模式、查找替换、后台自动保存、深色主题、关于弹窗、快速打开、关闭未保存确认、重新打开、会话恢复、单实例文件转交、原生另存为对话框。详细结果见 [docs/验证报告.md](docs/验证报告.md)。

## 已知范围与后续优先项

[开发任务与验收条件](docs/开发任务.md)

[DECISIONS.md](DECISIONS.md) 的 E 节列出了尚未实现的功能。下列工作优先级较高。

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

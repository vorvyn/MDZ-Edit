# MDZ Edit · Single-file Markdown editor

[简体中文](README.md) · **English**　|　[Windows downloads](#windows-downloads) · [Sample document](samples/Lake-Journal.mdz) · [MITNC-1.0](LICENSE)

**MDZ Edit** is a native Windows editor that keeps Markdown, illustrations and attachments in one `.mdz` file. Send a field report to a colleague and the illustrations and data travel with it. There is no separate image folder to keep in sync.

![MDZ Edit showing a field journal, the document outline and an illustration of a mountain lake](docs/screenshots/en/01-home.png)

**Try it out.** Open the [Lake Journal sample](samples/Lake-Journal.mdz). Select **The crossing** in the outline to see a table, a checklist and the attached CSV file. Press `Ctrl+Shift+M` to read the Markdown behind the page.

- **Edit in place.** Click a paragraph to edit its Markdown. Move to another block to see the formatted result alongside images, tables and code.
- **Keep your existing files.** Edit `.md`, `.markdown` and UTF-8 `.txt` directly. You can also save a copy of a Markdown document with its local resources bundled inside.
- **Work offline.** Documents stay on your computer. The Rust and GPUI Kit desktop app uses DirectWrite for text and needs no account, WebView, JavaScript runtime or local HTTP server.

[GitHub repository](https://github.com/vorvyn/MDZ-Edit) · [GitCode mirror](https://gitcode.com/gcw_kaRMzLd9/MDZ-Edit) · [Third-party notices](THIRD_PARTY_NOTICES.md)

## Windows downloads

**Version 0.2.1** sizes each table column to its widest header or cell. Hold `Ctrl` and scroll over the document to zoom the text. Press `Ctrl+0` to reset.

| Windows 10 or 11, x64 | GitHub | GitCode | Getting started |
| --- | --- | --- | --- |
| Standalone EXE | [Download EXE](https://github.com/vorvyn/MDZ-Edit/releases/download/v0.2.1/mdzedit.exe) | [Download EXE](https://gitcode.com/gcw_kaRMzLd9/MDZ-Edit/releases/download/v0.2.1/mdzedit.exe) | Run `mdzedit.exe` directly without installing it. |
| Portable ZIP | [Download ZIP](https://github.com/vorvyn/MDZ-Edit/releases/download/v0.2.1/MDZ-Edit-0.2.1-win-x64-portable.zip) | [Download ZIP](https://gitcode.com/gcw_kaRMzLd9/MDZ-Edit/releases/download/v0.2.1/MDZ-Edit-0.2.1-win-x64-portable.zip) | Extract the archive to a permanent folder and run `mdzedit.exe`. File associations are opt-in. |
| Installer EXE | [Download installer](https://github.com/vorvyn/MDZ-Edit/releases/download/v0.2.1/MDZ-Edit-0.2.1-win-x64-setup.exe) | [Download installer](https://gitcode.com/gcw_kaRMzLd9/MDZ-Edit/releases/download/v0.2.1/MDZ-Edit-0.2.1-win-x64-setup.exe) | Install for the current Windows user. Choose a desktop shortcut and file types during setup. |

[GitHub Releases](https://github.com/vorvyn/MDZ-Edit/releases) and [GitCode Releases](https://gitcode.com/gcw_kaRMzLd9/MDZ-Edit/releases) host all three files. GitCode is the recommended mirror in mainland China.

All three options use the same executable and share the current user's settings and recent files. The default installation folder is `%LOCALAPPDATA%\Programs\MDZ Edit`. Close the editor before upgrading. Uninstalling through **Installed apps** leaves personal documents, application data and edited samples in place.

## Interface language

Open the [Language menu](docs/screenshots/en/12-language.png) on the toolbar.

- **System Default** selects Simplified Chinese on Windows systems with a Simplified Chinese display language. All other display languages use English.
- Choose **English** or **简体中文** to switch immediately. The choice persists across restarts. Changing the language leaves unsaved text, filenames and search terms intact.
- Choose **Language → System Default** to follow Windows again. Native file dialogs use the Windows display language.

## Writing and editing

| To do this | Use |
| --- | --- |
| Switch between formatted blocks and the whole Markdown source | **Source** or `Ctrl+Shift+M` |
| Zoom document text in or out | Hold `Ctrl` and scroll up or down over the document. Press `Ctrl+0` to reset. |
| Jump to a heading | Select it in **Outline**. Toggle the panel with `Ctrl+Shift+O` |
| Search recent files and the current folder | `Ctrl+P` |
| Find text and replace all matches | `Ctrl+F` |
| Add a local image or an attachment | `Ctrl+Shift+I` or drag a file into the editor |
| Paste an image or file from the clipboard | `Ctrl+Shift+V` |
| Reopen the last closed tab | `Ctrl+Shift+T` |
| Switch themes | `Ctrl+Shift+D` |

Formatted text, Markdown source and plain text share the same zoom setting. It persists across restarts and leaves the document unchanged.

Each table column fits its widest header or cell. Longer entries wrap when you narrow the window or increase the font size. If the table still extends past the edge, hold `Shift` and scroll over it to move horizontally. Tables with more than 10,000 rows (including the header) or 10,000 columns use equal widths.

The editor displays headings, inline styles, links, quotes, nested lists, tasks, fenced code, tables and horizontal rules. It treats raw HTML as read-only content. The text input supports Chinese IME composition. The outline and status bar show document counts and resource status.

**Convert a folder of notes.** Open a Markdown file and choose **File → Convert to MDZ…**. The editor copies local images and linked files into the new document and adjusts the links in that copy. The original Markdown file stays intact. Review `importWarnings` in the manifest for resources that could not be imported.

**Take a document back to a folder.** Choose **File → Export as Markdown…**. The editor asks before replacing files with matching names in a nonempty folder and keeps unrelated files. You can also preview relative images while editing a plain Markdown file directly.

**Save and recover.** Autosave waits 1.5 seconds after editing stops. A save writes a temporary file and checks it before replacing the original. For MDZ files this includes ZIP and CRC checks. The editor keeps up to five backups and writes recovery snapshots. If the file changed on disk, choose whether to reload, save a copy or confirm an overwrite.

## Word, WPS and PDF

Choose **File → Export Word / WPS / PDF…** or press `Ctrl+Shift+S` and select the file type. The copy includes edits still in progress. Your tab keeps its original file and save status.

| Format | Requirements and scope |
| --- | --- |
| Word `.docx` | Built in. Recommended for further editing in Word or WPS Writer. |
| Word 97–2003 `.doc` | Built-in binary writer. No Office installation needed. |
| WPS Writer `.wps` | Built-in binary compatibility mode for content shared with Word. Proprietary extensions may be lost. Desktop WPS verification is pending. |
| PDF `.pdf` | Uses Windows PowerShell and a local installation of Microsoft Word or WPS Writer with automation enabled. Only PDF export starts Office, using a newly generated macro-free DOCX. |

Exports include headings, inline formatting, lists, code, tables and common images from the MDZ package or the Markdown file's folder and subfolders. Remote, missing or unsupported pictures use alt text. Attachment links keep their labels. Share the MDZ file to include the attachments themselves.

**Import** a `.doc`, `.docx` or compatible Kingsoft `.wps` file through Open or drag and drop. Body text, headings, common formatting, simple tables and supported pictures become an unsaved MDZ draft. Press `Ctrl+S` to choose a destination. Autosave leaves the source file intact. The input limit is 64 MiB. Encrypted documents and Microsoft Works files are unsupported. Keep the original for complex layout, headers, footers, comments, macros and embedded objects.

## Screenshots

These screenshots come from the running Windows app. Start on the [welcome screen](docs/screenshots/en/00-welcome.png), open the sample and use the outline to explore the document.

| Table, checklist and attachment | Markdown source |
| :---: | :---: |
| ![The crossing with a checklist and an attached CSV](docs/screenshots/en/02-sample.png) | ![The Markdown source for the lake journal](docs/screenshots/en/05-source.png) |
| **Dark theme** | **Find and replace** |
| ![Lake Journal in the dark theme](docs/screenshots/en/06-dark.png) | ![Finding North in the journal](docs/screenshots/en/04-find.png) |
| **Local image in plain Markdown** | **Image and attachment after conversion** |
| ![Shoreline notes referencing a local illustration](docs/screenshots/en/08-plain-md.png) | ![The illustration and CSV embedded in an MDZ document](docs/screenshots/en/03-imported.png) |

When closing a modified tab, you can [save, discard the changes or cancel](docs/screenshots/en/07-close-dialog.png).

## File associations

![Application icon followed by MDZ, MD and TXT file icons](docs/screenshots/13-icons.png)

A folded page and an M ending in a downward arrow represent single-file Markdown. The same artwork appears in the Windows executable, installer, tabs and recent files. The document icons use blue for `.mdz`, teal for `.md` and slate for `.txt`.

Use the installer or [File → File Associations…](docs/screenshots/en/09-file-menu.png) to [select file types](docs/screenshots/en/10-association.png). Only `.mdz` starts checked. You can select `.md` and `.txt` independently. Upgrades retain the choices for the installed copy.

Registration adds MDZ Edit to **Open with** for the current user. Choose it in Windows **Default apps** to use it on double-click and show its document icons. After moving a portable copy or replacing a build with older icons, apply the associations again.

```powershell
.\mdzedit.exe --register-mdz --register-md --register-txt
.\mdzedit.exe --unregister-md --unregister-txt
```

Omitted file types keep their existing settings. Plain text mode preserves Markdown punctuation, a UTF-8 BOM if present and the original LF or CRLF line endings. Convert other encodings to UTF-8 before opening.

## Check for updates

Choose **View → Check for Updates…** or press `F1` and click **Check for Updates**. [See an example with a simulated older build](docs/screenshots/en/14-updates.png).

- Automatic checks start 15 seconds after launch. A successful check postpones the next automatic check for 24 hours. You can disable automatic checks and still check manually.
- MDZ Edit queries GitCode and GitHub in parallel. It compares stable releases first, then times the first 64 KiB of the matching package from each available source for the newest version.
- The status bar announces an update. Click to review the recommendation, then open the installer or ZIP download in your browser. If neither package is reachable, the release page is available instead.
- Checks use public release information and package samples. Your documents, filenames, local paths and history stay on the device. Updates require your approval to download and install.

## File format and attribution

MDZ Edit uses the [MDZip 1.2.2 file format specification](https://github.com/mdzip-project/mdzip-spec/blob/v1.2.2/SPEC.md) as an interoperability reference. Its Rust implementation reads and writes `.mdz` archives. A new document stores `index.md`, `manifest.json` and its `assets/` in a ZIP archive. A standard ZIP tool can extract the Markdown and resources.

The editor focuses on single documents. In a `project` archive it edits the entry document and preserves the project mode. If a manifest is present, this reader currently expects `spec.name` to be `mdzip-spec`. The upstream format permits omission of that field.

The specification is © 2026 MDZip contributors, licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). MDZ Edit's original code and documentation are licensed separately under [MITNC-1.0](LICENSE). See [Third-party notices](THIRD_PARTY_NOTICES.md).

## Build and run

Install Visual Studio Build Tools with **Desktop development with C++**, the x64 MSVC tools and a Windows SDK that includes `fxc.exe`. Install the stable `x86_64-pc-windows-msvc` Rust toolchain with rustup. Open a new PowerShell window in the repository root.

```powershell
cargo fetch --locked --target x86_64-pc-windows-msvc
cargo run -p mdpack-app --locked
cargo build -p mdpack-app --release --locked
.\target\release\mdzedit.exe .\samples\Lake-Journal.mdz
```

The first build needs network access to fetch dependencies. Once cached, add `--offline` to the Cargo commands. The development environment uses Rust and Cargo 1.100.1.

On launch, MDZ Edit restores the last session or shows recent files. Opening another document from Explorer forwards it to the running instance.

### Build and publish for Windows

Install PowerShell 7.2 or later and NSIS 3 on the build machine. You can install NSIS with `winget install -e --id NSIS.NSIS`.

```powershell
pwsh -File .\packaging\build-release.ps1
```

The build stages the standalone executable, portable ZIP and installer in `target/windows-packages/`. Use `-MakeNsis` to specify the NSIS compiler or `-Offline` for cached dependencies.

A `v<version>` tag matching the Cargo version triggers the [Windows release workflow](https://github.com/vorvyn/MDZ-Edit/blob/main/.github/workflows/windows-release.yml). Starting with v0.2.1, the workflow packages the same `mdzedit.exe` in the portable ZIP and the installer. It tests the editor and the installation lifecycle, then publishes all three files to GitHub Releases. Push the same tag to both repositories. Once GitHub Actions has published the release, run the following from a computer with Git Credential Manager, Python 3.11+ and requests. Substitute the actual tag.

```powershell
python -m pip install requests
python packaging/sync-release.py v0.2.1
```

GitHub Actions is the sole source of release binaries. The script checks both tags and the SHA-256 digest of each GitHub download. It confirms that the standalone executable matches `mdzedit.exe` inside the portable ZIP, uploads the original files to GitCode and compares the public downloads from both sites byte for byte. Matching assets are skipped and conflicts stop the sync. The script checks the latest stable release badge and compares the files in memory. Use `--verify-only` for a read-only check. Release binaries are distributed exclusively through GitHub Releases and GitCode Releases. No copies are written to the repository root or `dist/`.

## Startup and performance

Document loading runs alongside window initialization. Session restore prioritizes the active document while keeping tabs in their original order. The editor lays out visible and nearby blocks, loads images on demand and reads attachment sizes from ZIP metadata.

```powershell
cargo build -p mdpack-app --features driver --locked
python scripts/benchmark_open.py --runs 7
```

The benchmark uses Python 3.11 or later and creates isolated test data under `target/`. It measures startup, opening a sample, forwarding a document to a running instance, restoring 12 tabs and opening a 500-paragraph document with a 16 MiB attachment. Timing ends when the New Document button or first outline item is visible. Some images may still be loading. Use `--before <path>` with an older driver build to alternate between two executables.

## Project layout

| Location | Responsibility |
| --- | --- |
| `crates/mdpack-core/src/zip.rs` and `mdz.rs` | ZIP reading and writing, CRC checks, size limits, entry selection, manifest handling, import and export |
| `crates/mdpack-core/src/markdown.rs` | Block and inline parsing, links, text statistics and replacement |
| `crates/mdpack-core/src/i18n.rs` and `storage.rs` | Windows UI language, translated strings, settings, recent files, backups and recovery |
| `crates/mdpack-app/src/main.rs`, `app.rs` and `render.rs` | GPUI Kit windows, tabs, editing, document operations, menus and dialogs |
| `crates/mdpack-app/src/association.rs`, `instance.rs` and `update.rs` | Windows file types, single-instance forwarding and update checks |
| `crates/mdpack-app/assets/` and `build.rs` | Original SVG icons and Windows resources |
| `packaging/` | Standalone executable, portable archive, NSIS installer, release sync and installation tests |
| `samples/` and `docs/` | Example documents, design notes, test results and localized screenshots |

Image files are stored in `assets/images/` and attachments in `assets/files/`. The writer adds a short content hash to each new filename and reuses identical resources. It preserves the original entry path, unknown manifest fields and untouched ZIP entries. Backup and recovery data live under `%LOCALAPPDATA%\MDZ Edit`.

## Tests

```powershell
cargo test --workspace --locked
cargo build -p mdpack-app --features driver --locked
python scripts/test_language.py
python scripts/test_editor.py
```

The tests cover Markdown editing, encoding and line endings, links, ZIP integrity and path validation, archive entry selection, import, preservation of unknown data, save conflicts, associations, single-instance forwarding and update selection. The language test checks the running Windows app, including unsaved text and keyboard shortcuts.

To capture a native frame, run the following in a separate PowerShell session after building with `--features driver`.

```powershell
$env:GPUI_KIT_DRIVER='stdin'
$env:GPUI_KIT_DRIVER_SIZE='1090x708'
$env:MDPACK_DATA_DIR=Join-Path $PWD 'target\driver-data-en'
New-Item -ItemType Directory -Force -Path $env:MDPACK_DATA_DIR | Out-Null
'{"language":"en","auto_check_updates":false}' | Set-Content -Encoding utf8 (Join-Path $env:MDPACK_DATA_DIR 'settings.json')
"wait 1000`nscreenshot target/smoke-en.png" | .\target\debug\mdzedit.exe .\samples\Lake-Journal.mdz
```

## Limitations and project notes

Visual table editing, code highlighting, precise drop placement, external file watching, untitled draft recovery, a workspace tree and full-text workspace search are planned. The [task list](docs/开发任务.md), [design decisions](DECISIONS.md), [architecture notes](docs/架构说明.md) and [validation report](docs/验证报告.md) are in Chinese.

## License

Press `F1` or choose **View → [About MDZ Edit](docs/screenshots/en/11-about.png)** to read the license and third-party notices offline. Both texts are embedded in the executable.

MDZ Edit's original code, documentation and artwork use the **[MIT + NO CLAUDE License (MITNC-1.0)](LICENSE)**, identified as `LicenseRef-MITNC-1.0`. This is a custom source-available license. It excludes the parties and uses defined in Section 2, including Anthropic and specified affiliates, agents, systems and models. It also reserves text and data mining rights. Read the [complete terms](LICENSE) before reuse.

GPUI Kit and other dependencies retain their respective licenses. For their terms and the MDZip specification credit, see [Third-party notices](THIRD_PARTY_NOTICES.md).

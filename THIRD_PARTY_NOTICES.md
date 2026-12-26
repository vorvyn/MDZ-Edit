# MDZ Edit Third-Party Notices

MDZ Edit is an independent Rust implementation; it contains no Node.js runtime, no web server, no WebView and no JavaScript rendering engine. It links the following open-source Rust crates and embeds GPUI Kit assets/icons. Exact versions and transitive dependencies are pinned in `Cargo.lock`.

## MDZip file format / MDZip 文件格式

[MDZip File Format Specification v1.2.2](https://github.com/mdzip-project/mdzip-spec/blob/v1.2.2/SPEC.md)

Copyright (c) 2026 MDZip contributors

[Upstream license](https://github.com/mdzip-project/mdzip-spec/blob/v1.2.2/LICENSE) · [Creative Commons Attribution 4.0 International (CC BY 4.0)](https://creativecommons.org/licenses/by/4.0/)

MDZ Edit independently implements reading and writing single-document `.mdz` archives in Rust. We reference the specification for interoperability. The distribution does not include the upstream specification text, schema, or example archives. CC BY 4.0 applies to the specification. MDZ Edit's original work is licensed separately under MITNC-1.0. This reference does not imply endorsement by the MDZip contributors.

MDZ Edit 参考上述规范，用 Rust 独立实现 `.mdz` 单文档的读写。发行包未收录上游规范原文、Schema 或示例压缩包。规范文档采用 CC BY 4.0，MDZ Edit 的原创部分采用 MITNC-1.0。引用规范不代表 MDZip 贡献者为本项目背书。

## Direct dependencies

| Crate | Version | Used for | License |
| :--- | :--- | :--- | :--- |
| `gpui-kit` (includes GPUI 0.3.0, `gpui-base`, `gpui-component`, `gpui-kit-assets`) | 1.1.0 / 0.3.0 | Native GPU UI, text editing, themes, icons, native file dialogs, driver | Apache-2.0 / MIT (see upstream crates; GPUI Component ships Apache-2.0 license text) |
| `serde` / `serde_json` | 1.0.230 / 1.0.157 | Manifest, session/recent/settings serialization | MIT OR Apache-2.0 |
| `flate2` | 1.1.11 | DEFLATE/ZIP entry compression & decompression | MIT OR Apache-2.0 |
| `crc32fast` | 1.5.6 | ZIP CRC-32 integrity checks | MIT OR Apache-2.0 |
| `sha2` | 0.11.3 | File/resource content hashing (SHA-256) | MIT OR Apache-2.0 |
| `time` | 0.3.55 | Backup file timestamps, DOS time encoding | MIT OR Apache-2.0 |
| `dirs` | 6.0.0 | Windows application data / documents directory discovery | MIT OR Apache-2.0 |
| `icu_normalizer` | 2.4.0 (compiled_data, utf8_iter) | Unicode NFC normalization for archive paths | Unicode-3.0 |
| `percent-encoding` | 2.3.2 | Markdown link path decoding | MIT OR Apache-2.0 |
| `imagesize` | 0.15.0 | Reading image dimensions for native preview layout | MIT |
| `windows-sys` | 0.61.2 | Windows Shell association change notifications | MIT OR Apache-2.0 |
| `async-channel` | 2.5.0 | Startup handoff and file notifications | Apache-2.0 OR MIT |
| `notify` | 9.0.1 | Single-instance inbox directory notifications | CC0-1.0 |
| `winreg` | 0.56.0 | Per-user Windows file type registration | MIT |
| `reqwest` | 0.12.28 | Public release metadata and download probes over HTTPS | MIT OR Apache-2.0 |
| `semver` | 1.0.28 | Release version comparisons | MIT OR Apache-2.0 |
| `resvg` | 0.49.0 | Windows icons and SVG export | Apache-2.0 OR MIT |
| `embed-resource` (build) | 3.0.12 | Compile Windows icon resources | MIT |
| `tempfile` | 3.27.0 | Staged exports and temporary directories | MIT OR Apache-2.0 |
| windows | 0.62.2 | Native Save As dialog | MIT OR Apache-2.0 |
| image | 0.25.10 | Office image detection and conversion | MIT OR Apache-2.0 |
| xxun-craft-wordmodel, xxun-craft-doc-binary, xxun-craft-docx, xxun-craft-cfb-b436ae9 | 0.7.0 | Office document model, Word formats and compound files | MIT OR Apache-2.0 |

GPUI Kit and its transitive crates (GPUI, `gpui-base`, `gpui-component`, `gpui-kit-assets`, `windows`, `resvg`, `image`, `notify`, `rust-embed`, `smol`, etc.), along with all Rust dependencies listed above, retain their own licenses and notices; see each crate in the Cargo registry and the upstream repositories. `LICENSE` in this directory is the MIT + NO CLAUDE License (MITNC-1.0, from https://github.com/the-shop/mitnc) covering MDZ Edit's original work and does not replace or restrict third-party licenses.

## Office document support

The [xxun packages](https://github.com/yfyang86/rsxxun) build [Craft libraries](https://github.com/storytold/craft-libs) at revision b436ae9. The following MIT notice covers the Craft components used for Office documents.

MIT License

Copyright (c) 2026 ArtCraft Team and the craft-libs contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

We used the [wps2md test document](https://github.com/listeng/wps2md/blob/main/tests/sample.wps) to study Writer's binary layout and tested the exported text with [wps2md](https://github.com/listeng/wps2md). Neither the fixture nor the Python library is distributed with MDZ Edit. Microsoft Word and WPS Office are optional external applications for PDF conversion.

## Assets and sample content

- `samples/Lake-Journal.mdz` and `samples/湖畔手记.mdz` contain original demonstration text, a vector illustration and fictional bird observations. Both were packaged with the MDZ Edit import and save functions.
- `samples/banner.png` is an original gradient banner generated for this project.
- `samples/项目方案.mdz`, `samples/legacy.md`, `samples/legacy-imported.mdz`, `samples/legacy-md/` are original demonstration fixtures generated by `crates/mdpack-core/examples/make_sample.rs`.
- The MDZ Edit application and document icons are original SVG artwork in `crates/mdpack-app/assets/`.
- Toolbar action glyphs are the default GPUI Kit / Lucide icon assets bundled with `gpui-kit-assets`.

## Non-origin

No Typora source code, icons, themes, activation logic or proprietary assets are included in MDZ Edit. Typora is mentioned only as the historical reverse-engineering/compatibility reference. The API/architecture concepts follow the public MDZ Edit PRD.

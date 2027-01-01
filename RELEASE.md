# Orynthia v1.0.0 Release Notes

**Release Date:** 2026-12-31  
**Tag:** `v1.0.0-Stable`

**Orynthia** is a local-first personal knowledge studio inspired by Obsidian—built from the ground up in **pure Rust** and **Dioxus 0.7** to be **faster, lighter, and more capable out of the box** than Electron-based alternatives.

Everything—notes (`.md`), infinite whiteboards (`.canvas`), and database schemas (`.dbschema`)—lives in plain local files you own forever, compiled natively to machine code with zero cloud lock-in.

---

## Why Orynthia Over Obsidian

| Capability | Orynthia (`v1.0.0`) | Obsidian |
|---|---|---|
| **Runtime & Memory** | **Pure Rust + Dioxus 0.7** with `flate2`-compressed coalesced undo, memoized previews, and OS heap trimming (`malloc_trim` / working-set trim) | Electron + Node.js + JavaScript runtime with higher baseline RAM |
| **Live Preview & Markdown Editor** | **Built-in** continuous Rust text editor (`MarkdownEditor`) + interactive Live Preview with multi-line selection (`Shift+Arrow`, `Shift+Click`, `Ctrl+C/X/B/I/K`, `Tab` indent), floating Mini Toolbar & searchable right-click Context Menu | CodeMirror 6 (JavaScript) |
| **Templates Gallery** | **Built-in** visual template gallery for **Notes**, **Canvas**, and **Database** schemas with category/source filters and live native previews | Core text-only templates or community plugins |
| **Visual Database / ERD Studio** | **Built-in** bidirectional **SQL**, **PostgreSQL** & **MongoDB (Mongoose)** code ↔ diagram editor with engine chooser, drag-to-connect ports, `1:1` / `1:N` / `M:N` relations, reversible/deletable links, `ON DELETE` / `ON UPDATE` actions, and live note/canvas embeds | Not built-in (requires external tools or community plugins) |
| **Infinite Canvas** | **Native SVG vector studio**: Frames, Sections, Shapes, freehand paths, code blocks, **rendered Note Cards**, **live ERD Cards**, and resizable `![[Canvas#Frame]]` note embeds | Basic card/file canvas; no vector shapes, freehand paths, code blocks, or live DB ERD cards |
| **PDF Viewer & Editor** | **Built-in** viewer with text annotations, highlights, and **drawn/typed signatures** saved directly to the PDF (`lopdf`) | Read-only PDF viewer unless paired with external editors |
| **AI Knowledge Assistant** | **Built-in** local-RAG assistant supporting **OpenAI-Compatible**, **Gemini**, and **Anthropic** endpoints with vault/folder/note scope and citations | Requires third-party plugins |
| **License & Ownership** | **100% Open Source (MIT)**, offline-first plain `.md`, `.canvas`, and `.dbschema` files | Proprietary closed-source desktop app |

---

## What's New in v1.0.0

- **Full-Area Markdown Editor & Safe WikiLink Navigation**:
  - `MarkdownEditor` now fills the full editor container (`max-width: 100%`, word-wrap support, and full-height synchronized `<textarea>` sizing) across Source, Split, and Live Preview modes.
  - Clicking unresolved WikiLinks or Outgoing Links only opens existing vault files and notifies when a target is missing, instead of auto-creating new pages.
- **Redesigned Templates Gallery & Live Preview Dialog**:
  - Clean 3-column card grid with taller (`h-56`), non-interactive live previews rendered directly inside each card (`MarkdownPreviewSurface` for Notes, `CanvasPreviewSurface` for Canvas, `DbSchemaPreviewSurface` for Database).
  - Template preview modal renders formatted Markdown (`MarkdownPreviewSurface`) in a taller `60vh` viewport instead of raw Markdown source.
- **AI Markdown Guide & Build Performance**:
  - Added [docs/ai-markdown-guide.md](docs/ai-markdown-guide.md) documenting Orynthia's Markdown syntax and copy-pasteable AI prompting guidelines.
  - Optimized Cargo dev/release profiles (`incremental = true`, `debug = "line-tables-only"`, parallel `codegen-units = 16` in release), removed unused `async-openai` from `orynthia-core`, and eliminated release-mode compiler warnings.
- **Live Preview Multi-Line Editing & Floating Context Menu**:
  - Multi-line/block selection in Live Preview (`Shift+Arrow`, `Shift+Home/End`, `Shift+Click`, `Ctrl+A`) with `Backspace`/`Delete`, `Ctrl+C`/`Ctrl+X`, `Ctrl+Z`/`Ctrl+Y`, `Tab`/`Shift+Tab`, and inline formatting (`Ctrl+B`, `Ctrl+I`, `Ctrl+K`).
  - Right-click Mini Formatting Toolbar (checkbox styles, table templates, inline formatting) + searchable Context Menu across Markdown, plain-text/code files, Canvas, and DB Editor.
- **Interactive Database / ERD Studio**:
  - Starts with an engine chooser (**SQL**, **PostgreSQL**, **MongoDB**) and blank canvas.
  - Drag-to-connect table/column ports, `1:N` / `1:1` / `M:N` (auto junction table) relationships, reversible & deletable links, `NN` / `UQ` / `AI` toggles, `ON DELETE` / `ON UPDATE` referential actions, and automatic FK propagation on table/column renames and deletes.
- **Pure-Rust Continuous Markdown Editor & Templates Gallery**:
  - Syntax-highlighted `MarkdownEditor`, interactive Live Preview tables (`Default`, `Striped`, `Grid`, `Minimal`), custom checkbox variants (`[ ]`, `[x]`, `[/]`, `[e]`, `[E]`, `[!]`, `[?]`, `[*]`, `[-]`), and 39 built-in templates.
- **Consistent SVG-Only UI & Icon System**:
  - Full shadcn-inspired UI component suite styled with Tailwind CSS v4 and crisp SVG icons throughout the entire application.

---

## Release Artifacts & Build

Automated release artifacts are built for **Windows** and **Linux** via [release-installers.yml](.github/workflows/release-installers.yml):

| Platform | Artifact / Format |
|---|---|
| **Windows (x64)** | Standalone Executable (`orynthia-windows-x86_64.exe`) |
| **Linux (Debian / Ubuntu)** | `.deb` Package |
| **Linux (Fedora / RHEL)** | `.rpm` Package |
| **Linux (Universal)** | `.AppImage` |

### Publish a Stable Release Automatically

1. Bump `[workspace.package]` `version` in `Cargo.toml` (e.g. `1.0.0`).
2. Update `RELEASE.md` with the new release notes.
3. Push a matching `-Stable` tag (`v<version>-Stable`, for example `v1.0.0-Stable`):

```bash
git tag v1.0.0-Stable
git push origin v1.0.0-Stable
```

GitHub Actions will only build and release when:
- The tag contains `-Stable` and matches `v<Cargo.toml version>-Stable`, and
- That release version does not already exist on GitHub.

### Build Release Executables Locally

```bash
cargo build --release -p desktop
```

### Run from Source

```bash
cargo run -p desktop
```

### Verify Workspace

```bash
cargo check --workspace --all-targets
```

---

## License

Orynthia is open-source software licensed under the **MIT License** — see the [LICENSE](LICENSE) file for full details.

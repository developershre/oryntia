# Orynthia v1.0.0 Release Notes

**Release Date:** 2026-12-29  
**Tag:** `v1.0.0`

**Orynthia** is a local-first personal knowledge studio inspired by Obsidian—built from the ground up in **pure Rust** and **Dioxus 0.7** to be **faster, lighter, and more capable out of the box** than Electron-based alternatives.

Everything—notes (`.md`), infinite whiteboards (`.canvas`), and database schemas (`.dbschema`)—lives in plain local files you own forever, compiled natively to machine code with zero cloud lock-in.

---

## Why Orynthia Over Obsidian

| Capability | Orynthia (`v1.0.0`) | Obsidian |
|---|---|---|
| **Runtime & Memory** | **Pure Rust + Dioxus 0.7** with `flate2`-compressed coalesced undo, memoized previews, and OS heap trimming (`malloc_trim` / working-set trim) | Electron + Node.js + JavaScript runtime with higher baseline RAM |
| **Pure-Rust Markdown Editor** | **Built-in** continuous Rust text editor (`MarkdownEditor`) with syntax highlighting, quick-insert plugin toolbar, and full Markdown plugin rendering | CodeMirror 6 (JavaScript) |
| **Templates Gallery** | **Built-in** visual template gallery for **Notes**, **Canvas**, and **Database** schemas with category/source filters and live native previews | Core text-only templates or community plugins |
| **Visual Database / ERD Studio** | **Built-in** bidirectional SQL, PostgreSQL & MongoDB (Mongoose) code ↔ diagram editor + live note & canvas embeds | Not built-in (requires external tools or community plugins) |
| **Infinite Canvas** | **Native SVG vector studio**: Frames, Sections, Shapes, freehand paths, code blocks, **rendered Note Cards**, **live ERD Cards**, and resizable `![[Canvas#Frame]]` note embeds | Basic card/file canvas; no vector shapes, freehand paths, code blocks, or live DB ERD cards |
| **PDF Viewer & Editor** | **Built-in** viewer with text annotations, highlights, and **drawn/typed signatures** saved directly to the PDF (`lopdf`) | Read-only PDF viewer unless paired with external editors |
| **AI Knowledge Assistant** | **Built-in** local-RAG assistant supporting **OpenAI-Compatible**, **Gemini**, and **Anthropic** endpoints with vault/folder/note scope and citations | Requires third-party plugins |
| **License & Ownership** | **100% Open Source (MIT)**, offline-first plain `.md`, `.canvas`, and `.dbschema` files | Proprietary closed-source desktop app |

---

## What's New in v1.0.0

- **Pure-Rust Continuous Markdown Editor & Plugin Toolbar**:
  - Replaced the JS/CodeMirror layer and line-by-line editor with a native Rust continuous text editor (`MarkdownEditor`) featuring syntax highlighting, word wrap, multi-line selection, `Ctrl+B`/`Ctrl+I`, coalesced `flate2` undo snapshots, and a quick-insert toolbar for **Bold**, **Italic**, **Code**, **Heading**, **Task**, **Edit Checkbox**, **WikiLink**, **Table**, **Callout**, **Mermaid**, and **Math**.
- **Visual Templates Gallery (`Templates` Page)**:
  - Added a dedicated **Templates** button next to **Switch Vault** on the Home view opening a visual gallery with **Start Blank** cards, search, and category/source filters (`All`, `Notes`, `Canvas`, `Database`, `Productivity`, `Meetings`, `Projects`, `Architecture`, `Engineering`, `Learning`, `Personal`, `Vault`).
  - Includes 39 built-in templates (19 Note, 10 Canvas, 10 Database) rendered with the app's native `MarkdownEditor`, `CanvasPreviewSurface`, and `DbSchemaPreviewSurface`—never writing files to `Templates/` until chosen.
- **Dual Checkbox Types**:
  - Standard Markdown task lists (`- [ ]` / `- [x]`) render proper shadcn `Checkbox` controls.
  - Added separate **Edit/Note Checkboxes** (`- [e]` / `- [E]`) with folded-note/pencil icons and a customizable shortcut (`ctrl+shift+e`) + Command Palette command.
- **Tags, Recent Notes & Core Plugins**:
  - Case-insensitive tag grouping and extraction across headings, blockquotes, callouts, and tables, plus clickable `#tag` pills in notes and the Right Sidebar Properties panel.
  - Added `×` remove buttons on **Recent Notes** items.
  - Wired all **Settings → Core plugins** toggles (`Backlinks`, `Canvas`, `Command palette`, `Daily notes`, `File recovery`, `Quick switcher`, `Templates`) across sub-pages and workspace actions.
- **UI & Icon System Overhaul**:
  - Full shadcn-inspired UI component suite styled with Tailwind CSS v4 and rounded duo-tone Wave/Iconex icons.
  - Left sidebar open by default; right sidebar closed by default.

---

## Installers & Build

Automated release installers are built and published via [release-installers.yml](.github/workflows/release-installers.yml):

| Platform | Package Formats |
|---|---|
| **Windows (x64)** | `.msi` (WiX) and `.exe` (NSIS) |
| **Linux (x64)** | `.deb`, `.rpm`, and `.AppImage` |

### Publish a Release Automatically

Push a version tag matching `v*` (for example `v1.0.0`):

```bash
git tag v1.0.0
git push origin v1.0.0
```

Or run **Build Packages (Windows & Linux)** manually from the GitHub **Actions** tab with `publish_release: true` and `tag_name: v1.0.0`.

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

# Orynthia v0.1.8 Release Notes

**Release Date:** 2026-12-26  
**Tag:** `v0.1.8`

**Orynthia** is a local-first personal knowledge studio inspired by Obsidian—and built from the ground up in **pure Rust** (with Dioxus 0.7) to be **faster, lighter, and more capable out of the box** than Obsidian.

Instead of wrapping a Chromium/Node.js Electron runtime and relying on fragile third-party JavaScript plugins to piece together whiteboards, databases, PDF annotation, and AI, Orynthia compiles natively to machine code and integrates every workflow into one cohesive, low-RAM workspace—while keeping your notes, canvases, and schemas in plain local files you own forever.

---

## Why Orynthia Over Obsidian

| Capability | Orynthia (`v0.1.8`) | Obsidian |
|---|---|---|
| **Runtime & Memory** | **Pure Rust + Dioxus 0.7** with `flate2`-compressed undo, memoized canvas rendering, and OS heap trimming (`malloc_trim` / working-set trim) | Electron + Node.js + JavaScript runtime with higher baseline RAM |
| **Visual Database / ERD Studio** | **Built-in** bidirectional SQL, PostgreSQL & MongoDB (Mongoose) code ↔ diagram editor + live note & canvas embeds | Not built-in (requires external tools or community plugins) |
| **Infinite Canvas** | **Native SVG vector studio**: Frames, Sections, 6 shapes, freehand paths, code blocks, **rendered Note Cards**, **live ERD Cards**, and resizable `![[Canvas#Frame]]` note embeds | Basic card/file canvas; no vector shapes, freehand paths, code blocks, or live DB ERD cards |
| **PDF Viewer & Editor** | **Built-in** viewer with text annotations, highlights, and **drawn/typed signatures** saved directly to the PDF (`lopdf`) | Read-only PDF viewer unless paired with plugins/external editors |
| **AI Knowledge Assistant** | **Built-in** local-RAG assistant supporting **OpenAI-Compatible**, **Gemini**, and **Anthropic** endpoints with vault/folder/note scope and citations | Requires third-party plugins |
| **Navigation & Speed** | **Single-click** file opening in both sidebar and canvas cards; debounced `notify` filesystem watcher | Standard file-tree navigation |
| **Keybindings** | **Lowercase, live-editable** shortcuts in Settings with conflict detection and instant updates | Hotkeys require navigating separate settings without unified lowercase format |
| **License & Ownership** | **100% Open Source (MIT)**, offline-first plain `.md`, `.canvas`, and `.dbschema` files | Proprietary closed-source desktop app |

---

## Complete Feature Overview

### 1. Local-First Vaults, Indexing & Search (`mindvault-core` + `mindvault-storage`)
- **Plain-File Source of Truth**: Notes (`.md`), whiteboards (`.canvas` JSON), and database schemas (`.dbschema` / `.erd` JSON) live directly in your local vault folder alongside YAML, JSON, CSV, source code, images, audio, video, and PDFs.
- **Fast `.oryntia/` Metadata & Index**: Stores compact local state (`index.bin`, `index.json`, `workspace.json`, `app.json`, `appearance.json`, `core-plugins.json`) with `content_hash` change detection, backlinks, outgoing links, tag counts, aliases, recent notes, and bookmarks—with zero external server or cloud account required.
- **Live Filesystem Watcher**: `notify`-powered recursive watcher with 350ms debounced refreshes keeps the file tree, search index, tags, and active document synced with external edits.
- **Advanced Search**: Filter across titles, content snippets, tags, and aliases using `tag:#name`, `path:folder`, `"exact phrase"`, `after:YYYY-MM-DD`, and `before:YYYY-MM-DD`.

### 2. Hybrid Markdown Workspace & CodeMirror 6 Source Editor
- **Three Seamless Modes**: Switch anytime between **Live Preview (`Hybrid`)**, **Split View** (side-by-side source + preview), and **Source Mode** (preloaded CodeMirror 6 with syntax highlighting).
- **Clean Inline Editing**: Edit any line directly in place without duplicate live-preview bars; lines render as formatted Markdown as soon as you leave them.
- **Rich Authoring**:
  - YAML frontmatter Properties panel, `#tags`, and `aliases`
  - `[[WikiLinks]]` (including `[[Note#Heading]]` and `[[Note|Alias]]`) and `![[Note]]` transclusion embeds
  - Inline `$...$` and block `$$...$$` / ```` ```math ```` mathematical equations
  - Offline Mermaid flowchart SVG rendering
  - Callouts (`> [!NOTE]`, `TIP`, `IMPORTANT`, `WARNING`, `CAUTION`), tables, interactive task checklists (`[ ]` ↔ `[x]`), collapsible headings, and inline HTML (`<kbd>`, `<sub>`, `<sup>`, `<abbr>`)
  - `Templates/` insertion (`{{title}}`, `{{date}}`), secondary split pane, word/character/line status bar, Go to Line (`alt+g`), and Word Wrap (`alt+z`).
- **Low-Memory Undo/Redo**: Note undo/redo snapshots are deflate-compressed in memory (`flate2`) and capped at 40 entries.

### 3. Infinite Vector Canvas & Live Note Embeds
- **Frustum-Culled SVG Engine**: Smooth pan/zoom, snap-to-grid, smart alignment snap guides, marquee selection, resize handles, lock/unlock, Z-order controls, and JSON / SVG export.
- **Complete Toolkit**: Frames, Sections, Shapes (Rectangle, Rounded Rect, Ellipse, Diamond, Hexagon, Pill), Code blocks, Text cards, Freehand paths, Images, Connectors (Curved, Straight, Orthogonal), **Note Cards**, and **Database Schema (ERD) Cards**.
- **Rich Note & ERD Cards**:
  - **Note Cards (`CanvasNodeKind::File`)** render formatted Markdown previews (frontmatter title, `#tag` chips, headings, styled inline text, checklists, callouts, code blocks with dynamic line-number gutters, tables, CSVs, and word counts).
  - **Database Schema Cards (`CanvasNodeKind::Schema`)** render an auto-laid-out visual ERD showing tables/collections, column types, `PK`/`FK`/`UQ` badges, and crow's-foot foreign-key relationship curves.
- **Single-Click Open**: Click any Note or Database Schema card once (without dragging) to open the note or jump straight into Database Builder.
- **Live Canvas Embeds Inside Notes**: Use `![[Architecture#Backend]]` or `[[Architecture#Backend|500]]` to embed any canvas or named frame/section directly inside a Markdown note with interactive resize controls.

### 4. Built-In Visual Database Builder (ERD Studio)
- **Three Dialects**: Design **SQL**, **PostgreSQL**, and **MongoDB (Mongoose)** schemas (`ctrl+shift+d` or `.dbschema` / `.erd` files).
- **Bidirectional Code ↔ Diagram Sync**: Edit SQL/Mongoose code on the left to update the ERD live, or create/rename/color tables, edit columns, toggle `PK`, and wire `FK`/`ref` targets directly on the diagram to regenerate clean code automatically.
- **Templates, Layout & Cross-App Integration**: Built-in templates (`Blog Platform`, `E-Commerce Core`, `Auth & RBAC`, `Blank Schema`), dependency-layered Auto Layout, `.dbschema` / `.sql` / `.js` export, **To Canvas**, and **Link Note** (`![[Schema]]` / `![[MyDb.dbschema#table]]`).

### 5. Knowledge Graph, PDF Editor & Local-RAG AI Assistant
- **Knowledge Graph (`petgraph`)**: Explore vault-wide connections or a focused local split graph alongside your active note (`ctrl+g`) with pan, zoom, filters, and click-to-open navigation.
- **Built-In PDF Viewer & Editor (`lopdf`)**: Read PDFs inside workspace tabs and save text annotations, highlights, and drawn/typed signatures directly back into the PDF file.
- **Multi-Protocol AI Assistant (`ctrl+shift+a`)**: Connect your own API keys for **OpenAI-Compatible** endpoints (OpenAI, OpenRouter, Groq, DeepSeek, Mistral, Ollama, LM Studio, vLLM), **Gemini API**, or **Anthropic API**—grounded by local vault RAG chunking and citation extraction scoped to **Entire Vault**, **Current Note**, or **Current Folder**.

### 6. Thoughtful Desktop Experience & Live-Editable Lowercase Keybindings
- Custom frameless titlebar with native-feeling menus, custom SVG window controls, dark/light themes, multi-language UI (`i18n`), multi-window vault support, and session restoration.
- **Clean Default Layout**: Left file explorer starts open by default while secondary panels (right sidebar, floating graph settings) start closed.
- **Streamlined New Tab**: Expanded **Search Vault** (`ctrl+o`) alongside Settings (`ctrl+,`), AI Assistant, New Note, New Canvas, New Database, and Recent Notes.
- **Live-Editable Lowercase Keybindings**: All shortcuts use lowercase (`ctrl+n`, `ctrl+shift+f`, `ctrl+,`, etc.) and can be customized live in **Settings → Hotkeys** with click-to-record, conflict detection, per-action `reset`, global `Reset all`, and instant updates across the entire app.

---

## What's New in v0.1.8

- **Canvas Note & ERD Cards**: Replaced plain text summaries on `File` and `Schema` nodes with full formatted Markdown/CSV/Code previews and auto-laid-out ERD table diagrams.
- **Single-Click Opening**: File explorer rows and canvas Note/Schema cards now open with a single click.
- **Live-Editable Lowercase Shortcuts**: Standardized all keybindings to lowercase and added the interactive Hotkeys editor in Settings with instant propagation.
- **Cleaner Workspace Defaults & Inline Editing**: Left sidebar open by default, secondary panels closed by default, wider Search Vault on New Tab, and removed the duplicate inline preview bar under active editing lines.
- **Low-RAM & Performance Tuning**: Added Linux glibc `malloc_trim(0)` alongside Windows working-set trimming, memoized canvas card file reads & SQL/Markdown parsing, capped undo/redo/navigation/chat histories, deferred canvas undo clones until actual drags (`> 4px`), and replaced full-document search-text joins with a streaming 1,024-char builder.

---

## Installers & Build

Automated release installers are built via `.github/workflows/release-installers.yml`:

| Platform | Package Formats |
|---|---|
| **Windows** | `.msi` (WiX) and `.exe` (NSIS) |
| **Linux** | `.deb`, `.rpm`, and `.AppImage` |

### Run from Source

```bash
cargo run -p desktop
```

### Verify Workspace

```bash
cargo check --workspace
```

---

## License

Orynthia is open-source software licensed under the **MIT License** — see the [LICENSE](LICENSE) file for full details.

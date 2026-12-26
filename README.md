<div align="center">

# Orynthia

**Local-First Knowledge Base, Markdown Workspace & Infinite Vector Canvas**

Write interconnected Markdown notes, sketch ideas on an infinite vector canvas, embed live canvas frames directly inside your notes, annotate and sign PDFs, and explore your knowledge graph — all stored locally in plain files you own.

[![Rust](https://img.shields.io/badge/Built%20with-Rust-orange.svg)](#tech-stack)
[![Dioxus](https://img.shields.io/badge/UI-Dioxus%200.7-blue.svg)](#tech-stack)
[![Local-First](https://img.shields.io/badge/Storage-Local--First%20Markdown-success.svg)](#local-first-philosophy)
[![License: MIT](https://img.shields.io/badge/License-MIT-lightgrey.svg)](#license)

</div>

---

## Why Orynthia?

Most note apps lock your thinking inside proprietary databases or separate your writing from your visual thinking. **Orynthia** brings them together in one fast, offline-capable desktop workspace:

- **Your files, your vault.** Every note is a standard `.md` file and every canvas is a `.canvas` JSON document in a local folder — no cloud account or lock-in required.
- **Visual thinking meets structured writing.** Design flows on an infinite vector canvas and embed any frame or section directly inside a Markdown note as a live, resizable preview.
- **All-in-one personal knowledge studio.** Edit Markdown, annotate and sign PDFs, navigate a live Knowledge Graph, and chat with your vault using your own AI API keys.

---

## Core Capabilities

### Markdown Notes & Hybrid Editing
- **Three Seamless Modes**: Switch anytime between **Live Preview** (`Hybrid`), **Split View** (Source + Preview), and **Source Mode**.
- **Clean Inline Editing**: Edit any line directly in place without duplicate preview bars; lines render as formatted Markdown as soon as you leave them.
- **Rich Note Authoring**: YAML frontmatter properties, `#tags`, callouts (`> [!NOTE]`), tables, task checklists (`- [ ]`), collapsible headings, and syntax-fenced code blocks.
- **Familiar Editor Ergonomics**: Multi-step Undo/Redo (`ctrl+z` / `ctrl+y`), In-Note Find & Replace (`ctrl+f` / `ctrl+h`) with Match Case, Cut/Copy/Paste/Select All (`ctrl+a`), `tab`/`shift+tab` indentation, and `ctrl+b` / `ctrl+i` formatting.

### Infinite Vector Canvas, Note Cards & DB ERD Cards
- **Vector Toolkit**: Create **Frames**, **Sections**, **Shapes** (Rectangle, Rounded Rect, Ellipse, Diamond, Hexagon, Pill), **Code** blocks, **Text** cards, **Freehand Paths**, **Images**, **Note Cards**, **Database Schema (ERD) Cards**, and **Connectors** (Curved, Straight, Orthogonal).
- **Rich Note & Database Cards**:
  - **Note Cards** render formatted Markdown previews (headings, inline styles, tags, checklists, code blocks, tables, CSVs) with memoized caching during pan/zoom/drag.
  - **Database Schema Cards** render an auto-laid-out visual ERD diagram showing tables/collections, column types, `PK`/`FK`/`UQ` badges, and crow's-foot foreign-key relationship curves.
  - **Single-Click Open**: Click any Note or Database Schema card once (without dragging) to jump straight into the note or Database Builder.
- **Embed Canvas Frames Inside Notes**: Link a full canvas or crop directly to a named `#Frame` or `#Section`:
  ```markdown
  ![[Architecture#Backend]]
  [[Architecture#Backend|500]]
  ```
  - Renders a live, interactive SVG frame card inside your note with an **Open in Canvas** button.
  - Resize previews directly with the bottom drag handle, `−` / `+` controls, or inline height syntax (`|500`, `|500px`, `|800x500`).

### Visual Database Builder (ERD Studio)
- Design **SQL**, **PostgreSQL**, and **MongoDB / Mongoose** schemas visually with draggable table cards, column constraints (`PK`, `FK`, `UQ`, `NOT NULL`), and live bi-directional code sync (`ctrl+shift+d`).
- Drop any schema directly onto a Canvas as a live visual ERD card.

### Connected Knowledge Graph
- **WikiLinks & Backlinks**: Link notes with `[[Note]]`, `[[Note#Heading]]`, or `[[Note|Alias]]` and inspect linked mentions and outgoing links in the right panel.
- **Interactive Graph View**: Visualize vault-wide connections or a focused local graph split alongside your active note.

### Built-In PDF Viewer & Editor
- Open PDF documents directly inside workspace tabs.
- Add text annotations, highlights, and **drawn or typed signatures** without leaving your vault.

### Multi-Provider AI Assistant
- Connect your own API keys for **Gemini**, **OpenAI**, or **OpenRouter**.
- Use the assistant in the right sidebar or open it as a dedicated workspace tab, with request interruption and chat reset controls.

### Thoughtful, Low-RAM Desktop Experience
- Custom frameless titlebar with native-feeling menus and window controls.
- **Clean Default Workspace**: Left file explorer open by default while secondary panels (right sidebar, graph settings) start closed.
- **Single-Click Navigation**: Open files from the explorer or canvas cards with a single click; New Tab provides quick access to Search Vault (`ctrl+o`), Settings (`ctrl+,`), AI Assistant, New Note, New Canvas, and New Database.
- **Live-Editable Lowercase Keybindings**: Customize any shortcut in **Settings → Hotkeys** (`ctrl+,`) with live key recording, conflict detection, and instant updates across menus, tooltips, command palette, and handlers.
- **Memory-Optimized Architecture**: Bounded undo/redo and chat histories, streaming search indexing, memoized canvas card rendering, lazy drag history snapshots, and automatic OS heap trimming (`malloc_trim` on Linux, working-set trim on Windows).
- Multi-tab workspace with navigation history (`alt+left` / `alt+right`), bookmarks, quick switcher (`ctrl+o`), command palette (`ctrl+p`), global vault search (`ctrl+shift+f`), dark/light themes, and multi-language UI support.

---

## Local-First Philosophy

1. **Plain Files First**: Your `.md` notes and `.canvas` files are the single source of truth.
2. **Offline by Default**: Everything works locally without an internet connection (except optional AI Assistant calls).
3. **Portable Vaults**: Move, back up, or version-control your vault folder with Git, Syncthing, or any file sync tool.

---

## Quick Start

### Prerequisites
- [Rust](https://www.rust-lang.org/tools/install) (stable toolchain)
- Optional: [Dioxus CLI (`dx`)](https://dioxuslabs.com/learn/0.7/getting_started)

### Build & Run

```bash
# Clone the repository
git clone https://github.com/orynthia-app/orynthia.git
cd knowledge_base_editor

# Run the desktop application
cargo run -p desktop
```

Or run with Dioxus CLI:

```bash
cd packages/desktop
dx serve
```

### Verify Workspace Compilation

```bash
cargo check --workspace
```

---

## Keyboard Shortcuts

All shortcuts use lowercase notation and can be customized live in **Settings → Hotkeys** (`ctrl+,`) with immediate effect:

| Shortcut | Action |
|---|---|
| `ctrl+n` | New note |
| `ctrl+shift+n` | New folder |
| `ctrl+t` | New tab |
| `ctrl+s` | Save active note |
| `ctrl+f` | Find in note |
| `ctrl+h` | Find & replace in note |
| `ctrl+shift+f` | Global vault search |
| `ctrl+o` | Quick switcher |
| `ctrl+p` | Command palette |
| `ctrl+e` | Toggle Reading / Source mode |
| `ctrl+g` | Toggle Knowledge Graph |
| `ctrl+shift+d` | Open Database Builder (ERD Studio) |
| `ctrl+shift+a` | Toggle AI Assistant tab |
| `ctrl+w` | Close current tab |
| `ctrl+tab` / `ctrl+shift+tab` | Next / Previous tab |
| `ctrl+1..9` | Switch to tab 1–9 |
| `ctrl+\` / `ctrl+shift+\` | Toggle Left / Right panel |
| `alt+left` / `alt+right` | Navigate back / forward |
| `alt+g` / `alt+z` | Go to line / Toggle word wrap |
| `ctrl+=` / `ctrl+-` / `ctrl+0` | Zoom in / out / reset |
| `ctrl+a` | Select all |
| `ctrl+z` / `ctrl+y` | Undo / Redo |
| `ctrl+x` / `ctrl+c` / `ctrl+v` | Cut / Copy / Paste |
| `ctrl+enter` | Commit inline block edit |
| `ctrl+,` | Open Settings |

---

## Architecture & Tech Stack

Orynthia is organized as a modular Rust workspace:

```text
knowledge_base_editor/
├── crates/
│   ├── mindvault-core/      # Vault scanning, Markdown/YAML/Canvas/PDF/Graph/AI core logic
│   └── mindvault-storage/   # Local vault index (.oryntia/), search, settings & workspace state
└── packages/
    ├── desktop/             # Dioxus Desktop application (orynthia)
    ├── ui/                  # Shared Tailwind & shadcn-style UI components and SVG icons
    ├── web/                 # Web platform target
    └── mobile/              # Mobile platform target
```

- **Language & UI**: Rust + Dioxus 0.7 + Tailwind CSS
- **Markdown & Graph**: `pulldown-cmark`, `petgraph`
- **PDF Editing**: `lopdf`
- **Async & Filesystem**: `tokio`, `walkdir`, `serde`

---

## Documentation

See the full **[User Guide](docs/user-guide.md)** for step-by-step instructions on writing Markdown, mathematical functions (`$...$` / `$$...$$`), Mermaid diagrams, WikiLinks, Canvas embeds, Database Builder (SQL / PostgreSQL / Mongoose), PDF annotations, and the AI Assistant.

---

## License

Licensed under the **MIT License**.

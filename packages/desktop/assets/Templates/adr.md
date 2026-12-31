---
title: {{title}}
created: {{date}}
status: proposed
aliases: []
deciders: ""
tags:
  - adr
  - architecture
---

# {{title}}

> [!IMPORTANT]
> **Status:** Proposed - Record architectural decisions permanently so future contributors understand the context and tradeoffs.

## 1. Context
Describe the technical forces, product constraints, scale assumptions, and requirements driving this decision.

## 2. Decision
We will adopt **Option A (Local-First Markdown + SQLite Index)** because it guarantees data ownership, fast offline search, and minimal operational overhead.

## 3. Options Evaluated
| Option | Pros | Cons | Alignment |
|---|---|---|---|
| **Option A** | Fast, offline-first, portable files | Requires index sync logic | High |
| **Option B** | Built-in remote sync | Vendor lock-in, offline friction | Low |
| **Option C** | In-memory only | No persistence across restarts | None |

## 4. Consequences
- **Positive:** Clean module boundaries, predictable performance, easy backup
- **Negative / Tradeoffs:** Requires file watcher and incremental re-indexing
- **Neutral:** Needs clear documentation for contributors

## 5. Follow-Up Tasks
- [x] Document alternatives and tradeoffs
- [/] Review ADR with core maintainers
- [ ] Implement initial prototype
- [e] Link from [[Architecture Overview]]

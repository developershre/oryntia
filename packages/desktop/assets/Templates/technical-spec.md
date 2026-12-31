---
title: {{title}}
created: {{date}}
author: ""
status: draft
aliases: []
reviewers: []
tags:
  - rfc
  - architecture
  - engineering
---

# {{title}}

> [!IMPORTANT]
> **Status:** Draft - **Created:** {{date}} - **Author:** @author  
> Requesting architecture review before implementation begins.

## 1. Problem Statement
Clearly define the problem, who is affected, current limitations, and why solving it now is valuable.

## 2. Goals & Non-Goals
- **Goals:**
  - Fast, modular, offline-capable architecture
  - Clean separation between core logic and UI presentation
- **Non-Goals:**
  - Backward-incompatible migrations without fallback
  - Scope deferred to future iterations

## 3. Proposed Architecture
Describe the data flow, API contracts, storage schema, and edge cases.

```mermaid
flowchart LR
    UI[Presentation Layer] --> State[App State]
    State --> Core[Core Engine]
    Core --> Storage[Markdown + SQLite]
```

## 4. Alternatives Considered
| Option | Pros | Cons | Verdict |
|---|---|---|---|
| **Option A (Proposed)** | Modular, low latency, testable | Requires initial refactor | **Selected** |
| **Option B** | Minimal short-term diff | Tightly coupled, hard to scale | Rejected |
| **Option C** | External service | Breaks offline-first rule | Rejected |

## 5. Security, Performance & Rollout Plan
| Check | Target | Owner | Status |
|---|---|---|---|
| Unit & Integration Tests | 100% core paths | @author | - [ ] |
| Latency Benchmark | < 16ms UI frame | @author | - [ ] |
| Migration Dry-Run | Zero data loss | @reviewer | - [ ] |

## 6. Open Questions & Sign-Off
- [?] Any edge cases with concurrent file writes?
- [!] Confirm rollback strategy before merging
- [e] Update [[Architecture Overview]] once approved

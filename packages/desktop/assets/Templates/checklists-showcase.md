---
title: {{title}}
created: {{date}}
status: active
aliases: []
tags:
  - checklists
  - tasks
  - workflow
---

# {{title}}

> [!NOTE]
> Demonstrates every interactive checkbox state and nested sub-task hierarchy available in Orynthia's editor and context menu.

## Complete Checkbox State Reference
| Syntax | State | Intended Use |
|---|---|---|
| `- [ ]` | **Open Task** | Standard actionable item waiting to be started |
| `- [x]` | **Completed Task** | Finished and verified deliverable |
| `- [/]` | **In Progress** | Currently being worked on |
| `- [e]` | **Edit / Note** | Requires drafting, editing, or annotation |
| `- [E]` | **Completed Note** | Editing or documentation task finished |
| `- [!]` | **Important** | High-priority blocker, warning, or critical item |
| `- [?]` | **Question** | Open question needing clarification or research |
| `- [*]` | **Starred** | Key highlight, favorite, or milestone item |
| `- [-]` | **Cancelled** | Dropped, superseded, or out-of-scope item |

## All Checkbox Types in Action
- [ ] Unchecked standard task (`- [ ]`)
- [x] Completed standard task (`- [x]`)
- [/] Task currently in progress (`- [/]`)
- [e] Draft or edit note item (`- [e]`)
- [E] Completed edit/note item (`- [E]`)
- [!] Critical or high-priority item (`- [!]`)
- [?] Open question requiring an answer (`- [?]`)
- [*] Starred priority or milestone (`- [*]`)
- [-] Cancelled or deferred task (`- [-]`)

## Nested Multi-Level Task Hierarchy
- [*] **Phase 1: Planning & Architecture**
  - [x] Define core scope and success criteria
  - [E] Review technical specification with stakeholders
  - [ ] Finalize milestone breakdown
    - [x] Estimate engineering effort
    - [/] Assign owners to each workstream
    - [?] Confirm external dependency timelines
- [/] **Phase 2: Execution & Quality**
  - [!] Resolve critical path blocker before feature freeze
  - [e] Update user-facing documentation and changelog
  - [-] Legacy migration script (superseded by v2 importer)

## Summary Metrics
| Category | Planned | Completed | Notes |
|---|---:|---:|---|
| Planning Tasks | 6 | 3 | Awaiting timeline sign-off |
| Execution Tasks | 4 | 1 | Active sprint focus |

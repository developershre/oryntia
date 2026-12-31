---
title: {{title}}
created: {{date}}
status: active
aliases: []
owner: ""
priority: high
tags:
  - project
  - planning
---

# {{title}}

> [!NOTE]
> High-level project brief covering problem statement, scope, milestones, timeline, risks, and deliverables.

## 1. Executive Summary
Describe the problem being solved, the target users, and the measurable business or technical impact expected from this project.

## 2. Project Metadata
| Attribute | Details |
|---|---|
| **Project Lead** | @owner |
| **Start Date** | {{date}} |
| **Target Launch** | TBD |
| **Current Phase** | Discovery / Build / QA |

## 3. Scope & Non-Goals
- **In Scope:**
  - Core end-to-end user workflow
  - Automated tests and documentation
- **Out of Scope (Deferred to v2):**
  - Advanced third-party integrations

## 4. Objectives & Milestones
- [*] **Milestone 1: Discovery & Architecture**
  - [x] Define problem statement and user stories
  - [/] Write technical specification ([[Technical Spec]])
  - [ ] Stakeholder sign-off
- [ ] **Milestone 2: Core Implementation**
  - [ ] Data model & storage layer
  - [ ] UI components & keyboard shortcuts
- [ ] **Milestone 3: Verification & Launch**
  - [ ] QA pass and performance check
  - [e] Release notes & user guide

## 5. Timeline & Deliverables
| Phase | Target Date | Status | Owner | Deliverable |
|---|---|---|---|---|
| Discovery | {{date}} | In Progress | @lead | Approved RFC |
| Build | TBD | Planned | @eng | Feature Complete PR |
| Launch | TBD | Planned | @team | Production Release |

## 6. Risks & Mitigations
| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| Scope creep | Medium | High | Lock v1 requirements before build |
| External dependency delay | Low | Medium | Build behind feature flag |

## Resources & Links
- [[Project Roadmap]]
- [[Meeting Notes]]
- [[Architecture Overview]]

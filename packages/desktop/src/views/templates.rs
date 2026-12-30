use std::path::PathBuf;

use dioxus::prelude::*;
use orynthia_core::canvas::{
    CanvasColor, CanvasDocument, CanvasEdge, CanvasNode, CanvasNodeKind, EdgeSide, VectorShape,
};
use orynthia_core::db_builder::{DbEngine, DbSchemaDocument};
use orynthia_core::{parse_document_blocks, BlockKind, DocumentKind, InlineSpan};
use ui::components::ui::badge::{Badge, BadgeVariant};
use ui::components::ui::button::{Button, ButtonSize, ButtonVariant};
use ui::components::ui::dialog::{
    Dialog, DialogContent, DialogDescription, DialogOverlay, DialogTitle, DismissBehavior,
};
use ui::components::ui::input::{Input, InputSize};
use ui::icons::{
    ArrowLeftIcon, CloseIcon, CodeIcon, CopyIcon, FilePlusIcon, NetworkIcon, PencilIcon, PlusIcon,
    SearchIcon,
};

use crate::components::{CanvasPreviewSurface, DbSchemaPreviewSurface};
use crate::editor::{EditorConfig as CmEditorConfig, EditorMode as CmEditorMode, MarkdownEditor};
use crate::state::{ActivePage, WorkspaceState};

#[derive(Clone, Copy, PartialEq, Eq)]
enum TemplateKind {
    Note,
    Canvas,
    Database,
}

impl TemplateKind {
    const fn label(self) -> &'static str {
        match self {
            Self::Note => "Note",
            Self::Canvas => "Canvas",
            Self::Database => "Database",
        }
    }

    const fn ext(self) -> &'static str {
        match self {
            Self::Note => "md",
            Self::Canvas => "canvas",
            Self::Database => "dbschema",
        }
    }
}

#[derive(Clone, PartialEq)]
struct TemplateEntry {
    id: String,
    name: String,
    category: &'static str,
    filename: String,
    kind: TemplateKind,
    rel_path: Option<PathBuf>,
    content: String,
    is_builtin: bool,
    is_blank: bool,
}

const BUILTIN_NOTE_TEMPLATES: [(&str, &str, &str, &str); 19] = [
    (
        "Default Note",
        "Productivity",
        "Default.md",
        "---\ntitle: {{title}}\ncreated: {{date}}\nupdated: {{date}}\nstatus: draft\ntags:\n  - note\n---\n\n# {{title}}\n\n> [!NOTE]\n> Created on {{date}} at {{time}}. Link related notes with `[[Note]]`.\n\n## Summary\nWrite a concise 2–3 sentence overview of this topic.\n\n## Key Points\n- **Point 1:** Core idea or observation\n  - Supporting detail or example\n- **Point 2:** Follow-up thought\n\n## Action Items\n- [ ] Flesh out main sections\n- [ ] Link related notes\n\n## References & Links\n- [[Index]]\n",
    ),
    (
        "Meeting Notes",
        "Meetings",
        "Meeting Notes.md",
        "---\ntitle: {{title}}\ndate: {{date}}\ntime: {{time}}\norganizer: \"\"\ntags:\n  - meeting\n---\n\n# {{title}}\n\n| Field | Details |\n|---|---|\n| **Date & Time** | {{date}} {{time}} |\n| **Location** | Video Call / Room |\n| **Attendees** | Team |\n\n## Agenda\n1. Review previous action items\n2. Main discussion topics\n3. Decisions & next steps\n\n## Discussion Notes\n- **Topic 1:** Key takeaways\n  - Context and open questions\n- **Topic 2:** Tradeoffs discussed\n\n## Decisions Made\n> [!TIP]\n> Record clear, final decisions here for future reference.\n\n## Action Items\n| Task | Owner | Due Date | Done |\n|---|---|---|---|\n| Follow up on open questions | @owner | {{date}} | - [ ] |\n| Share meeting summary | @owner | {{date}} | - [ ] |\n\n## Next Meeting\n- **Scheduled:** TBD\n- **Related:** [[Project Overview]]\n",
    ),
    (
        "Project Brief",
        "Projects",
        "Project.md",
        "---\ntitle: {{title}}\ncreated: {{date}}\nstatus: active\nowner: \"\"\ntags:\n  - project\n---\n\n# {{title}}\n\n> [!NOTE]\n> High-level project brief, milestones, and deliverables.\n\n## Overview\nDescribe the problem, target users, and expected impact.\n\n## Objectives & Key Results\n- [ ] **Milestone 1:** Discovery & architecture spec\n  - [ ] Stakeholder sign-off\n  - [ ] Technical design review\n- [ ] **Milestone 2:** Core implementation\n- [ ] **Milestone 3:** Testing, docs & launch\n\n## Timeline\n| Phase | Target Date | Status | Owner |\n|---|---|---|---|\n| Discovery | {{date}} | In Progress | - |\n| Build | TBD | Planned | - |\n| Launch | TBD | Planned | - |\n\n## Risks & Mitigations\n- **Risk:** Scope creep — *Mitigation:* Lock v1 requirements early.\n\n## Resources & Links\n- [[Project Roadmap]]\n- [[Meeting Notes]]\n",
    ),
    (
        "Daily Note",
        "Productivity",
        "Daily Note.md",
        "---\ndate: {{date}}\ntags:\n  - daily\n---\n\n# {{date}}\n\n## Top Priorities\n- [ ] Most important task of the day\n  - [ ] Break down first concrete step\n- [ ] Secondary focus item\n- [ ] Wrap up & review inbox\n\n## Schedule & Log\n| Time | Focus |\n|---|---|\n| Morning | Deep work |\n| Afternoon | Meetings & reviews |\n| Evening | Wrap-up & planning |\n\n## Notes & Ideas\n- Capture quick thoughts, links, and observations here.\n\n## End of Day Reflection\n- **Wins:** What went well today?\n- **Tomorrow:** Top item to start with tomorrow.\n\n---\n*Previous:* [[Yesterday]] · *Next:* [[Tomorrow]]\n",
    ),
    (
        "Weekly Review",
        "Productivity",
        "Weekly Review.md",
        "---\ntitle: {{title}}\ncreated: {{date}}\nweek: \"\"\ntags:\n  - review\n  - weekly\n---\n\n# {{title}}\n\n## Wins & Highlights\n- Completed major milestone\n- Unblocked key task\n\n## Metrics & Progress\n| Area | Target | Actual | Notes |\n|---|---|---|---|\n| Deep Work | 15h | - | - |\n| Tasks Closed | 10 | - | - |\n\n## Challenges & Lessons\n- What slowed progress down this week?\n- What should we stop, start, or continue?\n\n## Next Week Priorities\n- [ ] Priority 1\n  - [ ] Sub-task A\n  - [ ] Sub-task B\n- [ ] Priority 2\n- [ ] Clear backlog & review calendar\n",
    ),
    (
        "Technical Spec (RFC)",
        "Architecture",
        "Technical Spec.md",
        "---\ntitle: {{title}}\ncreated: {{date}}\nauthor: \"\"\nstatus: draft\ntags:\n  - rfc\n  - architecture\n---\n\n# {{title}}\n\n> [!IMPORTANT]\n> Status: **Draft** — Created {{date}}. Open for architecture review.\n\n## 1. Problem Statement\nWhat problem are we solving, who is affected, and why now?\n\n## 2. Goals & Non-Goals\n- **Goals:**\n  - Fast, reliable, maintainable solution\n- **Non-Goals:**\n  - Out-of-scope features deferred to v2\n\n## 3. Proposed Architecture\nDescribe the data flow, interfaces, and storage changes.\n\n```mermaid\nflowchart LR\n    Client --> API --> Core --> Storage\n```\n\n## 4. Alternatives Considered\n| Option | Pros | Cons |\n|---|---|---|\n| Option A (Chosen) | Clean, modular | Initial setup |\n| Option B | Quick hack | Hard to scale |\n\n## 5. Rollout & Verification Plan\n- [ ] Unit & integration tests\n- [ ] Performance benchmark\n- [ ] Documentation updated\n",
    ),
    (
        "Bug Report",
        "Engineering",
        "Bug Report.md",
        "---\ntitle: {{title}}\ncreated: {{date}}\nseverity: medium\nstatus: open\ntags:\n  - bug\n  - engineering\n---\n\n# {{title}}\n\n| Field | Value |\n|---|---|\n| **Severity** | Medium |\n| **OS / Platform** | Windows / Linux / macOS |\n| **Version / Commit** | `main` |\n\n## Summary\nConcise description of the bug.\n\n## Steps to Reproduce\n1. Open the application\n2. Navigate to the affected view\n3. Perform the triggering action\n\n## Expected vs Actual Behavior\n- **Expected:** Clean, predictable behavior\n- **Actual:** Error or unexpected UI state\n\n## Logs / Stack Trace\n```\nPaste relevant logs or error output here\n```\n\n## Fix Checklist\n- [ ] Reproduce reliably\n- [ ] Identify root cause\n- [ ] Implement fix\n- [ ] Add regression test\n",
    ),
    (
        "1-on-1 Meeting",
        "Meetings",
        "1-on-1 Meeting.md",
        "---\ntitle: {{title}}\ndate: {{date}}\nwith: \"\"\ntags:\n  - 1on1\n  - meeting\n---\n\n# {{title}}\n\n**Date:** {{date}} {{time}}\n\n## Check-in & Energy\n- How are things going this week?\n- Any wins to celebrate?\n\n## Topics & Discussion\n- **Current work:** Progress, priorities, and clarity\n- **Blockers:** Anything I can help unblock or escalate?\n\n## Feedback & Career Growth\n- Feedback on recent projects\n- Skills or areas to focus on this quarter\n\n## Action Items\n- [ ] Follow up on agreed action\n- [ ] Review next 1-on-1 on [[Next 1-on-1]]\n",
    ),
    (
        "Sprint Retrospective",
        "Projects",
        "Sprint Retro.md",
        "---\ntitle: {{title}}\ndate: {{date}}\nsprint: \"\"\ntags:\n  - retro\n  - agile\n---\n\n# {{title}}\n\n## Sprint Summary\n- **Goal:** Ship planned sprint deliverables\n- **Outcome:** Met / Partially Met\n\n## What Went Well\n- Smooth collaboration and fast code reviews\n- Clear acceptance criteria\n\n## What Could Be Improved\n- Earlier integration testing\n- Better estimation on complex tasks\n\n## Kudos & Shoutouts\n- Thank you to the team for great teamwork!\n\n## Action Items\n| Action | Owner | Target |\n|---|---|---|\n| Automate release checklist | @owner | Next Sprint |\n- [ ] Review action items at next planning\n",
    ),
    (
        "Book & Article Notes",
        "Learning",
        "Book Summary.md",
        "---\ntitle: {{title}}\ncreated: {{date}}\nauthor: \"\"\nsource: \"\"\nrating: \"\"\ntags:\n  - reading\n  - learning\n---\n\n# {{title}}\n\n| Metadata | Details |\n|---|---|\n| **Author** | - |\n| **Date Read** | {{date}} |\n| **Topic** | - |\n\n## Executive Summary\nWhat is the central thesis of this book or article in 3 sentences?\n\n## Key Takeaways\n1. **Idea 1:** Core principle\n   - Supporting example or evidence\n2. **Idea 2:** Counter-intuitive insight\n\n## Memorable Quotes\n> \"Insert a quote worth revisiting here.\"\n\n## Actionable Applications\n- [ ] Apply one concept to a current project\n- [ ] Share summary with [[Reading List]]\n",
    ),
    (
        "Habit & Goal Tracker",
        "Personal",
        "Habit Tracker.md",
        "---\ntitle: {{title}}\ncreated: {{date}}\nmonth: \"\"\ntags:\n  - personal\n  - goals\n---\n\n# {{title}}\n\n## Quarterly / Monthly Goals\n- [ ] **Health:** Consistent exercise & sleep\n- [ ] **Skill:** Complete focused learning project\n- [ ] **Craft:** Ship high-quality work\n\n## Daily Habits Checklist\n- [ ] Morning deep focus block (60m)\n- [ ] 30m reading or physical exercise\n- [ ] Evening review & tomorrow's top 3\n\n## Weekly Progress\n| Week | Focus Score | Notes |\n|---|---|---|\n| Week 1 | - / 10 | - |\n| Week 2 | - / 10 | - |\n| Week 3 | - / 10 | - |\n| Week 4 | - / 10 | - |\n\n## Reflections\n- What made consistency easier this week?\n",
    ),
    (
        "Product Requirements (PRD)",
        "Projects",
        "PRD.md",
        "---\ntitle: {{title}}\ncreated: {{date}}\nstatus: draft\nowner: \"\"\ntags:\n  - prd\n  - product\n---\n\n# {{title}}\n\n## 1. Executive Summary\nWhy are we building this, who is it for, and what measurable outcome do we expect?\n\n## 2. User Stories\n- **As a** user, **I want to** ... **so that** ...\n- **As an** admin, **I want to** ... **so that** ...\n\n## 3. Functional Requirements\n| Priority | Requirement | Acceptance Criteria |\n|---|---|---|\n| P0 | Core workflow | End-to-end flow works without errors |\n| P1 | Edge cases | Graceful error states & empty views |\n\n## 4. Launch Checklist\n- [ ] Design & UX review\n- [ ] Engineering implementation\n- [ ] QA & accessibility check\n- [ ] Release notes & docs\n\n## 5. Success Metrics\n- Adoption rate, task completion time, retention\n",
    ),
    (
        "API Endpoint Doc",
        "Engineering",
        "API Endpoint.md",
        "---\ntitle: {{title}}\ncreated: {{date}}\nversion: v1\ntags:\n  - api\n  - engineering\n---\n\n# {{title}}\n\n## Endpoint Overview\n| Property | Value |\n|---|---|\n| **Method** | `POST` |\n| **Path** | `/api/v1/resource` |\n| **Auth** | Bearer Token |\n| **Rate Limit** | 100 req/min |\n\n## Request Parameters\n| Field | Type | Required | Description |\n|---|---|---|---|\n| `name` | `string` | Yes | Resource display name |\n| `tags` | `string[]` | No | Optional labels |\n\n## Request Example\n```json\n{\n  \"name\": \"example\",\n  \"tags\": [\"v1\"]\n}\n```\n\n## Responses\n- `200 OK` — Resource created/updated\n- `400 Bad Request` — Validation error\n- `401 Unauthorized` — Missing or invalid token\n\n```json\n{\n  \"id\": \"res_123\",\n  \"status\": \"ok\"\n}\n```\n",
    ),
    (
        "Incident Postmortem",
        "Engineering",
        "Postmortem.md",
        "---\ntitle: {{title}}\ndate: {{date}}\nseverity: sev2\nstatus: review\ntags:\n  - postmortem\n  - incident\n---\n\n# {{title}}\n\n> [!WARNING]\n> Blameless postmortem — focus on systems, detection, and prevention.\n\n## Incident Summary\n- **Impact:** Brief summary of user/system impact\n- **Duration:** Start time – End time\n- **Severity:** SEV2\n\n## Timeline\n| Time | Event |\n|---|---|\n| 10:00 | Alert triggered |\n| 10:15 | Root cause identified |\n| 10:30 | Mitigation deployed & verified |\n\n## Root Cause\nDetailed technical explanation of what failed and why.\n\n## What Went Well / What Didn't\n- **Went well:** Fast detection and clear communication\n- **Needs work:** Missing automated check\n\n## Follow-up Action Items\n- [ ] Add automated monitoring alert\n- [ ] Add regression test coverage\n- [ ] Update runbook\n",
    ),
    (
        "Architecture Decision (ADR)",
        "Architecture",
        "ADR.md",
        "---\ntitle: {{title}}\ndate: {{date}}\nstatus: proposed\ndeciders: \"\"\ntags:\n  - adr\n  - architecture\n---\n\n# {{title}}\n\n## Context\nWhat architectural forces, constraints, and requirements are driving this decision?\n\n## Decision\nWe will adopt **Option A** because ...\n\n## Options Evaluated\n| Option | Pros | Cons |\n|---|---|---|\n| Option A | Simple, fast, local-first | Manual migration |\n| Option B | Feature-rich | Heavy dependencies |\n\n## Consequences\n- **Positive:** Cleaner boundaries and easier testing\n- **Negative / Tradeoffs:** One-time refactor required\n\n## Action Items\n- [ ] Finalize review with team\n- [ ] Link in [[Architecture Overview]]\n",
    ),
    (
        "Daily Standup",
        "Meetings",
        "Standup.md",
        "---\ntitle: {{title}}\ndate: {{date}}\ntags:\n  - standup\n  - meeting\n---\n\n# {{title}} ({{date}})\n\n## Yesterday\n- Completed implementation of ...\n- Reviewed PRs and fixed ...\n\n## Today\n- [ ] Finish main task\n- [ ] Pair / review open items\n- [ ] Update tests\n\n## Blockers & Help Needed\n- None at the moment\n",
    ),
    (
        "Course & Lecture Notes",
        "Learning",
        "Lecture Notes.md",
        "---\ntitle: {{title}}\ndate: {{date}}\ncourse: \"\"\ninstructor: \"\"\ntags:\n  - course\n  - learning\n---\n\n# {{title}}\n\n## Lecture Overview\n**Date:** {{date}} · **Topic:** Core Concepts\n\n## Key Concepts & Definitions\n- **Concept 1:** Definition and intuition\n- **Concept 2:** How it relates to Concept 1\n\n## Detailed Notes & Formulas\n$$\nE = mc^2\n$$\n\n```text\nAdd diagrams, pseudocode, or worked examples here.\n```\n\n## Review Questions\n- [ ] Can I explain the main idea in plain language?\n- [ ] Have I solved 2 practice problems?\n",
    ),
    (
        "Travel Itinerary",
        "Personal",
        "Travel Itinerary.md",
        "---\ntitle: {{title}}\ndate: {{date}}\ndestination: \"\"\ntags:\n  - travel\n  - personal\n---\n\n# {{title}}\n\n## Trip Overview\n| Detail | Info |\n|---|---|\n| **Destination** | - |\n| **Dates** | {{date}} |\n| **Accommodation** | - |\n| **Transport** | Flight / Train |\n\n## Packing Checklist\n- [ ] Passport / ID & tickets\n- [ ] Chargers, power bank & adapters\n- [ ] Essentials & medication\n\n## Day-by-Day Plan\n- **Day 1:** Arrival, check-in, evening walk\n- **Day 2:** Main sightseeing & local food\n- **Day 3:** Morning café & departure\n",
    ),
    (
        "Monthly Budget",
        "Personal",
        "Monthly Budget.md",
        "---\ntitle: {{title}}\ndate: {{date}}\nmonth: \"\"\ntags:\n  - finance\n  - personal\n---\n\n# {{title}}\n\n## Income\n| Source | Expected | Actual |\n|---|---|---|\n| Primary | - | - |\n| Other | - | - |\n\n## Fixed & Variable Expenses\n| Category | Budget | Actual |\n|---|---|---|\n| Housing & Utilities | - | - |\n| Groceries & Dining | - | - |\n| Transport | - | - |\n| Subscriptions | - | - |\n\n## Savings & Goals\n- [ ] Transfer to emergency fund\n- [ ] Monthly investment contribution\n- [ ] Review recurring subscriptions\n",
    ),
];

fn make_canvas_node(
    id: &str,
    kind: CanvasNodeKind,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    color: CanvasColor,
) -> CanvasNode {
    let mut n = CanvasNode::new(id.to_string(), kind, x, y, w, h);
    n.color = color;
    n
}

fn make_canvas_edge(id: &str, from: &str, to: &str) -> CanvasEdge {
    CanvasEdge {
        id: id.to_string(),
        from_node: from.to_string(),
        from_side: EdgeSide::Right,
        to_node: to.to_string(),
        to_side: EdgeSide::Left,
        from_pos: None,
        to_pos: None,
        label: String::new(),
        stroke_color: None,
        stroke_width: 2.0,
        dashed: false,
        edge_style: Default::default(),
        arrow_kind: Default::default(),
    }
}

fn builtin_canvas_templates(folder: &str) -> Vec<TemplateEntry> {
    let brainstorm = CanvasDocument {
        nodes: vec![
            make_canvas_node(
                "center",
                CanvasNodeKind::Shape {
                    shape: VectorShape::Pill,
                    label: "Core Idea".to_string(),
                },
                240.0,
                160.0,
                180.0,
                70.0,
                CanvasColor::Indigo,
            ),
            make_canvas_node(
                "n1",
                CanvasNodeKind::Text {
                    text: "## Problem\nWhat pain point?".to_string(),
                },
                20.0,
                40.0,
                190.0,
                100.0,
                CanvasColor::Rose,
            ),
            make_canvas_node(
                "n2",
                CanvasNodeKind::Text {
                    text: "## Audience\nWho benefits?".to_string(),
                },
                470.0,
                40.0,
                190.0,
                100.0,
                CanvasColor::Sky,
            ),
            make_canvas_node(
                "n3",
                CanvasNodeKind::Text {
                    text: "## Solutions\nKey features".to_string(),
                },
                20.0,
                260.0,
                190.0,
                100.0,
                CanvasColor::Emerald,
            ),
            make_canvas_node(
                "n4",
                CanvasNodeKind::Text {
                    text: "## Next Steps\nAction items".to_string(),
                },
                470.0,
                260.0,
                190.0,
                100.0,
                CanvasColor::Amber,
            ),
        ],
        edges: vec![
            make_canvas_edge("e1", "n1", "center"),
            make_canvas_edge("e2", "center", "n2"),
            make_canvas_edge("e3", "n3", "center"),
            make_canvas_edge("e4", "center", "n4"),
        ],
        background_color: None,
        show_grid: true,
    };

    let arch = CanvasDocument {
        nodes: vec![
            make_canvas_node(
                "client",
                CanvasNodeKind::Shape {
                    shape: VectorShape::RoundedRect,
                    label: "Client App".to_string(),
                },
                40.0,
                140.0,
                160.0,
                80.0,
                CanvasColor::Sky,
            ),
            make_canvas_node(
                "api",
                CanvasNodeKind::Shape {
                    shape: VectorShape::Hexagon,
                    label: "API Gateway".to_string(),
                },
                250.0,
                140.0,
                150.0,
                80.0,
                CanvasColor::Indigo,
            ),
            make_canvas_node(
                "svc",
                CanvasNodeKind::Shape {
                    shape: VectorShape::RoundedRect,
                    label: "Core Service".to_string(),
                },
                450.0,
                70.0,
                160.0,
                75.0,
                CanvasColor::Emerald,
            ),
            make_canvas_node(
                "db",
                CanvasNodeKind::Shape {
                    shape: VectorShape::RoundedRect,
                    label: "Database".to_string(),
                },
                450.0,
                210.0,
                160.0,
                75.0,
                CanvasColor::Amber,
            ),
        ],
        edges: vec![
            make_canvas_edge("a1", "client", "api"),
            make_canvas_edge("a2", "api", "svc"),
            make_canvas_edge("a3", "api", "db"),
        ],
        background_color: None,
        show_grid: true,
    };

    let kanban = CanvasDocument {
        nodes: vec![
            make_canvas_node(
                "todo",
                CanvasNodeKind::Frame {
                    title: "To Do".to_string(),
                },
                30.0,
                40.0,
                200.0,
                280.0,
                CanvasColor::Default,
            ),
            make_canvas_node(
                "prog",
                CanvasNodeKind::Frame {
                    title: "In Progress".to_string(),
                },
                260.0,
                40.0,
                200.0,
                280.0,
                CanvasColor::Amber,
            ),
            make_canvas_node(
                "done",
                CanvasNodeKind::Frame {
                    title: "Done".to_string(),
                },
                490.0,
                40.0,
                200.0,
                280.0,
                CanvasColor::Emerald,
            ),
            make_canvas_node(
                "t1",
                CanvasNodeKind::Text {
                    text: "Research requirements".to_string(),
                },
                45.0,
                95.0,
                170.0,
                70.0,
                CanvasColor::Sky,
            ),
            make_canvas_node(
                "t2",
                CanvasNodeKind::Text {
                    text: "Build core workflow".to_string(),
                },
                275.0,
                95.0,
                170.0,
                70.0,
                CanvasColor::Indigo,
            ),
        ],
        edges: Vec::new(),
        background_color: None,
        show_grid: true,
    };

    vec![
        TemplateEntry {
            id: "builtin:canvas:Brainstorming Board".to_string(),
            name: "Brainstorming Board".to_string(),
            category: "Productivity",
            filename: format!("{folder}/Brainstorming Board.canvas"),
            kind: TemplateKind::Canvas,
            rel_path: None,
            content: serde_json::to_string_pretty(&brainstorm).unwrap_or_default(),
            is_builtin: true,
            is_blank: false,
        },
        TemplateEntry {
            id: "builtin:canvas:System Architecture".to_string(),
            name: "System Architecture".to_string(),
            category: "Architecture",
            filename: format!("{folder}/System Architecture.canvas"),
            kind: TemplateKind::Canvas,
            rel_path: None,
            content: serde_json::to_string_pretty(&arch).unwrap_or_default(),
            is_builtin: true,
            is_blank: false,
        },
        TemplateEntry {
            id: "builtin:canvas:Kanban Board".to_string(),
            name: "Kanban Board".to_string(),
            category: "Projects",
            filename: format!("{folder}/Kanban Board.canvas"),
            kind: TemplateKind::Canvas,
            rel_path: None,
            content: serde_json::to_string_pretty(&kanban).unwrap_or_default(),
            is_builtin: true,
            is_blank: false,
        },
        TemplateEntry {
            id: "builtin:canvas:User Journey Map".to_string(),
            name: "User Journey Map".to_string(),
            category: "Projects",
            filename: format!("{folder}/User Journey Map.canvas"),
            kind: TemplateKind::Canvas,
            rel_path: None,
            content: serde_json::to_string_pretty(&CanvasDocument {
                nodes: vec![
                    make_canvas_node(
                        "s1",
                        CanvasNodeKind::Shape {
                            shape: VectorShape::Pill,
                            label: "1. Discovery".to_string(),
                        },
                        30.0,
                        120.0,
                        150.0,
                        64.0,
                        CanvasColor::Sky,
                    ),
                    make_canvas_node(
                        "s2",
                        CanvasNodeKind::Shape {
                            shape: VectorShape::Pill,
                            label: "2. Onboarding".to_string(),
                        },
                        220.0,
                        120.0,
                        150.0,
                        64.0,
                        CanvasColor::Indigo,
                    ),
                    make_canvas_node(
                        "s3",
                        CanvasNodeKind::Shape {
                            shape: VectorShape::Pill,
                            label: "3. Core Value".to_string(),
                        },
                        410.0,
                        120.0,
                        150.0,
                        64.0,
                        CanvasColor::Emerald,
                    ),
                    make_canvas_node(
                        "s4",
                        CanvasNodeKind::Shape {
                            shape: VectorShape::Pill,
                            label: "4. Retention".to_string(),
                        },
                        600.0,
                        120.0,
                        150.0,
                        64.0,
                        CanvasColor::Amber,
                    ),
                ],
                edges: vec![
                    make_canvas_edge("j1", "s1", "s2"),
                    make_canvas_edge("j2", "s2", "s3"),
                    make_canvas_edge("j3", "s3", "s4"),
                ],
                background_color: None,
                show_grid: true,
            })
            .unwrap_or_default(),
            is_builtin: true,
            is_blank: false,
        },
        TemplateEntry {
            id: "builtin:canvas:SWOT Analysis".to_string(),
            name: "SWOT Analysis".to_string(),
            category: "Productivity",
            filename: format!("{folder}/SWOT Analysis.canvas"),
            kind: TemplateKind::Canvas,
            rel_path: None,
            content: serde_json::to_string_pretty(&CanvasDocument {
                nodes: vec![
                    make_canvas_node(
                        "sw_s",
                        CanvasNodeKind::Frame {
                            title: "Strengths".to_string(),
                        },
                        30.0,
                        30.0,
                        230.0,
                        160.0,
                        CanvasColor::Emerald,
                    ),
                    make_canvas_node(
                        "sw_w",
                        CanvasNodeKind::Frame {
                            title: "Weaknesses".to_string(),
                        },
                        280.0,
                        30.0,
                        230.0,
                        160.0,
                        CanvasColor::Rose,
                    ),
                    make_canvas_node(
                        "sw_o",
                        CanvasNodeKind::Frame {
                            title: "Opportunities".to_string(),
                        },
                        30.0,
                        210.0,
                        230.0,
                        160.0,
                        CanvasColor::Sky,
                    ),
                    make_canvas_node(
                        "sw_t",
                        CanvasNodeKind::Frame {
                            title: "Threats".to_string(),
                        },
                        280.0,
                        210.0,
                        230.0,
                        160.0,
                        CanvasColor::Amber,
                    ),
                ],
                edges: Vec::new(),
                background_color: None,
                show_grid: true,
            })
            .unwrap_or_default(),
            is_builtin: true,
            is_blank: false,
        },
        TemplateEntry {
            id: "builtin:canvas:Decision Flowchart".to_string(),
            name: "Decision Flowchart".to_string(),
            category: "Architecture",
            filename: format!("{folder}/Decision Flowchart.canvas"),
            kind: TemplateKind::Canvas,
            rel_path: None,
            content: serde_json::to_string_pretty(&CanvasDocument {
                nodes: vec![
                    make_canvas_node(
                        "start",
                        CanvasNodeKind::Shape {
                            shape: VectorShape::Pill,
                            label: "Trigger Event".to_string(),
                        },
                        40.0,
                        140.0,
                        140.0,
                        64.0,
                        CanvasColor::Indigo,
                    ),
                    make_canvas_node(
                        "cond",
                        CanvasNodeKind::Shape {
                            shape: VectorShape::Diamond,
                            label: "Valid?".to_string(),
                        },
                        230.0,
                        122.0,
                        120.0,
                        100.0,
                        CanvasColor::Amber,
                    ),
                    make_canvas_node(
                        "yes",
                        CanvasNodeKind::Shape {
                            shape: VectorShape::RoundedRect,
                            label: "Process & Save".to_string(),
                        },
                        410.0,
                        60.0,
                        160.0,
                        68.0,
                        CanvasColor::Emerald,
                    ),
                    make_canvas_node(
                        "no",
                        CanvasNodeKind::Shape {
                            shape: VectorShape::RoundedRect,
                            label: "Return Error".to_string(),
                        },
                        410.0,
                        200.0,
                        160.0,
                        68.0,
                        CanvasColor::Rose,
                    ),
                ],
                edges: vec![
                    make_canvas_edge("d1", "start", "cond"),
                    make_canvas_edge("d2", "cond", "yes"),
                    make_canvas_edge("d3", "cond", "no"),
                ],
                background_color: None,
                show_grid: true,
            })
            .unwrap_or_default(),
            is_builtin: true,
            is_blank: false,
        },
        TemplateEntry {
            id: "builtin:canvas:Product Roadmap".to_string(),
            name: "Product Roadmap".to_string(),
            category: "Projects",
            filename: format!("{folder}/Product Roadmap.canvas"),
            kind: TemplateKind::Canvas,
            rel_path: None,
            content: serde_json::to_string_pretty(&CanvasDocument {
                nodes: vec![
                    make_canvas_node(
                        "q1",
                        CanvasNodeKind::Frame {
                            title: "Q1 · Foundation".to_string(),
                        },
                        20.0,
                        30.0,
                        190.0,
                        240.0,
                        CanvasColor::Sky,
                    ),
                    make_canvas_node(
                        "q2",
                        CanvasNodeKind::Frame {
                            title: "Q2 · Growth".to_string(),
                        },
                        230.0,
                        30.0,
                        190.0,
                        240.0,
                        CanvasColor::Indigo,
                    ),
                    make_canvas_node(
                        "q3",
                        CanvasNodeKind::Frame {
                            title: "Q3 · Scale".to_string(),
                        },
                        440.0,
                        30.0,
                        190.0,
                        240.0,
                        CanvasColor::Emerald,
                    ),
                    make_canvas_node(
                        "m1",
                        CanvasNodeKind::Text {
                            text: "Core MVP launch".to_string(),
                        },
                        35.0,
                        85.0,
                        160.0,
                        64.0,
                        CanvasColor::Sky,
                    ),
                    make_canvas_node(
                        "m2",
                        CanvasNodeKind::Text {
                            text: "Team collaboration".to_string(),
                        },
                        245.0,
                        85.0,
                        160.0,
                        64.0,
                        CanvasColor::Indigo,
                    ),
                    make_canvas_node(
                        "m3",
                        CanvasNodeKind::Text {
                            text: "Enterprise SSO".to_string(),
                        },
                        455.0,
                        85.0,
                        160.0,
                        64.0,
                        CanvasColor::Emerald,
                    ),
                ],
                edges: vec![
                    make_canvas_edge("r1", "m1", "m2"),
                    make_canvas_edge("r2", "m2", "m3"),
                ],
                background_color: None,
                show_grid: true,
            })
            .unwrap_or_default(),
            is_builtin: true,
            is_blank: false,
        },
        TemplateEntry {
            id: "builtin:canvas:Retrospective Board".to_string(),
            name: "Retrospective Board".to_string(),
            category: "Meetings",
            filename: format!("{folder}/Retrospective Board.canvas"),
            kind: TemplateKind::Canvas,
            rel_path: None,
            content: serde_json::to_string_pretty(&CanvasDocument {
                nodes: vec![
                    make_canvas_node(
                        "ret_start",
                        CanvasNodeKind::Frame {
                            title: "Start Doing".to_string(),
                        },
                        20.0,
                        30.0,
                        190.0,
                        240.0,
                        CanvasColor::Emerald,
                    ),
                    make_canvas_node(
                        "ret_stop",
                        CanvasNodeKind::Frame {
                            title: "Stop Doing".to_string(),
                        },
                        230.0,
                        30.0,
                        190.0,
                        240.0,
                        CanvasColor::Rose,
                    ),
                    make_canvas_node(
                        "ret_cont",
                        CanvasNodeKind::Frame {
                            title: "Continue Doing".to_string(),
                        },
                        440.0,
                        30.0,
                        190.0,
                        240.0,
                        CanvasColor::Sky,
                    ),
                    make_canvas_node(
                        "rs1",
                        CanvasNodeKind::Text {
                            text: "Automate smoke tests".to_string(),
                        },
                        35.0,
                        85.0,
                        160.0,
                        65.0,
                        CanvasColor::Emerald,
                    ),
                    make_canvas_node(
                        "rs2",
                        CanvasNodeKind::Text {
                            text: "Pair programming".to_string(),
                        },
                        455.0,
                        85.0,
                        160.0,
                        65.0,
                        CanvasColor::Sky,
                    ),
                ],
                edges: Vec::new(),
                background_color: None,
                show_grid: true,
            })
            .unwrap_or_default(),
            is_builtin: true,
            is_blank: false,
        },
        TemplateEntry {
            id: "builtin:canvas:Microservices Map".to_string(),
            name: "Microservices Map".to_string(),
            category: "Architecture",
            filename: format!("{folder}/Microservices Map.canvas"),
            kind: TemplateKind::Canvas,
            rel_path: None,
            content: serde_json::to_string_pretty(&CanvasDocument {
                nodes: vec![
                    make_canvas_node(
                        "gw",
                        CanvasNodeKind::Shape {
                            shape: VectorShape::Hexagon,
                            label: "API Gateway".to_string(),
                        },
                        30.0,
                        140.0,
                        150.0,
                        75.0,
                        CanvasColor::Indigo,
                    ),
                    make_canvas_node(
                        "auth_s",
                        CanvasNodeKind::Shape {
                            shape: VectorShape::RoundedRect,
                            label: "Auth Service".to_string(),
                        },
                        240.0,
                        40.0,
                        150.0,
                        64.0,
                        CanvasColor::Sky,
                    ),
                    make_canvas_node(
                        "ord_s",
                        CanvasNodeKind::Shape {
                            shape: VectorShape::RoundedRect,
                            label: "Orders Service".to_string(),
                        },
                        240.0,
                        145.0,
                        150.0,
                        64.0,
                        CanvasColor::Emerald,
                    ),
                    make_canvas_node(
                        "not_s",
                        CanvasNodeKind::Shape {
                            shape: VectorShape::RoundedRect,
                            label: "Notifications".to_string(),
                        },
                        240.0,
                        250.0,
                        150.0,
                        64.0,
                        CanvasColor::Amber,
                    ),
                    make_canvas_node(
                        "bus",
                        CanvasNodeKind::Shape {
                            shape: VectorShape::Pill,
                            label: "Event Bus".to_string(),
                        },
                        450.0,
                        145.0,
                        140.0,
                        64.0,
                        CanvasColor::Rose,
                    ),
                ],
                edges: vec![
                    make_canvas_edge("ms1", "gw", "auth_s"),
                    make_canvas_edge("ms2", "gw", "ord_s"),
                    make_canvas_edge("ms3", "ord_s", "bus"),
                    make_canvas_edge("ms4", "not_s", "bus"),
                ],
                background_color: None,
                show_grid: true,
            })
            .unwrap_or_default(),
            is_builtin: true,
            is_blank: false,
        },
        TemplateEntry {
            id: "builtin:canvas:Weekly Planner".to_string(),
            name: "Weekly Planner".to_string(),
            category: "Productivity",
            filename: format!("{folder}/Weekly Planner.canvas"),
            kind: TemplateKind::Canvas,
            rel_path: None,
            content: serde_json::to_string_pretty(&CanvasDocument {
                nodes: vec![
                    make_canvas_node(
                        "w1",
                        CanvasNodeKind::Frame {
                            title: "Mon – Tue".to_string(),
                        },
                        20.0,
                        30.0,
                        190.0,
                        230.0,
                        CanvasColor::Sky,
                    ),
                    make_canvas_node(
                        "w2",
                        CanvasNodeKind::Frame {
                            title: "Wed – Thu".to_string(),
                        },
                        230.0,
                        30.0,
                        190.0,
                        230.0,
                        CanvasColor::Indigo,
                    ),
                    make_canvas_node(
                        "w3",
                        CanvasNodeKind::Frame {
                            title: "Fri – Weekend".to_string(),
                        },
                        440.0,
                        30.0,
                        190.0,
                        230.0,
                        CanvasColor::Emerald,
                    ),
                ],
                edges: Vec::new(),
                background_color: None,
                show_grid: true,
            })
            .unwrap_or_default(),
            is_builtin: true,
            is_blank: false,
        },
    ]
}

fn builtin_db_templates(folder: &str) -> Vec<TemplateEntry> {
    let blog = DbSchemaDocument::starter_blog();
    let ecom = DbSchemaDocument::starter_ecommerce(DbEngine::Postgres);
    let auth = DbSchemaDocument::starter_auth(DbEngine::Postgres);
    let mut mongo = DbSchemaDocument::starter_blog();
    mongo.name = "mongo_app".to_string();
    mongo.engine = DbEngine::MongoDb;

    let mut saas = DbSchemaDocument {
        name: "saas_multitenant".to_string(),
        engine: DbEngine::Postgres,
        tables: Vec::new(),
    }
    .parse_from_code(
        "CREATE TABLE organizations (\n  id uuid PRIMARY KEY,\n  name text NOT NULL,\n  slug text UNIQUE NOT NULL\n);\nCREATE TABLE memberships (\n  id uuid PRIMARY KEY,\n  org_id uuid REFERENCES organizations(id),\n  role text NOT NULL\n);\nCREATE TABLE subscriptions (\n  id uuid PRIMARY KEY,\n  org_id uuid REFERENCES organizations(id),\n  plan text NOT NULL,\n  status text NOT NULL\n);",
    )
    .document;
    saas.auto_layout();

    let mut tasks = DbSchemaDocument {
        name: "project_tracker".to_string(),
        engine: DbEngine::Sql,
        tables: Vec::new(),
    }
    .parse_from_code(
        "CREATE TABLE projects (\n  id integer PRIMARY KEY,\n  name text NOT NULL,\n  status text NOT NULL\n);\nCREATE TABLE tasks (\n  id integer PRIMARY KEY,\n  project_id integer REFERENCES projects(id),\n  title text NOT NULL,\n  done boolean NOT NULL\n);\nCREATE TABLE task_comments (\n  id integer PRIMARY KEY,\n  task_id integer REFERENCES tasks(id),\n  body text NOT NULL\n);",
    )
    .document;
    tasks.auto_layout();

    let mut social = DbSchemaDocument {
        name: "social_feed".to_string(),
        engine: DbEngine::MongoDb,
        tables: Vec::new(),
    }
    .parse_from_code(
        "const profilesSchema = new mongoose.Schema({\n  handle: { type: String, required: true, unique: true },\n  bio: { type: String }\n});\nconst postsSchema = new mongoose.Schema({\n  author_id: { type: mongoose.Schema.Types.ObjectId, ref: 'profiles', required: true },\n  body: { type: String, required: true },\n  likes: { type: Number }\n});\nconst followsSchema = new mongoose.Schema({\n  follower_id: { type: mongoose.Schema.Types.ObjectId, ref: 'profiles', required: true },\n  target_id: { type: mongoose.Schema.Types.ObjectId, ref: 'profiles', required: true }\n});",
    )
    .document;
    social.auto_layout();

    let mut crm = DbSchemaDocument {
        name: "crm_pipeline".to_string(),
        engine: DbEngine::Postgres,
        tables: Vec::new(),
    }
    .parse_from_code(
        "CREATE TABLE accounts (\n  id uuid PRIMARY KEY,\n  company text NOT NULL,\n  industry text\n);\nCREATE TABLE contacts (\n  id uuid PRIMARY KEY,\n  account_id uuid REFERENCES accounts(id),\n  email text UNIQUE NOT NULL,\n  full_name text NOT NULL\n);\nCREATE TABLE deals (\n  id uuid PRIMARY KEY,\n  account_id uuid REFERENCES accounts(id),\n  stage text NOT NULL,\n  amount numeric NOT NULL\n);",
    )
    .document;
    crm.auto_layout();

    let mut lms = DbSchemaDocument {
        name: "lms_courses".to_string(),
        engine: DbEngine::Postgres,
        tables: Vec::new(),
    }
    .parse_from_code(
        "CREATE TABLE instructors (\n  id uuid PRIMARY KEY,\n  name text NOT NULL\n);\nCREATE TABLE courses (\n  id uuid PRIMARY KEY,\n  instructor_id uuid REFERENCES instructors(id),\n  title text NOT NULL\n);\nCREATE TABLE lessons (\n  id uuid PRIMARY KEY,\n  course_id uuid REFERENCES courses(id),\n  title text NOT NULL,\n  position integer NOT NULL\n);",
    )
    .document;
    lms.auto_layout();

    let mut analytics = DbSchemaDocument {
        name: "analytics_events".to_string(),
        engine: DbEngine::Sql,
        tables: Vec::new(),
    }
    .parse_from_code(
        "CREATE TABLE sessions (\n  id integer PRIMARY KEY,\n  user_agent text,\n  started_at timestamp NOT NULL\n);\nCREATE TABLE events (\n  id integer PRIMARY KEY,\n  session_id integer REFERENCES sessions(id),\n  event_name text NOT NULL,\n  payload text\n);",
    )
    .document;
    analytics.auto_layout();

    vec![
        TemplateEntry {
            id: "builtin:db:Blog Platform".to_string(),
            name: "Blog Platform".to_string(),
            category: "Architecture",
            filename: format!("{folder}/Blog Platform.dbschema"),
            kind: TemplateKind::Database,
            rel_path: None,
            content: blog.to_json(),
            is_builtin: true,
            is_blank: false,
        },
        TemplateEntry {
            id: "builtin:db:E-Commerce Core".to_string(),
            name: "E-Commerce Core".to_string(),
            category: "Projects",
            filename: format!("{folder}/E-Commerce Core.dbschema"),
            kind: TemplateKind::Database,
            rel_path: None,
            content: ecom.to_json(),
            is_builtin: true,
            is_blank: false,
        },
        TemplateEntry {
            id: "builtin:db:Auth & RBAC".to_string(),
            name: "Auth & RBAC".to_string(),
            category: "Architecture",
            filename: format!("{folder}/Auth & RBAC.dbschema"),
            kind: TemplateKind::Database,
            rel_path: None,
            content: auth.to_json(),
            is_builtin: true,
            is_blank: false,
        },
        TemplateEntry {
            id: "builtin:db:MongoDB App Schema".to_string(),
            name: "MongoDB App Schema".to_string(),
            category: "Architecture",
            filename: format!("{folder}/MongoDB App Schema.dbschema"),
            kind: TemplateKind::Database,
            rel_path: None,
            content: mongo.to_json(),
            is_builtin: true,
            is_blank: false,
        },
        TemplateEntry {
            id: "builtin:db:SaaS Multi-Tenant".to_string(),
            name: "SaaS Multi-Tenant".to_string(),
            category: "Architecture",
            filename: format!("{folder}/SaaS Multi-Tenant.dbschema"),
            kind: TemplateKind::Database,
            rel_path: None,
            content: saas.to_json(),
            is_builtin: true,
            is_blank: false,
        },
        TemplateEntry {
            id: "builtin:db:Task & Project Manager".to_string(),
            name: "Task & Project Manager".to_string(),
            category: "Projects",
            filename: format!("{folder}/Task & Project Manager.dbschema"),
            kind: TemplateKind::Database,
            rel_path: None,
            content: tasks.to_json(),
            is_builtin: true,
            is_blank: false,
        },
        TemplateEntry {
            id: "builtin:db:Social Network Feed".to_string(),
            name: "Social Network Feed".to_string(),
            category: "Engineering",
            filename: format!("{folder}/Social Network Feed.dbschema"),
            kind: TemplateKind::Database,
            rel_path: None,
            content: social.to_json(),
            is_builtin: true,
            is_blank: false,
        },
        TemplateEntry {
            id: "builtin:db:CRM & Sales Pipeline".to_string(),
            name: "CRM & Sales Pipeline".to_string(),
            category: "Projects",
            filename: format!("{folder}/CRM & Sales Pipeline.dbschema"),
            kind: TemplateKind::Database,
            rel_path: None,
            content: crm.to_json(),
            is_builtin: true,
            is_blank: false,
        },
        TemplateEntry {
            id: "builtin:db:LMS & Courses".to_string(),
            name: "LMS & Courses".to_string(),
            category: "Learning",
            filename: format!("{folder}/LMS & Courses.dbschema"),
            kind: TemplateKind::Database,
            rel_path: None,
            content: lms.to_json(),
            is_builtin: true,
            is_blank: false,
        },
        TemplateEntry {
            id: "builtin:db:Analytics & Events".to_string(),
            name: "Analytics & Events".to_string(),
            category: "Engineering",
            filename: format!("{folder}/Analytics & Events.dbschema"),
            kind: TemplateKind::Database,
            rel_path: None,
            content: analytics.to_json(),
            is_builtin: true,
            is_blank: false,
        },
    ]
}

fn list_vault_all_templates(root: &std::path::Path, folder: &str) -> Vec<TemplateEntry> {
    let dir = root.join(folder);
    if !dir.is_dir() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut stack = vec![dir.clone()];
    while let Some(cur) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&cur) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            if !p.is_file() {
                continue;
            }
            let ext = p
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            let kind = match ext.as_str() {
                "md" => TemplateKind::Note,
                "canvas" => TemplateKind::Canvas,
                "dbschema" | "erd" => TemplateKind::Database,
                _ => continue,
            };
            let Ok(rel) = p.strip_prefix(root) else {
                continue;
            };
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            let name = p
                .strip_prefix(&dir)
                .ok()
                .and_then(|r| r.with_extension("").to_str().map(|s| s.replace('\\', "/")))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| {
                    p.file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Template")
                        .to_string()
                });
            let content = std::fs::read_to_string(&p).unwrap_or_default();
            out.push(TemplateEntry {
                id: format!("vault:{rel_str}"),
                name,
                category: "Vault",
                filename: rel_str,
                kind,
                rel_path: Some(rel.to_path_buf()),
                content,
                is_builtin: false,
                is_blank: false,
            });
        }
    }
    out.sort_by_key(|a| a.name.to_ascii_lowercase());
    out
}

/// Word/Office-inspired visual template gallery page:
/// - Top row: Blank documents (Blank Note, Blank Canvas, Blank Database) + custom Vault templates
/// - Search bar + "Suggested searches:" category links (All, Notes, Canvas, Database, Productivity, Meetings, Projects, Architecture, Vault)
/// - Visual thumbnail gallery grid (rendered previews, never raw Markdown/JSON)
/// - Clicking a card opens a full rendered preview & creation dialog
#[component]
pub fn TemplatesView() -> Element {
    let mut state = use_context::<WorkspaceState>();
    let mut query = use_signal(String::new);
    let mut active_filter = use_signal(|| "All".to_string());
    let mut modal_entry = use_signal(|| Option::<TemplateEntry>::None);
    let mut new_title = use_signal(String::new);

    let folder = state.configured_templates_folder();
    let dark = (state.dark_mode)();

    let catalog_memo = use_memo(move || {
        let f = state.configured_templates_folder();
        let vault_root = (state.vault)().map(|v| v.root_path);
        let _tree_rev = (state.vault_tree)().len();

        let vault_entries: Vec<TemplateEntry> = if let Some(ref root) = vault_root {
            list_vault_all_templates(root, &f)
        } else {
            Vec::new()
        };

        let blank_entries = vec![
            TemplateEntry {
                id: "blank:note".to_string(),
                name: "Blank note".to_string(),
                category: "Productivity",
                filename: "Untitled.md".to_string(),
                kind: TemplateKind::Note,
                rel_path: None,
                content: String::new(),
                is_builtin: true,
                is_blank: true,
            },
            TemplateEntry {
                id: "blank:canvas".to_string(),
                name: "Blank canvas".to_string(),
                category: "Productivity",
                filename: "Untitled.canvas".to_string(),
                kind: TemplateKind::Canvas,
                rel_path: None,
                content: String::new(),
                is_builtin: true,
                is_blank: true,
            },
            TemplateEntry {
                id: "blank:db".to_string(),
                name: "Blank database".to_string(),
                category: "Architecture",
                filename: "Untitled.dbschema".to_string(),
                kind: TemplateKind::Database,
                rel_path: None,
                content: String::new(),
                is_builtin: true,
                is_blank: true,
            },
        ];

        let mut gallery_entries: Vec<TemplateEntry> = vault_entries.clone();
        for (name, category, filename, content) in BUILTIN_NOTE_TEMPLATES {
            if !vault_entries
                .iter()
                .any(|e| e.kind == TemplateKind::Note && e.name.eq_ignore_ascii_case(name))
            {
                gallery_entries.push(TemplateEntry {
                    id: format!("builtin:note:{name}"),
                    name: name.to_string(),
                    category,
                    filename: format!("{f}/{filename}"),
                    kind: TemplateKind::Note,
                    rel_path: None,
                    content: content.to_string(),
                    is_builtin: true,
                    is_blank: false,
                });
            }
        }
        for entry in builtin_canvas_templates(&f) {
            if !vault_entries
                .iter()
                .any(|e| e.kind == TemplateKind::Canvas && e.name.eq_ignore_ascii_case(&entry.name))
            {
                gallery_entries.push(entry);
            }
        }
        for entry in builtin_db_templates(&f) {
            if !vault_entries
                .iter()
                .any(|e| e.kind == TemplateKind::Database && e.name.eq_ignore_ascii_case(&entry.name))
            {
                gallery_entries.push(entry);
            }
        }
        (blank_entries, gallery_entries)
    });
    let (blank_entries, gallery_entries) = catalog_memo();

    let total_count = gallery_entries.len();
    let q = query().trim().to_ascii_lowercase();
    let f = active_filter();
    let filtered_gallery: Vec<TemplateEntry> = gallery_entries
        .into_iter()
        .filter(|e| match f.as_str() {
            "All" => true,
            "Notes" => e.kind == TemplateKind::Note,
            "Canvas" => e.kind == TemplateKind::Canvas,
            "Database" => e.kind == TemplateKind::Database,
            "Vault" => !e.is_builtin,
            other => e.category.eq_ignore_ascii_case(other),
        })
        .filter(|e| {
            q.is_empty()
                || e.name.to_ascii_lowercase().contains(&q)
                || e.category.to_ascii_lowercase().contains(&q)
                || e.kind.label().to_ascii_lowercase().contains(&q)
                || e.filename.to_ascii_lowercase().contains(&q)
        })
        .collect();

    let has_active_note = (state.active_note_path)().is_some() && (state.active_doc_editable)();
    let suggested = [
        "All",
        "Notes",
        "Canvas",
        "Database",
        "Productivity",
        "Meetings",
        "Projects",
        "Architecture",
        "Engineering",
        "Learning",
        "Personal",
        "Vault",
    ];

    rsx! {
        div { class: "flex-1 flex flex-col min-w-0 min-h-0 bg-background overflow-hidden",
            // Refined Top Bar
            div { class: "h-12 shrink-0 border-b border-border/70 px-6 flex items-center justify-between gap-4 bg-card/20",
                div { class: "flex items-center gap-3 min-w-0",
                    Button {
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Sm,
                        class: "h-8 px-2.5 text-xs gap-1.5",
                        onclick: move |_| state.active_page.set(ActivePage::Workspace),
                        ArrowLeftIcon { size: 14 }
                        "Back"
                    }
                    div { class: "h-4 w-px bg-border/80" }
                    div { class: "flex items-center gap-2 min-w-0",
                        CopyIcon { size: 15, class: "text-primary shrink-0" }
                        h1 { class: "text-sm font-semibold tracking-tight text-foreground truncate",
                            "Templates"
                        }
                        span { class: "text-[11px] text-muted-foreground hidden sm:inline",
                            "· {total_count} available"
                        }
                    }
                }
                Button {
                    variant: ButtonVariant::Outline,
                    size: ButtonSize::Sm,
                    class: "h-7 px-2.5 text-xs gap-1.5",
                    onclick: move |_| {
                        if state.ensure_workspace() {
                            if let Some(info) = (state.vault)() {
                                let dir = info.root_path.join(&folder);
                                let _ = std::fs::create_dir_all(&dir);
                                let mut name = "New Template".to_string();
                                let mut idx = 1usize;
                                while dir.join(format!("{name}.md")).exists() {
                                    name = format!("New Template {idx}");
                                    idx += 1;
                                }
                                let target = dir.join(format!("{name}.md"));
                                let starter = "---\ntitle: {{title}}\ncreated: {{date}}\ntags: []\n---\n\n# {{title}}\n\n";
                                if std::fs::write(&target, starter).is_ok() {
                                    if let Ok(rel) = target.strip_prefix(&info.root_path) {
                                        let rel_buf = rel.to_path_buf();
                                        if let Some(database) = (state.db)() {
                                            let _ = database.index_document(
                                                &rel_buf,
                                                DocumentKind::Markdown,
                                                starter,
                                            );
                                        }
                                        state.refresh_tree();
                                        state.open_note(rel_buf);
                                        state.active_page.set(ActivePage::Workspace);
                                    }
                                }
                            }
                        }
                    },
                    PlusIcon { size: 12 }
                    "New Template"
                }
            }

            // Scrollable Word-style Gallery Body
            div { class: "flex-1 min-h-0 overflow-y-auto px-8 py-7",
                div { class: "max-w-6xl mx-auto space-y-7",
                    // Top Row: Start Blank
                    div { class: "space-y-3 pb-7 border-b border-border/60",
                        div { class: "text-[11px] font-semibold uppercase tracking-wider text-muted-foreground",
                            "Start Blank"
                        }
                        div { class: "flex flex-wrap items-start gap-5",
                            for entry in blank_entries {
                                {
                                    let kind = entry.kind;
                                    rsx! {
                                        button {
                                            r#type: "button",
                                            class: "group w-36 flex flex-col items-center gap-2 text-center cursor-pointer",
                                            onclick: move |_| {
                                                let ok = match kind {
                                                    TemplateKind::Note => state.create_untitled_note(),
                                                    TemplateKind::Canvas => state.create_untitled_canvas(),
                                                    TemplateKind::Database => state.create_untitled_db_schema(),
                                                };
                                                if ok {
                                                    state.active_page.set(ActivePage::Workspace);
                                                }
                                            },
                                            div { class: "w-36 h-44 rounded-lg border border-border/80 bg-card/60 shadow-xs group-hover:border-primary/60 group-hover:shadow-md group-hover:-translate-y-0.5 transition-all duration-150 flex flex-col items-center justify-center p-3 overflow-hidden relative",
                                                { render_thumbnail(&entry, dark) }
                                            }
                                            span { class: "text-xs font-medium text-foreground/90 group-hover:text-primary transition-colors truncate w-full",
                                                "{entry.name}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Search Bar & Filter Pills Row
                    div { class: "space-y-3",
                        div { class: "relative max-w-md",
                            SearchIcon {
                                size: 14,
                                class: "absolute left-3 top-1/2 -translate-y-1/2 text-muted-foreground pointer-events-none",
                            }
                            Input {
                                size: InputSize::Sm,
                                placeholder: "Search templates by name, type, or category...",
                                class: "h-9 pl-9 pr-8 text-xs bg-card/70",
                                value: query(),
                                on_value_change: move |v| query.set(v),
                            }
                            if !query().is_empty() {
                                button {
                                    r#type: "button",
                                    title: "Clear search",
                                    class: "absolute right-2.5 top-1/2 -translate-y-1/2 h-5 w-5 rounded inline-flex items-center justify-center text-muted-foreground hover:text-foreground hover:bg-muted cursor-pointer",
                                    onclick: move |_| query.set(String::new()),
                                    CloseIcon { size: 12 }
                                }
                            }
                        }

                        div { class: "flex items-center flex-wrap gap-1.5 text-xs",
                            span { class: "text-[11px] font-medium text-muted-foreground mr-1", "Filter:" }
                            for item in suggested {
                                {
                                    let is_act = active_filter() == item;
                                    let item_str = item.to_string();
                                    rsx! {
                                        button {
                                            r#type: "button",
                                            class: if is_act {
                                                "px-2.5 py-1 rounded-full text-[11px] font-medium bg-primary text-primary-foreground cursor-pointer transition-colors"
                                            } else {
                                                "px-2.5 py-1 rounded-full text-[11px] font-medium bg-muted/50 text-muted-foreground hover:text-foreground hover:bg-muted cursor-pointer transition-colors"
                                            },
                                            onclick: move |_| active_filter.set(item_str.clone()),
                                            "{item}"
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Template Thumbnail Gallery Grid
                    if filtered_gallery.is_empty() {
                        div { class: "py-14 rounded-xl border border-dashed border-border/70 bg-card/20 text-center space-y-2.5",
                            p { class: "text-xs text-muted-foreground",
                                "No templates match \"{query()}\" in {active_filter()}."
                            }
                            Button {
                                variant: ButtonVariant::Outline,
                                size: ButtonSize::Sm,
                                class: "h-7 px-3 text-xs",
                                onclick: move |_| {
                                    query.set(String::new());
                                    active_filter.set("All".to_string());
                                },
                                "Show all templates"
                            }
                        }
                    } else {
                        div { class: "grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-5 pt-1",
                            for entry in filtered_gallery {
                                {
                                    let click_entry = entry.clone();
                                    let accent_bar = match entry.kind {
                                        TemplateKind::Note => "h-1 w-full bg-primary/70",
                                        TemplateKind::Canvas => "h-1 w-full bg-emerald-500/70",
                                        TemplateKind::Database => "h-1 w-full bg-sky-500/70",
                                    };
                                    rsx! {
                                        button {
                                            r#type: "button",
                                            class: "group flex flex-col items-center gap-2 text-center cursor-pointer min-w-0",
                                            onclick: move |_| {
                                                new_title.set(String::new());
                                                modal_entry.set(Some(click_entry.clone()));
                                            },
                                            div { class: "w-full aspect-[4/5] rounded-lg border border-border/80 bg-card/70 shadow-xs group-hover:border-primary/60 group-hover:shadow-md group-hover:-translate-y-0.5 transition-all duration-150 overflow-hidden relative flex flex-col",
                                                div { class: "{accent_bar} shrink-0" }
                                                div { class: "flex-1 min-h-0 overflow-hidden p-2.5",
                                                    { render_thumbnail(&entry, dark) }
                                                }
                                                div { class: "px-2.5 py-1.5 border-t border-border/50 bg-muted/25 flex items-center justify-between text-[10px] text-muted-foreground shrink-0",
                                                    span { class: "font-medium", "{entry.kind.label()}" }
                                                    if !entry.is_builtin {
                                                        span { class: "text-primary font-semibold", "Vault" }
                                                    } else {
                                                        span { class: "opacity-75", "{entry.category}" }
                                                    }
                                                }
                                            }
                                            span { class: "text-xs font-medium text-foreground/90 group-hover:text-primary transition-colors truncate w-full px-0.5",
                                                "{entry.name}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Full Preview & Create Dialog when user clicks a template card
            Dialog {
                open: modal_entry().is_some(),
                on_open_change: move |open: bool| {
                    if !open {
                        modal_entry.set(None);
                        new_title.set(String::new());
                    }
                },
                DialogOverlay {
                    dismiss: DismissBehavior {
                        escape_key: true,
                        outside_pointer: true,
                        focus_outside: false,
                    },
                }
                DialogContent { class: "max-w-2xl",
                    if let Some(entry) = modal_entry() {
                        {
                            let entry_name = entry.name.clone();
                            let entry_content = entry.content.clone();
                            let entry_rel = entry.rel_path.clone();
                            let entry_is_builtin = entry.is_builtin;
                            let entry_filename = entry.filename.clone();
                            let entry_kind = entry.kind;

                            let title_for_preview = if new_title().trim().is_empty() {
                                entry_name.clone()
                            } else {
                                new_title().trim().to_string()
                            };

                            let name_for_create = entry_name.clone();
                            let content_for_create = entry_content.clone();
                            let content_for_insert = entry_content.clone();
                            let content_for_save = entry_content.clone();
                            let name_for_save = entry_name.clone();

                            let create_label = match entry_kind {
                                TemplateKind::Note => "Create Note",
                                TemplateKind::Canvas => "Create Canvas",
                                TemplateKind::Database => "Create Database",
                            };

                            rsx! {
                                div { class: "flex items-start justify-between gap-4",
                                    div { class: "space-y-1",
                                        DialogTitle { "{entry_name}" }
                                        DialogDescription { "{entry.kind.label()} template · {entry_filename}" }
                                    }
                                    Badge { variant: BadgeVariant::Secondary, class: "text-[10px] shrink-0",
                                        "{entry.category}"
                                    }
                                }

                                div { class: "h-80 overflow-hidden rounded-lg border border-border bg-muted/20 my-2 flex flex-col",
                                    match entry_kind {
                                        TemplateKind::Note => {
                                            let preview_text = entry_content
                                                .replace("{{title}}", &title_for_preview)
                                                .replace("{{date}}", "2026-12-29")
                                                .replace("{{time}}", "09:45");
                                            let cm_cfg = CmEditorConfig {
                                                font_size: (state.editor_font_size)() as u16,
                                                ..Default::default()
                                            };
                                            rsx! {
                                                div { class: "flex-1 min-h-0 overflow-hidden",
                                                    MarkdownEditor {
                                                        content: preview_text,
                                                        doc_id: Some(entry.id.clone()),
                                                        mode: CmEditorMode::LivePreview,
                                                        theme: if dark { "dark".to_string() } else { "light".to_string() },
                                                        config: cm_cfg,
                                                        read_only: true,
                                                        on_change: move |_| {},
                                                    }
                                                }
                                            }
                                        }
                                        TemplateKind::Canvas => {
                                            let doc = CanvasDocument::from_json(&entry_content);
                                            rsx! {
                                                CanvasPreviewSurface {
                                                    doc,
                                                    dark,
                                                    interactive: true,
                                                    height_class: "h-full".to_string(),
                                                }
                                            }
                                        }
                                        TemplateKind::Database => {
                                            let schema = DbSchemaDocument::from_json(&entry_content);
                                            rsx! {
                                                DbSchemaPreviewSurface {
                                                    schema,
                                                    dark,
                                                    interactive: true,
                                                    height_class: "h-full".to_string(),
                                                }
                                            }
                                        }
                                    }
                                }

                                div { class: "flex flex-wrap items-center justify-between gap-2 pt-1",
                                    Input {
                                        size: InputSize::Sm,
                                        placeholder: "Title (defaults to {entry_name})...",
                                        class: "h-8 flex-1 min-w-44 px-3 text-xs",
                                        value: new_title(),
                                        on_value_change: move |v| new_title.set(v),
                                    }

                                    div { class: "flex items-center flex-wrap gap-2",
                                        if let Some(rel) = entry_rel {
                                            Button {
                                                variant: ButtonVariant::Ghost,
                                                size: ButtonSize::Sm,
                                                class: "h-8 px-2.5 text-xs gap-1",
                                                onclick: move |_| {
                                                    modal_entry.set(None);
                                                    state.open_note(rel.clone());
                                                    state.active_page.set(ActivePage::Workspace);
                                                },
                                                PencilIcon { size: 12 }
                                                "Edit"
                                            }
                                        } else if entry_is_builtin {
                                            Button {
                                                variant: ButtonVariant::Ghost,
                                                size: ButtonSize::Sm,
                                                class: "h-8 px-2.5 text-xs gap-1",
                                                onclick: move |_| {
                                                    if state.ensure_workspace() {
                                                        if let Some(info) = (state.vault)() {
                                                            let dir = info.root_path.join(state.configured_templates_folder());
                                                            let _ = std::fs::create_dir_all(&dir);
                                                            let target = dir.join(format!("{name_for_save}.{}", entry_kind.ext()));
                                                            if std::fs::write(&target, &content_for_save).is_ok() {
                                                                if let Ok(rel) = target.strip_prefix(&info.root_path) {
                                                                    let rel_buf = rel.to_path_buf();
                                                                    if let Some(database) = (state.db)() {
                                                                        let doc_k = if entry_kind == TemplateKind::Canvas {
                                                                            DocumentKind::Canvas
                                                                        } else {
                                                                            DocumentKind::Markdown
                                                                        };
                                                                        let _ = database.index_document(
                                                                            &rel_buf,
                                                                            doc_k,
                                                                            &content_for_save,
                                                                        );
                                                                    }
                                                                    modal_entry.set(None);
                                                                    state.refresh_tree();
                                                                    state.open_note(rel_buf);
                                                                    state.active_page.set(ActivePage::Workspace);
                                                                }
                                                            }
                                                        }
                                                    }
                                                },
                                                PencilIcon { size: 12 }
                                                "Save & Edit"
                                            }
                                        }

                                        if entry_kind == TemplateKind::Note && has_active_note {
                                            Button {
                                                variant: ButtonVariant::Outline,
                                                size: ButtonSize::Sm,
                                                class: "h-8 px-3 text-xs gap-1.5",
                                                onclick: move |_| {
                                                    state.insert_template_content(&content_for_insert);
                                                    modal_entry.set(None);
                                                    state.active_page.set(ActivePage::Workspace);
                                                },
                                                CopyIcon { size: 12 }
                                                "Insert"
                                            }
                                        }

                                        Button {
                                            variant: ButtonVariant::Primary,
                                            size: ButtonSize::Sm,
                                            class: "h-8 px-3 text-xs gap-1.5",
                                            onclick: move |_| {
                                                let custom = new_title();
                                                let title_opt = if custom.trim().is_empty() {
                                                    None
                                                } else {
                                                    Some(custom)
                                                };
                                                let ok = match entry_kind {
                                                    TemplateKind::Note => state.create_note_from_template_content(
                                                        &name_for_create,
                                                        &content_for_create,
                                                        title_opt,
                                                    ),
                                                    TemplateKind::Canvas => state.create_canvas_from_template_content(
                                                        &name_for_create,
                                                        &content_for_create,
                                                        title_opt,
                                                    ),
                                                    TemplateKind::Database => state.create_db_schema_from_template_content(
                                                        &name_for_create,
                                                        &content_for_create,
                                                        title_opt,
                                                    ),
                                                };
                                                if ok {
                                                    modal_entry.set(None);
                                                    new_title.set(String::new());
                                                    state.active_page.set(ActivePage::Workspace);
                                                }
                                            },
                                            FilePlusIcon { size: 12 }
                                            "{create_label}"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Compact visual thumbnail rendered inside each gallery card.
fn render_thumbnail(entry: &TemplateEntry, dark: bool) -> Element {
    if entry.is_blank {
        let (badge_cls, subtitle) = match entry.kind {
            TemplateKind::Note => ("bg-primary/10 text-primary", "Markdown"),
            TemplateKind::Canvas => ("bg-emerald-500/10 text-emerald-400", "Infinite Board"),
            TemplateKind::Database => ("bg-sky-500/10 text-sky-400", "ERD Schema"),
        };
        return rsx! {
            div { class: "w-full h-full flex flex-col items-center justify-center gap-2.5",
                div { class: "h-10 w-10 rounded-xl {badge_cls} flex items-center justify-center group-hover:scale-105 transition-transform",
                    match entry.kind {
                        TemplateKind::Note => rsx! { FilePlusIcon { size: 18 } },
                        TemplateKind::Canvas => rsx! { NetworkIcon { size: 18 } },
                        TemplateKind::Database => rsx! { CodeIcon { size: 18 } },
                    }
                }
                span { class: "text-[10px] font-medium text-muted-foreground", "{subtitle}" }
            }
        };
    }

    match entry.kind {
        TemplateKind::Note => {
            let preview_text = entry
                .content
                .replace("{{title}}", &entry.name)
                .replace("{{date}}", "2026-12-29")
                .replace("{{time}}", "09:45");
            let blocks = parse_document_blocks(DocumentKind::Markdown, &preview_text);
            rsx! {
                div { class: "w-full h-full text-left space-y-1.5 overflow-hidden select-none",
                    for block in blocks.into_iter().take(5) {
                        { render_mini_block(&block.kind) }
                    }
                }
            }
        }
        TemplateKind::Canvas => {
            let doc = CanvasDocument::from_json(&entry.content);
            rsx! {
                CanvasPreviewSurface {
                    doc,
                    dark,
                    interactive: false,
                    height_class: "h-full".to_string(),
                }
            }
        }
        TemplateKind::Database => {
            let schema = DbSchemaDocument::from_json(&entry.content);
            rsx! {
                DbSchemaPreviewSurface {
                    schema,
                    dark,
                    interactive: false,
                    height_class: "h-full".to_string(),
                }
            }
        }
    }
}

fn render_mini_block(kind: &BlockKind) -> Element {
    match kind {
        BlockKind::Frontmatter { entries } | BlockKind::YamlSection { entries } => {
            if entries.is_empty() {
                return rsx! {};
            }
            rsx! {
                div { class: "flex flex-wrap gap-1",
                    for e in entries.iter().take(2) {
                        span { class: "px-1 py-0.5 rounded bg-muted text-[8px] text-muted-foreground truncate max-w-20",
                            "{e.key}"
                        }
                    }
                }
            }
        }
        BlockKind::Heading { level, text } => {
            let cls = if *level == 1 {
                "text-[11px] font-bold text-foreground truncate"
            } else {
                "text-[9px] font-semibold text-primary/90 truncate pt-0.5"
            };
            rsx! {
                div { class: "{cls}", "{text}" }
            }
        }
        BlockKind::Paragraph { spans } => {
            let plain: String = spans
                .iter()
                .map(|s| match s {
                    InlineSpan::Text(t)
                    | InlineSpan::Bold(t)
                    | InlineSpan::Italic(t)
                    | InlineSpan::Code(t) => t.as_str(),
                    InlineSpan::Link { label, .. } => label.as_str(),
                    _ => "",
                })
                .collect();
            rsx! {
                p { class: "text-[9px] text-muted-foreground line-clamp-2 leading-tight", "{plain}" }
            }
        }
        BlockKind::List { items, .. } => rsx! {
            div { class: "space-y-0.5",
                for item in items.iter().take(2) {
                    {
                        let txt: String = item
                            .spans
                            .iter()
                            .map(|s| match s {
                                InlineSpan::Text(t) | InlineSpan::Bold(t) | InlineSpan::WikiLink(t) => t.as_str(),
                                _ => "",
                            })
                            .collect();
                        rsx! {
                            div { class: "text-[8px] text-muted-foreground truncate flex items-center gap-1",
                                if item.checked == Some(true) {
                                    ui::icons::SquareCheckIcon { size: 8 }
                                } else if item.checked == Some(false) {
                                    ui::icons::SquareIcon { size: 8 }
                                } else {
                                    span { "•" }
                                }
                                span { class: "truncate", "{txt}" }
                            }
                        }
                    }
                }
            }
        },
        _ => rsx! {},
    }
}

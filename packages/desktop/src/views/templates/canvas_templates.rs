use super::{TemplateEntry, TemplateKind};

const BUILTIN_CANVAS_TEMPLATES: [(&str, &str, &str, &str); 10] = [
    (
        "Brainstorming Board",
        "Productivity",
        "Brainstorming Board.canvas",
        include_str!("../../../assets/Templates/Canvas/brainstorming-board.canvas"),
    ),
    (
        "System Architecture",
        "Architecture",
        "System Architecture.canvas",
        include_str!("../../../assets/Templates/Canvas/system-architecture.canvas"),
    ),
    (
        "Kanban Board",
        "Projects",
        "Kanban Board.canvas",
        include_str!("../../../assets/Templates/Canvas/kanban-board.canvas"),
    ),
    (
        "User Journey Map",
        "Projects",
        "User Journey Map.canvas",
        include_str!("../../../assets/Templates/Canvas/user-journey-map.canvas"),
    ),
    (
        "SWOT Analysis",
        "Productivity",
        "SWOT Analysis.canvas",
        include_str!("../../../assets/Templates/Canvas/swot-analysis.canvas"),
    ),
    (
        "Decision Flowchart",
        "Architecture",
        "Decision Flowchart.canvas",
        include_str!("../../../assets/Templates/Canvas/decision-flowchart.canvas"),
    ),
    (
        "Product Roadmap",
        "Projects",
        "Product Roadmap.canvas",
        include_str!("../../../assets/Templates/Canvas/product-roadmap.canvas"),
    ),
    (
        "Retrospective Board",
        "Meetings",
        "Retrospective Board.canvas",
        include_str!("../../../assets/Templates/Canvas/retrospective-board.canvas"),
    ),
    (
        "Microservices Map",
        "Architecture",
        "Microservices Map.canvas",
        include_str!("../../../assets/Templates/Canvas/microservices-map.canvas"),
    ),
    (
        "Weekly Planner",
        "Productivity",
        "Weekly Planner.canvas",
        include_str!("../../../assets/Templates/Canvas/weekly-planner.canvas"),
    ),
];

pub(super) fn builtin_canvas_templates(folder: &str) -> Vec<TemplateEntry> {
    BUILTIN_CANVAS_TEMPLATES
        .iter()
        .map(|(name, category, filename, content)| TemplateEntry {
            id: format!("builtin:canvas:{name}"),
            name: (*name).to_string(),
            category,
            filename: format!("{folder}/{filename}"),
            kind: TemplateKind::Canvas,
            rel_path: None,
            content: (*content).to_string(),
            is_builtin: true,
            is_blank: false,
        })
        .collect()
}

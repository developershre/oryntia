use super::{TemplateEntry, TemplateKind};

const BUILTIN_DB_TEMPLATES: [(&str, &str, &str, &str); 10] = [
    (
        "Blog Platform",
        "Architecture",
        "Blog Platform.dbschema",
        include_str!("../../../assets/Templates/Database/blog-platform.dbschema"),
    ),
    (
        "E-Commerce Core",
        "Projects",
        "E-Commerce Core.dbschema",
        include_str!("../../../assets/Templates/Database/e-commerce-core.dbschema"),
    ),
    (
        "Auth & RBAC",
        "Architecture",
        "Auth & RBAC.dbschema",
        include_str!("../../../assets/Templates/Database/auth-rbac.dbschema"),
    ),
    (
        "MongoDB App Schema",
        "Architecture",
        "MongoDB App Schema.dbschema",
        include_str!("../../../assets/Templates/Database/mongodb-app-schema.dbschema"),
    ),
    (
        "SaaS Multi-Tenant",
        "Architecture",
        "SaaS Multi-Tenant.dbschema",
        include_str!("../../../assets/Templates/Database/saas-multi-tenant.dbschema"),
    ),
    (
        "Task & Project Manager",
        "Projects",
        "Task & Project Manager.dbschema",
        include_str!("../../../assets/Templates/Database/task-project-manager.dbschema"),
    ),
    (
        "Social Network Feed",
        "Engineering",
        "Social Network Feed.dbschema",
        include_str!("../../../assets/Templates/Database/social-network-feed.dbschema"),
    ),
    (
        "CRM & Sales Pipeline",
        "Projects",
        "CRM & Sales Pipeline.dbschema",
        include_str!("../../../assets/Templates/Database/crm-sales-pipeline.dbschema"),
    ),
    (
        "LMS & Courses",
        "Learning",
        "LMS & Courses.dbschema",
        include_str!("../../../assets/Templates/Database/lms-courses.dbschema"),
    ),
    (
        "Analytics & Events",
        "Engineering",
        "Analytics & Events.dbschema",
        include_str!("../../../assets/Templates/Database/analytics-events.dbschema"),
    ),
];

pub(super) fn builtin_db_templates(folder: &str) -> Vec<TemplateEntry> {
    BUILTIN_DB_TEMPLATES
        .iter()
        .map(|(name, category, filename, content)| TemplateEntry {
            id: format!("builtin:db:{name}"),
            name: (*name).to_string(),
            category,
            filename: format!("{folder}/{filename}"),
            kind: TemplateKind::Database,
            rel_path: None,
            content: (*content).to_string(),
            is_builtin: true,
            is_blank: false,
        })
        .collect()
}

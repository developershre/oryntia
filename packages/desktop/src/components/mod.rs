pub mod assistant_panel;
pub mod document_view;
pub mod left_sidebar;
pub mod media_viewer;
pub mod pdf_viewer;
pub mod right_sidebar;
pub mod template_picker;
pub mod titlebar;

pub use assistant_panel::AssistantChat;
pub use document_view::{CanvasPreviewSurface, DbSchemaPreviewSurface, DocumentView};
pub use left_sidebar::LeftSidebar;
pub use media_viewer::MediaViewer;
pub use pdf_viewer::PdfViewer;
pub use right_sidebar::RightSidebar;
pub use template_picker::TemplatePicker;
pub use titlebar::DesktopTitlebar;

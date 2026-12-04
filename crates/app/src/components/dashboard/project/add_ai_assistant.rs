//! ≈ `components/dashboard/project/add-ai-assistant.tsx`: o elemento "AI Assistant"
//! do menú Create Service (só con `permissions.ai.read`, que comproba a páxina).

use gpui_kit::*;

use super::ai::template_generator;
use crate::components::dashboard::projects::handle_project::OnSaved;

pub fn open(environment_id: String, _project_name: String, on_created: OnSaved, window: &mut Window, cx: &mut App) {
    template_generator::open(environment_id, on_created, window, cx);
}

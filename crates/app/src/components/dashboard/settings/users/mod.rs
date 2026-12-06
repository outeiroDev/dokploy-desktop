//! ≈ `components/dashboard/settings/users`
//!
//! De `project-assignments/` só está o diálogo de borrar usuario: `ShowProjectAssignments`
//! (`ResourceTree`, `ResourceActions`, `ProjectAccessDialog`) usa `project.reassign`, que
//! Dokploy v0.31.8 non ten.

pub mod add_invitation;
pub mod add_permissions;
pub mod change_role;
pub mod project_assignments;
pub mod security_settings;
pub mod show_invitations;
pub mod show_users;

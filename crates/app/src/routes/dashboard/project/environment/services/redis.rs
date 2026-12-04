//! `/dashboard/project/$projectId/environment/$environmentId/services/redis/$redisId`
//! · `apps/dokploy/src/routes/dashboard/project/$projectId/environment/$environmentId/services/redis/$redisId.tsx`
//!
//! A páxina é a mesma nas seis bases de datos: `services::database`.
//!
//! Sen pestana Backups.

use gpui_kit::*;

use crate::router::Route;

pub fn page(route: Route, window: &mut Window, cx: &mut App) -> AnyView {
    super::database::page(route, window, cx)
}

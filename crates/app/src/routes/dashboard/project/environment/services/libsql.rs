//! `/dashboard/project/$projectId/environment/$environmentId/services/libsql/$libsqlId`
//! · `apps/dokploy/src/routes/dashboard/project/$projectId/environment/$environmentId/services/libsql/$libsqlId.tsx`
//!
//! A páxina é a mesma nas seis bases de datos: `services::database`.
//!
//! Sen comprobación de permisos nas pestanas (Dokploy usa aínda `auth.canCreateServices`).

use gpui_kit::*;

use crate::router::Route;

pub fn page(route: Route, window: &mut Window, cx: &mut App) -> AnyView {
    super::database::page(route, window, cx)
}

//! ≈ `apps/dokploy/src/components/dashboard/mysql/`. Os compoñentes son iguais nos seis
//! motores salvo textos, así que a implementación está en `components/dashboard/shared/`:
//!
//! - `general/show-general-mysql.tsx` → `shared::show_general` (textos: `SPEC`)
//! - `general/show-internal-mysql-credentials.tsx` → `shared::show_internal_credentials`
//! - `general/show-external-mysql-credentials.tsx` → `shared::show_external_credentials`
//! - `update-mysql.tsx` → `shared::update_database` (textos: `SPEC`)

pub mod general;

use crate::components::dashboard::shared::database::DatabaseSpec;

/// Textos de `show-general-mysql.tsx` e `update-mysql.tsx`.
pub const SPEC: DatabaseSpec = DatabaseSpec {
    title: "MySQL",
    confirm_name: "mysql",
    reload_name: "mysql",
    tooltip_name: "MySQL",
    update_title: "Modify MySQL",
    update_description: "Update the MySQL data",
    update_success: "MySQL updated successfully",
    update_error: "Error updating MySQL",
};

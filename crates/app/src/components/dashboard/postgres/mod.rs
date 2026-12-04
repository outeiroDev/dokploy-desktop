//! ≈ `apps/dokploy/src/components/dashboard/postgres/`. Os compoñentes son iguais nos seis
//! motores salvo textos, así que a implementación está en `components/dashboard/shared/`:
//!
//! - `general/show-general-postgres.tsx` → `shared::show_general` (textos: `SPEC`)
//! - `general/show-internal-postgres-credentials.tsx` → `shared::show_internal_credentials`
//! - `general/show-external-postgres-credentials.tsx` → `shared::show_external_credentials`
//! - `update-postgres.tsx` → `shared::update_database` (textos: `SPEC`)
//! - `advanced/show-custom-command.tsx` → `advanced::show_custom_command` (úsano as seis)

pub mod advanced;
pub mod general;

use crate::components::dashboard::shared::database::DatabaseSpec;

/// Textos de `show-general-postgres.tsx` e `update-postgres.tsx`.
pub const SPEC: DatabaseSpec = DatabaseSpec {
    title: "PostgreSQL",
    confirm_name: "postgres",
    reload_name: "postgres",
    tooltip_name: "PostgreSQL",
    update_title: "Modify Postgres",
    update_description: "Update the Postgres data",
    update_success: "Postgres updated successfully",
    update_error: "Error updating Postgres",
};

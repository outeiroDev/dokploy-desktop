//! ≈ `apps/dokploy/src/components/dashboard/libsql/`. Os compoñentes son iguais nos seis
//! motores salvo textos, así que a implementación está en `components/dashboard/shared/`:
//!
//! - `general/show-general-libsql.tsx` → `shared::show_general` (textos: `SPEC`)
//! - `general/show-internal-libsql-credentials.tsx` → `shared::show_internal_credentials`
//! - `general/show-external-libsql-credentials.tsx` → `shared::show_external_credentials`
//! - `update-libsql.tsx` → `shared::update_database` (textos: `SPEC`)

pub mod general;

use crate::components::dashboard::shared::database::DatabaseSpec;

/// Textos de `show-general-libsql.tsx` e `update-libsql.tsx`.
pub const SPEC: DatabaseSpec = DatabaseSpec {
    title: "Libsql",
    confirm_name: "Libsql",
    reload_name: "libsql",
    tooltip_name: "Libsql",
    update_title: "Modify Libsql",
    update_description: "Update the Libsql data",
    update_success: "Libsql updated successfully",
    update_error: "Error updating the Libsql",
};

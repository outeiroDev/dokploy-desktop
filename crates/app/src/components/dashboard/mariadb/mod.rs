//! ≈ `apps/dokploy/src/components/dashboard/mariadb/`. Os compoñentes son iguais nos seis
//! motores salvo textos, así que a implementación está en `components/dashboard/shared/`:
//!
//! - `general/show-general-mariadb.tsx` → `shared::show_general` (textos: `SPEC`)
//! - `general/show-internal-mariadb-credentials.tsx` → `shared::show_internal_credentials`
//! - `general/show-external-mariadb-credentials.tsx` → `shared::show_external_credentials`
//! - `update-mariadb.tsx` → `shared::update_database` (textos: `SPEC`)

pub mod general;

use crate::components::dashboard::shared::database::DatabaseSpec;

/// Textos de `show-general-mariadb.tsx` e `update-mariadb.tsx`.
pub const SPEC: DatabaseSpec = DatabaseSpec {
    title: "Mariadb",
    confirm_name: "mariadb",
    reload_name: "mariadb",
    tooltip_name: "MariaDB",
    update_title: "Modify MariaDB",
    update_description: "Update the MariaDB data",
    update_success: "MariaDB updated successfully",
    update_error: "Error updating the Mariadb",
};

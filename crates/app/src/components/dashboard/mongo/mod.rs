//! ≈ `apps/dokploy/src/components/dashboard/mongo/`. Os compoñentes son iguais nos seis
//! motores salvo textos, así que a implementación está en `components/dashboard/shared/`:
//!
//! - `general/show-general-mongo.tsx` → `shared::show_general` (textos: `SPEC`)
//! - `general/show-internal-mongo-credentials.tsx` → `shared::show_internal_credentials`
//! - `general/show-external-mongo-credentials.tsx` → `shared::show_external_credentials`
//! - `update-mongo.tsx` → `shared::update_database` (textos: `SPEC`)

pub mod general;

use crate::components::dashboard::shared::database::DatabaseSpec;

/// Textos de `show-general-mongo.tsx` e `update-mongo.tsx`.
pub const SPEC: DatabaseSpec = DatabaseSpec {
    title: "Mongo",
    confirm_name: "mongo",
    reload_name: "mongo",
    tooltip_name: "MongoDB",
    update_title: "Modify MongoDB",
    update_description: "Update the MongoDB data",
    update_success: "Mongo updated successfully",
    update_error: "Error updating mongo database",
};

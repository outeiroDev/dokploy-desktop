//! ≈ `apps/dokploy/src/components/dashboard/redis/`. Os compoñentes son iguais nos seis
//! motores salvo textos, así que a implementación está en `components/dashboard/shared/`:
//!
//! - `general/show-general-redis.tsx` → `shared::show_general` (textos: `SPEC`)
//! - `general/show-internal-redis-credentials.tsx` → `shared::show_internal_credentials`
//! - `general/show-external-redis-credentials.tsx` → `shared::show_external_credentials`
//! - `update-redis.tsx` → `shared::update_database` (textos: `SPEC`)

pub mod general;

use crate::components::dashboard::shared::database::DatabaseSpec;

/// Textos de `show-general-redis.tsx` e `update-redis.tsx`.
pub const SPEC: DatabaseSpec = DatabaseSpec {
    title: "Redis",
    confirm_name: "redis",
    reload_name: "redis",
    tooltip_name: "Redis",
    update_title: "Modify Redis",
    update_description: "Update the redis data",
    update_success: "Redis updated successfully",
    update_error: "Error updating Redis",
};

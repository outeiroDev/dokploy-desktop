//! `packages/server/src/db/schema/destination.ts` (só o que usa a UI).

use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Destination {
    #[serde(default)]
    pub destination_id: String,
    pub name: String,
    #[serde(default)]
    pub encryption_enabled: bool,
}

//! `apps/dokploy/server/api/routers/schedule.ts`

use serde_json::{Value, json};

use crate::schema::schedule::RunResult;
use crate::schema::{Schedule, ScheduleInput, ScheduleType};
use crate::{Client, Result};

/// `schedule.list({ id, scheduleType })`. Para `dokploy-server` o id é `"dokploy-server"`.
pub async fn list(client: &Client, id: &str, schedule_type: ScheduleType) -> Result<Vec<Schedule>> {
    client
        .query_with("schedule.list", &[("id", id), ("scheduleType", schedule_type.as_str())])
        .await
}

pub async fn one(client: &Client, schedule_id: &str) -> Result<Schedule> {
    client.query_with("schedule.one", &[("scheduleId", schedule_id)]).await
}

pub async fn create(client: &Client, input: &ScheduleInput) -> Result<()> {
    client.mutate::<_, Value>("schedule.create", input).await.map(drop)
}

pub async fn update(client: &Client, input: &ScheduleInput) -> Result<()> {
    client.mutate::<_, Value>("schedule.update", input).await.map(drop)
}

pub async fn delete(client: &Client, schedule_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("schedule.delete", &json!({ "scheduleId": schedule_id }))
        .await
        .map(drop)
}

pub async fn run_manually(client: &Client, schedule_id: &str) -> Result<RunResult> {
    client
        .mutate("schedule.runManually", &json!({ "scheduleId": schedule_id }))
        .await
}

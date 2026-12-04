//! Tipos da API. Un ficheiro por táboa de `packages/server/src/db/schema/`.
//! Só modelamos os campos que usa a UI; o resto ignórase ao deserializar.

pub mod access_log;
pub mod backups;
pub mod database;
pub mod deployment;
pub mod destination;
pub mod docker;
pub mod monitoring;
pub mod organization;
pub mod overview;
pub mod project;
pub mod sandbox;
pub mod schedule;
pub mod server;
pub mod service;
pub mod settings;
pub mod tag;
pub mod user;

pub use database::Database;
pub use deployment::Deployment;
pub use organization::Organization;
pub use project::{Environment, Project};
pub use service::{Service, ServiceKind, Status};
pub use sandbox::{CreateSandbox, Sandbox, SandboxTemplate};
pub use schedule::{Schedule, ScheduleInput, ScheduleType};
pub use server::ServerOption;
pub use settings::{HomeStats, ServerTime, TreeItem, UpdateData, WebServerSettings};
pub use tag::{ProjectTag, Tag};
pub use user::{Member, Permissions, User};

//! Tipos da API. Un ficheiro por táboa de `packages/server/src/db/schema/`.
//! Só modelamos os campos que usa a UI; o resto ignórase ao deserializar.

pub mod access_log;
pub mod backups;
pub mod compose;
pub mod compose_template;
pub mod database;
pub mod deployment;
pub mod destination;
pub mod domain;
pub mod docker;
pub mod environment;
pub mod high_availability;
pub mod monitoring;
pub mod mount;
pub mod notification;
pub mod organization;
pub mod overview;
pub mod patch;
pub mod port;
pub mod project;
pub mod redirects;
pub mod registry;
pub mod sandbox;
pub mod schedule;
pub mod security;
pub mod server;
pub mod server_security;
pub mod service;
pub mod settings;
pub mod ssh_key;
pub mod tag;
pub mod user;
pub mod volume_backup;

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

pub mod application;
pub mod bitbucket;
pub mod git_provider;
pub mod gitea;
pub mod github;
pub mod gitlab;

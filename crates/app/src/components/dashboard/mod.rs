//! ≈ `apps/dokploy/src/components/dashboard`: un módulo por feature, co mesmo nome
//! que a carpeta en Dokploy (`application/`, `compose/`, `settings/ssh-keys/`...).
//! Vanse creando a medida que se porta cada páxina.

pub mod application;
pub mod database;
pub mod deployments;
pub mod docker;
pub mod file_system;
pub mod home;
pub mod libsql;
pub mod mariadb;
pub mod mongo;
pub mod monitoring;
pub mod mysql;
pub mod networks;
pub mod overview;
pub mod postgres;
pub mod project;
pub mod projects;
pub mod redis;
pub mod requests;
pub mod sandbox;
pub mod settings;
pub mod shared;
pub mod swarm;

pub mod compose;

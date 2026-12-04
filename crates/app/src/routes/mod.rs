//! ≈ `apps/dokploy/src/routes`: un ficheiro por ruta, coa mesma árbore.
//!
//! Regras de nomes: `kebab-case.tsx` → `snake_case.rs`; os directorios `$param`
//! colapsan e os parámetros chegan como argumentos de `page`.

pub mod dashboard;

use gpui_kit::*;

use crate::router::{Route, Settings};
use dashboard::project::environment::services;
use dashboard::settings as s;

/// Monta a páxina dunha ruta (≈ o `component` de cada `createFileRoute`).
pub fn build(route: &Route, window: &mut Window, cx: &mut App) -> AnyView {
    use dokploy_api::schema::ServiceKind as K;
    match route {
        Route::Home => dashboard::home::page(window, cx),
        Route::Projects => dashboard::projects::page(window, cx),
        Route::Overview { tab, subtab } => dashboard::overview::page(tab.clone(), subtab.clone(), window, cx),
        Route::Monitoring => dashboard::monitoring::page(window, cx),
        Route::Schedules => dashboard::schedules::page(window, cx),
        Route::Sandboxes => dashboard::sandboxes::index::page(window, cx),
        Route::Sandbox { sandbox_id } => dashboard::sandboxes::sandbox_id::page(sandbox_id, window, cx),
        Route::Traefik => dashboard::traefik::page(window, cx),
        Route::Docker {
            tab,
            subtab,
            server_id,
        } => dashboard::docker::page(tab.clone(), subtab.clone(), server_id.clone(), window, cx),
        Route::Requests => dashboard::requests::page(window, cx),
        Route::Environment {
            project_id,
            environment_id,
        } => dashboard::project::environment::index::page(project_id, environment_id, window, cx),
        Route::Service { kind, .. } => {
            let route = route.clone();
            match kind {
                K::Application => services::application::page(route, window, cx),
                K::Compose => services::compose::page(route, window, cx),
                K::Postgres => services::postgres::page(route, window, cx),
                K::Mysql => services::mysql::page(route, window, cx),
                K::Mariadb => services::mariadb::page(route, window, cx),
                K::Mongo => services::mongo::page(route, window, cx),
                K::Redis => services::redis::page(route, window, cx),
                K::Libsql => services::libsql::page(route, window, cx),
            }
        }
        Route::Settings(settings) => match settings {
            Settings::Server => s::server::page(window, cx),
            Settings::Profile => s::profile::page(window, cx),
            Settings::Sessions => s::sessions::page(window, cx),
            Settings::Servers => s::servers::page(window, cx),
            Settings::Deployments => s::deployments::page(window, cx),
            Settings::Users => s::users::page(window, cx),
            Settings::AuditLogs => s::audit_logs::page(window, cx),
            Settings::SshKeys => s::ssh_keys::page(window, cx),
            Settings::Ai => s::ai::page(window, cx),
            Settings::Tags => s::tags::page(window, cx),
            Settings::GitProviders => s::git_providers::page(window, cx),
            Settings::Registry => s::registry::page(window, cx),
            Settings::LogsAndMetrics => s::logs_and_metrics::page(window, cx),
            Settings::Secrets => s::secrets::page(window, cx),
            Settings::Dns => s::dns::index::page(window, cx),
            Settings::DnsProvider { dns_provider_id } => {
                s::dns::dns_provider_id::index::page(dns_provider_id, window, cx)
            }
            Settings::DnsZone {
                dns_provider_id,
                zone_id,
            } => s::dns::dns_provider_id::zone_id::page(dns_provider_id, zone_id, window, cx),
            Settings::Destinations => s::destinations::page(window, cx),
            Settings::Certificates => s::certificates::page(window, cx),
            Settings::Notifications => s::notifications::page(window, cx),
            Settings::Billing => s::billing::page(window, cx),
            Settings::Invoices => s::invoices::page(window, cx),
            Settings::CloudServers => s::cloud_servers::page(window, cx),
            Settings::License => s::license::page(window, cx),
            Settings::Sso => s::sso::page(window, cx),
            Settings::Whitelabeling => s::whitelabeling::page(window, cx),
        },
    }
}

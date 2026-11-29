pub mod agents;
pub mod apps;
pub mod artifacts;
pub mod backups;
pub mod browser;
pub mod builder;
pub mod computer;
pub mod connectors;
pub mod core;
pub mod dev;
pub mod ecosystem;
pub mod files;
pub mod intelligence;
pub mod knowledge;
pub mod marketplace;
pub mod mcp;
pub mod missions;
pub mod notifications;
pub mod oauth;
pub mod plugins;
pub mod profiles;
pub mod providers;
pub mod schedules;
pub mod security;
pub mod ssh;
pub mod system;
pub mod teams;
pub mod terminal;
pub mod trust;
pub mod websocket;
pub mod workflows;

use axum::Router;
use std::sync::Arc;

use crate::state::AppState;

pub fn api_router() -> Router<Arc<AppState>> {
    Router::new()
        .merge(core::router())
        .merge(backups::router())
        .merge(apps::router())
        .merge(security::router())
        .merge(websocket::router())
        .merge(ssh::router())
        .merge(builder::router())
        .merge(connectors::router())
        .merge(oauth::router())
        .merge(plugins::router())
        .merge(profiles::router())
        .merge(notifications::router())
        .merge(marketplace::router())
        .merge(ecosystem::router())
        .merge(files::router())
        .merge(agents::router())
        .merge(browser::router())
        .merge(computer::router())
        .merge(providers::router())
        .merge(trust::router())
        .merge(missions::router())
        .merge(workflows::router())
        .merge(knowledge::router())
        .merge(mcp::router())
        .merge(schedules::router())
        .merge(teams::router())
        .merge(terminal::router())
        .merge(artifacts::router())
        .merge(intelligence::router())
        .merge(system::router())
        .merge(dev::router())
        .merge(crate::terminal_ai::router())
}

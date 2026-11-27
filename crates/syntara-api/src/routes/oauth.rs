use axum::Router;
use axum::extract::{Query, State};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use serde::Deserialize;
use std::sync::Arc;

use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/oauth/callback", get(callback))
}

#[derive(Debug, Deserialize)]
struct CallbackQuery {
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    state: Option<String>,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    error_description: Option<String>,
}

async fn callback(
    State(state): State<Arc<AppState>>,
    Query(query): Query<CallbackQuery>,
) -> Response {
    if let Some(error) = query.error {
        return Html(format!(
            "<h1>OAuth refusé</h1><p>{} — {}</p><p><a href=\"/\">Retour au Studio</a></p>",
            html(&error),
            html(query.error_description.as_deref().unwrap_or(""))
        ))
        .into_response();
    }
    let (Some(code), Some(state_id)) = (query.code, query.state) else {
        return Html("<h1>OAuth invalide</h1><p>Paramètres manquants.</p>".to_owned())
            .into_response();
    };
    match state.connectors.complete_oauth(&state_id, &code).await {
        Ok(connector) => Html(format!(
            "<h1>Connexion OAuth réussie</h1><p>Connecteur : {}</p><p><a href=\"/#connectors\">Retour au Studio</a></p>",
            html(&connector.name)
        ))
        .into_response(),
        Err(error) => Html(format!(
            "<h1>Échec OAuth</h1><p>{}</p><p><a href=\"/#connectors\">Retour au Studio</a></p>",
            html(&error.to_string())
        ))
        .into_response(),
    }
}

fn html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

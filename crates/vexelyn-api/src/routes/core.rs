use axum::extract::{Query, State};
use axum::response::sse::{Event, Sse};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures::Stream;
use serde::Deserialize;
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;
use vexelyn_domain::events::EventEnvelope;

use crate::auth::whoami;
use crate::error::ApiResult;
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/auth/whoami", get(whoami))
        .route("/meta", get(meta))
        .route("/dashboard", get(dashboard))
        .route("/settings", get(settings).put(update_settings))
        .route("/events", get(events))
        .route("/events/stream", get(stream))
        .route("/usage", get(usage))
        .route("/resources", get(resources))
        .route("/metrics", get(metrics))
        .route("/media/capabilities", get(media_capabilities))
        .route("/notifications", get(notifications))
        .route("/notifications/{id}/read", post(read_notification))
        .route("/openapi.json", get(openapi))
}

async fn meta(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    let vault = state.vault.status().await?;
    Ok(Json(serde_json::json!({
        "product": vexelyn_domain::PRODUCT,
        "version": vexelyn_domain::VERSION,
        "workspace": state.workspace,
        "uptime_seconds": state.started_at.elapsed().as_secs(),
        "approval_mode": state.config.security.approval_mode,
        "host_computer_enabled": state.config.security.host_computer_enabled,
        "vault": vault,
        "providers": state.registry.models().await.len(),
        "capabilities": {
            "agents": true,
            "missions": true,
            "workflows": true,
            "approvals": true,
            "vault": true,
            "memory": true,
            "knowledge": true,
            "scheduler": true,
            "computer": true,
            "browser": true,
            "files": true,
            "terminal": true,
            "mcp": true,
            "notifications": true,
            "connectors": true,
            "plugins": true,
            "marketplace": true,
        }
    })))
}

async fn dashboard(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    let counts = state.db.dashboard_counts().await?;
    let missions = state.db.list_missions(8).await?;
    let approvals = state.approvals.pending().await?;
    let events = state.db.recent_events(30).await?;
    let notifications = state.db.list_notifications(10).await?;
    let resources = state.db.latest_resource_snapshot().await?;
    let providers = state.db.list_providers().await?;
    let models = state.registry.models().await;
    Ok(Json(serde_json::json!({
        "counts": counts,
        "missions": missions,
        "approvals": approvals,
        "events": events,
        "notifications": notifications,
        "resources": resources,
        "providers": providers.iter().map(|provider| serde_json::json!({
            "id": provider.id,
            "name": provider.name,
            "kind": provider.kind,
            "status": provider.status,
            "enabled": provider.enabled,
        })).collect::<Vec<_>>(),
        "models": models,
    })))
}

async fn settings(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    let stored = state.db.all_settings().await?;
    Ok(Json(serde_json::json!({
        "config": state.config,
        "stored": stored,
        "note": "Les changements de configuration système sont appliqués au prochain redémarrage.",
    })))
}

async fn update_settings(
    State(state): State<Arc<AppState>>,
    Json(values): Json<serde_json::Map<String, serde_json::Value>>,
) -> ApiResult<Json<serde_json::Value>> {
    for (key, value) in &values {
        if key.len() > 120 {
            return Err(crate::error::ApiError::bad_request("setting key too long"));
        }
        state.db.set_setting(key, value).await?;
    }
    let stored = state.db.all_settings().await?;
    Ok(Json(serde_json::json!({
        "stored": stored,
        "restart_required": true,
    })))
}

#[derive(Debug, Deserialize)]
struct EventsQuery {
    #[serde(default)]
    since: Option<u64>,
    #[serde(default)]
    limit: Option<i64>,
}

async fn events(
    State(state): State<Arc<AppState>>,
    Query(query): Query<EventsQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let since = query.since.unwrap_or(0);
    let limit = query.limit.unwrap_or(200).clamp(1, 1000);
    let events = state.db.list_events_since(since, limit).await?;
    Ok(Json(serde_json::json!({ "events": events })))
}

async fn stream(
    State(state): State<Arc<AppState>>,
    Query(query): Query<EventsQuery>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let mut receiver = state.events.subscribe();
    let db = state.db.clone();
    let since = query.since.unwrap_or(0);
    let stream = async_stream::stream! {
        if let Ok(events) = db.list_events_since(since, 200).await {
            for event in events {
                if let Ok(data) = serde_json::to_string(&event) {
                    yield Ok(Event::default().id(event.sequence.to_string()).event(&event.kind).data(data));
                }
            }
        }
        let mut heartbeat = tokio::time::interval(Duration::from_secs(15));
        loop {
            tokio::select! {
                received = receiver.recv() => {
                    match received {
                        Ok(event) => {
                            if let Ok(data) = serde_json::to_string(&event) {
                                let id = if event.sequence == 0 { String::new() } else { event.sequence.to_string() };
                                yield Ok(Event::default().id(id).event(&event.kind).data(data));
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                            let event = EventEnvelope::new(
                                state.workspace.id.clone(),
                                "stream.lagged",
                                serde_json::json!({ "skipped": skipped }),
                            );
                            if let Ok(data) = serde_json::to_string(&event) {
                                yield Ok(Event::default().event("stream.lagged").data(data));
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
                _ = heartbeat.tick() => {
                    yield Ok(Event::default().event("ping").data("{}"));
                }
            }
        }
    };
    Sse::new(stream).keep_alive(axum::response::sse::KeepAlive::default())
}

async fn media_capabilities(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    let models = state.registry.models().await;
    let vision = models
        .iter()
        .filter(|model| model.enabled && model.capabilities.vision)
        .map(|model| {
            serde_json::json!({
                "provider_id": model.provider_id,
                "model": model.id,
            })
        })
        .collect::<Vec<_>>();
    let audio = models
        .iter()
        .filter(|model| model.enabled && model.capabilities.audio)
        .map(|model| serde_json::json!({"provider_id": model.provider_id, "model": model.id}))
        .collect::<Vec<_>>();
    let images = models
        .iter()
        .filter(|model| model.enabled && model.capabilities.image_generation)
        .map(|model| serde_json::json!({"provider_id": model.provider_id, "model": model.id}))
        .collect::<Vec<_>>();
    Json(serde_json::json!({
        "vision": {"available": !vision.is_empty(), "models": vision},
        "audio_transcription": {
            "available": !audio.is_empty(),
            "models": audio,
            "reason": if audio.is_empty() { "no configured provider advertises audio transcription" } else { "" }
        },
        "image_generation": {
            "available": !images.is_empty(),
            "models": images,
            "reason": if images.is_empty() { "no configured provider advertises image generation" } else { "" }
        },
        "tts": {
            "available": false,
            "reason": "no configured provider advertises speech synthesis"
        }
    }))
}

async fn usage(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    let summary = state.db.usage_summary().await?;
    Ok(Json(serde_json::json!({ "usage": summary })))
}

async fn resources(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    let snapshot = state.db.latest_resource_snapshot().await?;
    Ok(Json(serde_json::json!({ "resources": snapshot })))
}

async fn metrics(State(state): State<Arc<AppState>>) -> ApiResult<String> {
    let counts = state.db.dashboard_counts().await?;
    let approvals = state.approvals.pending().await?.len();
    let body = format!(
        "# TYPE vexelyn_uptime_seconds gauge\nvexelyn_uptime_seconds {}\n# TYPE vexelyn_agents_total gauge\nvexelyn_agents_total {}\n# TYPE vexelyn_missions_active gauge\nvexelyn_missions_active {}\n# TYPE vexelyn_missions_completed gauge\nvexelyn_missions_completed {}\n# TYPE vexelyn_approvals_pending gauge\nvexelyn_approvals_pending {}\n",
        state.started_at.elapsed().as_secs(),
        counts.agents,
        counts.missions_active,
        counts.missions_completed,
        approvals,
    );
    Ok(body)
}

async fn notifications(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    let items = state.db.list_notifications(100).await?;
    Ok(Json(serde_json::json!({ "notifications": items })))
}

async fn read_notification(
    State(state): State<Arc<AppState>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state
        .db
        .mark_notification_read(&vexelyn_domain::ids::NotificationId::from(id))
        .await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn openapi() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "openapi": "3.1.0",
        "info": {
            "title": "VEXELYN API",
            "version": vexelyn_domain::VERSION,
            "description": "Local-first autonomous agent platform. Almost every route requires the local access token (Bearer or same-site cookie)."
        },
        "servers": [{ "url": "/api/v1" }],
        "components": {
            "securitySchemes": {
                "bearer": { "type": "http", "scheme": "bearer" },
                "cookie": { "type": "apiKey", "in": "cookie", "name": "vexelyn_session" }
            }
        },
        "security": [{ "bearer": [] }, { "cookie": [] }],
        "paths": {
            "/meta": {"get": {"summary": "Version, uptime and capability flags"}},
            "/dashboard": {"get": {"summary": "Live operational dashboard"}},
            "/agents": {"get": {"summary": "List agents"}, "post": {"summary": "Create an agent"}},
            "/agents/{id}": {"get": {"summary": "Inspect an agent"}, "put": {"summary": "Update an agent"}, "delete": {"summary": "Archive an agent"}},
            "/missions": {"get": {"summary": "List missions"}, "post": {"summary": "Create a mission"}},
            "/missions/{id}/plan": {"post": {"summary": "Plan a mission"}},
            "/missions/{id}/start": {"post": {"summary": "Start or resume a mission"}},
            "/workflows": {"get": {"summary": "List workflows"}, "post": {"summary": "Create a workflow"}},
            "/workflows/{id}/run": {"post": {"summary": "Run a workflow"}},
            "/approvals": {"get": {"summary": "List approvals"}},
            "/approvals/{id}/approve": {"post": {"summary": "Approve one exact action"}},
            "/approvals/{id}/reject": {"post": {"summary": "Reject an action"}},
            "/events/stream": {"get": {"summary": "Server-Sent Events stream"}},
            "/vault/status": {"get": {"summary": "Vault lock state"}},
            "/audit/verify": {"get": {"summary": "Verify the audit hash chain"}}
        }
    }))
}

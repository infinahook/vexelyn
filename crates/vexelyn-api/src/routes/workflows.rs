use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use serde::Deserialize;
use std::sync::Arc;
use vexelyn_automation::workflow::WorkflowOutcome;
use vexelyn_domain::ids::WorkflowId;
use vexelyn_domain::provider::{ChatMessage, CompletionRequest};
use vexelyn_domain::workflow::{NodeKind, Workflow, WorkflowEdge, WorkflowNode, WorkflowStatus};
use vexelyn_runtime::provider::RouteRequirements;

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/workflows", get(list).post(create))
        .route("/workflows/catalog", get(catalog))
        .route("/workflows/generate", post(generate))
        .route("/workflows/{id}", get(inspect).put(update).delete(delete))
        .route("/workflows/{id}/validate", post(validate))
        .route("/workflows/{id}/run", post(run))
        .route("/workflows/{id}/runs", get(runs))
        .route("/workflows/runs/{run_id}", get(run_detail))
        .route("/workflows/runs/{run_id}/resume", post(resume))
        .route("/workflows/runs/{run_id}/cancel", post(cancel))
}

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "workflows": state.db.list_workflows().await? }),
    ))
}

#[derive(Debug, Deserialize)]
pub struct WorkflowRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub nodes: Vec<WorkflowNode>,
    #[serde(default)]
    pub edges: Vec<WorkflowEdge>,
    #[serde(default)]
    pub variables: serde_json::Value,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub activate: bool,
}

async fn create(
    State(state): State<Arc<AppState>>,
    Json(request): Json<WorkflowRequest>,
) -> ApiResult<Json<Workflow>> {
    let now = Utc::now();
    let workflow = Workflow {
        id: WorkflowId::new(),
        workspace_id: state.workspace.id.clone(),
        name: request.name,
        description: request.description,
        version: 1,
        status: if request.activate {
            WorkflowStatus::Active
        } else {
            WorkflowStatus::Draft
        },
        nodes: request.nodes,
        edges: request.edges,
        variables: request.variables,
        permissions: request.permissions,
        created_at: now,
        updated_at: now,
    };
    workflow.validate()?;
    state.db.upsert_workflow(&workflow).await?;
    Ok(Json(workflow))
}

async fn inspect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let workflow = state.db.get_workflow(&WorkflowId::from(id)).await?;
    let runs = state.db.list_workflow_runs(&workflow.id, 20).await?;
    Ok(Json(serde_json::json!({
        "workflow": workflow,
        "runs": runs,
    })))
}

async fn update(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<WorkflowRequest>,
) -> ApiResult<Json<Workflow>> {
    let mut workflow = state.db.get_workflow(&WorkflowId::from(id)).await?;
    workflow.name = request.name;
    workflow.description = request.description;
    workflow.nodes = request.nodes;
    workflow.edges = request.edges;
    workflow.variables = request.variables;
    workflow.permissions = request.permissions;
    if request.activate {
        workflow.status = WorkflowStatus::Active;
    } else if workflow.status == WorkflowStatus::Active {
        workflow.status = WorkflowStatus::Disabled;
    }
    workflow.version += 1;
    workflow.updated_at = Utc::now();
    workflow.validate()?;
    state.db.upsert_workflow(&workflow).await?;
    Ok(Json(workflow))
}

async fn delete(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state.db.delete_workflow(&WorkflowId::from(id)).await?;
    Ok(Json(serde_json::json!({ "deleted": true })))
}

async fn validate(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let workflow = state.db.get_workflow(&WorkflowId::from(id)).await?;
    match workflow.validate() {
        Ok(()) => Ok(Json(serde_json::json!({ "valid": true, "errors": [] }))),
        Err(error) => Ok(Json(serde_json::json!({
            "valid": false,
            "errors": [error.to_string()],
        }))),
    }
}

#[derive(Debug, Deserialize, Default)]
struct RunRequest {
    #[serde(default)]
    input: serde_json::Value,
}

async fn run(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<RunRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let outcome = state
        .workflows
        .run(&WorkflowId::from(id), request.input)
        .await?;
    Ok(Json(outcome_value(outcome)))
}

async fn runs(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let runs = state
        .db
        .list_workflow_runs(&WorkflowId::from(id), 100)
        .await?;
    Ok(Json(serde_json::json!({ "runs": runs })))
}

async fn run_detail(
    State(state): State<Arc<AppState>>,
    Path(run_id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let run = state
        .db
        .get_workflow_run(&vexelyn_domain::ids::WorkflowRunId::from(run_id))
        .await?;
    let steps = state.db.list_workflow_steps(&run.id).await?;
    Ok(Json(serde_json::json!({ "run": run, "steps": steps })))
}

async fn resume(
    State(state): State<Arc<AppState>>,
    Path(run_id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let outcome = state
        .workflows
        .resume(&vexelyn_domain::ids::WorkflowRunId::from(run_id))
        .await?;
    Ok(Json(outcome_value(outcome)))
}

async fn cancel(
    State(state): State<Arc<AppState>>,
    Path(run_id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let run = state
        .workflows
        .cancel(&vexelyn_domain::ids::WorkflowRunId::from(run_id))
        .await?;
    Ok(Json(serde_json::json!({ "run": run })))
}

fn outcome_value(outcome: WorkflowOutcome) -> serde_json::Value {
    match outcome {
        WorkflowOutcome::Completed { run, output } => serde_json::json!({
            "status": "completed",
            "run": run,
            "output": output,
        }),
        WorkflowOutcome::WaitingApproval {
            run,
            node_id,
            approval,
        } => serde_json::json!({
            "status": "waiting_approval",
            "run": run,
            "node_id": node_id,
            "approval": approval,
        }),
        WorkflowOutcome::Failed { run, error } => serde_json::json!({
            "status": "failed",
            "run": run,
            "error": error,
        }),
    }
}

async fn catalog() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "nodes": vexelyn_automation::catalog(),
    }))
}

#[derive(Debug, Deserialize)]
struct GenerateRequest {
    prompt: String,
    #[serde(default)]
    activate: bool,
}

async fn generate(
    State(state): State<Arc<AppState>>,
    Json(request): Json<GenerateRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    if request.prompt.trim().len() < 10 {
        return Err(ApiError::bad_request(
            "describe the workflow in at least 10 characters",
        ));
    }
    if request.activate {
        return Err(ApiError::bad_request(
            "a generated workflow must be reviewed before activation",
        ));
    }
    let route = state
        .router
        .route(&RouteRequirements {
            needs_tools: false,
            min_context: 4096,
            ..Default::default()
        })
        .await?;
    let node_kinds = serde_json::json!([
        "manual_trigger",
        "schedule_trigger",
        "set",
        "json",
        "transform",
        "if",
        "switch",
        "merge",
        "filter",
        "delay",
        "http_request",
        "read_file",
        "write_file",
        "llm",
        "ai_agent",
        "approval",
        "audit_event"
    ]);
    let schema = serde_json::json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "name": {"type": "string"},
            "description": {"type": "string"},
            "nodes": {
                "type": "array",
                "minItems": 2,
                "maxItems": 24,
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "properties": {
                        "id": {"type": "string"},
                        "kind": {"type": "string", "enum": node_kinds},
                        "name": {"type": "string"},
                        "config": {"type": "object"},
                        "x": {"type": "number"},
                        "y": {"type": "number"}
                    },
                    "required": ["id","kind","name","config","x","y"]
                }
            },
            "edges": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "properties": {
                        "source": {"type": "string"},
                        "source_port": {"type": "string"},
                        "target": {"type": "string"},
                        "target_port": {"type": "string"}
                    },
                    "required": ["source","source_port","target","target_port"]
                }
            }
        },
        "required": ["name","description","nodes","edges"]
    });
    let response = route
        .provider
        .complete(CompletionRequest {
            model: route.model,
            messages: vec![
                ChatMessage::system(
                    "You design VEXELYN automation workflows as JSON DAGs. Use only the allowed node kinds and exact config keys from the catalogue. Every graph starts with a trigger. Do not activate the workflow. External writes or messages must be preceded by an Approval node. JSON only.",
                ),
                ChatMessage::user(format!(
                    "Request:\n{}\n\nAllowed node kinds: {}\n\nCatalogue details: {}",
                    request.prompt,
                    node_kinds,
                    serde_json::to_string(&vexelyn_automation::catalog()).unwrap_or_default()
                )),
            ],
            tools: Vec::new(),
            temperature: 0.2,
            top_p: 1.0,
            max_tokens: 4000,
            frequency_penalty: 0.0,
            presence_penalty: 0.0,
            reasoning_effort: None,
            stream: false,
            json_schema: Some(schema),
        })
        .await?;
    let parsed = parse_generated(&response.content)?;
    let now = Utc::now();
    let nodes = parsed
        .nodes
        .into_iter()
        .map(|node| WorkflowNode {
            id: node.id,
            kind: node.kind,
            name: node.name,
            config: node.config,
            position: vexelyn_domain::workflow::Position {
                x: node.x,
                y: node.y,
            },
            disabled: false,
            retries: 1,
            timeout_seconds: 300,
        })
        .collect::<Vec<_>>();
    let edges = parsed
        .edges
        .into_iter()
        .enumerate()
        .map(|(index, edge)| WorkflowEdge {
            id: format!("generated-edge-{index}"),
            source: edge.source,
            source_port: edge.source_port,
            target: edge.target,
            target_port: edge.target_port,
            condition: None,
        })
        .collect::<Vec<_>>();
    let workflow = Workflow {
        id: WorkflowId::new(),
        workspace_id: state.workspace.id.clone(),
        name: parsed.name,
        description: parsed.description,
        version: 1,
        status: WorkflowStatus::Draft,
        nodes,
        edges,
        variables: serde_json::json!({}),
        permissions: Vec::new(),
        created_at: now,
        updated_at: now,
    };
    workflow.validate()?;
    state.db.upsert_workflow(&workflow).await?;
    Ok(Json(serde_json::json!({
        "workflow": workflow,
        "draft": true,
        "message": "Workflow généré en brouillon. Vérifiez les nœuds et permissions avant activation."
    })))
}

#[derive(Debug, Deserialize)]
struct GeneratedNode {
    id: String,
    kind: NodeKind,
    name: String,
    #[serde(default)]
    config: serde_json::Value,
    #[serde(default)]
    x: f64,
    #[serde(default)]
    y: f64,
}

#[derive(Debug, Deserialize)]
struct GeneratedEdge {
    source: String,
    #[serde(default = "main_port")]
    source_port: String,
    target: String,
    #[serde(default = "main_port")]
    target_port: String,
}

fn main_port() -> String {
    "main".to_owned()
}

#[derive(Debug, Deserialize)]
struct GeneratedWorkflow {
    name: String,
    #[serde(default)]
    description: String,
    nodes: Vec<GeneratedNode>,
    edges: Vec<GeneratedEdge>,
}

fn parse_generated(content: &str) -> ApiResult<GeneratedWorkflow> {
    let trimmed = content.trim();
    let start = trimmed.find('{').ok_or_else(|| {
        ApiError::new(
            axum::http::StatusCode::BAD_GATEWAY,
            "invalid_workflow",
            "the model returned no JSON object",
        )
    })?;
    let end = trimmed
        .rfind('}')
        .unwrap_or(trimmed.len().saturating_sub(1));
    let parsed: GeneratedWorkflow =
        serde_json::from_str(&trimmed[start..=end]).map_err(|error| {
            ApiError::new(
                axum::http::StatusCode::BAD_GATEWAY,
                "invalid_workflow",
                format!("the model did not return a valid workflow: {error}"),
            )
        })?;
    Ok(parsed)
}

use async_trait::async_trait;
use chrono::Utc;
use vexelyn_domain::config::ApprovalMode;
use vexelyn_domain::contracts::PolicyEngine;
use vexelyn_domain::error::{Result, VexelynError};
use vexelyn_domain::ids::{PolicyId, WorkspaceId};
use vexelyn_domain::policy::{ActionRequest, PolicyDecision, PolicyEffect, PolicyRule, RiskLevel};
use vexelyn_store::Database;

/// Deterministic, server-side policy engine. It never calls a model.
pub struct PolicyEngineService {
    db: Database,
    mode: ApprovalMode,
    host_computer_enabled: bool,
}

impl PolicyEngineService {
    pub fn new(db: Database, mode: ApprovalMode, host_computer_enabled: bool) -> Self {
        Self {
            db,
            mode,
            host_computer_enabled,
        }
    }

    pub fn mode(&self) -> ApprovalMode {
        self.mode
    }

    pub async fn seed_builtin_policies(&self, workspace_id: &WorkspaceId) -> Result<()> {
        let now = Utc::now();
        let builtins = vec![
            PolicyRule {
                id: PolicyId::from("policy-builtin-host-control"),
                workspace_id: workspace_id.clone(),
                name: "Protect the host computer".to_owned(),
                description:
                    "Host desktop control is refused unless the operator explicitly enabled it."
                        .to_owned(),
                priority: 10_000,
                enabled: !self.host_computer_enabled,
                effect: PolicyEffect::Deny,
                risk_at_or_above: RiskLevel::SystemControl,
                tools: vec!["computer.host".to_owned(), "computer.host.*".to_owned()],
                agents: Vec::new(),
                targets: Vec::new(),
                conditions: serde_json::Value::Null,
                builtin: true,
                expires_at: None,
                created_at: now,
                updated_at: now,
            },
            PolicyRule {
                id: PolicyId::from("policy-builtin-secrets"),
                workspace_id: workspace_id.clone(),
                name: "Secrets always need a person".to_owned(),
                description: "Revealing or exporting a stored secret requires an approval."
                    .to_owned(),
                priority: 9_000,
                enabled: true,
                effect: PolicyEffect::RequireApproval,
                risk_at_or_above: RiskLevel::Secrets,
                tools: vec!["vault.reveal".to_owned(), "vault.export".to_owned()],
                agents: Vec::new(),
                targets: Vec::new(),
                conditions: serde_json::Value::Null,
                builtin: true,
                expires_at: None,
                created_at: now,
                updated_at: now,
            },
            PolicyRule {
                id: PolicyId::from("policy-builtin-policy-write"),
                workspace_id: workspace_id.clone(),
                name: "Changing security needs a person".to_owned(),
                description: "Agents cannot silently change policies, permissions or the Vault."
                    .to_owned(),
                priority: 9_000,
                enabled: true,
                effect: PolicyEffect::RequireApproval,
                risk_at_or_above: RiskLevel::SystemControl,
                tools: vec![
                    "policy.write".to_owned(),
                    "policy.delete".to_owned(),
                    "agent.permissions".to_owned(),
                    "vault.write".to_owned(),
                ],
                agents: Vec::new(),
                targets: Vec::new(),
                conditions: serde_json::Value::Null,
                builtin: true,
                expires_at: None,
                created_at: now,
                updated_at: now,
            },
            PolicyRule {
                id: PolicyId::from("policy-builtin-financial"),
                workspace_id: workspace_id.clone(),
                name: "Payments always need a person".to_owned(),
                description: "Any financial commitment requires an approval.".to_owned(),
                priority: 8_000,
                enabled: true,
                effect: PolicyEffect::RequireApproval,
                risk_at_or_above: RiskLevel::Financial,
                tools: Vec::new(),
                agents: Vec::new(),
                targets: Vec::new(),
                conditions: serde_json::Value::Null,
                builtin: true,
                expires_at: None,
                created_at: now,
                updated_at: now,
            },
        ];
        for rule in builtins {
            self.db.upsert_policy(&rule).await?;
        }
        Ok(())
    }

    pub async fn evaluate_detailed(&self, action: &ActionRequest) -> Result<PolicyDecision> {
        // Hard safety floor: these can never be allowed by a model or by a
        // lower-priority rule.
        if (action.tool == "computer.host" || action.tool.starts_with("computer.host."))
            && !self.host_computer_enabled
        {
            return Ok(PolicyDecision::Deny {
                reason: "host computer control is disabled in security settings".to_owned(),
            });
        }
        if action.risk >= RiskLevel::Secrets
            && matches!(action.tool.as_str(), "vault.reveal" | "vault.export")
        {
            return Ok(PolicyDecision::RequireApproval {
                reason: "revealing a stored secret always requires approval".to_owned(),
                risk: action.risk,
            });
        }

        let rules = self.db.list_policies().await?;
        if let Some(rule) = rules.iter().find(|rule| rule.matches(action)) {
            match rule.effect {
                PolicyEffect::Deny => {
                    return Ok(PolicyDecision::Deny {
                        reason: format!("policy '{}' denied this action", rule.name),
                    });
                }
                PolicyEffect::RequireApproval => {
                    return Ok(PolicyDecision::RequireApproval {
                        reason: format!("policy '{}' requires approval", rule.name),
                        risk: action.risk,
                    });
                }
                PolicyEffect::Allow => {
                    if action.risk >= RiskLevel::SystemControl {
                        return Ok(PolicyDecision::RequireApproval {
                            reason: "system control always requires approval".to_owned(),
                            risk: action.risk,
                        });
                    }
                    return Ok(PolicyDecision::Allow);
                }
            }
        }

        let autonomy = action
            .context
            .get("autonomy")
            .and_then(|value| value.as_str())
            .unwrap_or("");
        if autonomy == "ask_every_action" && action.risk >= RiskLevel::Read {
            return Ok(PolicyDecision::RequireApproval {
                reason: "the agent is configured to ask before every action".to_owned(),
                risk: action.risk,
            });
        }

        let decision = match self.mode {
            ApprovalMode::Strict => {
                if action.risk >= RiskLevel::Write {
                    Some("strict mode requires approval for any write or execution")
                } else {
                    None
                }
            }
            ApprovalMode::Balanced => {
                if action.risk >= RiskLevel::Delete {
                    Some("balanced mode requires approval for destructive or external actions")
                } else {
                    None
                }
            }
            ApprovalMode::Autonomous => {
                if action.risk >= RiskLevel::Financial {
                    Some("autonomous mode still requires approval for financial or system actions")
                } else {
                    None
                }
            }
        };
        match decision {
            Some(reason) => Ok(PolicyDecision::RequireApproval {
                reason: reason.to_owned(),
                risk: action.risk,
            }),
            None => Ok(PolicyDecision::Allow),
        }
    }

    /// An agent may only invoke tools it was explicitly granted. This is a
    /// second, cheap check performed before the risk policy.
    pub fn authorize_tool(&self, granted_tools: &[String], tool: &str) -> Result<()> {
        if granted_tools.is_empty() {
            return Err(VexelynError::Forbidden(
                "agent has no tool grants; add the tool to its configuration".to_owned(),
            ));
        }
        let allowed = granted_tools.iter().any(|grant| {
            grant == "*"
                || grant == tool
                || (grant.ends_with('*') && tool.starts_with(grant.trim_end_matches('*')))
                || tool.starts_with(&format!("{grant}."))
        });
        if allowed {
            Ok(())
        } else {
            Err(VexelynError::Forbidden(format!(
                "agent is not granted tool '{tool}'"
            )))
        }
    }
}

#[async_trait]
impl PolicyEngine for PolicyEngineService {
    async fn evaluate(&self, action: &ActionRequest) -> Result<PolicyDecision> {
        self.evaluate_detailed(action).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn engine(mode: ApprovalMode) -> (PolicyEngineService, WorkspaceId) {
        let db = Database::connect_memory().await.unwrap();
        let workspace = db.ensure_workspace("Test").await.unwrap();
        let engine = PolicyEngineService::new(db, mode, false);
        engine.seed_builtin_policies(&workspace.id).await.unwrap();
        (engine, workspace.id)
    }

    fn action(tool: &str, risk: RiskLevel) -> ActionRequest {
        ActionRequest {
            action: "test".to_owned(),
            tool: tool.to_owned(),
            agent_id: None,
            mission_id: None,
            task_id: None,
            params: serde_json::json!({}),
            target: None,
            risk,
            idempotency_key: None,
            context: serde_json::Value::Null,
        }
    }

    #[tokio::test]
    async fn host_control_is_denied_by_default() {
        let (engine, _) = engine(ApprovalMode::Balanced).await;
        let decision = engine
            .evaluate_detailed(&action("computer.host", RiskLevel::SystemControl))
            .await
            .unwrap();
        assert!(matches!(decision, PolicyDecision::Deny { .. }));
    }

    #[tokio::test]
    async fn balanced_mode_allows_reads_and_asks_for_deletes() {
        let (engine, _) = engine(ApprovalMode::Balanced).await;
        assert_eq!(
            engine
                .evaluate_detailed(&action("fs.read", RiskLevel::Read))
                .await
                .unwrap(),
            PolicyDecision::Allow
        );
        assert!(matches!(
            engine
                .evaluate_detailed(&action("fs.delete", RiskLevel::Delete))
                .await
                .unwrap(),
            PolicyDecision::RequireApproval { .. }
        ));
    }

    #[tokio::test]
    async fn tool_grants_are_enforced() {
        let (engine, _) = engine(ApprovalMode::Balanced).await;
        assert!(
            engine
                .authorize_tool(&["fs.*".to_owned()], "fs.read")
                .is_ok()
        );
        assert!(
            engine
                .authorize_tool(&["fs.read".to_owned()], "http.request")
                .is_err()
        );
    }
}

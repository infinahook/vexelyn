//! Cognitive core primitives shared by planner, executor and API.
//!
//! This module does not orchestrate anything by itself: it turns a free-text
//! objective into an auditable goal specification, ranks agents for the work,
//! checks capability coverage, derives model route hints, verifies execution
//! evidence and caps concurrency from the machine's real resources.
//!
//! MissionExecutor remains the only orchestrator and AgentRuntime the only tool
//! loop; these functions are pure so they can be tested without a provider.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use vexelyn_domain::agent::Agent;
use vexelyn_domain::mission::{Task, VerificationState};

// ---------------------------------------------------------------- goal spec

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GoalSpec {
    pub objective: String,
    pub intent: String,
    pub complexity: String,
    pub estimated_steps: u32,
    pub constraints: Vec<String>,
    pub success_criteria: Vec<String>,
    pub deliverables: Vec<String>,
    pub required_capabilities: Vec<String>,
    pub risks: Vec<String>,
    pub missing_information: Vec<String>,
    pub assumptions: Vec<String>,
    pub autonomy: String,
}

fn normalized(objective: &str) -> String {
    objective.to_lowercase()
}

fn contains_any(text: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| text.contains(needle))
}

fn capability_for_keywords(text: &str) -> BTreeSet<String> {
    let mut caps = BTreeSet::new();
    let map: [(&str, &[&str]); 12] = [
        (
            "web.search",
            &[
                "recherche web",
                "cherche sur le web",
                "internet",
                "actualité",
                "veille",
                "source web",
                "web search",
            ],
        ),
        (
            "research.deep",
            &[
                "recherche approfondie",
                "deep research",
                "synthèse",
                "état de l'art",
                "multi-sources",
            ],
        ),
        (
            "browser",
            &[
                "navigateur",
                "browser",
                "page web",
                "site web",
                "clique",
                "capture d'écran",
            ],
        ),
        (
            "git",
            &[
                "git",
                "commit",
                "branche",
                "dépôt",
                "repository",
                "diff",
                "pull request",
                "merge",
            ],
        ),
        (
            "shell.exec",
            &[
                "test",
                "tests",
                "cargo",
                "build",
                "compile",
                "compilation",
                "lint",
                "clippy",
                "exécute",
                "commande",
                "benchmark",
                "script",
                "shell",
            ],
        ),
        (
            "filesystem",
            &[
                "fichier",
                "fichiers",
                "écris",
                "écrit",
                "modifie",
                "crée",
                "crée un",
                "rapport",
                "documente",
                "inspecte",
                "analyse le projet",
                "code",
                "projet",
                "refactor",
            ],
        ),
        (
            "documents",
            &[
                "pdf",
                "docx",
                "xlsx",
                "pptx",
                "document existant",
                "rag",
                "contrat",
                "spécification",
            ],
        ),
        (
            "data",
            &[
                "csv",
                "données",
                "statistique",
                "calcul",
                "graphique",
                "tableur",
                "métrique",
                "analyse de données",
            ],
        ),
        (
            "memory",
            &["mémoire", "souviens", "préférence", "historique", "retiens"],
        ),
        (
            "system",
            &[
                "cpu",
                "ram",
                "processus",
                "disque",
                "gpu",
                "moniteur",
                "système",
                "ressources",
            ],
        ),
        (
            "media",
            &["image", "audio", "vidéo", "transcription", "photo"],
        ),
        ("mcp", &["mcp", "serveur mcp"]),
    ];
    for (capability, needles) in map {
        if contains_any(text, needles) {
            caps.insert(capability.to_owned());
        }
    }
    caps
}

fn intent_from(text: &str) -> String {
    let buckets: [(&str, &[&str]); 7] = [
        (
            "code_change",
            &[
                "modifie",
                "implémente",
                "corrige",
                "refactor",
                "développe",
                "code",
                "cargo",
                "compile",
                "test",
                "patch",
                "pull request",
                "commit",
            ],
        ),
        (
            "research",
            &[
                "recherche",
                "sources",
                "web",
                "état de l'art",
                "veille",
                "compare",
                "synthèse",
            ],
        ),
        (
            "analysis",
            &[
                "analyse",
                "audit",
                "inspecte",
                "diagnostique",
                "évalue",
                "vérifie",
                "comprends",
                "architecture",
            ],
        ),
        (
            "automation",
            &[
                "automatise",
                "workflow",
                "planifie",
                "ordonnance",
                "cron",
                "tous les jours",
                "routine",
            ],
        ),
        (
            "document",
            &[
                "rapport",
                "document",
                "pdf",
                "docx",
                "présentation",
                "rédige",
                "résume",
            ],
        ),
        (
            "data",
            &[
                "données",
                "csv",
                "statistique",
                "graphique",
                "tableur",
                "métrique",
                "calcul",
            ],
        ),
        (
            "direct",
            &[
                "explique",
                "description",
                "liste",
                "donne",
                "quel",
                "quelle",
                "combien",
            ],
        ),
    ];
    let mut best = ("direct", 0usize);
    let mut matched = 0usize;
    for (intent, needles) in buckets {
        let score = needles
            .iter()
            .filter(|needle| text.contains(**needle))
            .count();
        if score > 0 {
            matched += 1;
        }
        if score > best.1 {
            best = (intent, score);
        }
    }
    if matched >= 3 {
        "mixed".to_owned()
    } else {
        best.0.to_owned()
    }
}

fn success_criteria_for(intent: &str, has_tests: bool) -> Vec<String> {
    let mut criteria =
        vec!["le résultat final est cohérent avec le ledger des exécutions".to_owned()];
    match intent {
        "code_change" => {
            criteria.push(
                "les fichiers modifiés existent et leurs empreintes sont enregistrées".to_owned(),
            );
            if has_tests {
                criteria.push("les tests exécutés retournent un code de sortie 0".to_owned());
            }
        }
        "research" => {
            criteria.push("chaque affirmation majeure est reliée à une source persistée".to_owned())
        }
        "document" => {
            criteria.push("le fichier produit existe, est lisible et a une empreinte".to_owned())
        }
        "analysis" => criteria.push(
            "les problèmes identifiés citent des éléments vérifiables du workspace".to_owned(),
        ),
        "data" => {
            criteria.push("les calculs sont reproductibles et leurs entrées sont citées".to_owned())
        }
        "automation" => {
            criteria.push("le workflow exécuté et son historique sont consultables".to_owned())
        }
        _ => criteria.push("les livrables produits sont persistés avec leurs preuves".to_owned()),
    }
    criteria
}

fn constraints_from(text: &str) -> Vec<String> {
    let markers = [
        "sans ",
        "ne pas ",
        "ne jamais ",
        "uniquement ",
        "seulement ",
        "budget",
        "maximum",
        "au plus",
        "hors ligne",
        "offline",
        "local",
        "sans réseau",
        "ne touche pas",
    ];
    let mut out = Vec::new();
    for sentence in text.split(['.', ';', '!', '?']) {
        let sentence = sentence.trim();
        if sentence.is_empty() || sentence.len() > 240 {
            continue;
        }
        if markers
            .iter()
            .any(|marker| sentence.to_lowercase().contains(marker))
        {
            out.push(sentence.to_owned());
        }
    }
    out.truncate(6);
    out
}

fn deliverables_from(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (needle, label) in [
        ("rapport", "rapport"),
        ("patch", "patch"),
        ("script", "script"),
        ("document", "document"),
        ("présentation", "présentation"),
        ("export", "export"),
        ("synthèse", "synthèse"),
        ("plan", "plan"),
        ("fichier", "fichier produit"),
    ] {
        if text.contains(needle) {
            out.push(label.to_owned());
        }
    }
    out.dedup();
    out
}

fn risks_from(text: &str, intent: &str) -> Vec<String> {
    let mut risks = Vec::new();
    if contains_any(
        text,
        &[
            "supprime",
            "efface",
            "force",
            "déploie",
            "publie",
            "installe",
            "reset hard",
        ],
    ) {
        risks.push(
            "l'objectif mentionne une action destructive ou externe : approbation requise"
                .to_owned(),
        );
    }
    if contains_any(
        text,
        &["secret", "token", "mot de passe", "clé api", "credential"],
    ) {
        risks.push("l'objectif mentionne des secrets : ne jamais les journaliser".to_owned());
    }
    if contains_any(text, &["web", "internet", "api externe", "mcp"]) {
        risks.push(
            "le contenu externe est non fiable et ne peut pas élargir les permissions".to_owned(),
        );
    }
    if intent == "code_change" {
        risks.push(
            "une modification de code peut casser l'existant : tests et révision nécessaires"
                .to_owned(),
        );
    }
    risks
}

/// Deterministic goal specification. The same objective always yields the same
/// spec, which makes missions auditable and tests reproducible.
pub fn analyze_objective(objective: &str, autonomy: &str) -> GoalSpec {
    let text = normalized(objective);
    let intent = intent_from(&text);
    let mut estimated_steps = 1u32;
    for marker in [
        "puis",
        "ensuite",
        "alors",
        "enfin",
        "and then",
        "after that",
        " et ",
        " ; ",
        " avec ",
        " analyse ",
        " identifie ",
        " propose ",
        " réalise ",
        " teste ",
        " vérifie ",
        " rapporte ",
    ] {
        estimated_steps += text.matches(marker).count() as u32;
    }
    let complexity = if estimated_steps >= 7 || text.len() > 600 {
        "complex"
    } else if estimated_steps >= 3 || text.len() > 200 {
        "moderate"
    } else {
        "simple"
    };
    let has_tests = contains_any(
        &text,
        &["test", "tests", "cargo test", "vérifie", "vérification"],
    );
    let mut required_capabilities: Vec<String> =
        capability_for_keywords(&text).into_iter().collect();
    if required_capabilities.is_empty() {
        required_capabilities.push("filesystem".to_owned());
    }
    let mut missing_information = Vec::new();
    if objective.trim().len() < 25 {
        missing_information.push(
            "objectif très court : les critères de réussite sont déduits, à confirmer".to_owned(),
        );
    }
    if deliverables_from(&text).is_empty() {
        missing_information.push(
            "aucun livrable explicite n'est nommé ; le résultat sera un compte rendu vérifié"
                .to_owned(),
        );
    }
    let mut assumptions = Vec::new();
    if contains_any(
        &text,
        &[
            "ce projet",
            "le projet",
            "cette application",
            "le dépôt",
            "ce dépôt",
        ],
    ) {
        assumptions.push("le workspace actif est le projet visé".to_owned());
    }
    if text.contains("rapport") {
        assumptions.push(
            "le rapport doit être un fichier persisté, pas seulement une réponse de chat"
                .to_owned(),
        );
    }
    if assumptions.is_empty() {
        assumptions.push(
            "les actions restent soumises au PolicyEngine et aux approbations existantes"
                .to_owned(),
        );
    }
    let success_criteria = success_criteria_for(&intent, has_tests);
    let mut risks = risks_from(&text, &intent);
    if required_capabilities
        .iter()
        .any(|capability| capability == "shell.exec" || capability == "git")
        && !risks.iter().any(|risk| risk.contains("code"))
    {
        risks.push(
            "des commandes ou des modifications de code sont impliquées : tests et révision nécessaires"
                .to_owned(),
        );
    }
    GoalSpec {
        objective: objective.trim().to_owned(),
        intent,
        complexity: complexity.to_owned(),
        estimated_steps,
        constraints: constraints_from(objective),
        success_criteria,
        deliverables: deliverables_from(&text),
        required_capabilities,
        risks,
        missing_information,
        assumptions,
        autonomy: autonomy.to_owned(),
    }
}

// ---------------------------------------------------------------- selection

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AgentCandidate {
    pub agent_id: String,
    pub name: String,
    pub role: String,
    pub score: f64,
    pub reasons: Vec<String>,
}

fn role_affinity(intent: &str, role: &str) -> Option<(&'static str, f64)> {
    let role = role.to_lowercase();
    let table: [(&str, &[&str], &str, f64); 9] = [
        (
            "code_change",
            &["developer", "coder", "dev", "engineer"],
            "developer",
            30.0,
        ),
        ("code_change", &["tester", "test", "qa"], "tester", 22.0),
        (
            "research",
            &["research", "researcher", "chercheur"],
            "researcher",
            30.0,
        ),
        (
            "analysis",
            &["reviewer", "review", "audit", "analyst", "architect"],
            "analyst",
            28.0,
        ),
        ("analysis", &["security", "auditor"], "security", 20.0),
        (
            "document",
            &["document", "writer", "rédacteur"],
            "document",
            26.0,
        ),
        ("data", &["data", "analyst", "statistic"], "data", 28.0),
        (
            "automation",
            &["automation", "ops", "operator"],
            "operator",
            24.0,
        ),
        (
            "mixed",
            &["supervisor", "orchestrator", "lead", "architect"],
            "supervisor",
            15.0,
        ),
    ];
    for (target, needles, label, score) in table {
        if target == intent && needles.iter().any(|needle| role.contains(needle)) {
            return Some((label, score));
        }
    }
    None
}

/// Rank agents for an objective. The score is heuristic and explainable: it is
/// persisted next to the plan so a human can see why an agent was preferred.
pub fn rank_agents(goal: &GoalSpec, agents: &[Agent]) -> Vec<AgentCandidate> {
    let mut ranked = Vec::new();
    for agent in agents {
        let mut score = 0.0;
        let mut reasons = Vec::new();
        if let Some((_, affinity)) = role_affinity(&goal.intent, &agent.role) {
            score += affinity;
            reasons.push(format!(
                "rôle '{}' adapté à l'intention '{}'",
                agent.role, goal.intent
            ));
        }
        let mut covered = 0usize;
        for capability in &goal.required_capabilities {
            let prefix = capability.split('.').next().unwrap_or(capability);
            if agent.tools.iter().any(|tool| {
                tool == capability || tool.starts_with(&format!("{prefix}.")) || tool == prefix
            }) || agent
                .required_capabilities
                .iter()
                .any(|cap| cap == capability)
            {
                covered += 1;
            }
        }
        if covered > 0 {
            let bonus = (covered as f64 * 15.0).min(45.0);
            score += bonus;
            reasons.push(format!("{covered} capacité(s) requise(s) couverte(s)"));
        }
        if agent.provider_id.is_some() || agent.model.is_some() {
            score += 10.0;
            reasons.push("modèle configuré".to_owned());
        }
        if agent.status.can_accept_work() {
            score += 5.0;
        }
        if agent.limits.max_steps >= 12 {
            score += 2.0;
        }
        if reasons.is_empty() {
            reasons.push(
                "aucune affinité détectée, sélection possible mais non prioritaire".to_owned(),
            );
        }
        ranked.push(AgentCandidate {
            agent_id: agent.id.to_string(),
            name: agent.name.clone(),
            role: agent.role.clone(),
            score,
            reasons,
        });
    }
    ranked.sort_by(|left, right| {
        right
            .score
            .partial_cmp(&left.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.name.cmp(&right.name))
    });
    ranked
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CapabilityCoverage {
    pub capability: String,
    pub covered_by: Vec<String>,
    pub covered: bool,
}

pub fn capability_coverage(goal: &GoalSpec, agents: &[Agent]) -> Vec<CapabilityCoverage> {
    goal.required_capabilities
        .iter()
        .map(|capability| {
            let prefix = capability.split('.').next().unwrap_or(capability);
            let mut covered_by = Vec::new();
            for agent in agents {
                let direct = agent.tools.iter().any(|tool| {
                    tool == capability || tool.starts_with(&format!("{prefix}.")) || tool == prefix
                });
                let declared = agent
                    .required_capabilities
                    .iter()
                    .any(|cap| cap == capability);
                if direct || declared {
                    covered_by.push(agent.name.clone());
                }
            }
            CapabilityCoverage {
                capability: capability.clone(),
                covered: !covered_by.is_empty(),
                covered_by,
            }
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RouteHints {
    pub needs_tools: bool,
    pub needs_structured_output: bool,
    pub min_context: u32,
    pub prefer_local: bool,
    pub reason: String,
}

/// Route requirements derived from the goal, applied by MissionExecutor when it
/// asks the router for the planner model.
pub fn route_hints(goal: &GoalSpec) -> RouteHints {
    let needs_tools = goal.intent == "code_change"
        || goal.required_capabilities.iter().any(|cap| {
            cap == "shell.exec" || cap == "git" || cap == "browser" || cap == "web.search"
        });
    let min_context = match goal.complexity.as_str() {
        "complex" => 16384,
        "moderate" => 8192,
        _ => 4096,
    };
    RouteHints {
        needs_tools,
        needs_structured_output: true,
        min_context,
        prefer_local: goal
            .constraints
            .iter()
            .any(|constraint| constraint.contains("local") || constraint.contains("hors ligne")),
        reason: format!(
            "intent={} complexity={} capabilities={}",
            goal.intent,
            goal.complexity,
            goal.required_capabilities.join(",")
        ),
    }
}

// ---------------------------------------------------------------- evidence

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Evidence {
    pub kind: String,
    pub detail: String,
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExecutionEvidence {
    pub state: VerificationState,
    pub reason: String,
    pub evidence: Vec<Evidence>,
}

fn normalize_tool(name: &str) -> String {
    name.replace("__", ".")
}

fn sha256_file(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    Some(hex::encode(hasher.finalize()))
}

/// Verify a task's persisted execution against the side effects it claims.
///
/// Ledger equality alone is not proof: shell exit codes, written files (with
/// hash) and retrieved sources are checked explicitly.
pub fn verify_execution(
    execution: &serde_json::Value,
    expected_content: &str,
    roots: &[PathBuf],
) -> ExecutionEvidence {
    let mut evidence = Vec::new();
    let mut failed = false;
    let mut checked_side_effect = false;
    let status = execution
        .get("status")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    let final_content = execution
        .get("final_content")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    let ledger_ok = status == "completed" && final_content == expected_content;
    evidence.push(Evidence {
        kind: "ledger".to_owned(),
        detail: format!(
            "status={status}, final_content_matches={}",
            final_content == expected_content
        ),
        ok: ledger_ok,
    });
    if !ledger_ok {
        failed = !matches!(status, "completed");
    }
    if let Some(messages) = execution.get("messages").and_then(|value| value.as_array()) {
        let mut calls: Vec<(String, String, serde_json::Value)> = Vec::new();
        for message in messages {
            if message.get("role").and_then(|value| value.as_str()) != Some("assistant") {
                continue;
            }
            if let Some(tool_calls) = message.get("tool_calls").and_then(|value| value.as_array()) {
                for call in tool_calls {
                    let id = call
                        .get("id")
                        .and_then(|value| value.as_str())
                        .unwrap_or_default()
                        .to_owned();
                    let name = normalize_tool(
                        call.get("name")
                            .and_then(|value| value.as_str())
                            .unwrap_or("tool"),
                    );
                    let arguments = call
                        .get("arguments")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null);
                    calls.push((id, name, arguments));
                }
            }
        }
        for message in messages {
            if message.get("role").and_then(|value| value.as_str()) != Some("tool") {
                continue;
            }
            let Some(call_id) = message.get("tool_call_id").and_then(|value| value.as_str()) else {
                continue;
            };
            let Some((_, tool, arguments)) = calls.iter().find(|(id, _, _)| id == call_id) else {
                continue;
            };
            let raw = message
                .get("content")
                .and_then(|value| value.as_str())
                .unwrap_or("");
            let parsed: serde_json::Value =
                serde_json::from_str(raw).unwrap_or_else(|_| serde_json::json!({ "text": raw }));
            let tool_failed = parsed.get("error").is_some()
                || parsed.get("ok").and_then(|value| value.as_bool()) == Some(false);
            match tool.as_str() {
                "shell.exec" => {
                    checked_side_effect = true;
                    let exit = parsed
                        .get("output")
                        .and_then(|value| value.get("exit_code"))
                        .and_then(|value| value.as_i64());
                    let ok = !tool_failed && exit == Some(0);
                    if !ok {
                        failed = true;
                    }
                    evidence.push(Evidence {
                        kind: "shell.exit_code".to_owned(),
                        detail: format!(
                            "exit_code={:?} program={}",
                            exit,
                            arguments
                                .get("program")
                                .and_then(|value| value.as_str())
                                .unwrap_or("?")
                        ),
                        ok,
                    });
                }
                "fs.write" => {
                    checked_side_effect = true;
                    let raw_path = arguments
                        .get("path")
                        .and_then(|value| value.as_str())
                        .unwrap_or_default();
                    let resolved = roots
                        .iter()
                        .map(|root| root.join(raw_path))
                        .find(|candidate| candidate.exists())
                        .or_else(|| {
                            let direct = PathBuf::from(raw_path);
                            direct.exists().then_some(direct)
                        });
                    let (ok, detail) = match resolved {
                        Some(path) => (
                            true,
                            format!(
                                "file={} bytes={} sha256={}",
                                path.display(),
                                std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0),
                                sha256_file(&path).unwrap_or_else(|| "unavailable".to_owned())
                            ),
                        ),
                        None => (false, format!("missing file {raw_path}")),
                    };
                    if !ok || tool_failed {
                        failed = true;
                    }
                    evidence.push(Evidence {
                        kind: "file.written".to_owned(),
                        detail,
                        ok: ok && !tool_failed,
                    });
                }
                "web.search" | "research.deep" => {
                    checked_side_effect = true;
                    let count = parsed
                        .get("output")
                        .and_then(|value| {
                            value
                                .get("results")
                                .or_else(|| value.get("sources"))
                                .and_then(|value| value.as_array())
                                .map(|items| items.len())
                        })
                        .unwrap_or(0);
                    // Research quality is recorded, not enforced here: only
                    // proven side effects decide the verification state. A
                    // search error or an empty result stays visible in the
                    // evidence array.
                    evidence.push(Evidence {
                        kind: "sources".to_owned(),
                        detail: format!(
                            "{count} source(s) persisted{}",
                            if tool_failed { " (tool error)" } else { "" }
                        ),
                        ok: !tool_failed && count > 0,
                    });
                }
                "git.status" | "git.diff" | "git.log" => {
                    checked_side_effect = true;
                    let ok = !tool_failed;
                    if !ok {
                        failed = true;
                    }
                    evidence.push(Evidence {
                        kind: tool.clone(),
                        detail: "git command completed".to_owned(),
                        ok,
                    });
                }
                _ => {
                    // Read-only auxiliaries (documents.search, memory.search,
                    // ...) can legitimately return "nothing found". Their
                    // failure is recorded as evidence but does not by itself
                    // invalidate a text answer: only proven side effects and
                    // external evidence decide the state.
                    let ok = !tool_failed;
                    evidence.push(Evidence {
                        kind: "tool".to_owned(),
                        detail: format!("{tool} ok={ok}"),
                        ok,
                    });
                }
            }
        }
    }
    let state = if failed {
        VerificationState::Failed
    } else if !ledger_ok && final_content.is_empty() {
        VerificationState::Unverified
    } else if ledger_ok && (!expected_content.trim().is_empty()) {
        VerificationState::Verified
    } else {
        VerificationState::Unverified
    };
    let reason = match state {
        VerificationState::Verified if checked_side_effect => {
            "ledger and side-effect evidence agree".to_owned()
        }
        VerificationState::Verified => {
            "ledger match; no side effect required by this task".to_owned()
        }
        VerificationState::Failed => "a tool call or the ledger reports a failure".to_owned(),
        VerificationState::Unverified => {
            "the execution ledger does not fully confirm the reported result".to_owned()
        }
    };
    ExecutionEvidence {
        state,
        reason,
        evidence,
    }
}

// ---------------------------------------------------------------- arbitration

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Arbitration {
    /// "a", "b" or "manual_review" (never an arbitrary vote).
    pub decision: String,
    pub rationale: String,
    pub score_a: f32,
    pub score_b: f32,
}

fn evidence_score(evidence: &ExecutionEvidence) -> f32 {
    let mut score = match evidence.state {
        VerificationState::Verified => 60.0,
        VerificationState::Unverified => 20.0,
        VerificationState::Failed => 0.0,
    };
    for item in &evidence.evidence {
        if !item.ok {
            continue;
        }
        score += 4.0;
        match item.kind.as_str() {
            "shell.exit_code" => score += 10.0,
            "file.written" => {
                score += 10.0;
                if item.detail.contains("sha256=") {
                    score += 5.0;
                }
            }
            "sources" => score += 5.0,
            _ => {}
        }
    }
    score
}

/// Compare two task executions by their persisted evidence. The decision is
/// deterministic; when the evidence is equivalent the result is
/// `manual_review`, never an arbitrary choice between two equally supported
/// conclusions.
pub fn arbitrate_evidence(a: &ExecutionEvidence, b: &ExecutionEvidence) -> Arbitration {
    let score_a = evidence_score(a);
    let score_b = evidence_score(b);
    let strong = |evidence: &ExecutionEvidence| {
        evidence.evidence.iter().any(|item| {
            item.ok
                && matches!(
                    item.kind.as_str(),
                    "shell.exit_code" | "file.written" | "sources"
                )
        })
    };
    if a.state == VerificationState::Failed && b.state == VerificationState::Failed {
        return Arbitration {
            decision: "manual_review".to_owned(),
            rationale: "les deux exécutions ont échoué : aucune conclusion ne peut être retenue sans examen humain"
                .to_owned(),
            score_a,
            score_b,
        };
    }
    if a.state == VerificationState::Verified
        && b.state == VerificationState::Verified
        && !strong(a)
        && !strong(b)
    {
        return Arbitration {
            decision: "manual_review".to_owned(),
            rationale: "les deux résultats sont vérifiés par le ledger mais sans preuve de bord : départage humain requis"
                .to_owned(),
            score_a,
            score_b,
        };
    }
    if (score_a - score_b).abs() < 5.0 {
        return Arbitration {
            decision: "manual_review".to_owned(),
            rationale: format!(
                "preuves équivalentes (score {score_a:.0} vs {score_b:.0}) : aucune décision automatique n'est prise"
            ),
            score_a,
            score_b,
        };
    }
    let (decision, winner, loser) = if score_a > score_b {
        ("a", a, b)
    } else {
        ("b", b, a)
    };
    Arbitration {
        decision: decision.to_owned(),
        rationale: format!(
            "{} retenu (score {:.0} vs {:.0}) : état {:?} contre {:?}{}",
            decision,
            score_a.max(score_b),
            score_a.min(score_b),
            winner.state,
            loser.state,
            winner
                .evidence
                .iter()
                .filter(|item| item.ok)
                .map(|item| format!(" · {}: {}", item.kind, item.detail))
                .take(3)
                .collect::<Vec<_>>()
                .join("")
        ),
        score_a,
        score_b,
    }
}

// ---------------------------------------------------------------- resources

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct ResourceSnapshot {
    pub available_bytes: u64,
    pub load_one: f64,
    pub cores: usize,
    /// NVIDIA VRAM when `nvidia-smi` exposes it; 0 means unknown/unavailable.
    pub vram_used_bytes: u64,
    pub vram_total_bytes: u64,
}

/// Best-effort VRAM snapshot, cached for 60 s to keep the scheduler cheap.
fn vram_snapshot() -> (u64, u64) {
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};
    type VramCache = Mutex<Option<(Instant, (u64, u64))>>;
    static CACHE: OnceLock<VramCache> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = cache.lock() {
        if let Some((at, value)) = *guard {
            if at.elapsed() < Duration::from_secs(60) {
                return value;
            }
        }
    }
    let value = std::process::Command::new("nvidia-smi")
        .args([
            "--query-gpu=memory.used,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).to_string())
        .and_then(|text| {
            let line = text.lines().next()?.trim().to_owned();
            let mut parts = line.split(',').map(|part| part.trim().to_owned());
            let used: u64 = parts.next()?.parse().ok()?;
            let total: u64 = parts.next()?.parse().ok()?;
            Some((
                used.saturating_mul(1024 * 1024),
                total.saturating_mul(1024 * 1024),
            ))
        })
        .unwrap_or((0, 0));
    if let Ok(mut guard) = cache.lock() {
        *guard = Some((Instant::now(), value));
    }
    value
}

pub fn resource_snapshot() -> ResourceSnapshot {
    let mut available_bytes = 0u64;
    if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
        for line in meminfo.lines() {
            if let Some(rest) = line.strip_prefix("MemAvailable:") {
                let kb: u64 = rest
                    .split_whitespace()
                    .next()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(0);
                available_bytes = kb.saturating_mul(1024);
                break;
            }
        }
    }
    let load_one = std::fs::read_to_string("/proc/loadavg")
        .ok()
        .and_then(|value| {
            value
                .split_whitespace()
                .next()
                .and_then(|first| first.parse::<f64>().ok())
        })
        .unwrap_or(0.0);
    let cores = std::thread::available_parallelism()
        .map(|value| value.get())
        .unwrap_or(1);
    let (vram_used_bytes, vram_total_bytes) = vram_snapshot();
    ResourceSnapshot {
        available_bytes,
        load_one,
        cores,
        vram_used_bytes,
        vram_total_bytes,
    }
}

/// Cap concurrency from measured resources. Never returns 0, never exceeds the
/// requested maximum, and always explains the decision.
pub fn parallel_limit(requested: usize, snapshot: &ResourceSnapshot) -> (usize, String) {
    let requested = requested.clamp(1, 8);
    if snapshot.available_bytes > 0 && snapshot.available_bytes < 1024 * 1024 * 1024 {
        return (
            1,
            format!(
                "available memory {} MiB < 1 GiB",
                snapshot.available_bytes / (1024 * 1024)
            ),
        );
    }
    if snapshot.vram_total_bytes > 0
        && snapshot.vram_used_bytes * 100 >= snapshot.vram_total_bytes * 90
    {
        return (
            1,
            format!(
                "NVIDIA VRAM {} / {} MiB used (>= 90%): one task at a time",
                snapshot.vram_used_bytes / (1024 * 1024),
                snapshot.vram_total_bytes / (1024 * 1024)
            ),
        );
    }
    if snapshot.available_bytes > 0 && snapshot.available_bytes < 2560 * 1024 * 1024 {
        let limited = requested.min(2);
        return (
            limited,
            format!(
                "available memory {} MiB < 2.5 GiB: at most {limited} parallel task(s)",
                snapshot.available_bytes / (1024 * 1024)
            ),
        );
    }
    let per_core = if snapshot.cores == 0 {
        0.0
    } else {
        snapshot.load_one / snapshot.cores as f64
    };
    if per_core > 1.2 {
        let limited = requested.min((snapshot.cores / 2).max(1));
        return (
            limited,
            format!(
                "load {:.2} on {} core(s) (per-core {per_core:.2} > 1.2): reduced parallelism",
                snapshot.load_one, snapshot.cores
            ),
        );
    }
    (
        requested,
        format!(
            "load {:.2} on {} core(s), {} MiB available: requested parallelism allowed",
            snapshot.load_one,
            snapshot.cores,
            snapshot.available_bytes / (1024 * 1024)
        ),
    )
}

/// Task fields used by the repair policy.
pub fn repair_allowed(task: &Task) -> bool {
    task.idempotent && task.attempts < task.max_attempts
}

#[cfg(test)]
mod tests {
    use super::*;
    use vexelyn_domain::agent::Agent;

    fn agent(name: &str, role: &str, tools: &[&str]) -> Agent {
        let mut agent = Agent::new(vexelyn_domain::ids::WorkspaceId::new(), name);
        agent.role = role.to_owned();
        agent.tools = tools.iter().map(|tool| (*tool).to_owned()).collect();
        agent.model = Some("mock".to_owned());
        agent.status = vexelyn_domain::agent::AgentStatus::Ready;
        agent
    }

    #[test]
    fn classifies_code_change_and_infers_capabilities() {
        let goal = analyze_objective(
            "Analyse ce projet, identifie les problèmes, réalise les modifications autorisées, lance les tests et produis un rapport.",
            "supervised",
        );
        assert!(matches!(
            goal.intent.as_str(),
            "code_change" | "mixed" | "analysis"
        ));
        assert!(
            goal.required_capabilities
                .contains(&"shell.exec".to_owned())
        );
        assert!(
            goal.required_capabilities.contains(&"git".to_owned())
                || goal
                    .required_capabilities
                    .contains(&"filesystem".to_owned())
        );
        assert!(goal.success_criteria.len() >= 2);
        assert!(goal.risks.iter().any(|risk| risk.contains("code")));
        assert!(!goal.assumptions.is_empty());
    }

    #[test]
    fn research_objective_requires_sources() {
        let goal = analyze_objective(
            "Fais une recherche approfondie sur les bases vectorielles, compare les sources et rédige une synthèse.",
            "assist",
        );
        assert_eq!(goal.intent, "research");
        assert!(
            goal.required_capabilities
                .contains(&"research.deep".to_owned())
        );
        assert!(
            goal.success_criteria
                .iter()
                .any(|item| item.contains("source"))
        );
        assert!(goal.deliverables.contains(&"synthèse".to_owned()));
    }

    #[test]
    fn ranks_developer_over_researcher_for_code() {
        let goal = analyze_objective(
            "Corrige le bug, lance les tests et commit le correctif.",
            "supervised",
        );
        let agents = vec![
            agent("Researcher", "researcher", &["web.search"]),
            agent(
                "Dev",
                "developer",
                &["shell.exec", "fs.write", "git.status"],
            ),
        ];
        let ranked = rank_agents(&goal, &agents);
        assert_eq!(ranked[0].name, "Dev");
        assert!(ranked[0].score > ranked[1].score);
        assert!(!ranked[0].reasons.is_empty());
    }

    #[test]
    fn capability_coverage_reports_missing_tool() {
        let goal = analyze_objective("Cherche sur le web et cite les sources.", "assist");
        let agents = vec![agent("Writer", "developer", &["fs.write"])];
        let coverage = capability_coverage(&goal, &agents);
        let web = coverage
            .iter()
            .find(|item| item.capability == "web.search")
            .expect("web capability inferred");
        assert!(!web.covered);
    }

    #[test]
    fn route_hints_scale_with_complexity() {
        let simple = analyze_objective("Explique git rebase.", "assist");
        let complex = analyze_objective(
            "Analyse ce projet, identifie les problèmes, propose un plan, réalise les modifications, lance les tests, vérifie les résultats et rédige un rapport avec les sources.",
            "autonomous",
        );
        assert!(route_hints(&complex).min_context >= route_hints(&simple).min_context);
    }

    #[test]
    fn verification_checks_shell_exit_code_and_files() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("report.md");
        std::fs::write(&file, "# rapport\n").unwrap();
        let execution = serde_json::json!({
            "status": "completed",
            "final_content": "done",
            "messages": [
                {"role": "assistant", "tool_calls": [
                    {"id": "1", "name": "fs__write", "arguments": {"path": "report.md", "content": "# rapport\n"}},
                    {"id": "2", "name": "shell__exec", "arguments": {"program": "/usr/bin/true"}}
                ]},
                {"role": "tool", "tool_call_id": "1", "content": "{\"ok\":true,\"output\":{\"path\":\"report.md\"}}"},
                {"role": "tool", "tool_call_id": "2", "content": "{\"ok\":true,\"output\":{\"exit_code\":0}}"}
            ]
        });
        let evidence = verify_execution(&execution, "done", &[dir.path().to_path_buf()]);
        assert_eq!(evidence.state, VerificationState::Verified);
        assert!(
            evidence
                .evidence
                .iter()
                .any(|item| item.kind == "file.written" && item.ok)
        );
        assert!(
            evidence
                .evidence
                .iter()
                .any(|item| item.kind == "shell.exit_code" && item.ok)
        );
        assert!(
            evidence
                .evidence
                .iter()
                .any(|item| item.detail.contains("sha256="))
        );
    }

    #[test]
    fn verification_rejects_nonzero_exit() {
        let execution = serde_json::json!({
            "status": "completed",
            "final_content": "done",
            "messages": [
                {"role": "assistant", "tool_calls": [
                    {"id": "1", "name": "shell__exec", "arguments": {"program": "/usr/bin/false"}}
                ]},
                {"role": "tool", "tool_call_id": "1", "content": "{\"ok\":true,\"output\":{\"exit_code\":101}}"}
            ]
        });
        let evidence = verify_execution(&execution, "done", &[]);
        assert_eq!(evidence.state, VerificationState::Failed);
        assert!(!evidence.evidence[1].ok);
    }

    #[test]
    fn verification_reports_unverified_without_ledger_match() {
        let execution =
            serde_json::json!({"status": "completed", "final_content": "other", "messages": []});
        let evidence = verify_execution(&execution, "expected", &[]);
        assert_eq!(evidence.state, VerificationState::Unverified);
    }

    #[test]
    fn parallel_limit_respects_memory_and_load() {
        let low_memory = ResourceSnapshot {
            available_bytes: 512 * 1024 * 1024,
            load_one: 0.1,
            cores: 8,
            vram_used_bytes: 0,
            vram_total_bytes: 0,
        };
        assert_eq!(parallel_limit(4, &low_memory).0, 1);
        let medium = ResourceSnapshot {
            available_bytes: 2 * 1024 * 1024 * 1024,
            load_one: 0.1,
            cores: 8,
            vram_used_bytes: 0,
            vram_total_bytes: 0,
        };
        assert_eq!(parallel_limit(4, &medium).0, 2);
        let loaded = ResourceSnapshot {
            available_bytes: 8 * 1024 * 1024 * 1024,
            load_one: 32.0,
            cores: 8,
            vram_used_bytes: 0,
            vram_total_bytes: 0,
        };
        assert!(
            parallel_limit(8, &loaded).0 <= 4,
            "high load must reduce parallelism"
        );
        let healthy = ResourceSnapshot {
            available_bytes: 8 * 1024 * 1024 * 1024,
            load_one: 1.0,
            cores: 8,
            vram_used_bytes: 0,
            vram_total_bytes: 0,
        };
        assert_eq!(parallel_limit(4, &healthy).0, 4);
        assert!(!parallel_limit(4, &healthy).1.is_empty());
    }

    fn evidence(items: Vec<(&str, bool)>, state: VerificationState) -> ExecutionEvidence {
        ExecutionEvidence {
            state,
            reason: "test".to_owned(),
            evidence: items
                .into_iter()
                .map(|(kind, ok)| Evidence {
                    kind: kind.to_owned(),
                    detail: "sha256=abc file=x".to_owned(),
                    ok,
                })
                .collect(),
        }
    }

    #[test]
    fn arbitration_prefers_proven_side_effect_over_ledger_only() {
        let with_file = evidence(
            vec![
                ("ledger", true),
                ("file.written", true),
                ("shell.exit_code", true),
            ],
            VerificationState::Verified,
        );
        let ledger_only = evidence(vec![("ledger", true)], VerificationState::Verified);
        let result = arbitrate_evidence(&with_file, &ledger_only);
        assert_eq!(result.decision, "a");
        assert!(result.score_a > result.score_b);
        assert!(result.rationale.contains("file.written"));
    }

    #[test]
    fn arbitration_rejects_failed_evidence() {
        let good = evidence(vec![("ledger", true)], VerificationState::Verified);
        let bad = evidence(vec![("shell.exit_code", false)], VerificationState::Failed);
        let result = arbitrate_evidence(&bad, &good);
        assert_eq!(result.decision, "b");
    }

    #[test]
    fn arbitration_never_chooses_arbitrarily() {
        let first = evidence(vec![("ledger", true)], VerificationState::Verified);
        let second = evidence(vec![("ledger", true)], VerificationState::Verified);
        let result = arbitrate_evidence(&first, &second);
        assert_eq!(result.decision, "manual_review");
        let failed = evidence(vec![("shell.exit_code", false)], VerificationState::Failed);
        let result = arbitrate_evidence(&failed, &failed);
        assert_eq!(result.decision, "manual_review");
    }

    #[test]
    fn saturated_vram_reduces_parallelism() {
        let snapshot = ResourceSnapshot {
            available_bytes: 8 * 1024 * 1024 * 1024,
            load_one: 0.5,
            cores: 8,
            vram_used_bytes: 9 * 1024 * 1024 * 1024,
            vram_total_bytes: 10 * 1024 * 1024 * 1024,
        };
        let (limit, reason) = parallel_limit(4, &snapshot);
        assert_eq!(limit, 1);
        assert!(reason.contains("VRAM"));
        let healthy = ResourceSnapshot {
            vram_used_bytes: 1024 * 1024 * 1024,
            ..snapshot
        };
        assert_eq!(parallel_limit(4, &healthy).0, 4);
    }

    #[test]
    fn repair_only_for_idempotent_tasks_below_max_attempts() {
        let mut task = Task {
            id: vexelyn_domain::ids::TaskId::new(),
            mission_id: vexelyn_domain::ids::MissionId::new(),
            workspace_id: vexelyn_domain::ids::WorkspaceId::new(),
            parent_id: None,
            agent_id: None,
            title: "t".to_owned(),
            description: "d".to_owned(),
            required_capabilities: Vec::new(),
            model: None,
            permissions: Vec::new(),
            budget_used_usd: 0.0,
            status: vexelyn_domain::mission::TaskStatus::Failed,
            priority: vexelyn_domain::mission::TaskPriority::Normal,
            dependencies: Vec::new(),
            inputs: serde_json::Value::Null,
            expected_output: "e".to_owned(),
            output: None,
            attempts: 1,
            max_attempts: 2,
            idempotent: true,
            timeout_seconds: 60,
            created_at: chrono::Utc::now(),
            started_at: None,
            completed_at: None,
            error: Some("boom".to_owned()),
        };
        assert!(repair_allowed(&task));
        task.idempotent = false;
        assert!(!repair_allowed(&task));
        task.idempotent = true;
        task.attempts = 2;
        assert!(!repair_allowed(&task));
    }
}

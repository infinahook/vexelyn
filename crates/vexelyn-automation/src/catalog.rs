use serde::{Deserialize, Serialize};
use vexelyn_domain::workflow::NodeKind;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeDescriptor {
    pub kind: NodeKind,
    pub name: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub config_schema: serde_json::Value,
    pub output_schema: serde_json::Value,
    pub implemented: bool,
}

fn object(properties: serde_json::Value, required: &[&str]) -> serde_json::Value {
    serde_json::json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": true,
    })
}

pub fn catalog() -> Vec<NodeDescriptor> {
    use NodeKind::*;
    vec![
        NodeDescriptor {
            kind: ManualTrigger,
            name: "Déclenchement manuel",
            category: "trigger",
            description: "Démarre le workflow depuis le Studio ou l'API.",
            config_schema: object(serde_json::json!({}), &[]),
            output_schema: serde_json::json!({"type":"object"}),
            implemented: true,
        },
        NodeDescriptor {
            kind: ScheduleTrigger,
            name: "Planification",
            category: "trigger",
            description: "Démarre le workflow selon un schedule persistant.",
            config_schema: object(serde_json::json!({"schedule_id":{"type":"string"}}), &[]),
            output_schema: serde_json::json!({"type":"object"}),
            implemented: true,
        },
        NodeDescriptor {
            kind: WebhookTrigger,
            name: "Webhook",
            category: "trigger",
            description: "Démarre le workflow sur un appel HTTP signé.",
            config_schema: object(serde_json::json!({"secret_ref":{"type":"string"}}), &[]),
            output_schema: serde_json::json!({"type":"object"}),
            implemented: false,
        },
        NodeDescriptor {
            kind: Set,
            name: "Définir des valeurs",
            category: "data",
            description: "Construit un objet JSON à partir de valeurs ou de références {{...}}.",
            config_schema: object(serde_json::json!({"values":{"type":"object"}}), &["values"]),
            output_schema: serde_json::json!({"type":"object"}),
            implemented: true,
        },
        NodeDescriptor {
            kind: Json,
            name: "JSON",
            category: "data",
            description: "Analyse ou sérialise une valeur JSON.",
            config_schema: object(
                serde_json::json!({"value":{},"parse":{"type":"boolean"}}),
                &["value"],
            ),
            output_schema: serde_json::json!({"type":"object"}),
            implemented: true,
        },
        NodeDescriptor {
            kind: Transform,
            name: "Transformer",
            category: "data",
            description: "Interpole un template avec {{input.x}}, {{nodes.id.x}} ou {{vars.x}}.",
            config_schema: object(serde_json::json!({"template":{}}), &["template"]),
            output_schema: serde_json::json!({"type":"object"}),
            implemented: true,
        },
        NodeDescriptor {
            kind: If,
            name: "Si",
            category: "logic",
            description: "Compare une valeur et oriente la sortie true/false.",
            config_schema: object(
                serde_json::json!({"path":{"type":"string"},"equals":{},"exists":{"type":"boolean"}}),
                &["path"],
            ),
            output_schema: serde_json::json!({"type":"object","properties":{"_branch":{"type":"string"}}}),
            implemented: true,
        },
        NodeDescriptor {
            kind: Switch,
            name: "Aiguillage",
            category: "logic",
            description: "Oriente vers le port correspondant à une valeur.",
            config_schema: object(
                serde_json::json!({"path":{"type":"string"},"cases":{"type":"object"},"default":{"type":"string"}}),
                &["path", "cases"],
            ),
            output_schema: serde_json::json!({"type":"object","properties":{"_branch":{"type":"string"}}}),
            implemented: true,
        },
        NodeDescriptor {
            kind: Merge,
            name: "Fusionner",
            category: "logic",
            description: "Rassemble les sorties entrantes en un tableau.",
            config_schema: object(serde_json::json!({}), &[]),
            output_schema: serde_json::json!({"type":"array"}),
            implemented: true,
        },
        NodeDescriptor {
            kind: Filter,
            name: "Filtrer",
            category: "logic",
            description: "Filtre un tableau selon un chemin et une valeur.",
            config_schema: object(
                serde_json::json!({"path":{"type":"string"},"equals":{}}),
                &["path", "equals"],
            ),
            output_schema: serde_json::json!({"type":"array"}),
            implemented: true,
        },
        NodeDescriptor {
            kind: Delay,
            name: "Attendre",
            category: "logic",
            description: "Attend un nombre de millisecondes (max 60 s).",
            config_schema: object(
                serde_json::json!({"ms":{"type":"integer","minimum":0,"maximum":60000}}),
                &["ms"],
            ),
            output_schema: serde_json::json!({"type":"object"}),
            implemented: true,
        },
        NodeDescriptor {
            kind: HttpRequest,
            name: "Requête HTTP",
            category: "data",
            description: "Requête HTTP avec protection SSRF et approbation pour les écritures.",
            config_schema: object(
                serde_json::json!({
                    "method":{"type":"string","enum":["GET","POST","PUT","PATCH","DELETE"]},
                    "url":{"type":"string"},
                    "headers":{"type":"object"},
                    "body":{"type":"string"}
                }),
                &["method", "url"],
            ),
            output_schema: serde_json::json!({"type":"object"}),
            implemented: true,
        },
        NodeDescriptor {
            kind: ReadFile,
            name: "Lire un fichier",
            category: "data",
            description: "Lit un fichier UTF-8 sous une racine autorisée.",
            config_schema: object(serde_json::json!({"path":{"type":"string"}}), &["path"]),
            output_schema: serde_json::json!({"type":"object"}),
            implemented: true,
        },
        NodeDescriptor {
            kind: WriteFile,
            name: "Écrire un fichier",
            category: "data",
            description: "Écrit un fichier sous une racine autorisée ; approbation en mode strict.",
            config_schema: object(
                serde_json::json!({"path":{"type":"string"},"content":{"type":"string"}}),
                &["path", "content"],
            ),
            output_schema: serde_json::json!({"type":"object"}),
            implemented: true,
        },
        NodeDescriptor {
            kind: Llm,
            name: "LLM",
            category: "ai",
            description: "Appelle un modèle avec un prompt et retourne le texte.",
            config_schema: object(
                serde_json::json!({
                    "prompt":{"type":"string"},
                    "system":{"type":"string"},
                    "model":{"type":"string"},
                    "max_tokens":{"type":"integer"}
                }),
                &["prompt"],
            ),
            output_schema: serde_json::json!({"type":"object"}),
            implemented: true,
        },
        NodeDescriptor {
            kind: AiAgent,
            name: "Agent IA",
            category: "ai",
            description: "Confie une tâche à un agent VEXELYN et retourne sa réponse.",
            config_schema: object(
                serde_json::json!({"agent_id":{"type":"string"},"prompt":{"type":"string"}}),
                &["agent_id", "prompt"],
            ),
            output_schema: serde_json::json!({"type":"object"}),
            implemented: true,
        },
        NodeDescriptor {
            kind: Approval,
            name: "Approbation",
            category: "security",
            description: "Suspend le workflow jusqu'à une décision humaine liée à une empreinte.",
            config_schema: object(
                serde_json::json!({"reason":{"type":"string"},"risk":{"type":"string"},"payload":{}}),
                &["reason"],
            ),
            output_schema: serde_json::json!({"type":"object"}),
            implemented: true,
        },
        NodeDescriptor {
            kind: AuditEvent,
            name: "Événement d'audit",
            category: "security",
            description: "Écrit un événement dans la chaîne d'audit.",
            config_schema: object(
                serde_json::json!({"action":{"type":"string"},"data":{}}),
                &["action"],
            ),
            output_schema: serde_json::json!({"type":"object"}),
            implemented: true,
        },
    ]
}

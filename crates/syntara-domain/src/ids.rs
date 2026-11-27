use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;

macro_rules! id_type {
    ($name:ident) => {
        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub String);

        impl $name {
            pub fn new() -> Self {
                Self(Uuid::now_v7().to_string())
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self(value)
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                Self(value.to_owned())
            }
        }
    };
}

id_type!(WorkspaceId);
id_type!(AgentId);
id_type!(TeamId);
id_type!(ConversationId);
id_type!(MessageId);
id_type!(MissionId);
id_type!(TaskId);
id_type!(ExecutionId);
id_type!(ProviderId);
id_type!(WorkflowId);
id_type!(WorkflowRunId);
id_type!(ApprovalId);
id_type!(PolicyId);
id_type!(AuditId);
id_type!(MemoryId);
id_type!(KnowledgeId);
id_type!(ChunkId);
id_type!(VaultItemId);
id_type!(ConnectorId);
id_type!(ScheduleId);
id_type!(NotificationId);
id_type!(PluginId);
id_type!(ToolId);
id_type!(ComputerSessionId);
id_type!(EventId);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_ordered_by_time() {
        let a = AgentId::new();
        let b = AgentId::new();
        assert_ne!(a, b);
        assert_eq!(a.as_str().len(), 36);
        assert!(a < b);
    }
}

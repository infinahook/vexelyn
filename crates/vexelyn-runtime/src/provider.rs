use async_trait::async_trait;
use futures::stream::{BoxStream, StreamExt};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use vexelyn_domain::agent::{Agent, ModelSelectionMode};
use vexelyn_domain::contracts::ModelProvider;
use vexelyn_domain::error::{Result, VexelynError};
use vexelyn_domain::ids::ProviderId;
use vexelyn_domain::provider::{
    ChatMessage, CompletionRequest, CompletionResponse, CompletionStreamEvent, ModelInfo,
    ProviderCapabilities, ProviderKind, ProviderRecord, Role, ToolCall, ToolDefinition, Usage,
};
use vexelyn_store::Database;
use vexelyn_trust::VaultService;

fn client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(300))
        .user_agent(format!("VEXELYN/{}", vexelyn_domain::VERSION))
        .build()
        .map_err(|error| VexelynError::Internal(format!("http client: {error}")))
}

fn auth_error(status: reqwest::StatusCode, body: &str) -> VexelynError {
    let snippet: String = body.chars().take(500).collect();
    match status.as_u16() {
        401 | 403 => VexelynError::Provider(format!(
            "provider rejected the credentials (HTTP {status}). Check the API key in the Vault. {snippet}"
        )),
        404 => VexelynError::Provider(format!(
            "provider endpoint or model not found (HTTP 404). Check the base URL and model. {snippet}"
        )),
        429 => VexelynError::Provider(format!("provider rate limit (HTTP 429). {snippet}")),
        _ if status.is_server_error() => {
            VexelynError::Provider(format!("provider unavailable (HTTP {status}). {snippet}"))
        }
        _ => VexelynError::Provider(format!("provider error (HTTP {status}). {snippet}")),
    }
}

pub struct OpenAiCompatibleProvider {
    id: ProviderId,
    name: String,
    base_url: String,
    api_key: Option<String>,
    capabilities: ProviderCapabilities,
    client: reqwest::Client,
}

impl OpenAiCompatibleProvider {
    pub fn new(record: &ProviderRecord, api_key: Option<String>) -> Result<Self> {
        let base_url = record.base_url.trim_end_matches('/').to_owned();
        if base_url.is_empty() {
            return Err(VexelynError::Validation(
                "provider base URL is required".to_owned(),
            ));
        }
        Ok(Self {
            id: record.id.clone(),
            name: record.name.clone(),
            base_url,
            api_key,
            capabilities: record.capabilities.clone(),
            client: client()?,
        })
    }

    fn request(&self, url: &str) -> reqwest::RequestBuilder {
        self.client.post(url)
    }

    fn auth_headers(&self, mut request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        if let Some(key) = &self.api_key {
            request = request.header("Authorization", format!("Bearer {key}"));
        }
        request
    }

    fn openai_messages(messages: &[ChatMessage]) -> Vec<serde_json::Value> {
        messages
            .iter()
            .map(|message| {
                let role = match message.role {
                    Role::System => "system",
                    Role::User => "user",
                    Role::Assistant => "assistant",
                    Role::Tool => "tool",
                };
                let content = if message.images.is_empty() {
                    serde_json::json!(message.content)
                } else {
                    let mut parts = vec![serde_json::json!({
                        "type": "text",
                        "text": message.content,
                    })];
                    for image in &message.images {
                        parts.push(serde_json::json!({
                            "type": "image_url",
                            "image_url": {
                                "url": format!("data:{};base64,{}", image.media_type, image.data_base64)
                            }
                        }));
                    }
                    serde_json::json!(parts)
                };
                let mut value = serde_json::json!({
                    "role": role,
                    "content": content,
                });
                if let Some(name) = &message.name {
                    value["name"] = serde_json::json!(name);
                }
                if let Some(call_id) = &message.tool_call_id {
                    value["tool_call_id"] = serde_json::json!(call_id);
                }
                if !message.tool_calls.is_empty() {
                    value["tool_calls"] = serde_json::json!(
                        message
                            .tool_calls
                            .iter()
                            .map(|call| serde_json::json!({
                                "id": call.id,
                                "type": "function",
                                "function": {
                                    "name": provider_tool_name(&call.name),
                                    "arguments": call.arguments.to_string(),
                                }
                            }))
                            .collect::<Vec<_>>()
                    );
                }
                value
            })
            .collect()
    }

    fn openai_tools(tools: &[ToolDefinition]) -> Vec<serde_json::Value> {
        tools
            .iter()
            .map(|tool| {
                serde_json::json!({
                    "type": "function",
                    "function": {
                        "name": provider_tool_name(&tool.name),
                        "description": tool.description,
                        "parameters": tool.parameters,
                    }
                })
            })
            .collect()
    }

    fn payload(&self, request: &CompletionRequest, stream: bool) -> serde_json::Value {
        let mut payload = serde_json::json!({
            "model": request.model,
            "messages": Self::openai_messages(&request.messages),
            "temperature": request.temperature,
            "top_p": request.top_p,
            "max_tokens": request.max_tokens,
            "frequency_penalty": request.frequency_penalty,
            "presence_penalty": request.presence_penalty,
            "stream": stream,
        });
        if !request.tools.is_empty() {
            payload["tools"] = serde_json::json!(Self::openai_tools(&request.tools));
            payload["tool_choice"] = serde_json::json!("auto");
        }
        if let Some(effort) = &request.reasoning_effort {
            payload["reasoning_effort"] = serde_json::json!(effort);
        }
        if let Some(schema) = &request.json_schema {
            payload["response_format"] = serde_json::json!({
                "type": "json_schema",
                "json_schema": { "name": "vexelyn_response", "strict": true, "schema": schema }
            });
        }
        if stream {
            payload["stream_options"] = serde_json::json!({ "include_usage": true });
        }
        payload
    }

    fn parse_usage(value: &serde_json::Value) -> Usage {
        let input = value
            .get("prompt_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let output = value
            .get("completion_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        Usage {
            input_tokens: input,
            output_tokens: output,
            cost_usd: 0.0,
        }
    }
}

#[async_trait]
impl ModelProvider for OpenAiCompatibleProvider {
    fn id(&self) -> &ProviderId {
        &self.id
    }

    fn kind(&self) -> ProviderKind {
        ProviderKind::OpenAiCompatible
    }

    fn capabilities(&self) -> ProviderCapabilities {
        self.capabilities.clone()
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>> {
        let url = format!("{}/models", self.base_url);
        let response = self
            .auth_headers(self.client.get(&url))
            .send()
            .await
            .map_err(|error| VexelynError::Provider(format!("cannot reach {url}: {error}")))?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(auth_error(status, &body));
        }
        let value: serde_json::Value = serde_json::from_str(&body)
            .map_err(|error| VexelynError::Provider(format!("invalid models response: {error}")))?;
        let mut models = Vec::new();
        if let Some(items) = value.get("data").and_then(|v| v.as_array()) {
            for item in items {
                let Some(id) = item.get("id").and_then(|v| v.as_str()) else {
                    continue;
                };
                models.push(ModelInfo {
                    id: id.to_owned(),
                    name: item
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or(id)
                        .to_owned(),
                    provider_id: self.id.clone(),
                    capabilities: self.capabilities.clone(),
                    input_cost_per_mtok: 0.0,
                    output_cost_per_mtok: 0.0,
                    local: false,
                    enabled: true,
                });
            }
        }
        if models.is_empty() {
            return Err(VexelynError::Provider(
                "provider returned no models; check the base URL and credentials".to_owned(),
            ));
        }
        Ok(models)
    }

    async fn complete(&self, request: CompletionRequest) -> Result<CompletionResponse> {
        let url = format!("{}/chat/completions", self.base_url);
        let response = self
            .auth_headers(self.request(&url))
            .json(&self.payload(&request, false))
            .send()
            .await
            .map_err(|error| VexelynError::Provider(format!("cannot reach {url}: {error}")))?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(auth_error(status, &body));
        }
        let value: serde_json::Value = serde_json::from_str(&body).map_err(|error| {
            VexelynError::Provider(format!("invalid completion response: {error}"))
        })?;
        let choice = value
            .get("choices")
            .and_then(|v| v.as_array())
            .and_then(|v| v.first())
            .ok_or_else(|| {
                VexelynError::Provider("completion response has no choices".to_owned())
            })?;
        let content = choice
            .get("message")
            .and_then(|v| v.get("content"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_owned();
        let mut tool_calls = Vec::new();
        if let Some(calls) = choice
            .get("message")
            .and_then(|v| v.get("tool_calls"))
            .and_then(|v| v.as_array())
        {
            for call in calls {
                let function = call.get("function").cloned().unwrap_or_default();
                tool_calls.push(ToolCall {
                    id: call
                        .get("id")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_owned(),
                    name: decode_provider_tool_name(
                        function
                            .get("name")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default(),
                    ),
                    arguments: parse_arguments(
                        function
                            .get("arguments")
                            .and_then(|v| v.as_str())
                            .unwrap_or("{}"),
                    ),
                });
            }
        }
        Ok(CompletionResponse {
            content,
            tool_calls,
            usage: value
                .get("usage")
                .map(Self::parse_usage)
                .unwrap_or_default(),
            finish_reason: choice
                .get("finish_reason")
                .and_then(|v| v.as_str())
                .unwrap_or("stop")
                .to_owned(),
            model: request.model,
            provider: self.name.clone(),
        })
    }

    async fn stream(
        &self,
        request: CompletionRequest,
    ) -> Result<BoxStream<'static, Result<CompletionStreamEvent>>> {
        let url = format!("{}/chat/completions", self.base_url);
        let response = self
            .auth_headers(self.request(&url))
            .json(&self.payload(&request, true))
            .send()
            .await
            .map_err(|error| VexelynError::Provider(format!("cannot reach {url}: {error}")))?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(auth_error(status, &body));
        }
        let mut bytes = response.bytes_stream();
        let stream = async_stream::try_stream! {
            let mut buffer = String::new();
            let mut calls: BTreeMap<usize, PartialToolCall> = BTreeMap::new();
            let mut finish_reason = "stop".to_owned();
            let mut done = false;
            while let Some(chunk) = bytes.next().await {
                let chunk = chunk.map_err(|error| VexelynError::Provider(format!("stream interrupted: {error}")))?;
                buffer.push_str(&String::from_utf8_lossy(&chunk));
                while let Some(newline) = buffer.find('\n') {
                    let line = buffer[..newline].trim_end_matches('\r').to_owned();
                    buffer.drain(..=newline);
                    let Some(data) = line.strip_prefix("data:") else { continue; };
                    let data = data.trim();
                    if data == "[DONE]" {
                        done = true;
                        break;
                    }
                    if data.is_empty() { continue; }
                    let value: serde_json::Value = match serde_json::from_str(data) {
                        Ok(value) => value,
                        Err(_) => continue,
                    };
                    if let Some(usage_value) = value.get("usage") {
                        if !usage_value.is_null() {
                            yield CompletionStreamEvent::Usage { usage: Self::parse_usage(usage_value) };
                        }
                    }
                    let Some(choice) = value.get("choices").and_then(|v| v.as_array()).and_then(|v| v.first()) else {
                        continue;
                    };
                    if let Some(reason) = choice.get("finish_reason").and_then(|v| v.as_str()) {
                        finish_reason = reason.to_owned();
                    }
                    let delta = choice.get("delta").cloned().unwrap_or_default();
                    if let Some(text) = delta.get("content").and_then(|v| v.as_str()) {
                        if !text.is_empty() {
                            yield CompletionStreamEvent::Delta { text: text.to_owned() };
                        }
                    }
                    if let Some(tool_calls) = delta.get("tool_calls").and_then(|v| v.as_array()) {
                        for call in tool_calls {
                            let index = call.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                            let entry = calls.entry(index).or_default();
                            if let Some(id) = call.get("id").and_then(|v| v.as_str()) {
                                entry.id = id.to_owned();
                            }
                            if let Some(function) = call.get("function") {
                                if let Some(name) = function.get("name").and_then(|v| v.as_str()) {
                                    entry.name.push_str(name);
                                }
                                if let Some(args) = function.get("arguments").and_then(|v| v.as_str()) {
                                    entry.arguments.push_str(args);
                                }
                            }
                        }
                    }
                }
                if done { break; }
            }
            for (_, call) in calls {
                if !call.name.is_empty() {
                    yield CompletionStreamEvent::ToolCall {
                        call: ToolCall {
                            id: if call.id.is_empty() { format!("call-{}", uuid::Uuid::now_v7()) } else { call.id },
                            name: decode_provider_tool_name(&call.name),
                            arguments: parse_arguments(&call.arguments),
                        },
                    };
                }
            }
            yield CompletionStreamEvent::Done { finish_reason };
        };
        Ok(Box::pin(stream))
    }

    async fn health(&self) -> Result<()> {
        self.list_models().await.map(|_| ())
    }
}

#[derive(Default)]
struct PartialToolCall {
    id: String,
    name: String,
    arguments: String,
}

/// OpenAI-compatible providers and Anthropic restrict function names to
/// `[a-zA-Z0-9_-]`; VEXELYN's public tool names contain dots. Encode only at
/// the provider boundary and decode in responses so the internal registry and
/// approval fingerprints stay unchanged.
fn provider_tool_name(name: &str) -> String {
    name.replace('.', "__")
}

fn decode_provider_tool_name(name: &str) -> String {
    name.replace("__", ".")
}

fn parse_arguments(raw: &str) -> serde_json::Value {
    serde_json::from_str(raw).unwrap_or_else(|_| serde_json::json!({ "_raw": raw }))
}

pub struct AnthropicProvider {
    id: ProviderId,
    name: String,
    base_url: String,
    api_key: String,
    capabilities: ProviderCapabilities,
    client: reqwest::Client,
}

impl AnthropicProvider {
    pub fn new(record: &ProviderRecord, api_key: String) -> Result<Self> {
        Ok(Self {
            id: record.id.clone(),
            name: record.name.clone(),
            base_url: record.base_url.trim_end_matches('/').to_owned(),
            api_key,
            capabilities: record.capabilities.clone(),
            client: client()?,
        })
    }

    fn request(&self, url: &str) -> reqwest::RequestBuilder {
        self.client
            .post(url)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
    }
}

#[async_trait]
impl ModelProvider for AnthropicProvider {
    fn id(&self) -> &ProviderId {
        &self.id
    }

    fn kind(&self) -> ProviderKind {
        ProviderKind::Anthropic
    }

    fn capabilities(&self) -> ProviderCapabilities {
        self.capabilities.clone()
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>> {
        let url = format!("{}/models", self.base_url);
        let response = self
            .client
            .get(&url)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .send()
            .await
            .map_err(|error| VexelynError::Provider(format!("cannot reach {url}: {error}")))?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(auth_error(status, &body));
        }
        let value: serde_json::Value = serde_json::from_str(&body)
            .map_err(|error| VexelynError::Provider(format!("invalid models response: {error}")))?;
        let mut models = Vec::new();
        if let Some(items) = value.get("data").and_then(|v| v.as_array()) {
            for item in items {
                if let Some(id) = item.get("id").and_then(|v| v.as_str()) {
                    models.push(ModelInfo {
                        id: id.to_owned(),
                        name: item
                            .get("display_name")
                            .and_then(|v| v.as_str())
                            .unwrap_or(id)
                            .to_owned(),
                        provider_id: self.id.clone(),
                        capabilities: self.capabilities.clone(),
                        input_cost_per_mtok: 0.0,
                        output_cost_per_mtok: 0.0,
                        local: false,
                        enabled: true,
                    });
                }
            }
        }
        if models.is_empty() {
            return Err(VexelynError::Provider(
                "provider returned no models".to_owned(),
            ));
        }
        Ok(models)
    }

    async fn complete(&self, request: CompletionRequest) -> Result<CompletionResponse> {
        let url = format!("{}/messages", self.base_url);
        let system = request
            .messages
            .iter()
            .filter(|message| message.role == Role::System)
            .map(|message| message.content.clone())
            .collect::<Vec<_>>()
            .join("\n\n");
        let messages: Vec<serde_json::Value> = request
            .messages
            .iter()
            .filter(|message| message.role != Role::System)
            .map(|message| {
                let role = match message.role {
                    Role::Assistant => "assistant",
                    Role::Tool => "user",
                    _ => "user",
                };
                if message.role == Role::Tool {
                    serde_json::json!({
                        "role": "user",
                        "content": [{
                            "type": "tool_result",
                            "tool_use_id": message.tool_call_id,
                            "content": message.content,
                        }]
                    })
                } else if !message.tool_calls.is_empty() || !message.images.is_empty() {
                    let mut blocks: Vec<serde_json::Value> = Vec::new();
                    if !message.content.is_empty() {
                        blocks.push(serde_json::json!({"type": "text", "text": message.content}));
                    }
                    for image in &message.images {
                        blocks.push(serde_json::json!({
                            "type": "image",
                            "source": {
                                "type": "base64",
                                "media_type": image.media_type,
                                "data": image.data_base64,
                            }
                        }));
                    }
                    for call in &message.tool_calls {
                        blocks.push(serde_json::json!({
                            "type": "tool_use",
                            "id": call.id,
                            "name": provider_tool_name(&call.name),
                            "input": call.arguments,
                        }));
                    }
                    serde_json::json!({"role": role, "content": blocks})
                } else {
                    serde_json::json!({"role": role, "content": message.content})
                }
            })
            .collect();
        let tools: Vec<serde_json::Value> = request
            .tools
            .iter()
            .map(|tool| {
                serde_json::json!({
                    "name": provider_tool_name(&tool.name),
                    "description": tool.description,
                    "input_schema": tool.parameters,
                })
            })
            .collect();
        let mut payload = serde_json::json!({
            "model": request.model,
            "max_tokens": request.max_tokens,
            "temperature": request.temperature,
            "messages": messages,
        });
        if !system.is_empty() {
            payload["system"] = serde_json::json!(system);
        }
        if !tools.is_empty() {
            payload["tools"] = serde_json::json!(tools);
        }
        let response = self
            .request(&url)
            .json(&payload)
            .send()
            .await
            .map_err(|error| VexelynError::Provider(format!("cannot reach {url}: {error}")))?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(auth_error(status, &body));
        }
        let value: serde_json::Value = serde_json::from_str(&body).map_err(|error| {
            VexelynError::Provider(format!("invalid completion response: {error}"))
        })?;
        let mut content = String::new();
        let mut tool_calls = Vec::new();
        if let Some(blocks) = value.get("content").and_then(|v| v.as_array()) {
            for block in blocks {
                match block.get("type").and_then(|v| v.as_str()) {
                    Some("text") => {
                        if let Some(text) = block.get("text").and_then(|v| v.as_str()) {
                            content.push_str(text);
                        }
                    }
                    Some("tool_use") => {
                        tool_calls.push(ToolCall {
                            id: block
                                .get("id")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default()
                                .to_owned(),
                            name: decode_provider_tool_name(
                                block
                                    .get("name")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or_default(),
                            ),
                            arguments: block.get("input").cloned().unwrap_or_default(),
                        });
                    }
                    _ => {}
                }
            }
        }
        let usage = value.get("usage").cloned().unwrap_or_default();
        Ok(CompletionResponse {
            content,
            tool_calls,
            usage: Usage {
                input_tokens: usage
                    .get("input_tokens")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0),
                output_tokens: usage
                    .get("output_tokens")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0),
                cost_usd: 0.0,
            },
            finish_reason: value
                .get("stop_reason")
                .and_then(|v| v.as_str())
                .unwrap_or("stop")
                .to_owned(),
            model: request.model,
            provider: self.name.clone(),
        })
    }

    async fn stream(
        &self,
        _request: CompletionRequest,
    ) -> Result<BoxStream<'static, Result<CompletionStreamEvent>>> {
        Err(VexelynError::Unsupported(
            "Anthropic streaming is not enabled in this build; use complete() or an OpenAI-compatible endpoint".to_owned(),
        ))
    }

    async fn health(&self) -> Result<()> {
        self.list_models().await.map(|_| ())
    }
}

struct DeterministicProvider {
    id: ProviderId,
    name: String,
    capabilities: ProviderCapabilities,
    calls: AtomicUsize,
}

impl DeterministicProvider {
    fn new(record: &ProviderRecord) -> Self {
        Self {
            id: record.id.clone(),
            name: record.name.clone(),
            capabilities: record.capabilities.clone(),
            calls: AtomicUsize::new(0),
        }
    }
}

#[async_trait]
impl ModelProvider for DeterministicProvider {
    fn id(&self) -> &ProviderId {
        &self.id
    }

    fn kind(&self) -> ProviderKind {
        ProviderKind::OpenAiCompatible
    }

    fn capabilities(&self) -> ProviderCapabilities {
        self.capabilities.clone()
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![ModelInfo {
            id: "deterministic".to_owned(),
            name: "Deterministic".to_owned(),
            provider_id: self.id.clone(),
            capabilities: self.capabilities.clone(),
            input_cost_per_mtok: 0.0,
            output_cost_per_mtok: 0.0,
            local: true,
            enabled: true,
        }])
    }

    async fn complete(&self, _request: CompletionRequest) -> Result<CompletionResponse> {
        let call = self.calls.fetch_add(1, Ordering::SeqCst);
        let content = if call == 0 {
            "first deterministic response".to_owned()
        } else if call == 1 {
            "deterministic response 2".to_owned()
        } else {
            let context = _request
                .messages
                .iter()
                .map(|message| message.content.as_str())
                .collect::<Vec<_>>()
                .join(" || ");
            format!("deterministic response {} | context={}", call + 1, context)
        };
        Ok(CompletionResponse {
            content,
            tool_calls: Vec::new(),
            usage: Usage {
                input_tokens: 4,
                output_tokens: 4,
                cost_usd: 0.0,
            },
            finish_reason: "stop".to_owned(),
            model: "deterministic".to_owned(),
            provider: self.name.clone(),
        })
    }

    async fn stream(
        &self,
        request: CompletionRequest,
    ) -> Result<BoxStream<'static, Result<CompletionStreamEvent>>> {
        let response = self.complete(request).await?;
        Ok(Box::pin(futures::stream::iter(vec![
            Ok(CompletionStreamEvent::Delta {
                text: response.content,
            }),
            Ok(CompletionStreamEvent::Done {
                finish_reason: "stop".to_owned(),
            }),
        ])))
    }

    async fn health(&self) -> Result<()> {
        Ok(())
    }
}

pub fn build_provider(
    record: &ProviderRecord,
    secret: Option<String>,
) -> Result<Arc<dyn ModelProvider>> {
    if record.base_url.starts_with("mock://") || record.base_url.contains("deterministic.invalid") {
        return Ok(Arc::new(DeterministicProvider::new(record)));
    }
    match record.kind {
        ProviderKind::Anthropic => {
            let key = secret.ok_or_else(|| {
                VexelynError::Validation("Anthropic requires an API key in the Vault".to_owned())
            })?;
            Ok(Arc::new(AnthropicProvider::new(record, key)?))
        }
        _ => Ok(Arc::new(OpenAiCompatibleProvider::new(record, secret)?)),
    }
}

struct RegistryEntry {
    provider: Arc<dyn ModelProvider>,
    record: ProviderRecord,
}

pub struct ProviderRegistry {
    entries: RwLock<HashMap<ProviderId, RegistryEntry>>,
}

impl ProviderRegistry {
    pub fn new() -> Self {
        Self {
            entries: RwLock::new(HashMap::new()),
        }
    }

    pub async fn register(&self, provider: Arc<dyn ModelProvider>, record: ProviderRecord) {
        self.entries
            .write()
            .await
            .insert(record.id.clone(), RegistryEntry { provider, record });
    }

    pub async fn get(&self, id: &ProviderId) -> Option<Arc<dyn ModelProvider>> {
        self.entries
            .read()
            .await
            .get(id)
            .map(|entry| entry.provider.clone())
    }

    pub async fn all(&self) -> Vec<(ProviderRecord, Arc<dyn ModelProvider>)> {
        self.entries
            .read()
            .await
            .values()
            .map(|entry| (entry.record.clone(), entry.provider.clone()))
            .collect()
    }

    pub async fn models(&self) -> Vec<ModelInfo> {
        let entries = self.entries.read().await;
        let mut models = Vec::new();
        for entry in entries.values() {
            if entry.record.models.is_empty() {
                if let Some(default) = &entry.record.default_model {
                    models.push(ModelInfo {
                        id: default.clone(),
                        name: default.clone(),
                        provider_id: entry.record.id.clone(),
                        capabilities: entry.record.capabilities.clone(),
                        input_cost_per_mtok: 0.0,
                        output_cost_per_mtok: 0.0,
                        local: entry.record.kind.is_local(),
                        enabled: entry.record.enabled,
                    });
                }
            } else {
                models.extend(entry.record.models.clone());
            }
        }
        models
    }

    /// Rebuild the live registry from persisted provider records. Missing or
    /// locked secrets produce a provider that can be configured but not used,
    /// rather than a silent mock.
    pub async fn rebuild(&self, db: &Database, vault: &VaultService) -> Result<usize> {
        let records = db.list_providers().await?;
        let mut count = 0;
        let mut entries = self.entries.write().await;
        entries.clear();
        for record in records {
            if !record.enabled {
                continue;
            }
            let secret = match &record.api_key_ref {
                Some(reference) => {
                    let id = reference.trim_start_matches("vault://");
                    match vault
                        .reveal(
                            &vexelyn_domain::ids::VaultItemId::from(id),
                            "provider-registry",
                            "provider configuration",
                        )
                        .await
                    {
                        Ok(value) => Some(value.to_string()),
                        Err(error) => {
                            tracing::warn!(provider = %record.name, %error, "provider secret unavailable");
                            None
                        }
                    }
                }
                None => None,
            };
            match build_provider(&record, secret) {
                Ok(provider) => {
                    entries.insert(record.id.clone(), RegistryEntry { provider, record });
                    count += 1;
                }
                Err(error) => {
                    tracing::warn!(provider = %record.name, %error, "provider could not be built");
                }
            }
        }
        Ok(count)
    }
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self::new()
    }
}

pub fn agent_route_requirements(
    agent: &Agent,
    needs_tools: bool,
    needs_vision: bool,
    min_context: u64,
) -> RouteRequirements {
    let fixed = matches!(
        agent.model_mode,
        ModelSelectionMode::Inherit | ModelSelectionMode::Fixed
    );
    let mut requirements = RouteRequirements {
        provider_id: fixed
            .then_some(agent.provider_id.as_ref())
            .flatten()
            .map(|id| ProviderId::from(id.as_str())),
        model: fixed.then(|| agent.model.clone()).flatten(),
        needs_tools,
        needs_vision,
        needs_streaming: false,
        needs_embeddings: false,
        needs_structured_output: false,
        min_context,
        prefer_local: agent
            .required_capabilities
            .iter()
            .any(|capability| capability == "local"),
        max_cost_per_mtok: None,
    };
    for capability in &agent.required_capabilities {
        match capability.as_str() {
            "vision" | "image_input" => requirements.needs_vision = true,
            "tools" | "tool_calling" => requirements.needs_tools = true,
            "streaming" => requirements.needs_streaming = true,
            "embeddings" => requirements.needs_embeddings = true,
            "structured_output" | "json_mode" => requirements.needs_structured_output = true,
            "long_context" => requirements.min_context = requirements.min_context.max(32_768),
            "local" => requirements.prefer_local = true,
            _ => {}
        }
    }
    requirements
}

#[derive(Debug, Clone, Default)]
pub struct RouteRequirements {
    pub provider_id: Option<ProviderId>,
    pub model: Option<String>,
    pub needs_tools: bool,
    pub needs_vision: bool,
    pub needs_streaming: bool,
    pub needs_embeddings: bool,
    pub needs_structured_output: bool,
    pub min_context: u64,
    pub prefer_local: bool,
    pub max_cost_per_mtok: Option<f64>,
}

#[derive(Clone)]
pub struct Route {
    pub provider: Arc<dyn ModelProvider>,
    pub model: String,
    pub info: ModelInfo,
    pub provider_name: String,
}

pub struct ModelRouter {
    registry: Arc<ProviderRegistry>,
    failures: tokio::sync::Mutex<HashMap<ProviderId, (u32, Instant)>>,
}

impl ModelRouter {
    pub fn new(registry: Arc<ProviderRegistry>) -> Self {
        Self {
            registry,
            failures: tokio::sync::Mutex::new(HashMap::new()),
        }
    }

    pub async fn route(&self, requirements: &RouteRequirements) -> Result<Route> {
        let entries = self.registry.all().await;
        if entries.is_empty() {
            return Err(VexelynError::Provider(
                "no AI provider is configured. Add a provider in Settings → Providers and store its API key in the Vault."
                    .to_owned(),
            ));
        }
        let failures = self.failures.lock().await;
        let mut candidates: Vec<Route> = Vec::new();
        for (record, provider) in entries {
            if let Some((count, at)) = failures.get(&record.id) {
                if *count >= 3 && at.elapsed() < Duration::from_secs(60) {
                    continue;
                }
            }
            if let Some(required) = &requirements.provider_id {
                if &record.id != required {
                    continue;
                }
            }
            let models = if record.models.is_empty() {
                record
                    .default_model
                    .clone()
                    .map(|model| {
                        vec![ModelInfo {
                            id: model.clone(),
                            name: model,
                            provider_id: record.id.clone(),
                            capabilities: record.capabilities.clone(),
                            input_cost_per_mtok: 0.0,
                            output_cost_per_mtok: 0.0,
                            local: record.kind.is_local(),
                            enabled: true,
                        }]
                    })
                    .unwrap_or_default()
            } else {
                record.models.clone()
            };
            for info in models {
                if let Some(model) = &requirements.model {
                    if &info.id != model {
                        continue;
                    }
                }
                if requirements.needs_tools && !info.capabilities.tool_calling {
                    continue;
                }
                if requirements.needs_vision && !info.capabilities.vision {
                    continue;
                }
                if requirements.needs_streaming && !info.capabilities.streaming {
                    continue;
                }
                if requirements.needs_embeddings && !info.capabilities.embeddings {
                    continue;
                }
                if requirements.needs_structured_output && !info.capabilities.structured_output {
                    continue;
                }
                if info.capabilities.max_context_tokens < requirements.min_context {
                    continue;
                }
                if let Some(max) = requirements.max_cost_per_mtok {
                    if info.input_cost_per_mtok > max {
                        continue;
                    }
                }
                candidates.push(Route {
                    provider: provider.clone(),
                    model: info.id.clone(),
                    info,
                    provider_name: record.name.clone(),
                });
            }
        }
        drop(failures);
        if candidates.is_empty() {
            return Err(VexelynError::Provider(
                "no provider/model matches the requested capabilities, context or budget"
                    .to_owned(),
            ));
        }
        candidates.sort_by(|a, b| {
            let score = |route: &Route| {
                let mut score = 0.0f64;
                if requirements.prefer_local && route.info.local {
                    score += 100.0;
                }
                if route.info.capabilities.tool_calling {
                    score += 10.0;
                }
                score - route.info.input_cost_per_mtok
            };
            score(b)
                .partial_cmp(&score(a))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(candidates.remove(0))
    }

    pub async fn note_failure(&self, id: &ProviderId) {
        let mut failures = self.failures.lock().await;
        let entry = failures.entry(id.clone()).or_insert((0, Instant::now()));
        entry.0 += 1;
        entry.1 = Instant::now();
    }

    pub async fn note_success(&self, id: &ProviderId) {
        self.failures.lock().await.remove(id);
    }

    pub async fn fallbacks(&self, requirements: &RouteRequirements) -> Result<Vec<Route>> {
        let entries = self.registry.all().await;
        let mut routes = Vec::new();
        for (record, provider) in entries {
            let models = if record.models.is_empty() {
                record.default_model.clone().into_iter().collect::<Vec<_>>()
            } else {
                record
                    .models
                    .iter()
                    .map(|model| model.id.clone())
                    .collect::<Vec<_>>()
            };
            for model in models {
                if requirements.model.as_ref() == Some(&model) {
                    continue;
                }
                if requirements.needs_tools && !record.capabilities.tool_calling {
                    continue;
                }
                if requirements.needs_vision && !record.capabilities.vision {
                    continue;
                }
                if requirements.needs_streaming && !record.capabilities.streaming {
                    continue;
                }
                if requirements.needs_embeddings && !record.capabilities.embeddings {
                    continue;
                }
                if requirements.needs_structured_output && !record.capabilities.structured_output {
                    continue;
                }
                if record.capabilities.max_context_tokens < requirements.min_context {
                    continue;
                }
                routes.push(Route {
                    provider: provider.clone(),
                    model,
                    info: ModelInfo {
                        id: String::new(),
                        name: String::new(),
                        provider_id: record.id.clone(),
                        capabilities: record.capabilities.clone(),
                        input_cost_per_mtok: 0.0,
                        output_cost_per_mtok: 0.0,
                        local: record.kind.is_local(),
                        enabled: true,
                    },
                    provider_name: record.name.clone(),
                });
            }
        }
        Ok(routes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vexelyn_domain::ids::WorkspaceId;

    fn record() -> ProviderRecord {
        let now = chrono::Utc::now();
        ProviderRecord {
            id: ProviderId::new(),
            workspace_id: WorkspaceId::new(),
            name: "Local".to_owned(),
            kind: ProviderKind::OpenAiCompatible,
            base_url: "http://127.0.0.1:11434/v1".to_owned(),
            api_key_ref: None,
            default_model: Some("llama3.2".to_owned()),
            models: Vec::new(),
            capabilities: ProviderCapabilities {
                tool_calling: true,
                max_context_tokens: 8192,
                ..Default::default()
            },
            status: vexelyn_domain::provider::ProviderStatus::Ready,
            enabled: true,
            last_checked_at: None,
            last_error: None,
            created_at: now,
            updated_at: now,
        }
    }

    #[tokio::test]
    async fn router_uses_default_model_when_catalog_is_empty() {
        let registry = Arc::new(ProviderRegistry::new());
        let record = record();
        registry
            .register(build_provider(&record, None).unwrap(), record.clone())
            .await;
        let router = ModelRouter::new(registry);
        let route = router
            .route(&RouteRequirements {
                needs_tools: true,
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(route.model, "llama3.2");
    }

    #[tokio::test]
    async fn router_reports_missing_provider_clearly() {
        let router = ModelRouter::new(Arc::new(ProviderRegistry::new()));
        let error = match router.route(&RouteRequirements::default()).await {
            Ok(_) => panic!("route should fail without providers"),
            Err(error) => error,
        };
        assert!(error.to_string().contains("no AI provider"));
    }
    #[test]
    fn provider_tool_names_are_encoded_and_decoded() {
        assert_eq!(provider_tool_name("fs.list"), "fs__list");
        assert_eq!(decode_provider_tool_name("fs__list"), "fs.list");
        assert_eq!(provider_tool_name("time.now"), "time__now");
        assert_eq!(decode_provider_tool_name("time__now"), "time.now");
        let tools = OpenAiCompatibleProvider::openai_tools(&[ToolDefinition {
            name: "fs.list".to_owned(),
            description: "list".to_owned(),
            parameters: serde_json::json!({"type": "object"}),
        }]);
        assert_eq!(tools[0]["function"]["name"], "fs__list");
    }
    #[test]
    fn openai_image_messages_use_multimodal_parts() {
        let mut message = ChatMessage::user("describe");
        message.images.push(vexelyn_domain::provider::ImagePart {
            media_type: "image/png".to_owned(),
            data_base64: "aGVsbG8=".to_owned(),
        });
        let payload = OpenAiCompatibleProvider::openai_messages(&[message]);
        assert!(payload[0]["content"].is_array());
        assert_eq!(payload[0]["content"][1]["type"], "image_url");
        assert!(
            payload[0]["content"][1]["image_url"]["url"]
                .as_str()
                .unwrap()
                .starts_with("data:image/png;base64,")
        );
    }
    #[test]
    fn agent_resolver_keeps_fixed_and_drops_model_for_automatic() {
        let mut agent = Agent::new(WorkspaceId::new(), "Resolver");
        agent.provider_id = Some(ProviderId::new().to_string());
        agent.model = Some("specific".to_owned());
        agent.model_mode = ModelSelectionMode::Fixed;
        let fixed = agent_route_requirements(&agent, false, false, 0);
        assert!(fixed.provider_id.is_some());
        assert_eq!(fixed.model.as_deref(), Some("specific"));
        agent.model_mode = ModelSelectionMode::Automatic;
        let automatic = agent_route_requirements(&agent, false, false, 0);
        assert!(automatic.provider_id.is_none());
        assert!(automatic.model.is_none());
        agent.required_capabilities = vec!["vision".to_owned(), "long_context".to_owned()];
        let constrained = agent_route_requirements(&agent, false, false, 0);
        assert!(constrained.needs_vision);
        assert_eq!(constrained.min_context, 32_768);
    }
    #[tokio::test]
    async fn router_rejects_models_missing_streaming_or_structured_output() {
        let registry = Arc::new(ProviderRegistry::new());
        let record = record();
        registry
            .register(build_provider(&record, None).unwrap(), record.clone())
            .await;
        let router = ModelRouter::new(registry);
        assert!(
            router
                .route(&RouteRequirements {
                    needs_streaming: true,
                    ..Default::default()
                })
                .await
                .is_ok()
        );
        let error = match router
            .route(&RouteRequirements {
                needs_structured_output: true,
                ..Default::default()
            })
            .await
        {
            Ok(_) => panic!("structured output should be rejected"),
            Err(error) => error,
        };
        assert!(error.to_string().contains("no provider/model"));
    }
    #[tokio::test]
    async fn fallbacks_preserve_capability_requirements() {
        let registry = Arc::new(ProviderRegistry::new());
        let first = record();
        registry
            .register(build_provider(&first, None).unwrap(), first.clone())
            .await;
        let mut second = record();
        second.name = "No streaming".to_owned();
        second.default_model = Some("no-stream".to_owned());
        second.capabilities.streaming = false;
        registry
            .register(build_provider(&second, None).unwrap(), second.clone())
            .await;
        let router = ModelRouter::new(registry);
        let routes = router
            .fallbacks(&RouteRequirements {
                needs_streaming: true,
                ..Default::default()
            })
            .await
            .unwrap();
        assert!(!routes.is_empty());
        assert!(routes.iter().all(|route| route.info.capabilities.streaming));
    }
}

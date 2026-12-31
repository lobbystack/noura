use std::{
    collections::{HashMap, hash_map::Entry},
    future::Future,
    path::{Path, PathBuf},
    pin::Pin,
    sync::{Arc, Mutex},
    time::Duration,
};

use futures::{Stream, StreamExt};
use genai::{
    Client, ModelIden, ServiceTarget,
    adapter::AdapterKind,
    chat::{
        ChatMessage, ChatOptions, ChatRequest, ChatStreamEvent, ContentPart, MessageContent,
        ReasoningEffort, StopReason, Tool, ToolCall, ToolResponse,
    },
    resolver::{AuthData, Endpoint, ServiceTargetResolver},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::{mpsc, watch};

use crate::{CoreError, ErrorCategory, Result};
use crate::{CredentialStore, ProfileKeys, SystemVault};

pub mod chatgpt;
#[cfg(any(test, feature = "test-hooks"))]
pub mod chatgpt_fake;
pub mod chatgpt_page;
mod chatgpt_stream;
pub mod failures;
mod genai_streamer;
mod key_check;
mod ollama_stream;
mod operations;
mod providers;
mod validation;

use operations::*;
use providers::*;
use validation::*;

pub use genai_streamer::GenAiStreamer;
pub use key_check::AiKeyCheck;
pub use providers::{
    AI_PROVIDER_KINDS, LM_STUDIO_DEFAULT_ENDPOINT, LM_STUDIO_KIND, RETIRED_MODELS,
    is_provider_kind, normalize_lm_studio_endpoint, replacement_model, validate_lm_studio_endpoint,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiProviderConfig {
    pub id: String,
    pub kind: String,
    pub display_name: String,
    pub model: String,
    pub endpoint: Option<String>,
    pub credential_ref: Option<String>,
    pub enabled: bool,
    /// How many tokens the model reads at most, when you set it. Chats
    /// summarize their earlier messages to stay within it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<u32>,
    /// The IDs of the models you chose to show. Noura chooses for every
    /// model you didn't choose for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shown_models: Vec<String>,
    /// The IDs of the models you chose to hide.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_models: Vec<String>,
    /// What's wrong with the key, when something is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_state: Option<AiKeyState>,
}

/// What keeps a provider's saved key from counting as connected.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AiKeyState {
    /// Noura couldn't check it when you saved it, and nothing has answered
    /// with it since.
    Unchecked,
    /// The provider refused it.
    Refused,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiModelRef {
    pub provider_id: String,
    pub model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AiContentPart {
    Text {
        text: String,
    },
    ToolCall {
        call_id: String,
        name: String,
        arguments: serde_json::Value,
    },
    ToolResult {
        call_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        content: String,
    },
    /// What the model reasoned before an answer that asked for tools, as
    /// its provider returned it, to send back unchanged with the tool
    /// results. Anthropic requires its thinking blocks within a tool-use
    /// turn, and Gemini 3 a call's thought signature. Only a provider of
    /// `kind` gets it; any other drops it.
    Thought {
        /// The provider kind that wrote it, such as `anthropic`.
        kind: String,
        /// The provider's signature over the reasoning.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        signature: Option<String>,
        /// The reasoning text, empty when the provider omits it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
        /// A whole block to send back as is, such as Anthropic's
        /// `redacted_thinking`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        block: Option<serde_json::Value>,
        /// The tool call the signature belongs to, for Gemini.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        call_id: Option<String>,
    },
    /// An image, in a user message, such as one a tool returned. Only a
    /// model that takes images gets one.
    Image {
        /// `image/png`, `image/jpeg`, `image/gif` or `image/webp`.
        media_type: String,
        /// The image's bytes in standard base64.
        data: String,
    },
}

/// The image types a request may carry.
pub const AI_IMAGE_TYPES: [&str; 4] = ["image/png", "image/jpeg", "image/gif", "image/webp"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiToolDefinition {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub input_schema: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiToolCall {
    pub call_id: String,
    pub name: String,
    pub arguments: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiTransportMessage {
    pub role: String,
    pub content: Vec<AiContentPart>,
}

/// How hard the model reasons before it answers, as the provider's
/// request names it. Each provider maps these to its own parameter: an
/// Anthropic model's `output_config.effort` and thinking, OpenAI's
/// `reasoning_effort` and Gemini's thinking budget or level. `Zero` turns
/// reasoning off, and `Minimal` asks for the least a model that can't turn
/// it off allows.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AiReasoning {
    Zero,
    Minimal,
    Low,
    Medium,
    High,
    XHigh,
    Max,
}

/// What the list of models says about a request's model, beyond how hard
/// it reasons.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct AiModelFacts {
    /// The model takes each level by its name. The request then writes the
    /// level as Anthropic's or Gemini's newest models take it, even for a
    /// model `genai` doesn't know by name.
    pub named_levels: bool,
    /// The most tokens the model writes in one answer, its thinking
    /// included. Anthropic's requests must give a limit.
    pub max_output: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiStreamInput {
    pub operation_id: String,
    /// The provider, and the model to ask: the provider's own, or another
    /// model of the same provider.
    pub model: AiModelRef,
    pub messages: Vec<AiTransportMessage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<AiToolDefinition>>,
    /// How hard the model reasons, or none for the provider's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<AiReasoning>,
    #[serde(default)]
    pub facts: AiModelFacts,
    /// The index of the message the provider's prompt cache may end
    /// after: the messages up to it stay the same from one request to the
    /// next. A provider that takes a cache mark, such as Anthropic, gets
    /// one there; the others cache a stable prefix by themselves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_after: Option<usize>,
    /// The conversation the request belongs to, by an ID of its own. No
    /// provider gets it: one that asks for a session ID gets another made
    /// from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiUsage {
    pub prompt_tokens: Option<i32>,
    pub completion_tokens: Option<i32>,
    pub total_tokens: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AiStopReason {
    Completed { raw: String },
    MaxTokens { raw: String },
    ToolCall { raw: String },
    ContentFilter { raw: String },
    StopSequence { raw: String },
    Other { raw: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiStreamSummary {
    pub model: AiModelRef,
    pub usage: Option<AiUsage>,
    pub stop_reason: Option<AiStopReason>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AiStreamEvent {
    Started {
        model: AiModelRef,
    },
    TextDelta {
        text: String,
    },
    /// More of the model's thinking, in words you can read, as it arrives.
    /// It is only to show: [`Self::Thoughts`] holds what goes back to the
    /// provider.
    ThoughtDelta {
        text: String,
    },
    /// The reasoning the answer's tool calls need sent back, as
    /// [`AiContentPart::Thought`] parts. It comes before the calls.
    Thoughts {
        parts: Vec<AiContentPart>,
    },
    ToolCall {
        call: AiToolCall,
    },
    Completed {
        summary: AiStreamSummary,
    },
    Cancelled,
    Error {
        error: CoreError,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiStreamFrame {
    pub operation_id: String,
    /// Serialized as a JSON number; a stream never approaches 2^53 frames.
    pub sequence: u64,
    pub event: AiStreamEvent,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiCancelOutcome {
    pub operation_id: String,
    pub cancelled: bool,
}

#[derive(Clone)]
pub struct ResolvedAiStreamRequest {
    /// The provider, with the model the request asks in its `model`.
    pub provider: AiProviderConfig,
    pub credential: Option<String>,
    pub messages: Vec<AiTransportMessage>,
    pub tools: Vec<AiToolDefinition>,
    pub reasoning: Option<AiReasoning>,
    pub facts: AiModelFacts,
    /// The message the prompt cache may end after, as
    /// [`AiStreamInput::cache_after`] says.
    pub cache_after: Option<usize>,
    /// As [`AiStreamInput::conversation`] says.
    pub conversation: Option<String>,
}

pub type AiProviderEventStream = Pin<Box<dyn Stream<Item = Result<AiProviderStreamEvent>> + Send>>;

#[derive(Debug, Clone)]
pub enum AiProviderStreamEvent {
    TextDelta(String),
    /// More of the model's readable thinking.
    ThoughtDelta(String),
    /// [`AiContentPart::Thought`] parts, just before `Completed`.
    Thoughts(Vec<AiContentPart>),
    Completed {
        usage: Option<AiUsage>,
        stop_reason: Option<AiStopReason>,
        tool_calls: Vec<AiToolCall>,
    },
}

pub trait AiStreamer: Send + Sync + 'static {
    fn stream(
        &self,
        request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>>;

    /// Whether `provider` accepts `key`, asked with its cheapest request.
    /// A client that has no way to ask doesn't know.
    fn check_key<'a>(
        &'a self,
        _provider: &'a AiProviderConfig,
        _key: &'a str,
    ) -> Pin<Box<dyn Future<Output = AiKeyCheck> + Send + 'a>> {
        Box::pin(async { AiKeyCheck::Unknown })
    }

    /// How many tokens the server of `provider` runs its model with, when
    /// the server says. It may load the model to find out.
    fn context_window<'a>(
        &'a self,
        _provider: &'a AiProviderConfig,
    ) -> Pin<Box<dyn Future<Output = Option<u32>> + Send + 'a>> {
        Box::pin(async { None })
    }

    /// The model IDs the server of `provider` lists, such as LM Studio's
    /// OpenAI-compatible `/v1/models` endpoint.
    fn list_models<'a>(
        &'a self,
        _provider: &'a AiProviderConfig,
        _key: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<String>>> + Send + 'a>> {
        Box::pin(async { Ok(Vec::new()) })
    }
}

pub struct AiStreamOperation {
    pub receiver: mpsc::Receiver<AiStreamFrame>,
}

pub struct AiFoundation {
    config_path: PathBuf,
    providers: Mutex<Vec<AiProviderConfig>>,
    credentials: Arc<dyn CredentialStore>,
    stream_gate: Mutex<()>,
    operations: Arc<AiOperationRegistry>,
    chatgpt: Mutex<Arc<PlanSessions>>,
}

impl AiFoundation {
    /// Open the provider settings at `config_path`, on this device, with
    /// keys in the operating system's credential store for the profile of
    /// the app data folder that holds it.
    pub fn open(config_path: impl AsRef<Path>) -> Result<Self> {
        let config_path = config_path.as_ref();
        let app_data = crate::profile::app_data_of_config(config_path, "ai/providers.json");
        let keys = ProfileKeys::open(app_data, Arc::new(SystemVault))?;
        let _ = keys.ensure_migrated();
        Self::open_with(config_path, keys.credentials())
    }

    /// [`AiFoundation::open`] with keys in `credentials`.
    pub fn open_with(
        config_path: impl AsRef<Path>,
        credentials: Arc<dyn CredentialStore>,
    ) -> Result<Self> {
        let config_path = config_path.as_ref().to_owned();
        let providers: Vec<AiProviderConfig> = if config_path.exists() {
            let bytes = std::fs::read(&config_path)
                .map_err(|error| CoreError::io(error, "ai_provider_load", config_path.to_str()))?;
            serde_json::from_slice(&bytes).map_err(|_| {
                CoreError::new(
                    "provider_config_invalid",
                    ErrorCategory::Parse,
                    "AI provider settings are invalid",
                    "ai_provider_load",
                )
            })?
        } else {
            Vec::new()
        };
        validate_provider_configs(&providers, "ai_provider_load")?;
        let mut providers = providers;
        let today = jiff::Zoned::now().date();
        if retire_models(&mut providers, today)
            && let Err(error) = write_json(&config_path, &providers)
        {
            // The move happens again at the next start; requests use the
            // replacement now.
            tracing::warn!(code = %error.code, "a retired model's replacement wasn't saved");
        }
        Ok(Self {
            config_path,
            providers: Mutex::new(providers),
            chatgpt: Mutex::new(Arc::new(PlanSessions {
                endpoints: chatgpt::ChatGptEndpoints::default(),
                credentials: credentials.clone(),
                locks: Mutex::new(HashMap::new()),
            })),
            credentials,
            stream_gate: Mutex::new(()),
            operations: Arc::new(AiOperationRegistry {
                operations: Mutex::new(HashMap::new()),
            }),
        })
    }

    /// Sign in with ChatGPT at `endpoints` in place of OpenAI's, as tests
    /// do with a server on this computer.
    pub fn with_chatgpt_endpoints(self, endpoints: chatgpt::ChatGptEndpoints) -> Self {
        self.set_chatgpt_endpoints(endpoints);
        self
    }

    /// [`Self::with_chatgpt_endpoints`] on settings already open.
    pub fn set_chatgpt_endpoints(&self, endpoints: chatgpt::ChatGptEndpoints) {
        let sessions = Arc::new(PlanSessions {
            endpoints,
            credentials: self.credentials.clone(),
            locks: Mutex::new(HashMap::new()),
        });
        *self
            .chatgpt
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = sessions;
    }

    fn plan(&self) -> Arc<PlanSessions> {
        self.chatgpt
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Where Sign in with ChatGPT goes.
    pub fn chatgpt_endpoints(&self) -> chatgpt::ChatGptEndpoints {
        self.plan().endpoints.clone()
    }

    fn registration_path(&self) -> PathBuf {
        self.config_path.with_file_name("chatgpt.json")
    }

    /// The client this device registered with ChatGPT, if one, and its
    /// host ID, which Noura chooses and keeps before the first sign-in.
    pub fn chatgpt_registration(&self) -> Result<chatgpt::ChatGptRegistration> {
        let path = self.registration_path();
        let saved = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<chatgpt::ChatGptRegistration>(&bytes).ok())
            .filter(|registration| !registration.ext_agent_host_id.is_empty());
        match saved {
            Some(registration) => Ok(registration),
            None => {
                let registration = chatgpt::ChatGptRegistration::new();
                write_json(&path, &registration)?;
                Ok(registration)
            }
        }
    }

    /// Keep `registration` for the next sign-in.
    pub fn save_chatgpt_registration(
        &self,
        registration: &chatgpt::ChatGptRegistration,
    ) -> Result<()> {
        write_json(&self.registration_path(), registration)
    }

    /// Keep a finished ChatGPT sign-in: its tokens go to the credential
    /// store as the ChatGPT provider's credential, and the settings keep
    /// the provider, which answers with `model`, and the account's email.
    /// A provider you had keeps its model. Returns its ID.
    pub fn save_chatgpt(
        &self,
        credential: &chatgpt::ChatGptCredential,
        model: &str,
    ) -> Result<String> {
        let id = chatgpt::CHATGPT_PROVIDER;
        let existing = self.configured_provider(id)?;
        let provider = AiProviderConfig {
            id: id.to_owned(),
            kind: chatgpt::CHATGPT_KIND.to_owned(),
            display_name: "ChatGPT".to_owned(),
            model: existing
                .as_ref()
                .map_or_else(|| model.to_owned(), |provider| provider.model.clone()),
            endpoint: None,
            credential_ref: existing
                .as_ref()
                .and_then(|provider| provider.credential_ref.clone()),
            enabled: true,
            context_window: existing
                .as_ref()
                .and_then(|provider| provider.context_window),
            shown_models: existing
                .as_ref()
                .map(|provider| provider.shown_models.clone())
                .unwrap_or_default(),
            hidden_models: existing
                .map(|provider| provider.hidden_models)
                .unwrap_or_default(),
            key_state: None,
        };
        self.save_provider(provider)?;
        self.set_credential(id, &credential.to_secret()?)?;
        let mut registration = self.chatgpt_registration()?;
        registration.client_id = Some(credential.client_id.clone());
        registration.email.clone_from(&credential.email);
        self.save_chatgpt_registration(&registration)?;
        Ok(id.to_owned())
    }

    /// A fresh access token for the ChatGPT provider, to list its models.
    pub async fn chatgpt_access_token(&self) -> Result<String> {
        let reference = self
            .provider(chatgpt::CHATGPT_PROVIDER, "chatgpt_token")?
            .credential_ref
            .ok_or_else(|| {
                failures::failure_error(failures::PROVIDER_SIGNED_OUT, "chatgpt_token")
            })?;
        self.plan().access_token(&reference, false).await
    }

    /// The models your ChatGPT plan offers, as `(slug, name)`.
    pub async fn chatgpt_models(&self, access_token: &str) -> Result<Vec<(String, String)>> {
        chatgpt::models(&self.plan().endpoints, access_token).await
    }

    /// Sign out of ChatGPT: end the renewable session at OpenAI, then
    /// forget the provider and its tokens. The registration stays for the
    /// next sign-in. Returns whether OpenAI confirmed the sign-out.
    pub async fn sign_out_chatgpt(&self) -> Result<bool> {
        let id = chatgpt::CHATGPT_PROVIDER;
        let credential = self
            .configured_provider(id)?
            .and_then(|provider| provider.credential_ref)
            .and_then(|reference| self.credentials.get(&reference).ok())
            .and_then(|secret| chatgpt::ChatGptCredential::from_secret(&secret).ok());
        let confirmed = match &credential {
            Some(credential) => chatgpt::revoke(&self.plan().endpoints, credential).await,
            None => true,
        };
        self.remove_provider(id)?;
        Ok(confirmed)
    }

    pub fn list_providers(&self) -> Result<Vec<AiProviderConfig>> {
        Ok(self
            .providers
            .lock()
            .map_err(|_| provider_lock_error("ai_provider_list"))?
            .clone())
    }

    /// Whether `reference` has a secret in the credential store. A missing
    /// item is `Ok(false)`; a locked or failing store is an error.
    pub fn has_credential(&self, reference: &str) -> Result<bool> {
        Ok(self.credentials.get_optional(reference)?.is_some())
    }

    pub fn save_provider(&self, mut provider: AiProviderConfig) -> Result<()> {
        validate_provider(&provider, "ai_provider_save")?;
        ensure_secure_endpoint(&provider, "ai_provider_save")?;
        if provider.kind == LM_STUDIO_KIND {
            provider.endpoint = Some(validate_lm_studio_endpoint(
                provider.endpoint.as_deref(),
                "ai_provider_save",
            )?);
        }
        // A stream must use either the provider configuration it started
        // with or the replacement, never a snapshot raced with an update.
        let _gate = self
            .stream_gate
            .lock()
            .map_err(|_| operation_lock_error("ai_provider_save"))?;
        let mut values = self
            .providers
            .lock()
            .map_err(|_| provider_lock_error("ai_provider_save"))?;
        let mut next = values.clone();
        next.retain(|value| value.id != provider.id);
        next.push(provider);
        write_json(&self.config_path, &next)?;
        *values = next;
        Ok(())
    }

    /// Keep `secret` as the key of the provider `provider_id`, in the
    /// credential store. The settings keep only a new reference to it, and
    /// the key it replaces leaves the store.
    pub fn set_credential(&self, provider_id: &str, secret: &str) -> Result<String> {
        if secret.is_empty() {
            return Err(CoreError::validation(
                "credential_empty",
                "A credential value is required",
                "ai_credential_set",
            ));
        }
        let mut values = self
            .providers
            .lock()
            .map_err(|_| credential_error("ai_credential_set"))?;
        let position = values
            .iter()
            .position(|value| value.id == provider_id)
            .ok_or_else(|| {
                CoreError::validation(
                    "provider_not_found",
                    "The AI provider does not exist",
                    "ai_credential_set",
                )
            })?;
        let previous = values[position].credential_ref.clone();
        let reference = format!("credential_{}", uuid::Uuid::new_v4());
        self.credentials.set(&reference, secret)?;
        let mut next = values.clone();
        next[position].credential_ref = Some(reference.clone());
        next[position].key_state = None;
        if let Err(error) = write_json(&self.config_path, &next) {
            let _ = self.credentials.delete(&reference);
            return Err(error);
        }
        *values = next;
        if let Some(previous) = previous {
            let _ = self.credentials.delete(&previous);
        }
        Ok(reference)
    }

    /// Mark the key of the provider `provider_id`, unless `reference` names
    /// another key than its own. Returns whether the mark changed.
    pub fn set_key_state(
        &self,
        provider_id: &str,
        reference: Option<&str>,
        state: Option<AiKeyState>,
    ) -> Result<bool> {
        let mut values = self
            .providers
            .lock()
            .map_err(|_| provider_lock_error("ai_key_state_set"))?;
        let mut next = values.clone();
        let Some(provider) = next.iter_mut().find(|value| value.id == provider_id) else {
            return Ok(false);
        };
        let other = reference.is_some() && provider.credential_ref.as_deref() != reference;
        if other || provider.credential_ref.is_none() || provider.key_state == state {
            return Ok(false);
        }
        provider.key_state = state;
        write_json(&self.config_path, &next)?;
        *values = next;
        Ok(true)
    }

    /// The provider `provider_id` with its key, when it has one.
    pub fn provider_and_key(
        &self,
        provider_id: &str,
    ) -> Result<Option<(AiProviderConfig, String)>> {
        let Some(provider) = self.configured_provider(provider_id)? else {
            return Ok(None);
        };
        let Some(reference) = &provider.credential_ref else {
            return Ok(None);
        };
        let key = self.credentials.get_optional(reference)?;
        Ok(key.map(|key| (provider, key)))
    }

    /// Forget the key of the provider `provider_id`: its reference leaves
    /// the settings and the key leaves the credential store.
    pub fn clear_credential(&self, provider_id: &str) -> Result<()> {
        let mut values = self
            .providers
            .lock()
            .map_err(|_| credential_error("ai_credential_delete"))?;
        let Some(position) = values.iter().position(|value| value.id == provider_id) else {
            return Err(CoreError::validation(
                "provider_not_found",
                "The AI provider does not exist",
                "ai_credential_delete",
            ));
        };
        let Some(reference) = values[position].credential_ref.clone() else {
            return Ok(());
        };
        let mut next = values.clone();
        next[position].credential_ref = None;
        write_json(&self.config_path, &next)?;
        *values = next;
        self.credentials.delete(&reference)
    }

    pub fn delete_credential(&self, reference: &str) -> Result<()> {
        self.credentials.delete(reference)
    }

    /// Remove the provider `provider_id` from the settings, with its key.
    /// Its running requests stop.
    pub fn remove_provider(&self, provider_id: &str) -> Result<()> {
        let _gate = self
            .stream_gate
            .lock()
            .map_err(|_| operation_lock_error("ai_provider_remove"))?;
        let mut values = self
            .providers
            .lock()
            .map_err(|_| provider_lock_error("ai_provider_remove"))?;
        let Some(removed) = values.iter().find(|value| value.id == provider_id).cloned() else {
            return Ok(());
        };
        let next: Vec<AiProviderConfig> = values
            .iter()
            .filter(|value| value.id != provider_id)
            .cloned()
            .collect();
        write_json(&self.config_path, &next)?;
        *values = next;
        // The key leaves the store before the list lets anyone read that
        // the provider is gone, as `set_credential` keeps the key it
        // replaces under the same lock. Settings that read the provider
        // as gone, such as a finished ChatGPT sign-out, find no key left.
        if let Some(reference) = removed.credential_ref {
            let _ = self.credentials.delete(&reference);
        }
        drop(values);
        self.operations.cancel_provider(provider_id)?;
        Ok(())
    }

    /// Ask the provider `input` names and stream its answer. Choosing the
    /// provider is your say-so: nothing asks before the request goes out.
    pub fn start_stream(&self, input: AiStreamInput) -> Result<AiStreamOperation> {
        self.start_stream_with(input, Arc::new(GenAiStreamer))
    }

    pub fn start_stream_with<S: AiStreamer + ?Sized>(
        &self,
        input: AiStreamInput,
        streamer: Arc<S>,
    ) -> Result<AiStreamOperation> {
        validate_operation_id(&input.operation_id, "ai_stream")?;
        validate_transport_messages(&input.messages, "ai_stream")?;
        validate_tools(input.tools.as_deref().unwrap_or_default(), "ai_stream")?;
        // Keep provider lookup and operation registration in the same
        // critical section as provider updates and removals, so a removed
        // provider can't race a request.
        let _gate = self
            .stream_gate
            .lock()
            .map_err(|_| operation_lock_error("ai_stream"))?;
        let mut provider = self.provider(&input.model.provider_id, "ai_stream")?;
        ensure_secure_endpoint(&provider, "ai_stream")?;
        // A request may ask another model of the provider, as an Orb that
        // names one does; the provider's key and address stay its own.
        if provider.model != input.model.model {
            validate_model(&input.model.model, "ai_stream")?;
            provider.model.clone_from(&input.model.model);
        }
        // A ChatGPT plan's access token comes fresh from its sign-in as
        // the request starts; any other provider's key is read now.
        let plan = provider.kind == chatgpt::CHATGPT_KIND;
        let credential = if plan {
            None
        } else {
            provider
                .credential_ref
                .as_ref()
                .map(|reference| self.credentials.get(reference))
                .transpose()?
        };
        let reference = provider.credential_ref.clone();
        let sessions = self.plan();
        if plan {
            provider.endpoint = Some(sessions.endpoints.api.clone());
        }
        let operation = self
            .operations
            .start(input.operation_id.clone(), provider.id.clone())?;
        let (sender, receiver) = mpsc::channel(STREAM_BUFFER_CAPACITY);
        let model = input.model;
        let cache_after = input
            .cache_after
            .filter(|index| *index < input.messages.len());
        let request = ResolvedAiStreamRequest {
            provider,
            credential,
            messages: input.messages,
            tools: input.tools.unwrap_or_default(),
            reasoning: input.reasoning,
            facts: input.facts,
            cache_after,
            conversation: input.conversation,
        };
        if plan {
            let streamer = Arc::new(PlanStreamer {
                inner: streamer,
                sessions,
                reference,
            });
            tokio::spawn(run_stream(operation, sender, model, request, streamer));
        } else {
            tokio::spawn(run_stream(operation, sender, model, request, streamer));
        }
        Ok(AiStreamOperation { receiver })
    }

    /// The web search the provider `provider_id` answers itself, with the
    /// model `model` or the provider's own, and its key or a fresh access
    /// token for your ChatGPT plan. `None` when the provider doesn't
    /// search, has no key, or isn't there: the keyless services search
    /// then.
    pub async fn native_search(
        &self,
        provider_id: &str,
        model: Option<&str>,
    ) -> Option<crate::NativeSearch> {
        let provider = self.provider(provider_id, "web_search").ok()?;
        let api =
            crate::NativeSearchApi::for_provider(&provider.kind, provider.endpoint.as_deref())?;
        let reference = provider.credential_ref.as_deref()?;
        let (credential, base) = if api == crate::NativeSearchApi::ChatGpt {
            let sessions = self.plan();
            let token = sessions.access_token(reference, false).await.ok()?;
            (token, Some(sessions.endpoints.api.clone()))
        } else {
            (self.credentials.get(reference).ok()?, None)
        };
        Some(crate::NativeSearch {
            api,
            model: model.unwrap_or(&provider.model).to_owned(),
            credential: zeroize::Zeroizing::new(credential),
            base,
            only: false,
        })
    }

    pub fn cancel_stream(&self, operation_id: &str) -> Result<AiCancelOutcome> {
        validate_operation_id(operation_id, "ai_stream_cancel")?;
        Ok(AiCancelOutcome {
            operation_id: operation_id.into(),
            cancelled: self.operations.cancel(operation_id)?,
        })
    }

    fn provider(&self, provider_id: &str, operation: &str) -> Result<AiProviderConfig> {
        self.configured_provider(provider_id)?
            .filter(|value| value.enabled)
            .ok_or_else(|| {
                CoreError::validation(
                    "provider_not_found",
                    "The enabled AI provider does not exist",
                    operation,
                )
            })
    }

    fn configured_provider(&self, provider_id: &str) -> Result<Option<AiProviderConfig>> {
        Ok(self
            .list_providers()?
            .into_iter()
            .find(|value| value.id == provider_id))
    }
}

/// The ChatGPT sign-ins' tokens: where to refresh them, and one lock per
/// credential so two requests never race a rotating refresh token.
struct PlanSessions {
    endpoints: chatgpt::ChatGptEndpoints,
    credentials: Arc<dyn CredentialStore>,
    locks: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
}

impl PlanSessions {
    /// The access token under `reference`, refreshed first when it expires
    /// soon or when `force` says the provider refused it.
    async fn access_token(&self, reference: &str, force: bool) -> Result<String> {
        let lock = self
            .locks
            .lock()
            .map_err(|_| credential_error("chatgpt_token"))?
            .entry(reference.to_owned())
            .or_default()
            .clone();
        let _held = lock.lock().await;
        let credential =
            chatgpt::ChatGptCredential::from_secret(&self.credentials.get(reference)?)?;
        if !force && !credential.expires_soon(chatgpt::now()) {
            return Ok(credential.access_token);
        }
        let next = chatgpt::refresh(&self.endpoints, &credential).await?;
        // The access token, its expiry, the scopes and the rotated refresh
        // token replace the old ones together.
        self.credentials.set(reference, &next.to_secret()?)?;
        Ok(next.access_token)
    }
}

/// Requests to a ChatGPT plan: a fresh access token goes in as the
/// credential, and a refused one is refreshed and tried once more.
struct PlanStreamer<S: ?Sized> {
    inner: Arc<S>,
    sessions: Arc<PlanSessions>,
    reference: Option<String>,
}

impl<S: AiStreamer + ?Sized> AiStreamer for PlanStreamer<S> {
    fn stream(
        &self,
        mut request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
        Box::pin(async move {
            let signed_out = || failures::failure_error(failures::PROVIDER_SIGNED_OUT, "ai_stream");
            let reference = self.reference.as_deref().ok_or_else(signed_out)?;
            request.credential = Some(self.sessions.access_token(reference, false).await?);
            let mut again = request.clone();
            match self.inner.stream(request).await {
                Err(error) if error.code == failures::PROVIDER_AUTH_FAILED => {
                    again.credential = Some(self.sessions.access_token(reference, true).await?);
                    match self.inner.stream(again).await {
                        Err(error) if error.code == failures::PROVIDER_AUTH_FAILED => {
                            Err(signed_out())
                        }
                        other => other,
                    }
                }
                other => other,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    struct MockStreamer;
    impl AiStreamer for MockStreamer {
        fn stream(
            &self,
            request: ResolvedAiStreamRequest,
        ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
            Box::pin(async move {
                assert!(request.credential.is_none());
                let stream: AiProviderEventStream = Box::pin(futures::stream::iter(vec![
                    Ok(AiProviderStreamEvent::TextDelta("mock ".into())),
                    Ok(AiProviderStreamEvent::TextDelta("stream".into())),
                    Ok(AiProviderStreamEvent::Completed {
                        usage: Some(AiUsage {
                            prompt_tokens: Some(3),
                            completion_tokens: Some(2),
                            total_tokens: Some(5),
                        }),
                        stop_reason: Some(AiStopReason::Completed { raw: "stop".into() }),
                        tool_calls: vec![AiToolCall {
                            call_id: "call_1".into(),
                            name: "read_workspace".into(),
                            arguments: serde_json::json!({"path": "notes/plan.md"}),
                        }],
                    }),
                ]));
                Ok(stream)
            })
        }
    }

    struct PendingMockStreamer;
    impl AiStreamer for PendingMockStreamer {
        fn stream(
            &self,
            request: ResolvedAiStreamRequest,
        ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
            Box::pin(async move {
                assert!(request.credential.is_none());
                let stream: AiProviderEventStream = Box::pin(futures::stream::pending());
                Ok(stream)
            })
        }
    }

    struct ClosedMockStreamer;
    impl AiStreamer for ClosedMockStreamer {
        fn stream(
            &self,
            _request: ResolvedAiStreamRequest,
        ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
            Box::pin(async {
                let stream: AiProviderEventStream = Box::pin(futures::stream::empty());
                Ok(stream)
            })
        }
    }

    fn enabled_provider() -> AiProviderConfig {
        AiProviderConfig {
            id: "test".into(),
            kind: "openai".into(),
            display_name: "Test".into(),
            model: "test-model".into(),
            endpoint: Some("https://example.test/v1/".into()),
            credential_ref: None,
            enabled: true,
            context_window: None,
            shown_models: Vec::new(),
            hidden_models: Vec::new(),
            key_state: None,
        }
    }

    /// Keys in memory, and for each key that leaves, whether the provider
    /// list was free to read at that moment.
    #[derive(Default)]
    struct WatchedCredentials {
        inner: crate::MemoryCredentials,
        foundation: std::sync::OnceLock<std::sync::Weak<AiFoundation>>,
        list_free_on_delete: Mutex<Vec<bool>>,
    }

    impl CredentialStore for WatchedCredentials {
        fn set(&self, reference: &str, secret: &str) -> Result<()> {
            self.inner.set(reference, secret)
        }

        fn get(&self, reference: &str) -> Result<String> {
            self.inner.get(reference)
        }

        fn get_optional(&self, reference: &str) -> Result<Option<String>> {
            self.inner.get_optional(reference)
        }

        fn delete(&self, reference: &str) -> Result<()> {
            if let Some(foundation) = self.foundation.get().and_then(std::sync::Weak::upgrade) {
                let free = foundation.providers.try_lock().is_ok();
                self.list_free_on_delete.lock().unwrap().push(free);
            }
            self.inner.delete(reference)
        }
    }

    /// Each provider that searches itself searches with its key, or your
    /// plan's access token, and its model; any other provider, one at an
    /// address you set and one without a key leave the search to the
    /// keyless services.
    #[tokio::test]
    async fn a_provider_that_searches_itself_searches_with_its_own_key_and_model() {
        let folder = tempdir().unwrap();
        let credentials = Arc::new(crate::MemoryCredentials::new());
        let foundation =
            AiFoundation::open_with(folder.path().join("ai.json"), credentials.clone()).unwrap();
        let hosted = |id: &str, kind: &str, endpoint: Option<&str>| AiProviderConfig {
            id: id.into(),
            kind: kind.into(),
            display_name: id.into(),
            model: format!("{id}-model"),
            endpoint: endpoint.map(str::to_owned),
            credential_ref: None,
            enabled: true,
            context_window: None,
            shown_models: Vec::new(),
            hidden_models: Vec::new(),
            key_state: None,
        };
        for (id, kind, endpoint, key) in [
            ("openai", "openai", None, Some("sk-openai")),
            ("anthropic", "anthropic", None, Some("sk-ant")),
            ("deepseek", "deepseek", None, Some("sk-deepseek")),
            ("xai", "xai", None, Some("xai-key")),
            ("openrouter", "open_router", None, Some("sk-or")),
            ("gemini", "gemini", None, Some("gemini-key")),
            ("ollama", "ollama", None, None),
            (
                "lmstudio",
                "openai",
                Some("http://localhost:1234/v1"),
                Some("lm"),
            ),
            ("keyless", "anthropic", None, None),
        ] {
            foundation
                .save_provider(hosted(id, kind, endpoint))
                .unwrap();
            if let Some(key) = key {
                foundation.set_credential(id, key).unwrap();
            }
        }
        let credential = chatgpt::ChatGptCredential {
            email: None,
            issuer: "https://auth.openai.com".into(),
            subject: "user-1".into(),
            client_id: "oaiapp_1".into(),
            ext_agent_host_id: "host-1".into(),
            id_token: "id-token".into(),
            access_token: "plan-access-token".into(),
            refresh_token: "plan-refresh-token".into(),
            token_type: "Bearer".into(),
            expires_at: chatgpt::now() + 3600,
            scopes: Vec::new(),
            saved_at: chatgpt::now(),
        };
        foundation.save_chatgpt(&credential, "gpt-6.2-sol").unwrap();

        let searched = |found: Option<crate::NativeSearch>| {
            found.map(|search| {
                (
                    search.api,
                    search.model.clone(),
                    search.credential.to_string(),
                    search.base.clone(),
                )
            })
        };
        use crate::NativeSearchApi as Api;
        for (id, expected) in [
            (
                "openai",
                Some((Api::OpenAi, "openai-model", "sk-openai", None)),
            ),
            (
                "anthropic",
                Some((Api::Anthropic, "anthropic-model", "sk-ant", None)),
            ),
            (
                "deepseek",
                Some((Api::DeepSeek, "deepseek-model", "sk-deepseek", None)),
            ),
            ("xai", Some((Api::Xai, "xai-model", "xai-key", None))),
            (
                "openrouter",
                Some((Api::OpenRouter, "openrouter-model", "sk-or", None)),
            ),
            (
                "chatgpt",
                Some((
                    Api::ChatGpt,
                    "gpt-6.2-sol",
                    "plan-access-token",
                    Some(chatgpt::RESOURCE),
                )),
            ),
            ("gemini", None),
            ("ollama", None),
            ("lmstudio", None),
            ("keyless", None),
            ("missing", None),
        ] {
            let expected = expected.map(|(api, model, key, base)| {
                (
                    api,
                    model.to_owned(),
                    key.to_owned(),
                    base.map(str::to_owned),
                )
            });
            assert_eq!(
                searched(foundation.native_search(id, None).await),
                expected,
                "{id}"
            );
        }
        // An Orb that names another model of the provider searches with it.
        assert_eq!(
            foundation
                .native_search("anthropic", Some("claude-haiku-5-5"))
                .await
                .unwrap()
                .model,
            "claude-haiku-5-5"
        );
    }

    /// Whoever reads the provider list as without a provider finds its key
    /// gone too: a ChatGPT sign-out reads as finished only once the tokens
    /// left the credential store.
    #[test]
    fn a_removed_provider_s_key_leaves_before_the_list_shows_the_provider_gone() {
        let folder = tempdir().unwrap();
        let credentials = Arc::new(WatchedCredentials::default());
        let foundation = Arc::new(
            AiFoundation::open_with(folder.path().join("ai.json"), credentials.clone()).unwrap(),
        );
        let _ = credentials.foundation.set(Arc::downgrade(&foundation));
        foundation.save_provider(enabled_provider()).unwrap();
        foundation.set_credential("test", "sk-test").unwrap();

        foundation.remove_provider("test").unwrap();

        assert_eq!(*credentials.list_free_on_delete.lock().unwrap(), [false]);
        assert!(credentials.inner.secrets().is_empty());
        assert!(foundation.list_providers().unwrap().is_empty());
    }

    #[test]
    fn every_offered_provider_kind_is_one_genai_connects_to() {
        for (kind, name) in AI_PROVIDER_KINDS {
            assert!(is_provider_kind(kind), "{kind}");
            assert!(!name.is_empty());
        }
    }

    #[test]
    fn keys_go_to_the_credential_store_and_settings_keep_a_reference() {
        let root = tempdir().unwrap();
        let credentials = Arc::new(crate::MemoryCredentials::new());
        let ai = AiFoundation::open_with(root.path().join("providers.json"), credentials.clone())
            .unwrap();
        ai.save_provider(enabled_provider()).unwrap();
        let first = ai.set_credential("test", "sk-first-secret").unwrap();
        let second = ai.set_credential("test", "sk-second-secret").unwrap();
        assert_ne!(first, second);
        assert_eq!(credentials.secrets(), vec!["sk-second-secret".to_owned()]);
        let settings = std::fs::read_to_string(root.path().join("providers.json")).unwrap();
        assert!(settings.contains(&second));
        assert!(!settings.contains("secret"));

        ai.clear_credential("test").unwrap();
        assert!(credentials.secrets().is_empty());
        assert_eq!(ai.list_providers().unwrap()[0].credential_ref, None);

        ai.set_credential("test", "sk-third-secret").unwrap();
        ai.remove_provider("test").unwrap();
        assert!(credentials.secrets().is_empty());
        assert!(ai.list_providers().unwrap().is_empty());
    }

    #[test]
    fn plain_http_endpoints_are_limited_to_this_computer() {
        for (endpoint, allowed) in [
            ("https://api.example.com/v1/", true),
            ("http://localhost:11434/v1/", true),
            ("http://LOCALHOST:1234/", true),
            ("http://127.0.0.1:1234/", true),
            ("http://127.8.0.1/", true),
            ("http://[::1]:8080/", true),
            ("http://api.example.com/v1/", false),
            ("http://192.168.1.20:11434/", false),
            ("http://localhost.example.com/", false),
            ("ftp://localhost/", false),
            ("file:///tmp/model", false),
        ] {
            let mut provider = enabled_provider();
            provider.endpoint = Some(endpoint.into());
            assert_eq!(
                validate_provider(&provider, "ai_provider_save")
                    .and_then(|()| ensure_secure_endpoint(&provider, "ai_provider_save"))
                    .is_ok(),
                allowed,
                "{endpoint}"
            );
        }
    }

    fn stream_input() -> AiStreamInput {
        AiStreamInput {
            operation_id: uuid::Uuid::new_v4().to_string(),
            model: AiModelRef {
                provider_id: "test".into(),
                model: "test-model".into(),
            },
            messages: vec![AiTransportMessage {
                role: "user".into(),
                content: vec![AiContentPart::Text {
                    text: "Hello".into(),
                }],
            }],
            tools: Some(vec![AiToolDefinition {
                name: "read_workspace".into(),
                description: Some("Read a workspace file".into()),
                input_schema: serde_json::json!({"type": "object", "properties": {"path": {"type": "string"}}}),
            }]),
            reasoning: None,
            facts: AiModelFacts::default(),
            cache_after: None,
            conversation: None,
        }
    }

    #[tokio::test]
    async fn duplicate_operation_ids_preserve_cancellation_and_cleanup_allows_reuse() {
        let registry = Arc::new(AiOperationRegistry {
            operations: Mutex::new(HashMap::new()),
        });
        let provider = "test".to_owned();
        let mut original = registry
            .start("operation".into(), provider.clone())
            .unwrap();

        let Err(error) = registry.start("operation".into(), provider.clone()) else {
            panic!("a duplicate operation should be rejected");
        };
        assert_eq!(error.code, "ai_operation_in_progress");

        assert!(registry.cancel("operation").unwrap());
        assert!(original.cancellation.changed().await.is_ok());

        drop(original);
        let replacement = registry.start("operation".into(), provider).unwrap();
        drop(replacement);
    }

    #[tokio::test]
    async fn stream_frames_are_ordered_and_include_a_terminal_summary() {
        let root = tempdir().unwrap();
        let ai = AiFoundation::open(root.path().join("providers.json")).unwrap();
        ai.save_provider(enabled_provider()).unwrap();
        let mut operation = ai
            .start_stream_with(stream_input(), Arc::new(MockStreamer))
            .unwrap();
        let mut frames = Vec::new();
        while let Some(frame) = operation.receiver.recv().await {
            let terminal = matches!(frame.event, AiStreamEvent::Completed { .. });
            frames.push(frame);
            if terminal {
                break;
            }
        }
        assert_eq!(
            frames
                .iter()
                .map(|frame| frame.sequence)
                .collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 5]
        );
        assert!(matches!(frames[3].event, AiStreamEvent::ToolCall { .. }));
        assert!(matches!(
            frames.last().unwrap().event,
            AiStreamEvent::Completed { .. }
        ));
    }

    #[tokio::test]
    async fn cancellation_stops_an_active_stream() {
        let root = tempdir().unwrap();
        let ai = AiFoundation::open(root.path().join("providers.json")).unwrap();
        ai.save_provider(enabled_provider()).unwrap();
        let input = stream_input();
        let operation_id = input.operation_id.clone();
        let mut operation = ai
            .start_stream_with(input, Arc::new(PendingMockStreamer))
            .unwrap();
        let first = operation.receiver.recv().await.unwrap();
        assert!(matches!(first.event, AiStreamEvent::Started { .. }));
        assert!(ai.cancel_stream(&operation_id).unwrap().cancelled);
        let cancelled = loop {
            let frame = operation.receiver.recv().await.unwrap();
            if matches!(frame.event, AiStreamEvent::Cancelled) {
                break true;
            }
        };
        assert!(cancelled);
    }

    #[tokio::test]
    async fn a_provider_stream_must_emit_an_explicit_terminal_event() {
        let root = tempdir().unwrap();
        let ai = AiFoundation::open(root.path().join("providers.json")).unwrap();
        ai.save_provider(enabled_provider()).unwrap();

        let mut operation = ai
            .start_stream_with(stream_input(), Arc::new(ClosedMockStreamer))
            .unwrap();
        assert!(matches!(
            operation.receiver.recv().await.unwrap().event,
            AiStreamEvent::Started { .. }
        ));
        let frame = operation.receiver.recv().await.unwrap();
        let AiStreamEvent::Error { error } = frame.event else {
            panic!("a closed provider stream must fail rather than complete");
        };
        assert_eq!(error.code, "provider_stream_incomplete");
        assert!(error.retryable);
    }

    #[test]
    fn opening_the_settings_moves_a_retired_model_to_its_replacement_on_disk() {
        let root = tempdir().unwrap();
        let path = root.path().join("providers.json");
        let saved = vec![AiProviderConfig {
            id: "deepseek".into(),
            kind: "deepseek".into(),
            display_name: "DeepSeek".into(),
            model: "deepseek-chat".into(),
            endpoint: None,
            credential_ref: None,
            enabled: true,
            context_window: None,
            shown_models: Vec::new(),
            hidden_models: Vec::new(),
            key_state: None,
        }];
        std::fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();
        let ai = AiFoundation::open(&path).unwrap();
        assert_eq!(ai.list_providers().unwrap()[0].model, "deepseek-flash");
        let on_disk: Vec<AiProviderConfig> =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(on_disk[0].model, "deepseek-flash");
    }

    #[test]
    fn unknown_provider_kind_is_rejected_instead_of_falling_back() {
        let root = tempdir().unwrap();
        let ai = AiFoundation::open(root.path().join("providers.json")).unwrap();
        let mut provider = enabled_provider();
        provider.kind = "not-a-provider".into();
        let error = ai.save_provider(provider).unwrap_err();
        assert_eq!(error.code, "provider_kind_invalid");
        assert!(ai.list_providers().unwrap().is_empty());
    }

    #[test]
    fn provider_settings_reopen_durably_and_reject_duplicate_ids() {
        let root = tempdir().unwrap();
        let providers_path = root.path().join("providers.json");
        let ai = AiFoundation::open(&providers_path).unwrap();
        ai.save_provider(enabled_provider()).unwrap();
        drop(ai);

        let reopened = AiFoundation::open(&providers_path).unwrap();
        assert_eq!(reopened.list_providers().unwrap(), vec![enabled_provider()]);
        drop(reopened);

        let duplicate = vec![enabled_provider(), enabled_provider()];
        std::fs::write(&providers_path, serde_json::to_vec(&duplicate).unwrap()).unwrap();
        let Err(error) = AiFoundation::open(&providers_path) else {
            panic!("duplicate provider IDs must be rejected");
        };
        assert_eq!(error.code, "provider_config_invalid");
    }

    /// The models you chose to show or hide reopen as you left them, and
    /// settings saved before you could choose still load.
    #[test]
    fn model_choices_reopen_and_older_settings_load_without_them() {
        let root = tempdir().unwrap();
        let providers_path = root.path().join("providers.json");
        let ai = AiFoundation::open(&providers_path).unwrap();
        let provider = AiProviderConfig {
            shown_models: vec!["old-model".into()],
            hidden_models: vec!["slow-model".into(), "other-model".into()],
            ..enabled_provider()
        };
        ai.save_provider(provider.clone()).unwrap();
        drop(ai);
        let saved = std::fs::read_to_string(&providers_path).unwrap();
        assert!(saved.contains("\"shownModels\""), "{saved}");
        assert!(saved.contains("\"hiddenModels\""), "{saved}");
        let reopened = AiFoundation::open(&providers_path).unwrap();
        assert_eq!(reopened.list_providers().unwrap(), vec![provider]);
        drop(reopened);

        // Empty lists leave the fields out.
        let ai = AiFoundation::open(&providers_path).unwrap();
        ai.save_provider(enabled_provider()).unwrap();
        drop(ai);
        let saved = std::fs::read_to_string(&providers_path).unwrap();
        assert!(!saved.contains("Models"), "{saved}");

        std::fs::write(
            &providers_path,
            br#"[{"id":"old","kind":"openai","displayName":"Old","model":"m","enabled":true}]"#,
        )
        .unwrap();
        let reopened = AiFoundation::open(&providers_path).unwrap();
        let old = &reopened.list_providers().unwrap()[0];
        assert!(old.shown_models.is_empty() && old.hidden_models.is_empty());
    }

    #[test]
    fn model_choices_must_be_model_ids() {
        let root = tempdir().unwrap();
        let providers_path = root.path().join("providers.json");
        let ai = AiFoundation::open(&providers_path).unwrap();
        let bad_lists = || {
            [
                vec![String::new()],
                vec!["  ".into()],
                vec!["a\nb".into()],
                vec!["m".repeat(257)],
                vec!["m".into(); MAX_MODEL_CHOICES + 1],
            ]
        };
        for bad in bad_lists() {
            let shown = ai.save_provider(AiProviderConfig {
                shown_models: bad,
                ..enabled_provider()
            });
            assert_eq!(shown.unwrap_err().code, "model_invalid");
        }
        for bad in bad_lists() {
            let hidden = ai.save_provider(AiProviderConfig {
                hidden_models: bad,
                ..enabled_provider()
            });
            assert_eq!(hidden.unwrap_err().code, "model_invalid");
        }
        assert!(ai.list_providers().unwrap().is_empty());

        // A file holding a bad one is refused on load.
        for field in ["shownModels", "hiddenModels"] {
            std::fs::write(
                &providers_path,
                format!(
                    r#"[{{"id":"old","kind":"openai","displayName":"Old","model":"m","enabled":true,"{field}":["a\u0000b"]}}]"#
                ),
            )
            .unwrap();
            assert!(AiFoundation::open(&providers_path).is_err(), "{field}");
        }
    }

    #[test]
    fn stream_rejects_invalid_tool_definitions_and_history_roles() {
        let root = tempdir().unwrap();
        let ai = AiFoundation::open(root.path().join("providers.json")).unwrap();
        ai.save_provider(enabled_provider()).unwrap();

        let mut invalid_tool = stream_input();
        invalid_tool.tools.as_mut().unwrap()[0].input_schema = serde_json::json!("not a schema");
        let Err(error) = ai.start_stream_with(invalid_tool, Arc::new(MockStreamer)) else {
            panic!("a non-schema tool definition must be rejected");
        };
        assert_eq!(error.code, "tool_definition_invalid");

        let mut boolean_schema = stream_input();
        boolean_schema.tools.as_mut().unwrap()[0].input_schema = serde_json::json!(true);
        assert!(validate_tools(boolean_schema.tools.as_deref().unwrap(), "ai_test").is_ok());
        boolean_schema.tools.as_mut().unwrap()[0].input_schema = serde_json::json!(false);
        assert!(validate_tools(boolean_schema.tools.as_deref().unwrap(), "ai_test").is_ok());

        let mut invalid_history = stream_input();
        invalid_history.messages[0].role = "tool".into();
        let Err(error) = ai.start_stream_with(invalid_history, Arc::new(MockStreamer)) else {
            panic!("tool history must contain tool results");
        };
        assert_eq!(error.code, "message_content_invalid");
    }

    #[tokio::test]
    async fn a_stream_goes_out_without_asking_and_removing_its_provider_stops_it() {
        let root = tempdir().unwrap();
        let ai = AiFoundation::open(root.path().join("providers.json")).unwrap();
        ai.save_provider(enabled_provider()).unwrap();
        let input = stream_input();
        let mut operation = ai
            .start_stream_with(input.clone(), Arc::new(PendingMockStreamer))
            .unwrap();
        assert!(matches!(
            operation.receiver.recv().await.unwrap().event,
            AiStreamEvent::Started { .. }
        ));
        let Err(error) = ai.start_stream_with(input, Arc::new(PendingMockStreamer)) else {
            panic!("a duplicate operation should be rejected");
        };
        assert_eq!(error.code, "ai_operation_in_progress");

        ai.remove_provider("test").unwrap();

        assert!(matches!(
            operation.receiver.recv().await.unwrap().event,
            AiStreamEvent::Cancelled
        ));
        let Err(error) = ai.start_stream_with(stream_input(), Arc::new(MockStreamer)) else {
            panic!("a stream to a removed provider should be rejected");
        };
        assert_eq!(error.code, "provider_not_found");
    }

    /// Keeps the model and the reasoning of each request it gets.
    #[derive(Default)]
    struct Recording(Mutex<Vec<(String, Option<AiReasoning>)>>);

    impl AiStreamer for Recording {
        fn stream(
            &self,
            request: ResolvedAiStreamRequest,
        ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
            self.0
                .lock()
                .unwrap()
                .push((request.provider.model.clone(), request.reasoning));
            Box::pin(async {
                let stream: AiProviderEventStream = Box::pin(futures::stream::iter(vec![Ok(
                    AiProviderStreamEvent::Completed {
                        usage: None,
                        stop_reason: None,
                        tool_calls: Vec::new(),
                    },
                )]));
                Ok(stream)
            })
        }
    }

    #[tokio::test]
    async fn a_request_may_ask_another_model_of_its_provider_and_how_hard_it_reasons() {
        let root = tempdir().unwrap();
        let ai = AiFoundation::open(root.path().join("providers.json")).unwrap();
        ai.save_provider(enabled_provider()).unwrap();
        let recording = Arc::new(Recording::default());
        let mut input = stream_input();
        input.model.model = "other-model".into();
        input.reasoning = Some(AiReasoning::High);
        let mut operation = ai.start_stream_with(input, recording.clone()).unwrap();
        while let Some(frame) = operation.receiver.recv().await {
            if matches!(frame.event, AiStreamEvent::Completed { .. }) {
                break;
            }
        }
        assert_eq!(
            recording.0.lock().unwrap().as_slice(),
            [("other-model".to_owned(), Some(AiReasoning::High))]
        );
        // The provider keeps its own model.
        assert_eq!(ai.list_providers().unwrap()[0].model, "test-model");

        let mut input = stream_input();
        input.model.model = "bad\nmodel".into();
        let Err(error) = ai.start_stream_with(input, recording) else {
            panic!("a model with a line break should be rejected");
        };
        assert_eq!(error.code, "model_invalid");
    }

    #[test]
    fn each_reasoning_reaches_genai_as_its_effort() {
        use genai_streamer::reasoning_effort;
        let keywords: Vec<String> = [
            AiReasoning::Zero,
            AiReasoning::Minimal,
            AiReasoning::Low,
            AiReasoning::Medium,
            AiReasoning::High,
            AiReasoning::XHigh,
            AiReasoning::Max,
        ]
        .into_iter()
        .map(|reasoning| reasoning_effort(reasoning).to_string())
        .collect();
        assert_eq!(
            keywords,
            ["zero", "minimal", "low", "medium", "high", "xhigh", "max"]
        );
    }

    /// OpenAI's own address gets the Responses API, without what OpenAI
    /// refuses for some keys and models.
    #[test]
    fn openai_itself_is_asked_through_the_responses_api() {
        let openai = AiProviderConfig {
            endpoint: None,
            kind: "openai".into(),
            ..enabled_provider()
        };
        let body = |provider: &AiProviderConfig, reasoning| {
            genai_streamer::chat_options(provider, reasoning, AiModelFacts::default()).extra_body
        };
        assert_eq!(
            body(&openai, Some(AiReasoning::Max)),
            Some(serde_json::json!({ "reasoning": { "effort": "max" }, "include": [] }))
        );
        assert_eq!(
            body(&openai, None),
            Some(serde_json::json!({ "reasoning": null, "include": [] }))
        );
        let elsewhere = AiProviderConfig {
            endpoint: Some("http://localhost:1234/v1/".into()),
            ..openai
        };
        assert_eq!(body(&elsewhere, Some(AiReasoning::Max)), None);
    }
}

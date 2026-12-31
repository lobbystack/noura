//! Whether a provider accepts a key, asked with the cheapest request it
//! has: its model list, which costs nothing.
//!
//! Some providers show that list to anyone, so an answer there proves
//! nothing. Those get a message with nothing in it, which a provider turns
//! down before a model runs, and it says whether the key or the message
//! was wrong.

use std::time::Duration;

use reqwest::{Client, RequestBuilder};
use serde_json::json;
use url::Url;

use super::{
    AiProviderConfig, LM_STUDIO_KIND,
    failures::{
        PROVIDER_AUTH_FAILED, PROVIDER_BILLING, PROVIDER_MODEL_OFF, ProviderFailure, of_reqwest,
    },
    genai_streamer::opencode_headers,
    validate_lm_studio_endpoint,
};

/// How long each request may take.
const PATIENCE: Duration = Duration::from_secs(15);

/// What a provider said about a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiKeyCheck {
    /// It works.
    Accepted,
    /// The provider doesn't know it, or it can't use this provider.
    Refused,
    /// The provider couldn't be reached, or its answer doesn't tell.
    Unknown,
}

/// What one request came to.
enum Said {
    Yes,
    /// The provider doesn't take the key, or asks for one.
    NoKey,
    /// The provider knows who asks and says no, or blocks everyone.
    Forbidden,
    /// It turned the request down for something other than the key.
    Other,
    /// The key is good and the account or the model isn't.
    KeyWorks,
    /// No answer, or the provider is down or busy.
    Nothing,
}

/// Ask `provider` whether it accepts `key`. The key goes only to the
/// address its messages go to.
pub(super) async fn check(provider: &AiProviderConfig, key: &str) -> AiKeyCheck {
    let Some(base) = base(provider) else {
        return AiKeyCheck::Unknown;
    };
    let Ok(http) = Client::builder()
        .timeout(PATIENCE)
        .redirect(reqwest::redirect::Policy::none())
        .build()
    else {
        return AiKeyCheck::Unknown;
    };
    let asks = Asks {
        http,
        base,
        provider,
    };
    let answer = asks.check(key).await;
    tracing::info!(
        provider = provider.kind.as_str(),
        ?answer,
        "a key was checked"
    );
    answer
}

struct Asks<'a> {
    http: Client,
    /// Where the provider's requests go, with a slash at its end.
    base: Url,
    provider: &'a AiProviderConfig,
}

impl Asks<'_> {
    async fn check(&self, key: &str) -> AiKeyCheck {
        // OpenCode Go says how much of the plan a key has left, and only
        // for a key the plan covers.
        if let Some(usage) = go_usage(&self.base) {
            return match self.send(self.http.get(usage), Some(key)).await {
                Said::Yes | Said::KeyWorks => AiKeyCheck::Accepted,
                Said::NoKey | Said::Forbidden => AiKeyCheck::Refused,
                Said::Other | Said::Nothing => AiKeyCheck::Unknown,
            };
        }
        let open_router = self.provider.kind == "open_router";
        let path = if open_router { "key" } else { "models" };
        match self.get(path, Some(key)).await {
            Said::NoKey => AiKeyCheck::Refused,
            Said::Nothing => AiKeyCheck::Unknown,
            Said::KeyWorks => AiKeyCheck::Accepted,
            // The makers' own lists need a key, as does OpenRouter's page
            // about one. LM Studio runs locally without auth by default, so
            // check whether the server also answers without a key.
            Said::Yes
                if self.provider.kind != LM_STUDIO_KIND
                    && (self.provider.endpoint.is_none() || open_router) =>
            {
                AiKeyCheck::Accepted
            }
            Said::Yes => match self.get(path, None).await {
                Said::NoKey | Said::Forbidden => AiKeyCheck::Accepted,
                _ => self.check_with_a_message(key).await,
            },
            Said::Forbidden | Said::Other => self.check_with_a_message(key).await,
        }
    }

    async fn check_with_a_message(&self, key: &str) -> AiKeyCheck {
        if !matches!(
            self.provider.kind.as_str(),
            "openai" | "open_router" | LM_STUDIO_KIND
        ) {
            return AiKeyCheck::Unknown;
        }
        match self.empty_message(Some(key)).await {
            Said::NoKey => AiKeyCheck::Refused,
            Said::KeyWorks => AiKeyCheck::Accepted,
            // It read past the key, unless it never looks at one first.
            Said::Yes | Said::Other => match self.empty_message(None).await {
                Said::NoKey | Said::Forbidden => AiKeyCheck::Accepted,
                _ => AiKeyCheck::Unknown,
            },
            Said::Forbidden | Said::Nothing => AiKeyCheck::Unknown,
        }
    }

    async fn get(&self, path: &str, key: Option<&str>) -> Said {
        let Ok(address) = self.base.join(path) else {
            return Said::Nothing;
        };
        self.send(self.http.get(address), key).await
    }

    async fn empty_message(&self, key: Option<&str>) -> Said {
        let Ok(address) = self.base.join("chat/completions") else {
            return Said::Nothing;
        };
        let body = json!({ "model": self.provider.model, "messages": [], "max_tokens": 1 });
        self.send(self.http.post(address).json(&body), key).await
    }

    async fn send(&self, mut request: RequestBuilder, key: Option<&str>) -> Said {
        for (name, value) in opencode_headers(self.provider, None).unwrap_or_default() {
            request = request.header(name, value);
        }
        request = match (self.provider.kind.as_str(), key) {
            ("anthropic", key) => {
                let request = request.header("anthropic-version", "2023-06-01");
                match key {
                    Some(key) => request.header("x-api-key", key),
                    None => request,
                }
            }
            ("gemini", Some(key)) => request.header("x-goog-api-key", key),
            (_, Some(key)) => request.bearer_auth(key),
            (_, None) => request,
        };
        let answer = match request.send().await {
            Ok(answer) => answer,
            Err(error) => {
                tracing::warn!(
                    provider = self.provider.kind.as_str(),
                    code = of_reqwest(&error).code(),
                    "a key check didn't reach the provider"
                );
                return Said::Nothing;
            }
        };
        let status = answer.status().as_u16();
        if answer.status().is_success() {
            return Said::Yes;
        }
        let body = answer.text().await.unwrap_or_default();
        match ProviderFailure::from_http(status, &body, None).code() {
            PROVIDER_BILLING | PROVIDER_MODEL_OFF => Said::KeyWorks,
            PROVIDER_AUTH_FAILED if status == 403 => Said::Forbidden,
            PROVIDER_AUTH_FAILED => Said::NoKey,
            _ if status == 429 || !(400..500).contains(&status) => Said::Nothing,
            _ => Said::Other,
        }
    }
}

/// The address the requests of `provider` go to: the one it has, or its
/// kind's own.
fn base(provider: &AiProviderConfig) -> Option<Url> {
    if provider.kind == LM_STUDIO_KIND {
        let normalized =
            validate_lm_studio_endpoint(provider.endpoint.as_deref(), "ai_key_check").ok()?;
        return Url::parse(&normalized).ok();
    }
    let own = match provider.kind.as_str() {
        "openai" | "openai_resp" => "https://api.openai.com/v1/",
        "anthropic" => "https://api.anthropic.com/v1/",
        "gemini" => "https://generativelanguage.googleapis.com/v1beta/",
        "groq" => "https://api.groq.com/openai/v1/",
        "deepseek" => "https://api.deepseek.com/v1/",
        "xai" => "https://api.x.ai/v1/",
        "together" => "https://api.together.xyz/v1/",
        "fireworks" => "https://api.fireworks.ai/inference/v1/",
        "cohere" => "https://api.cohere.com/v1/",
        "mistral" => "https://api.mistral.ai/v1/",
        "open_router" => "https://openrouter.ai/api/v1/",
        _ => return None,
    };
    let mut base = Url::parse(provider.endpoint.as_deref().unwrap_or(own)).ok()?;
    if !base.path().ends_with('/') {
        base.set_path(&format!("{}/", base.path()));
    }
    Some(base)
}

/// Where OpenCode Go says what a key's plan has left
/// (https://opencode.ai/docs/go/#usage), when `base` is Go's.
fn go_usage(base: &Url) -> Option<Url> {
    (base.host_str() == Some("opencode.ai") && base.path().starts_with("/inference/go/"))
        .then(|| base.join("/inference/go/v1/usage").ok())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AI_PROVIDER_KINDS;

    fn provider(kind: &str, endpoint: Option<&str>) -> AiProviderConfig {
        AiProviderConfig {
            id: "p".into(),
            kind: kind.into(),
            display_name: "P".into(),
            model: "m".into(),
            endpoint: endpoint.map(str::to_owned),
            credential_ref: None,
            enabled: true,
            context_window: None,
            shown_models: Vec::new(),
            hidden_models: Vec::new(),
            key_state: None,
        }
    }

    #[test]
    fn every_kind_that_takes_a_key_has_an_address() {
        for (kind, _) in AI_PROVIDER_KINDS {
            let base = base(&provider(kind, None));
            assert_eq!(base.is_some(), kind != "ollama", "{kind}");
        }
        let mine = base(&provider("openai", Some("https://example.com/v1"))).unwrap();
        assert_eq!(
            mine.join("models").unwrap().as_str(),
            "https://example.com/v1/models"
        );
    }

    #[test]
    fn go_is_asked_for_its_usage_as_its_list_is_public() {
        let usage = |address: &str| go_usage(&Url::parse(address).unwrap()).map(String::from);
        assert_eq!(
            usage("https://opencode.ai/inference/go/openai/v1/").as_deref(),
            Some("https://opencode.ai/inference/go/v1/usage")
        );
        assert_eq!(usage("https://opencode.ai/inference/openai/v1/"), None);
        assert_eq!(usage("https://example.com/inference/go/openai/v1/"), None);
    }

    /// A stand-in provider at an address of its own. `list_needs_key` and
    /// `reads_key_first` say how it treats its model list and an empty
    /// message.
    async fn stand_in(list_needs_key: bool, reads_key_first: bool) -> String {
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/v1/", listener.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut heard = Vec::new();
                let mut chunk = [0; 4096];
                loop {
                    let read = socket.read(&mut chunk).await.unwrap();
                    heard.extend_from_slice(&chunk[..read]);
                    let whole = heard.windows(4).any(|end| end == b"\r\n\r\n");
                    if read == 0 || (whole && (heard[0] == b'G' || heard.ends_with(b"}"))) {
                        break;
                    }
                }
                let heard = String::from_utf8(heard).unwrap();
                let known = heard.contains("Bearer good-key");
                let (status, body) = match heard.starts_with("GET /v1/models ") {
                    true if known || !list_needs_key => ("200 OK", r#"{"data":[]}"#),
                    false if known || !reads_key_first => (
                        "400 Bad Request",
                        r#"{"error":{"message":"messages is empty"}}"#,
                    ),
                    _ => ("401 Unauthorized", r#"{"error":{"message":"no"}}"#),
                };
                let answer = format!(
                    "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(answer.as_bytes()).await.unwrap();
            }
        });
        address
    }

    async fn said(address: &str, key: &str) -> AiKeyCheck {
        check(&provider("openai", Some(address)), key).await
    }

    #[tokio::test]
    async fn a_list_that_needs_the_key_tells_a_good_one_from_a_wrong_one() {
        let address = stand_in(true, true).await;
        assert_eq!(said(&address, "good-key").await, AiKeyCheck::Accepted);
        assert_eq!(said(&address, "wrong-key").await, AiKeyCheck::Refused);
    }

    /// OpenCode, Hugging Face and others show their list to anyone.
    #[tokio::test]
    async fn a_public_list_proves_nothing_so_an_empty_message_asks() {
        let address = stand_in(false, true).await;
        assert_eq!(said(&address, "good-key").await, AiKeyCheck::Accepted);
        assert_eq!(said(&address, "wrong-key").await, AiKeyCheck::Refused);
        // This one never says whether it read the key.
        let address = stand_in(false, false).await;
        assert_eq!(said(&address, "wrong-key").await, AiKeyCheck::Unknown);
    }

    #[tokio::test]
    async fn a_provider_out_of_reach_leaves_the_key_unknown() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/v1/", listener.local_addr().unwrap());
        drop(listener);
        assert_eq!(said(&address, "good-key").await, AiKeyCheck::Unknown);
    }
}

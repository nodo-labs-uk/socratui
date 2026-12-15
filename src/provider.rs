//! Which model tutors: the service, its address, the key and the model name.

use anyhow::Result;
use serde_json::{Value, json};
use std::io::Write;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Anthropic,
    OpenAi,
    HuggingFace,
    OpenRouter,
    /// A llama.cpp server, or any other server with an OpenAI-style API.
    Local,
    OpenCodeGo,
}

impl Kind {
    pub const ALL: [Kind; 6] = [
        Kind::Anthropic,
        Kind::OpenAi,
        Kind::HuggingFace,
        Kind::OpenRouter,
        Kind::Local,
        Kind::OpenCodeGo,
    ];

    fn id(self) -> &'static str {
        match self {
            Kind::Anthropic => "anthropic",
            Kind::OpenAi => "openai",
            Kind::HuggingFace => "huggingface",
            Kind::OpenRouter => "openrouter",
            Kind::Local => "local",
            Kind::OpenCodeGo => "opencode-go",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::Anthropic => "Anthropic",
            Kind::OpenAi => "OpenAI",
            Kind::HuggingFace => "Hugging Face",
            Kind::OpenRouter => "OpenRouter",
            Kind::Local => "Local model",
            Kind::OpenCodeGo => "OpenCode Go",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Kind::Anthropic => "Claude. Needs an API key from console.anthropic.com.",
            Kind::OpenAi => "GPT models. Needs an API key from platform.openai.com.",
            Kind::HuggingFace => "Open models. Needs a token from huggingface.co/settings/tokens.",
            Kind::OpenRouter => {
                "Many models behind one key. Needs an API key from openrouter.ai/keys."
            }
            Kind::Local => "A llama.cpp server on this machine, or any OpenAI-style URL.",
            Kind::OpenCodeGo => {
                "Coding models through an OpenCode Go subscription. Needs an API key from opencode.ai/console."
            }
        }
    }

    pub fn default_url(self) -> &'static str {
        match self {
            Kind::Anthropic => "https://api.anthropic.com/v1",
            Kind::OpenAi => "https://api.openai.com/v1",
            Kind::HuggingFace => "https://router.huggingface.co/v1",
            Kind::OpenRouter => "https://openrouter.ai/api/v1",
            Kind::Local => "http://localhost:8080/v1",
            Kind::OpenCodeGo => "https://opencode.ai/inference/go/openai/v1",
        }
    }

    /// Shown in the model picker until the provider's own list arrives,
    /// and if it never does.
    pub fn presets(self) -> &'static [&'static str] {
        match self {
            Kind::Anthropic => &[
                "claude-fable-5-2",
                "claude-opus-5-5",
                "claude-sonnet-5-5",
                "claude-haiku-5-5",
            ],
            Kind::OpenAi => &["gpt-5.6-sol", "gpt-5.6-terra", "gpt-5.6-luna"],
            Kind::HuggingFace => &["openai/gpt-oss-120b", "deepseek-ai/DeepSeek-R1-0528"],
            Kind::OpenRouter => &[
                "anthropic/claude-sonnet-5.5",
                "openai/gpt-5.6-sol",
                "openai/gpt-oss-120b",
            ],
            Kind::Local => &[],
            Kind::OpenCodeGo => &[
                "deepseek-v4.1-flash",
                "glm-5.3",
                "kimi-k3.1-pro",
                "step-5",
                "hy4-flash",
            ],
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Kind::Anthropic => "claude-fable-5-2",
            Kind::OpenAi => "gpt-5.6-sol",
            Kind::HuggingFace => "openai/gpt-oss-120b",
            Kind::OpenRouter => "anthropic/claude-sonnet-5.5",
            // llama-server answers with whichever model it loaded.
            Kind::Local => "local",
            Kind::OpenCodeGo => "deepseek-v4.1-flash",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Provider {
    pub kind: Kind,
    pub base_url: String,
    pub key: String,
    pub model: String,
}

impl Provider {
    pub fn new(kind: Kind, key: &str) -> Self {
        Self {
            kind,
            base_url: kind.default_url().to_string(),
            key: key.to_string(),
            model: kind.default_model().to_string(),
        }
    }

    /// The first key found in the environment decides the provider.
    pub fn from_env(get: impl Fn(&str) -> Option<String>) -> Option<Self> {
        [
            ("ANTHROPIC_API_KEY", Kind::Anthropic),
            ("OPENAI_API_KEY", Kind::OpenAi),
            ("HF_TOKEN", Kind::HuggingFace),
            ("OPENROUTER_API_KEY", Kind::OpenRouter),
            ("OPENCODE_API_KEY", Kind::OpenCodeGo),
        ]
        .into_iter()
        .find_map(|(name, kind)| get(name).map(|key| Self::new(kind, key.trim())))
    }

    pub fn load(path: &Path) -> Option<Self> {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
        let kind = Kind::ALL.into_iter().find(|k| v["provider"] == k.id())?;
        Some(Self {
            kind,
            base_url: v["base_url"].as_str()?.to_string(),
            key: v["key"].as_str()?.to_string(),
            model: v["model"].as_str()?.to_string(),
        })
    }

    /// Writes the provider into the config file and keeps its other settings.
    pub fn save(&self, path: &Path) -> Result<()> {
        let mut config = read_config(path)?;
        config["provider"] = self.kind.id().into();
        config["base_url"] = self.base_url.clone().into();
        config["key"] = self.key.clone().into();
        config["model"] = self.model.clone().into();
        write_config(path, &config)
    }
}

/// The settings in the config file, or an empty object when there is none.
/// A file that exists but cannot be read is an error, so that a save never
/// replaces it and loses the settings in it.
pub fn read_config(path: &Path) -> Result<Value> {
    let text = match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(json!({})),
        other => other.ok(),
    };
    text.and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .filter(Value::is_object)
        .ok_or_else(|| anyhow::anyhow!("config.json could not be read, so it was not changed"))
}

/// Writes the settings, key included, to a file only the owner can read.
pub fn write_config(path: &Path, config: &Value) -> Result<()> {
    let text = serde_json::to_string_pretty(config)?;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(text.as_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_loads_with_owner_only_permissions() {
        let path = std::env::temp_dir().join(format!("socratui-test-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut provider = Provider::new(Kind::Local, "");
        provider.base_url = "http://localhost:9999/v1".into();
        provider.save(&path).unwrap();
        assert_eq!(Provider::load(&path), Some(provider));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        std::fs::remove_file(&path).unwrap();
        assert_eq!(Provider::load(&path), None);
    }

    #[test]
    fn save_keeps_other_keys() {
        let path = std::env::temp_dir().join(format!("socratui-keep-{}.json", std::process::id()));
        std::fs::write(&path, r#"{"plan_path":"/p.json","plan_enabled":true}"#).unwrap();
        let provider = Provider::new(Kind::Local, "");
        provider.save(&path).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(v["plan_path"], "/p.json");
        assert_eq!(v["plan_enabled"], true);
        assert_eq!(v["provider"], "local");
        assert_eq!(Provider::load(&path), Some(provider));
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn picks_the_first_key_in_the_environment() {
        let only_openai =
            |name: &str| (name == "OPENAI_API_KEY").then(|| " sk-test \n".to_string());
        let provider = Provider::from_env(only_openai).unwrap();
        assert_eq!(
            (provider.kind, provider.key.as_str()),
            (Kind::OpenAi, "sk-test")
        );
        assert_eq!(provider.base_url, "https://api.openai.com/v1");
        assert_eq!(Provider::from_env(|_| None), None);
    }

    #[test]
    fn detects_openrouter_after_the_other_keys() {
        let only = |name: &str| (name == "OPENROUTER_API_KEY").then(|| "sk-or-test".to_string());
        let provider = Provider::from_env(only).unwrap();
        assert_eq!(provider.kind, Kind::OpenRouter);
        assert_eq!(provider.base_url, "https://openrouter.ai/api/v1");
        assert_eq!(provider.model, "anthropic/claude-sonnet-5.5");

        let both =
            |name: &str| matches!(name, "HF_TOKEN" | "OPENROUTER_API_KEY").then(|| "k".to_string());
        assert_eq!(Provider::from_env(both).unwrap().kind, Kind::HuggingFace);
    }

    #[test]
    fn detects_opencode_go_after_the_other_keys() {
        let only = |name: &str| (name == "OPENCODE_API_KEY").then(|| " oc_sk_test ".to_string());
        let provider = Provider::from_env(only).unwrap();
        assert_eq!(provider.kind, Kind::OpenCodeGo);
        assert_eq!(provider.key, "oc_sk_test");
        assert_eq!(
            provider.base_url,
            "https://opencode.ai/inference/go/openai/v1"
        );
        assert_eq!(provider.model, "deepseek-v4.1-flash");

        let both = |name: &str| {
            matches!(name, "OPENCODE_API_KEY" | "OPENROUTER_API_KEY").then(|| "k".to_string())
        };
        assert_eq!(Provider::from_env(both).unwrap().kind, Kind::OpenRouter);
    }

    #[test]
    fn an_opencode_go_config_survives_save_and_load() {
        let path = std::env::temp_dir().join(format!("socratui-go-{}.json", std::process::id()));
        let provider = Provider::new(Kind::OpenCodeGo, "oc_sk_test");
        provider.save(&path).unwrap();
        assert_eq!(Provider::load(&path), Some(provider));
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn an_openrouter_config_survives_save_and_load() {
        let path = std::env::temp_dir().join(format!("socratui-or-{}.json", std::process::id()));
        let provider = Provider::new(Kind::OpenRouter, "sk-or-test");
        provider.save(&path).unwrap();
        assert_eq!(Provider::load(&path), Some(provider));
        std::fs::remove_file(&path).unwrap();
    }
}

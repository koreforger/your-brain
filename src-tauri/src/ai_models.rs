use crate::domain::{AppError, Result};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    io::Read,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

pub const DEFAULT_IDS: [&str; 5] = [
    "nvidia/nemotron-3.5-lightning:free",
    "openrouter/free",
    "z-ai/glm-5.3:free",
    "google/gemma-4-31b-it:free",
    "google/gemma-4-26b-a4b-it:free",
];
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelConfig {
    pub id: String,
    pub enabled: bool,
    #[serde(default)]
    pub allow_paid: bool,
}
pub fn defaults() -> Vec<ModelConfig> {
    DEFAULT_IDS
        .iter()
        .map(|id| ModelConfig {
            id: (*id).into(),
            enabled: true,
            allow_paid: false,
        })
        .collect()
}
fn bad(s: &str) -> AppError {
    AppError::new("ai", s)
}
pub fn validate(models: &[ModelConfig]) -> Result<()> {
    if models.is_empty() || models.len() > 20 || !models.iter().any(|m| m.enabled) {
        return Err(bad(
            "Keep between one and twenty models, with at least one enabled.",
        ));
    }
    let mut seen = std::collections::HashSet::new();
    for m in models {
        if m.id.len() > 200
            || m.id.split('/').count() != 2
            || m.id.starts_with('/')
            || m.id.ends_with('/')
            || m.id.contains("://")
            || !m
                .id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"/-_.:~".contains(&c))
            || !seen.insert(&m.id)
        {
            return Err(bad(
                "Use unique OpenRouter model IDs such as provider/model:free.",
            ));
        }
    }
    Ok(())
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub free: bool,
    pub prompt_price: String,
    pub completion_price: String,
    pub request_price: String,
    pub reasoning_required: bool,
    pub supports_reasoning: bool,
    pub supports_temperature: bool,
    pub max_output: usize,
}
pub fn builtin(id: &str) -> Option<ModelInfo> {
    let name = match id {
        "nvidia/nemotron-3.5-lightning:free" => "NVIDIA Nemotron 3.5 Lightning · free",
        "openrouter/free" => "OpenRouter Free Router",
        "z-ai/glm-5.3:free" => "Z.ai GLM 5.3 · free",
        "google/gemma-4-31b-it:free" => "Gemma 4 31B · free",
        "google/gemma-4-26b-a4b-it:free" => "Gemma 4 26B A4B · free",
        _ => return None,
    };
    Some(ModelInfo {
        id: id.into(),
        name: name.into(),
        free: true,
        prompt_price: "0".into(),
        completion_price: "0".into(),
        request_price: "0".into(),
        reasoning_required: id == "z-ai/glm-5.3:free",
        supports_reasoning: true,
        supports_temperature: true,
        max_output: 32768,
    })
}
pub fn parse_catalog(value: &Value) -> Result<Vec<ModelInfo>> {
    let items = value["data"]
        .as_array()
        .ok_or_else(|| bad("OpenRouter returned an invalid model catalog."))?;
    let mut models = Vec::new();
    for m in items {
        let Some(id) = m["id"].as_str() else { continue };
        if !m
            .pointer("/architecture/output_modalities")
            .and_then(Value::as_array)
            .is_some_and(|a| a.iter().any(|v| v == "text"))
        {
            continue;
        }
        if let Some(endpoints) = m["endpoints"].as_array() {
            if !endpoints.iter().any(|v| v == "/api/v1/chat/completions") {
                continue;
            }
        }
        let (Some(prompt), Some(completion)) = (
            m.pointer("/pricing/prompt").and_then(Value::as_str),
            m.pointer("/pricing/completion").and_then(Value::as_str),
        ) else {
            continue;
        };
        let request = m
            .pointer("/pricing/request")
            .and_then(Value::as_str)
            .unwrap_or("0");
        let (Ok(p), Ok(c), Ok(r)) = (
            prompt.parse::<f64>(),
            completion.parse::<f64>(),
            request.parse::<f64>(),
        ) else {
            continue;
        };
        if !p.is_finite() || !c.is_finite() || !r.is_finite() || p < 0.0 || c < 0.0 || r < 0.0 {
            continue;
        }
        let supports = |parameter: &str| {
            m["supported_parameters"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v == parameter))
        };
        models.push(ModelInfo {
            id: id.into(),
            name: m["name"].as_str().unwrap_or(id).into(),
            free: p == 0.0 && c == 0.0 && r == 0.0,
            prompt_price: prompt.into(),
            completion_price: completion.into(),
            request_price: request.into(),
            reasoning_required: m
                .pointer("/reasoning/mandatory")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            supports_reasoning: supports("reasoning"),
            supports_temperature: supports("temperature"),
            max_output: m
                .pointer("/top_provider/max_completion_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(32768)
                .clamp(1, 32768) as usize,
        });
    }
    if !models.iter().any(|m| m.id == "openrouter/free") {
        models.push(builtin("openrouter/free").unwrap())
    }
    models.sort_by(|a, b| b.free.cmp(&a.free).then(a.name.cmp(&b.name)));
    Ok(models)
}
type Cache = Mutex<Option<(Instant, Vec<ModelInfo>)>>;
static CATALOG: OnceLock<Cache> = OnceLock::new();
pub fn catalog(client: &Client, refresh: bool) -> Result<Vec<ModelInfo>> {
    let cache = CATALOG.get_or_init(|| Mutex::new(None));
    if !refresh {
        if let Ok(guard) = cache.lock() {
            if let Some((at, models)) = &*guard {
                if at.elapsed() < Duration::from_secs(300) {
                    return Ok(models.clone());
                }
            }
        }
    }
    let response=client.get("https://openrouter.ai/api/v1/models").timeout(Duration::from_secs(20)).send().map_err(|_|bad("Could not load OpenRouter’s model catalog. Check the connection or proxy and retry."))?;
    if !response.status().is_success() {
        return Err(bad(
            "OpenRouter’s model catalog is unavailable. Try again later.",
        ));
    }
    let mut bytes = Vec::new();
    response
        .take(10_000_001)
        .read_to_end(&mut bytes)
        .map_err(|_| bad("The model catalog download was interrupted."))?;
    if bytes.len() > 10_000_000 {
        return Err(bad("OpenRouter returned an oversized model catalog."));
    }
    let value = serde_json::from_slice(&bytes)
        .map_err(|_| bad("OpenRouter returned an invalid model catalog."))?;
    let models = parse_catalog(&value)?;
    if let Ok(mut guard) = cache.lock() {
        *guard = Some((Instant::now(), models.clone()))
    }
    Ok(models)
}
pub fn resolve(client: &Client, config: &ModelConfig) -> Result<ModelInfo> {
    if !config.enabled {
        return Err(bad(
            "This model is disabled. Enable it in AI settings first.",
        ));
    }
    let info = if let Some(info) = builtin(&config.id) {
        info
    } else {
        catalog(client,false)?.into_iter().find(|m|m.id==config.id).ok_or_else(||bad("This model is not an available OpenRouter text-chat model. Update the model list in AI settings."))?
    };
    authorize(config, &info)?;
    Ok(info)
}
fn authorize(config: &ModelConfig, info: &ModelInfo) -> Result<()> {
    if !config.enabled || config.id != info.id {
        return Err(bad(
            "Enable this exact model in AI settings before using it.",
        ));
    }
    if !info.free && !config.allow_paid {
        return Err(bad("This model has a price. Explicitly allow charges for it in AI settings before using it."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn validates_lists_and_requires_explicit_paid_authorization() {
        let mut models = defaults();
        assert_eq!(models.len(), 5);
        validate(&models).unwrap();
        models.push(models[0].clone());
        assert!(validate(&models).is_err());
        models.pop();
        for m in &mut models {
            m.enabled = false
        }
        assert!(validate(&models).is_err());
        let mut config = ModelConfig {
            id: "example/paid".into(),
            enabled: true,
            allow_paid: false,
        };
        let mut info = builtin(DEFAULT_IDS[0]).unwrap();
        info.id = config.id.clone();
        info.free = false;
        assert!(authorize(&config, &info).is_err());
        config.allow_paid = true;
        authorize(&config, &info).unwrap();
        config.enabled = false;
        assert!(authorize(&config, &info).is_err());
    }
    #[test]
    fn catalog_filters_non_chat_and_unknown_prices_and_preserves_reasoning_requirements() {
        let model = |id: &str, price: Value| json!({"id":id,"name":id,"architecture":{"output_modalities":["text"]},"endpoints":["/api/v1/chat/completions"],"pricing":{"prompt":price,"completion":"0"},"supported_parameters":["reasoning"],"reasoning":{"mandatory":true},"top_provider":{"max_completion_tokens":4000}});
        let mut embedding = model("test/embedding", json!("0"));
        embedding["endpoints"] = json!(["/api/v1/embeddings"]);
        let catalog=parse_catalog(&json!({"data":[model("test/free:free",json!("0")),model("test/paid",json!("0.000001")),model("test/unknown",Value::Null),embedding]})).unwrap();
        assert_eq!(catalog.len(), 3);
        let free = catalog.iter().find(|m| m.id == "test/free:free").unwrap();
        assert!(free.free && free.reasoning_required && !free.supports_temperature);
        assert_eq!(free.max_output, 4000);
        assert!(!catalog.iter().find(|m| m.id == "test/paid").unwrap().free);
    }
}

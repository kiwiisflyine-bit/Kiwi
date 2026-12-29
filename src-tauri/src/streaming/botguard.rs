use base64::{engine::general_purpose, Engine as _};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use thiserror::Error;

const BOTGUARD_API_KEY: &str = "AIzaSyDyT5W0Jh49F30Pqqtyfdf7pDLFKLJoAnw";
const BOTGUARD_REQUEST_KEY: &str = "O43z0dpjhgX20SCx4KAo";
const BOTGUARD_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Debug, Error)]
pub enum BotGuardError {
    #[error("BotGuard network error: {0}")]
    Network(#[from] reqwest::Error),
    #[error("BotGuard Create API failed (HTTP {0})")]
    CreateFailed(u16),
    #[error("BotGuard GenerateIT API failed (HTTP {0})")]
    GenerateItFailed(u16),
    #[error("Invalid BotGuard API response")]
    InvalidResponse,
    #[error("Failed to descramble BotGuard challenge")]
    DescrambleFailed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BotGuardChallenge {
    pub program: String,
    pub message_id: Option<String>,
    pub interpreter_hash: Option<String>,
    pub global_name: Option<String>,
    pub interpreter_javascript: Option<String>,
}

/// Rust port of Nugget's `BotGuardService.swift`.
/// Talks to YouTube's `/api/jnn/v1/Create` and `/api/jnn/v1/GenerateIT`.
/// The returned challenge is executed inside the app's WebView (`ui/po_token.html`).
pub struct BotGuardService;

impl BotGuardService {
    pub async fn create_challenge(
        http: &reqwest::Client,
    ) -> Result<BotGuardChallenge, BotGuardError> {
        let resp = http
            .post("https://www.youtube.com/api/jnn/v1/Create")
            .header("User-Agent", BOTGUARD_USER_AGENT)
            .header("Accept", "application/json")
            .header("Content-Type", "application/json+protobuf")
            .header("x-goog-api-key", BOTGUARD_API_KEY)
            .header("x-user-agent", "grpc-web-javascript/0.1")
            .json(&json!([BOTGUARD_REQUEST_KEY]))
            .send()
            .await?;

        let status = resp.status().as_u16();
        if !(200..=299).contains(&status) {
            return Err(BotGuardError::CreateFailed(status));
        }
        let body = resp.text().await?;
        parse_challenge(&body)
    }

    pub async fn generate_integrity_token(
        http: &reqwest::Client,
        botguard_response: &str,
    ) -> Result<(String, i64), BotGuardError> {
        let resp = http
            .post("https://www.youtube.com/api/jnn/v1/GenerateIT")
            .header("User-Agent", BOTGUARD_USER_AGENT)
            .header("Accept", "application/json")
            .header("Content-Type", "application/json+protobuf")
            .header("x-goog-api-key", BOTGUARD_API_KEY)
            .header("x-user-agent", "grpc-web-javascript/0.1")
            .json(&json!([BOTGUARD_REQUEST_KEY, botguard_response]))
            .send()
            .await?;

        let status = resp.status().as_u16();
        if !(200..=299).contains(&status) {
            return Err(BotGuardError::GenerateItFailed(status));
        }
        let body = resp.text().await?;
        parse_integrity_token(&body)
    }
}

pub fn parse_challenge(raw: &str) -> Result<BotGuardChallenge, BotGuardError> {
    let json: Value = serde_json::from_str(raw).map_err(|_| BotGuardError::InvalidResponse)?;
    let arr = json.as_array().ok_or(BotGuardError::InvalidResponse)?;
    if arr.len() < 2 {
        return Err(BotGuardError::InvalidResponse);
    }

    let challenge_arr: Vec<Value> = if let Some(scrambled) = arr[1].as_str() {
        let descrambled = descramble(scrambled);
        let parsed: Value =
            serde_json::from_str(&descrambled).map_err(|_| BotGuardError::DescrambleFailed)?;
        parsed
            .as_array()
            .cloned()
            .ok_or(BotGuardError::DescrambleFailed)?
    } else if let Some(inner) = arr[0].as_array() {
        inner.clone()
    } else {
        return Err(BotGuardError::InvalidResponse);
    };

    if challenge_arr.len() < 8 {
        return Err(BotGuardError::InvalidResponse);
    }

    let message_id = challenge_arr[0].as_str().map(String::from);
    let interpreter_hash = challenge_arr[3].as_str().map(String::from);
    let program = challenge_arr[4]
        .as_str()
        .ok_or(BotGuardError::InvalidResponse)?
        .to_string();
    let global_name = challenge_arr[5].as_str().map(String::from);

    let interpreter_javascript = challenge_arr
        .get(1)
        .and_then(|v| v.as_array())
        .and_then(|a| a.iter().find_map(|item| item.as_str().map(String::from)));

    Ok(BotGuardChallenge {
        program,
        message_id,
        interpreter_hash,
        global_name,
        interpreter_javascript,
    })
}

pub fn parse_integrity_token(raw: &str) -> Result<(String, i64), BotGuardError> {
    let json: Value = serde_json::from_str(raw).map_err(|_| BotGuardError::InvalidResponse)?;
    let arr = json.as_array().ok_or(BotGuardError::InvalidResponse)?;
    if arr.len() < 2 {
        return Err(BotGuardError::InvalidResponse);
    }
    let token_b64 = arr[0].as_str().ok_or(BotGuardError::InvalidResponse)?;
    let expires_in = arr[1].as_i64().unwrap_or(3600);
    Ok((token_b64.to_string(), expires_in))
}

/// Descrambles BotGuard program payload: URL-safe base64 decode + byte add 97 (mod 256).
pub fn descramble(scrambled: &str) -> String {
    let mut fixed = scrambled
        .replace('-', "+")
        .replace('_', "/")
        .replace('.', "=");
    while fixed.len() % 4 != 0 {
        fixed.push('=');
    }
    match general_purpose::STANDARD.decode(&fixed) {
        Ok(bytes) => {
            let decoded: Vec<u8> = bytes.into_iter().map(|b| b.wrapping_add(97)).collect();
            String::from_utf8(decoded).unwrap_or_else(|_| scrambled.to_string())
        }
        Err(_) => scrambled.to_string(),
    }
}

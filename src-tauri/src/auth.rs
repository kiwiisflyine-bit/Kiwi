use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use sha1::{Digest, Sha1};
use thiserror::Error;

use crate::models::AuthState;

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("Cookie input is empty or invalid")]
    InvalidCookie,
    #[error("Missing SAPISID / __Secure-3PSAPISID in cookies (make sure you copied full music.youtube.com cookies)")]
    MissingSapisid,
}

/// Computes YouTube's `SAPISIDHASH <ts>_<sha1>` Authorization header.
/// Mirrors Nugget's `SAPISIDAuth.swift`.
pub fn sapisid_authorization_header(sapisid: &str, origin: &str) -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let input = format!("{ts} {sapisid} {origin}");
    let mut hasher = Sha1::new();
    hasher.update(input.as_bytes());
    let digest = hex::encode(hasher.finalize());
    format!("SAPISIDHASH {ts}_{digest}")
}

/// Parses either a standard HTTP `Cookie` header (`k=v; k2=v2`) or
/// Netscape `cookies.txt` format (tab-separated lines) into a sorted map.
pub fn parse_cookies(raw: &str) -> BTreeMap<String, String> {
    let mut cookies = BTreeMap::new();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return cookies;
    }

    // Detect Netscape cookies.txt (contains tab-separated columns).
    if trimmed.contains('\t') {
        for line in trimmed.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() >= 7 {
                let name = parts[5].trim();
                let value = parts[6].trim();
                if !name.is_empty() {
                    cookies.insert(name.to_string(), value.to_string());
                }
            }
        }
        if !cookies.is_empty() {
            return cookies;
        }
    }

    // Strip optional leading "Cookie:" prefix.
    let header = trimmed
        .strip_prefix("Cookie:")
        .or_else(|| trimmed.strip_prefix("cookie:"))
        .unwrap_or(trimmed);

    for pair in header.split(';') {
        let pair = pair.trim();
        if let Some((name, value)) = pair.split_once('=') {
            let name = name.trim();
            let value = value.trim();
            if !name.is_empty() {
                cookies.insert(name.to_string(), value.to_string());
            }
        }
    }

    cookies
}

/// Extracts `__Secure-3PSAPISID` (preferred) or legacy `SAPISID`.
/// Mirrors Nugget's `SessionImporter.extractSAPISID`.
pub fn extract_sapisid(cookies: &BTreeMap<String, String>) -> Option<String> {
    cookies
        .get("__Secure-3PSAPISID")
        .or_else(|| cookies.get("SAPISID"))
        .or_else(|| cookies.get("__Secure-1PSAPISID"))
        .cloned()
        .filter(|s| !s.is_empty())
}

/// Builds an `AuthState` from a user-supplied cookie string or cookies.txt.
pub fn import_session(
    raw_cookies: &str,
    data_sync_id: Option<String>,
    visitor_data_override: Option<String>,
) -> Result<AuthState, AuthError> {
    let cookies = parse_cookies(raw_cookies);
    if cookies.is_empty() {
        return Err(AuthError::InvalidCookie);
    }
    let sapisid = extract_sapisid(&cookies).ok_or(AuthError::MissingSapisid)?;
    let visitor_data = visitor_data_override
        .filter(|s| !s.trim().is_empty())
        .or_else(|| cookies.get("visitor_data").cloned());
    Ok(AuthState {
        cookies,
        sapisid: Some(sapisid),
        visitor_data,
        data_sync_id: data_sync_id.filter(|s| !s.trim().is_empty()),
    })
}

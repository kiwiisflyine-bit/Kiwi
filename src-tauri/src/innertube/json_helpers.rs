use serde_json::Value;

/// Extracts joined text from a `{ "runs": [{ "text": "..." }] }` or `{ "simpleText": "..." }` node.
pub fn runs_text(value: Option<&Value>) -> Option<String> {
    let v = value?;
    if let Some(simple) = v.get("simpleText").and_then(|s| s.as_str()) {
        if !simple.is_empty() {
            return Some(simple.to_string());
        }
    }
    if let Some(s) = v.as_str() {
        if !s.is_empty() {
            return Some(s.to_string());
        }
    }
    let runs = v.get("runs").and_then(|r| r.as_array())?;
    let joined: String = runs
        .iter()
        .filter_map(|r| r.get("text").and_then(|t| t.as_str()))
        .collect();
    if joined.is_empty() {
        None
    } else {
        Some(joined)
    }
}

/// Picks the highest-resolution thumbnail URL from a `{ "thumbnails": [...] }` array.
pub fn last_thumbnail_url(value: Option<&Value>) -> Option<String> {
    let arr = value.and_then(|v| {
        v.get("thumbnails")
            .and_then(|t| t.as_array())
            .or_else(|| v.as_array())
    })?;
    arr.last()
        .and_then(|item| item.get("url"))
        .and_then(|u| u.as_str())
        .map(|s| s.to_string())
}

/// Parses `"3:45"` or `"1:02:03"` into seconds.
pub fn parse_duration_seconds(text: &str) -> Option<u64> {
    let parts: Vec<u64> = text
        .trim()
        .split(':')
        .map(|p| p.trim().parse::<u64>())
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    match parts.as_slice() {
        [m, s] => Some(m * 60 + s),
        [h, m, s] => Some(h * 3600 + m * 60 + s),
        _ => None,
    }
}

/// Recursively searches a JSON tree for a key matching `key` and collects references.
pub fn collect_by_key<'a>(node: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    match node {
        Value::Object(map) => {
            for (k, v) in map {
                if k == key {
                    out.push(v);
                } else {
                    collect_by_key(v, key, out);
                }
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_by_key(v, key, out);
            }
        }
        _ => {}
    }
}

/// Extracts continuation token from standard YouTube Music list/shelf/grid payloads.
pub fn extract_continuation_token(json: &Value) -> Option<String> {
    let mut nodes = Vec::new();
    collect_by_key(json, "nextContinuationData", &mut nodes);
    for n in nodes {
        if let Some(tok) = n.get("continuation").and_then(|c| c.as_str()) {
            if !tok.is_empty() {
                return Some(tok.to_string());
            }
        }
    }
    let mut items = Vec::new();
    collect_by_key(json, "continuationItemRenderer", &mut items);
    for item in items {
        if let Some(tok) = item
            .pointer("/continuationEndpoint/continuationCommand/token")
            .and_then(|t| t.as_str())
        {
            if !tok.is_empty() {
                return Some(tok.to_string());
            }
        }
    }
    None
}

use serde_json::Value;

/// Strips `<think>...</think>` reasoning blocks emitted by Qwen3 / DeepSeek-style models
/// before searching for a JSON payload, so braces inside reasoning text never break parsing.
pub fn strip_think_blocks(raw: &str) -> String {
    let mut s = raw.to_string();
    loop {
        let Some(start) = s.find("<think>") else {
            break;
        };
        if let Some(end_rel) = s[start..].find("</think>") {
            let end = start + end_rel + "</think>".len();
            s.replace_range(start..end, "");
        } else {
            // Unclosed think block: truncate from <think> onward
            s.truncate(start);
            break;
        }
    }
    s.trim().to_string()
}

pub fn extract_json_value(raw: &str) -> Option<Value> {
    let cleaned = strip_think_blocks(raw);
    let unwrapped = strip_markdown_fence(&cleaned);
    if let Ok(v) = serde_json::from_str::<Value>(&unwrapped) {
        return Some(v);
    }
    // Prefer object or array based on which delimiter comes first
    let obj_start = unwrapped.find('{');
    let arr_start = unwrapped.find('[');
    match (obj_start, arr_start) {
        (Some(os), Some(as_)) if as_ < os => {
            let end = unwrapped.rfind(']')?;
            if end > as_ {
                if let Ok(v) = serde_json::from_str::<Value>(&unwrapped[as_..=end]) {
                    return Some(v);
                }
            }
            let oend = unwrapped.rfind('}')?;
            serde_json::from_str::<Value>(&unwrapped[os..=oend]).ok()
        }
        (Some(os), _) => {
            let oend = unwrapped.rfind('}')?;
            if oend > os {
                serde_json::from_str::<Value>(&unwrapped[os..=oend]).ok()
            } else {
                None
            }
        }
        (None, Some(as_)) => {
            let end = unwrapped.rfind(']')?;
            if end > as_ {
                serde_json::from_str::<Value>(&unwrapped[as_..=end]).ok()
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn extract_json_object(raw: &str) -> Option<Value> {
    let v = extract_json_value(raw)?;
    if v.is_object() {
        Some(v)
    } else {
        None
    }
}

fn strip_markdown_fence(s: &str) -> String {
    let trimmed = s.trim();
    if let Some(rest) = trimmed.strip_prefix("```json") {
        if let Some(inner) = rest.strip_suffix("```") {
            return inner.trim().to_string();
        }
    }
    if let Some(rest) = trimmed.strip_prefix("```") {
        if let Some(inner) = rest.strip_suffix("```") {
            return inner.trim().to_string();
        }
    }
    trimmed.to_string()
}

pub fn normalize_mood(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "happy" | "warm" | "excited" | "hype" => "happy",
        "flirty" | "teasing" | "playful" => "flirty",
        "annoyed" | "petty" | "irritated" => "annoyed",
        "angry" | "furious" | "mad" => "angry",
        "nervous" | "anxious" | "worried" => "nervous",
        "sad" | "vulnerable" | "hurt" => "sad",
        "smug" | "confident" | "cocky" => "smug",
        "sleepy" | "tired" | "groggy" => "sleepy",
        _ => "neutral",
    }
    .to_string()
}

pub fn clamp_i64(v: i64, min: i64, max: i64) -> i64 {
    v.clamp(min, max)
}

pub fn clamp_f64(v: f64, min: f64, max: f64) -> f64 {
    v.clamp(min, max)
}

pub fn truncate_chars(s: &str, max: usize) -> String {
    let t = s.trim();
    if t.chars().count() <= max {
        t.to_string()
    } else {
        t.chars().take(max).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_think_block_before_json() {
        let raw = "<think>maybe {not json}</think>\n```json\n{\"reply\":\"hey\"}\n```";
        let v = extract_json_object(raw).unwrap();
        assert_eq!(v["reply"].as_str().unwrap(), "hey");
    }

    #[test]
    fn normalizes_mood_enum() {
        assert_eq!(normalize_mood("PETTY"), "annoyed");
        assert_eq!(normalize_mood("unknown"), "neutral");
    }
}

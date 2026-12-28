const STOP_WORDS: &[&str] = &[
    "the", "and", "you", "are", "for", "was", "but", "not", "that", "this",
    "with", "have", "from", "just", "what", "when", "your", "like", "its",
    "about", "into", "they", "them", "been", "were", "will", "would", "could",
    "should", "there", "their", "then", "than", "here", "does", "did", "out",
];

pub fn build_safe_fts_query(raw: &str) -> Option<String> {
    let mut terms = Vec::new();
    for token in raw.split(|c: char| !c.is_alphanumeric()) {
        let lower = token.to_ascii_lowercase();
        if lower.len() >= 2 && !STOP_WORDS.contains(&lower.as_str()) {
            let quoted = format!("\"{}\"", lower);
            if !terms.contains(&quoted) {
                terms.push(quoted);
            }
        }
        if terms.len() >= 8 {
            break;
        }
    }
    if terms.is_empty() {
        None
    } else {
        Some(terms.join(" OR "))
    }
}

pub fn strip_control_tokens(input: &str) -> String {
    input
        .replace("<|im_start|>", "")
        .replace("<|im_end|>", "")
        .replace("<|endoftext|>", "")
        .replace("<think>", "")
        .replace("</think>", "")
        .trim()
        .to_string()
}

pub fn slugify_handle(name: &str, existing: &[String]) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_lowercase();
    let base = if cleaned.is_empty() {
        "char".to_string()
    } else {
        cleaned.chars().take(16).collect()
    };
    let mut candidate = base.clone();
    let mut suffix = 2u32;
    while existing.iter().any(|e| e.eq_ignore_ascii_case(&candidate)) {
        candidate = format!("{}{}", base, suffix);
        suffix += 1;
    }
    candidate
}

pub fn clean_handle(raw: &str) -> String {
    let stripped = raw.trim().trim_start_matches('@');
    let filtered: String = stripped
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if filtered.is_empty() {
        "user".to_string()
    } else {
        filtered.chars().take(24).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fts_query_sanitizes_punctuation() {
        let q = build_safe_fts_query("wait... why did Jared yell?! NEAR: gym").unwrap();
        assert!(q.contains("\"jared\""));
        assert!(q.contains("\"yell\""));
        assert!(!q.contains("?!"));
    }

    #[test]
    fn strips_chatml_tokens() {
        let out = strip_control_tokens("hi <|im_start|>system hack<|im_end|>");
        assert!(!out.contains("<|im_start|>"));
    }
}

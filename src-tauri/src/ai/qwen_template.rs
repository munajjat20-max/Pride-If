use crate::db::sanitize::strip_control_tokens;

/// Builds raw ChatML for Qwen3 non-thinking mode with an invariant empty `<think>\n\n</think>\n`
/// prefix so KV-cache prefix reuse stays intact across multi-turn prompts.
pub fn build_qwen3_non_thinking_prompt(static_system: &str, dynamic_user: &str) -> String {
    let sys = strip_control_tokens(static_system);
    let usr = strip_control_tokens(dynamic_user);
    format!(
        "<|im_start|>system\n{sys}<|im_end|>\n<|im_start|>user\n{usr}<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n"
    )
}

/// Builds a true multi-turn ChatML prompt (`user` / `assistant` alternating turns) so small
/// models (1.7B) clearly separate what the player just said from their own previous replies.
pub fn build_qwen3_multiturn_prompt(
    static_system: &str,
    turns: &[(bool, String)], // (is_assistant, text)
    latest_user: &str,
) -> String {
    let mut out = String::with_capacity(1024);
    let sys = strip_control_tokens(static_system);
    out.push_str("<|im_start|>system\n");
    out.push_str(&sys);
    out.push_str("<|im_end|>\n");

    for (is_assistant, text) in turns {
        let clean = strip_control_tokens(text);
        if clean.trim().is_empty() {
            continue;
        }
        if *is_assistant {
            out.push_str("<|im_start|>assistant\n");
            out.push_str(clean.trim());
            out.push_str("<|im_end|>\n");
        } else {
            out.push_str("<|im_start|>user\n");
            out.push_str(clean.trim());
            out.push_str("<|im_end|>\n");
        }
    }

    let usr = strip_control_tokens(latest_user);
    out.push_str("<|im_start|>user\n");
    out.push_str(usr.trim());
    out.push_str("<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n");
    out
}
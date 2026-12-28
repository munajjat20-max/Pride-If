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

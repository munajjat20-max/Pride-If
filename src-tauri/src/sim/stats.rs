pub fn difficulty_multiplier(difficulty: &str) -> f64 {
    match difficulty {
        "Chill" => 0.7,
        "Chaos" => 1.4,
        _ => 1.0,
    }
}

pub fn deterministic_roll(seed: i64, low: f64, high: f64) -> f64 {
    let mut x = (seed as u64).wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    x ^= x >> 33;
    let frac = ((x % 10_000) as f64) / 10_000.0;
    low + (high - low) * frac
}

pub fn compute_post_engagement(followers: i64, aura: f64, mood: &str, seed: i64) -> (i64, i64) {
    let base_reach = (followers.max(10) as f64).powf(0.72) * 0.48;
    let aura_mult = 0.65 + (aura.clamp(0.0, 100.0) / 100.0) * 1.15;
    let mood_mult = match mood {
        "drama" | "controversial" | "petty" | "gossip" => 1.45,
        "flirty" | "hype" => 1.25,
        "sad" | "vulnerable" => 1.15,
        _ => 1.0,
    };
    let jitter = deterministic_roll(seed, 0.78, 1.35);
    let likes = (base_reach * aura_mult * mood_mult * jitter).round().max(1.0) as i64;
    let reposts = ((likes as f64) * deterministic_roll(seed + 7, 0.04, 0.14)).round() as i64;
    (likes, reposts)
}

pub fn derive_relationship_label(affinity: i64, trust: i64, tension: i64, romance: &str) -> &'static str {
    if romance == "dating" {
        "Dating"
    } else if romance == "crush" && affinity >= 35 {
        "Crush"
    } else if affinity >= 70 && trust >= 60 {
        "Close Friend"
    } else if affinity >= 40 && trust >= 30 {
        "Friend"
    } else if affinity <= -50 && tension >= 60 {
        "Bitter Rival"
    } else if affinity <= -25 {
        "Rival"
    } else if tension >= 65 && affinity >= 10 {
        "Complicated"
    } else {
        "Acquaintance"
    }
}

pub fn starting_relation_values(label: &str) -> (i64, i64, i64, &'static str) {
    match label {
        "Best Friend" | "Close Friend" => (75, 70, 10, "none"),
        "Friend" => (45, 40, 12, "none"),
        "Crush" => (50, 35, 30, "crush"),
        "Dating" => (80, 72, 18, "dating"),
        "Rival" => (-35, -20, 62, "none"),
        "Ex" => (-10, -15, 70, "ex"),
        "Stranger" => (0, 0, 5, "none"),
        _ => (10, 8, 10, "none"),
    }
}

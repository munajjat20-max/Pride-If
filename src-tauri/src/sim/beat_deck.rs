//! Condition-driven Story Director Beat Deck (Part 5.5).
//!
//! Small 1B–4B models produce dramatically better plots when Rust selects a fitting,
//! condition-checked narrative beat and the LLM only words the character reaction.

use crate::models::ClockState;

#[derive(Debug, Clone)]
pub struct DirectorBeat {
    pub id: &'static str,
    pub title: &'static str,
    pub description_tpl: &'static str,
    pub location: &'static str,
    pub min_day: i64,
    pub min_tension: i64,
    pub min_affinity: i64,
    pub night_only: bool,
}

pub const BEAT_DECK: &[DirectorBeat] = &[
    DirectorBeat {
        id: "late_checkin",
        title: "Late-Night Check-In",
        description_tpl: "{npc} is still awake and sends a surprisingly honest message before sleep.",
        location: "Online / DM",
        min_day: 1,
        min_tension: 0,
        min_affinity: 10,
        night_only: true,
    },
    DirectorBeat {
        id: "timeline_subtweet",
        title: "Vague Subtweet",
        description_tpl: "{npc} posts something vague that obviously references recent tension.",
        location: "Public Feed",
        min_day: 1,
        min_tension: 25,
        min_affinity: -100,
        night_only: false,
    },
    DirectorBeat {
        id: "screenshot_rumor",
        title: "Cropped Screenshot",
        description_tpl: "A cropped chat screenshot hits the group and {npc} wants to know the real story.",
        location: "Group Chat",
        min_day: 2,
        min_tension: 40,
        min_affinity: -100,
        night_only: false,
    },
    DirectorBeat {
        id: "coffee_truce",
        title: "Quiet Truce",
        description_tpl: "{npc} offers an unexpected coffee meetup to clear the air face-to-face.",
        location: "Corner Cafe",
        min_day: 2,
        min_tension: 30,
        min_affinity: 15,
        night_only: false,
    },
    DirectorBeat {
        id: "public_callout",
        title: "Public Callout",
        description_tpl: "Tension boils over — {npc} challenges the narrative right on the timeline.",
        location: "Main Courtyard",
        min_day: 3,
        min_tension: 55,
        min_affinity: -100,
        night_only: false,
    },
    DirectorBeat {
        id: "secret_confession",
        title: "Unfiltered Confession",
        description_tpl: "After hours, {npc} admits something they haven't told anyone else in the circle.",
        location: "Rooftop",
        min_day: 3,
        min_tension: 20,
        min_affinity: 35,
        night_only: true,
    },
    DirectorBeat {
        id: "broken_promise",
        title: "Missed Plan Fallout",
        description_tpl: "Everyone remembers who bailed last time — {npc} brings receipts.",
        location: "Central Plaza",
        min_day: 4,
        min_tension: 45,
        min_affinity: -100,
        night_only: false,
    },
    DirectorBeat {
        id: "surprise_invite",
        title: "Private After-Hours Invite",
        description_tpl: "{npc} drops a last-minute invite to a small hangout only a few people know about.",
        location: "After-Hours Lounge",
        min_day: 4,
        min_tension: 10,
        min_affinity: 25,
        night_only: true,
    },
    DirectorBeat {
        id: "shifting_alliance",
        title: "Shifting Alliances",
        description_tpl: "Two unexpected people are seen talking privately, and {npc} starts connecting dots.",
        location: "Main Hall",
        min_day: 5,
        min_tension: 50,
        min_affinity: -100,
        night_only: false,
    },
    DirectorBeat {
        id: "confrontation_peak",
        title: "Breaking Point",
        description_tpl: "All the rumors, side-taking, and unspoken tension collide around {npc} tonight.",
        location: "Main Venue",
        min_day: 6,
        min_tension: 70,
        min_affinity: -100,
        night_only: false,
    },
    DirectorBeat {
        id: "rainy_detour",
        title: "Unexpected Detour",
        description_tpl: "Bad timing forces an unplanned pause with {npc} where small talk stops working.",
        location: "Covered Walkway",
        min_day: 2,
        min_tension: 15,
        min_affinity: 0,
        night_only: false,
    },
    DirectorBeat {
        id: "loyal_backup",
        title: "Someone Has Your Back",
        description_tpl: "When rumors heat up, {npc} quietly steps in to defend you in front of everyone.",
        location: "Public Feed",
        min_day: 3,
        min_tension: 35,
        min_affinity: 40,
        night_only: false,
    },
];

pub fn pick_next_beat(
    clock: &ClockState,
    tension: i64,
    affinity: i64,
    npc_name: &str,
    seed: usize,
) -> Option<(String, String, String)> {
    let is_night = clock.hour >= 20 || clock.hour < 6;
    let eligible: Vec<&DirectorBeat> = BEAT_DECK
        .iter()
        .filter(|b| {
            clock.game_day >= b.min_day
                && tension >= b.min_tension
                && affinity >= b.min_affinity
                && (!b.night_only || is_night)
        })
        .collect();
    if eligible.is_empty() {
        return None;
    }
    let chosen = eligible[seed % eligible.len()];
    Some((
        chosen.title.to_string(),
        chosen.description_tpl.replace("{npc}", npc_name),
        chosen.location.to_string(),
    ))
}

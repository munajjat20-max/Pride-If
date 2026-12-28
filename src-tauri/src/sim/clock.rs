use chrono::{Datelike, Duration, NaiveDateTime, Timelike, Weekday};
use rusqlite::{params, Connection};

use crate::error::AppResult;
use crate::models::ClockState;

pub fn parse_start(iso: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(iso, "%Y-%m-%dT%H:%M:%S")
        .or_else(|_| NaiveDateTime::parse_from_str(iso, "%Y-%m-%dT%H:%M"))
        .unwrap_or_else(|_| {
            NaiveDateTime::parse_from_str("2026-09-07T07:30:00", "%Y-%m-%dT%H:%M:%S").unwrap()
        })
}

pub fn slot_name_for_hour(hour: u32) -> &'static str {
    match hour {
        5..=7 => "Early Morning",
        8..=11 => "Morning",
        12..=13 => "Midday",
        14..=17 => "Afternoon",
        18..=21 => "Evening",
        22..=23 | 0..=1 => "Late Night",
        _ => "Dead of Night",
    }
}

pub fn short_weekday(w: Weekday) -> &'static str {
    match w {
        Weekday::Mon => "Mon",
        Weekday::Tue => "Tue",
        Weekday::Wed => "Wed",
        Weekday::Thu => "Thu",
        Weekday::Fri => "Fri",
        Weekday::Sat => "Sat",
        Weekday::Sun => "Sun",
    }
}

pub fn full_weekday(w: Weekday) -> &'static str {
    match w {
        Weekday::Mon => "Monday",
        Weekday::Tue => "Tuesday",
        Weekday::Wed => "Wednesday",
        Weekday::Thu => "Thursday",
        Weekday::Fri => "Friday",
        Weekday::Sat => "Saturday",
        Weekday::Sun => "Sunday",
    }
}

pub fn short_month(month: u32) -> &'static str {
    match month {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        _ => "Dec",
    }
}

pub fn compute_clock(start_iso: &str, elapsed_minutes: i64, weather: &str) -> ClockState {
    let start_dt = parse_start(start_iso);
    let current_dt = start_dt + Duration::minutes(elapsed_minutes.max(0));
    let game_day = (current_dt.date() - start_dt.date()).num_days() + 1;
    let wd = current_dt.weekday();
    let is_weekend = matches!(wd, Weekday::Sat | Weekday::Sun);
    let hour = current_dt.hour();
    let minute = current_dt.minute();
    let short_wd = short_weekday(wd);
    let short_time = format!("{:02}:{:02}", hour, minute);
    let display_label = format!("Day {} · {} {}", game_day, short_wd, short_time);
    let date_header = format!(
        "{}, {} {}",
        full_weekday(wd),
        short_month(current_dt.month()),
        current_dt.day()
    );
    ClockState {
        start_iso: start_dt.format("%Y-%m-%dT%H:%M:%S").to_string(),
        current_iso: current_dt.format("%Y-%m-%dT%H:%M:%S").to_string(),
        elapsed_minutes: elapsed_minutes.max(0),
        game_day,
        weekday: short_wd.to_string(),
        is_weekend,
        hour,
        minute,
        slot_name: slot_name_for_hour(hour).to_string(),
        weather: weather.to_string(),
        display_label,
        short_time,
        date_header,
    }
}

pub fn current_clock(conn: &Connection) -> AppResult<ClockState> {
    let (start_iso, elapsed, weather): (String, i64, String) = conn.query_row(
        "SELECT start_iso, elapsed_minutes, weather FROM story_meta LIMIT 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    Ok(compute_clock(&start_iso, elapsed, &weather))
}

pub fn roll_weather(seed_day: i64) -> &'static str {
    let options = ["Clear", "Overcast", "Clear", "Rain", "Breezy", "Clear", "Storm"];
    let idx = (seed_day.abs() * 37 + 13) as usize % options.len();
    options[idx]
}

pub fn set_elapsed_minutes(conn: &Connection, new_elapsed: i64, now_real: i64) -> AppResult<ClockState> {
    let (start_iso, old_elapsed, old_weather): (String, i64, String) = conn.query_row(
        "SELECT start_iso, elapsed_minutes, weather FROM story_meta LIMIT 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let clamped = new_elapsed.max(old_elapsed);
    let old_clock = compute_clock(&start_iso, old_elapsed, &old_weather);
    let provisional = compute_clock(&start_iso, clamped, &old_weather);
    let weather = if provisional.game_day > old_clock.game_day {
        roll_weather(provisional.game_day).to_string()
    } else {
        old_weather
    };
    conn.execute(
        "UPDATE story_meta SET elapsed_minutes = ?1, weather = ?2, updated_at_real = ?3",
        params![clamped, weather, now_real],
    )?;
    Ok(compute_clock(&start_iso, clamped, &weather))
}

pub fn minutes_until_next_slot(clock: &ClockState) -> i64 {
    let mod_min = (clock.hour * 60 + clock.minute) as i64;
    let next_boundary = if mod_min < 5 * 60 {
        5 * 60
    } else if mod_min < 8 * 60 {
        8 * 60
    } else if mod_min < 12 * 60 {
        12 * 60
    } else if mod_min < 14 * 60 {
        14 * 60
    } else if mod_min < 18 * 60 {
        18 * 60
    } else if mod_min < 22 * 60 {
        22 * 60
    } else {
        24 * 60 + 8 * 60
    };
    (next_boundary - mod_min).max(15)
}

pub fn minutes_until_morning_8am(clock: &ClockState) -> i64 {
    let mod_min = (clock.hour * 60 + clock.minute) as i64;
    if mod_min < 8 * 60 {
        (8 * 60 - mod_min).max(15)
    } else {
        24 * 60 - mod_min + 8 * 60
    }
}

pub fn format_relative_minutes(delta_min: i64) -> String {
    let d = delta_min.max(0);
    if d < 1 {
        "now".to_string()
    } else if d < 60 {
        format!("{}m", d)
    } else if d < 24 * 60 {
        format!("{}h", d / 60)
    } else {
        format!("{}d", d / (24 * 60))
    }
}

pub fn real_unix_now() -> i64 {
    chrono::Utc::now().timestamp()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_rolls_over_at_midnight() {
        let c1 = compute_clock("2026-09-07T23:45:00", 0, "Clear");
        let c2 = compute_clock("2026-09-07T23:45:00", 20, "Clear");
        assert_eq!(c1.game_day, 1);
        assert_eq!(c2.game_day, 2);
        assert_eq!(c2.weekday, "Tue");
        assert_eq!(c2.short_time, "00:05");
    }
}

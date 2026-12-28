use rusqlite::{params, Connection};

use crate::error::AppResult;
use crate::models::{ClockState, ScheduleSlotView};

pub fn seed_routine_for_character(conn: &Connection, char_id: &str, preset: &str) -> AppResult<()> {
    let slots: Vec<(&str, i64, i64, &str, &str, &str)> = match preset {
        "Night Owl" => vec![
            ("weekday", 0, 120, "Late hangout", "online", "Room"),
            ("weekday", 120, 570, "Asleep", "asleep", "Bedroom"),
            ("weekday", 570, 840, "Classes", "busy", "Campus"),
            ("weekday", 840, 1440, "Free / Online", "online", "Downtown"),
            ("weekend", 0, 180, "Gaming / Chatting", "online", "Room"),
            ("weekend", 180, 660, "Asleep", "asleep", "Bedroom"),
            ("weekend", 660, 1440, "Free / Online", "online", "Cafe"),
        ],
        "Athlete" => vec![
            ("weekday", 0, 390, "Asleep", "asleep", "Bedroom"),
            ("weekday", 390, 480, "Morning Run", "busy", "Track"),
            ("weekday", 480, 720, "Classes", "busy", "Campus"),
            ("weekday", 720, 840, "Lunch Break", "online", "Cafeteria"),
            ("weekday", 840, 1080, "Team Practice", "busy", "Gym"),
            ("weekday", 1080, 1380, "Free / Online", "online", "Home"),
            ("weekday", 1380, 1440, "Asleep", "asleep", "Bedroom"),
            ("weekend", 0, 480, "Asleep", "asleep", "Bedroom"),
            ("weekend", 480, 660, "Gym Session", "busy", "Gym"),
            ("weekend", 660, 1410, "Free / Online", "online", "Out"),
            ("weekend", 1410, 1440, "Asleep", "asleep", "Bedroom"),
        ],
        "Early Bird" => vec![
            ("weekday", 0, 360, "Asleep", "asleep", "Bedroom"),
            ("weekday", 360, 480, "Morning Coffee", "online", "Home"),
            ("weekday", 480, 960, "Classes / Work", "busy", "Campus"),
            ("weekday", 960, 1320, "Free / Online", "online", "Library"),
            ("weekday", 1320, 1440, "Asleep", "asleep", "Bedroom"),
            ("weekend", 0, 420, "Asleep", "asleep", "Bedroom"),
            ("weekend", 420, 1320, "Free / Online", "online", "Park"),
            ("weekend", 1320, 1440, "Asleep", "asleep", "Bedroom"),
        ],
        "Always Online" => vec![
            ("weekday", 0, 1440, "Online", "online", "Everywhere"),
            ("weekend", 0, 1440, "Online", "online", "Everywhere"),
        ],
        _ => vec![
            // Student default
            ("weekday", 0, 450, "Asleep", "asleep", "Bedroom"),
            ("weekday", 450, 510, "Getting Ready", "online", "Home"),
            ("weekday", 510, 720, "Classes", "busy", "Campus"),
            ("weekday", 720, 810, "Lunch", "online", "Cafeteria"),
            ("weekday", 810, 960, "Classes", "busy", "Campus"),
            ("weekday", 960, 1380, "Free / Online", "online", "Campus / Home"),
            ("weekday", 1380, 1440, "Asleep", "asleep", "Bedroom"),
            ("weekend", 0, 540, "Asleep", "asleep", "Bedroom"),
            ("weekend", 540, 1440, "Free / Online", "online", "Downtown"),
        ],
    };

    for (day_kind, start_m, end_m, activity, avail, loc) in slots {
        conn.execute(
            "INSERT INTO npc_schedules (character_id, day_kind, start_minute_of_day, end_minute_of_day, activity, availability, location)
             VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![char_id, day_kind, start_m, end_m, activity, avail, loc],
        )?;
    }
    Ok(())
}

pub struct LiveAvailability {
    pub availability: String,
    pub activity: String,
    pub location: String,
    pub next_change_time: String,
    pub minutes_until_free: i64,
}

pub fn format_min_of_day(m: i64) -> String {
    let wrapped = m.rem_euclid(1440);
    format!("{:02}:{:02}", wrapped / 60, wrapped % 60)
}

pub fn get_live_availability(
    conn: &Connection,
    char_id: &str,
    clock: &ClockState,
) -> LiveAvailability {
    let day_kind = if clock.is_weekend { "weekend" } else { "weekday" };
    let mod_min = (clock.hour * 60 + clock.minute) as i64;
    let res = conn.query_row(
        "SELECT activity, availability, location, end_minute_of_day
         FROM npc_schedules
         WHERE character_id = ?1 AND day_kind = ?2 AND start_minute_of_day <= ?3 AND end_minute_of_day > ?3
         LIMIT 1",
        params![char_id, day_kind, mod_min],
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        },
    );
    match res {
        Ok((activity, availability, location, end_m)) => {
            let until = (end_m - mod_min).max(1);
            LiveAvailability {
                availability,
                activity,
                location,
                next_change_time: format_min_of_day(end_m),
                minutes_until_free: until,
            }
        }
        Err(_) => LiveAvailability {
            availability: "online".to_string(),
            activity: "Free".to_string(),
            location: "Unknown".to_string(),
            next_change_time: "00:00".to_string(),
            minutes_until_free: 0,
        },
    }
}

pub fn list_schedule_slots(conn: &Connection, char_id: &str) -> AppResult<Vec<ScheduleSlotView>> {
    let mut stmt = conn.prepare(
        "SELECT day_kind, start_minute_of_day, end_minute_of_day, activity, availability, location
         FROM npc_schedules WHERE character_id = ?1 ORDER BY day_kind DESC, start_minute_of_day ASC",
    )?;
    let mut out = Vec::new();
    let rows = stmt.query_map(params![char_id], |r| {
        let s: i64 = r.get(1)?;
        let e: i64 = r.get(2)?;
        Ok(ScheduleSlotView {
            day_kind: r.get(0)?,
            start_label: format_min_of_day(s),
            end_label: format_min_of_day(e),
            activity: r.get(3)?,
            availability: r.get(4)?,
            location: r.get(5)?,
        })
    })?;
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

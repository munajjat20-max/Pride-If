use rusqlite::{params, Connection};
use tauri::State;

use crate::ai::engine::{
    evaluate_arc_progress, generate_blank_slate_profile, generate_dm_reply, generate_post_reply,
    generate_social_post, DmGenInput,
};
use crate::commands::clock::run_advance_time_inner;
use crate::db::memory::{
    format_memories_for_prompt, insert_memory, record_raw_event, retrieve_scored_memories, NewMemory,
};
use crate::db::sanitize::strip_control_tokens;
use crate::error::{AppError, AppResult};
use crate::models::{
    DmMessageView, DmSendResult, DmThreadView, NotificationView, PostActionResult, PostReplyView,
    PostView, ReplyActionResult,
};
use crate::sim::arcs::check_and_advance_beat;
use crate::sim::clock::{
    compute_clock, current_clock, format_relative_minutes, real_unix_now, set_elapsed_minutes,
};
use crate::sim::consolidation::{collect_blank_slate_context, commit_blank_slate_profile};
use crate::sim::director::get_recent_post_openers;
use crate::sim::epistemic::{fanout_public_memory, maybe_leak_rumor};
use crate::sim::schedules::get_live_availability;
use crate::sim::stats::{compute_post_engagement, derive_relationship_label};
use crate::state::AppState;

fn fetch_replies_for_post(conn: &Connection, post_id: i64) -> AppResult<Vec<PostReplyView>> {
    let mut stmt = conn.prepare(
        "SELECT r.id, r.post_id, r.author_id, c.name, c.handle, c.is_verified, c.gender_type,
                r.content, r.game_day, r.game_time_label, r.created_at_min, r.likes_count
         FROM post_replies r
         JOIN characters c ON c.id = r.author_id
         WHERE r.post_id = ?1
         ORDER BY r.id ASC",
    )?;
    let mut out = Vec::new();
    let rows = stmt.query_map(params![post_id], |r| {
        let verified: i64 = r.get(5)?;
        Ok(PostReplyView {
            id: r.get(0)?,
            post_id: r.get(1)?,
            author_id: r.get(2)?,
            author_name: r.get(3)?,
            author_handle: r.get(4)?,
            author_verified: verified == 1,
            author_gender: r.get(6)?,
            content: r.get(7)?,
            game_day: r.get(8)?,
            game_time_label: r.get(9)?,
            created_at_min: r.get(10)?,
            likes_count: r.get(11)?,
        })
    })?;
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn query_posts(
    conn: &Connection,
    author_filter: Option<&str>,
    limit: i64,
) -> AppResult<Vec<PostView>> {
    let clock = current_clock(conn)?;
    let mut posts_raw = Vec::new();
    let sql = if author_filter.is_some() {
        "SELECT p.id, p.author_id, c.name, c.handle, c.is_verified, c.gender_type,
                p.content, p.mood, p.topic_tag, p.game_day, p.game_time_label,
                p.created_at_min, p.likes_count, p.reposts_count,
                p.is_bookmarked, p.is_player_liked, p.is_player_reposted, p.is_gossip_post
         FROM posts p
         JOIN characters c ON c.id = p.author_id
         WHERE p.author_id = ?1
         ORDER BY p.id DESC LIMIT ?2"
    } else {
        "SELECT p.id, p.author_id, c.name, c.handle, c.is_verified, c.gender_type,
                p.content, p.mood, p.topic_tag, p.game_day, p.game_time_label,
                p.created_at_min, p.likes_count, p.reposts_count,
                p.is_bookmarked, p.is_player_liked, p.is_player_reposted, p.is_gossip_post
         FROM posts p
         JOIN characters c ON c.id = p.author_id
         ORDER BY p.id DESC LIMIT ?1"
    };

    let mut stmt = conn.prepare(sql)?;
    let map_fn = |r: &rusqlite::Row<'_>| -> rusqlite::Result<PostView> {
        let created_min: i64 = r.get(11)?;
        Ok(PostView {
            id: r.get(0)?,
            author_id: r.get(1)?,
            author_name: r.get(2)?,
            author_handle: r.get(3)?,
            author_verified: r.get::<_, i64>(4)? == 1,
            author_gender: r.get(5)?,
            content: r.get(6)?,
            mood: r.get(7)?,
            topic_tag: r.get(8)?,
            game_day: r.get(9)?,
            game_time_label: r.get(10)?,
            created_at_min: created_min,
            relative_label: format_relative_minutes(clock.elapsed_minutes - created_min),
            likes_count: r.get(12)?,
            reposts_count: r.get(13)?,
            reply_count: 0,
            is_bookmarked: r.get::<_, i64>(14)? == 1,
            is_player_liked: r.get::<_, i64>(15)? == 1,
            is_player_reposted: r.get::<_, i64>(16)? == 1,
            is_gossip_post: r.get::<_, i64>(17)? == 1,
            latest_reply: None,
            replies: Vec::new(),
        })
    };

    if let Some(aid) = author_filter {
        let rows = stmt.query_map(params![aid, limit], map_fn)?;
        for row in rows {
            posts_raw.push(row?);
        }
    } else {
        let rows = stmt.query_map(params![limit], map_fn)?;
        for row in rows {
            posts_raw.push(row?);
        }
    }

    for post in &mut posts_raw {
        let reps = fetch_replies_for_post(conn, post.id)?;
        post.reply_count = reps.len() as i64;
        post.latest_reply = reps.last().cloned();
        post.replies = reps;
    }
    Ok(posts_raw)
}

#[tauri::command]
pub fn get_feed(state: State<'_, AppState>, limit: Option<i64>) -> AppResult<Vec<PostView>> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    query_posts(&active.conn, None, limit.unwrap_or(40).clamp(1, 100))
}

#[tauri::command]
pub fn create_post(
    state: State<'_, AppState>,
    content: String,
    topic_tag: Option<String>,
) -> AppResult<PostActionResult> {
    let clean_text = strip_control_tokens(&content);
    if clean_text.is_empty() {
        return Err(AppError::Validation("Post content cannot be empty.".into()));
    }
    let settings = state
        .settings
        .lock()
        .map_err(|_| AppError::Engine("Lock poisoned".into()))?
        .clone();

    // Phase 1: insert post, fan out public memory, gather reactor NPC context
    let (
        story_id,
        story_title,
        clock,
        post_id,
        ev_id,
        player_id,
        player_handle,
        reactor_info,
        active_beat_info,
        blank_ctx,
    ) = {
        let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
        let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
        let conn = &active.conn;

        let old_clock = current_clock(conn)?;
        let clock = set_elapsed_minutes(conn, old_clock.elapsed_minutes + 15, real_unix_now())?;
        let story_title: String = conn.query_row("SELECT title FROM story_meta LIMIT 1", [], |r| r.get(0))?;
        let (player_id, player_handle, followers, aura): (String, String, i64, f64) = conn.query_row(
            "SELECT id, handle, followers, aura FROM characters WHERE is_player = 1 LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;

        let (likes, reposts) = compute_post_engagement(followers, aura, "drama", clock.elapsed_minutes);
        conn.execute(
            "INSERT INTO posts (author_id, content, mood, topic_tag, game_day, game_time_label, created_at_min, likes_count, reposts_count, is_gossip_post)
             VALUES (?1,?2,'neutral',?3,?4,?5,?6,?7,?8,0)",
            params![
                player_id,
                clean_text,
                topic_tag.as_deref().unwrap_or("post"),
                clock.game_day,
                clock.display_label,
                clock.elapsed_minutes,
                likes,
                reposts
            ],
        )?;
        let post_id = conn.last_insert_rowid();

        let ev_id = record_raw_event(
            conn,
            &clock,
            "post",
            Some(&player_id),
            "public",
            Some("Feed"),
            &serde_json::json!({ "post_id": post_id, "content": clean_text }).to_string(),
        )?;

        fanout_public_memory(
            conn,
            &player_id,
            None,
            &clock,
            "Feed",
            5,
            Some(ev_id),
            "post",
            &format!("@{} posted: {}", player_handle, clean_text),
        )?;

        let reactor: Option<(String, String, String, String)> = conn
            .query_row(
                "SELECT id, name, handle, behavior FROM characters WHERE is_player = 0 ORDER BY last_posted_min ASC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .ok();
        let reactor_info = if let Some((rid, rname, rhandle, rbeh)) = reactor {
            let scored = retrieve_scored_memories(conn, &rid, &clean_text, clock.elapsed_minutes, 3)?;
            let block = format_memories_for_prompt(&scored);
            Some((rid, rname, rhandle, rbeh, block))
        } else {
            None
        };

        conn.execute("UPDATE story_meta SET player_action_count = player_action_count + 1", [])?;
        let active_beat_info: Option<(String, String)> = conn
            .query_row(
                "SELECT title, objective_text FROM beats WHERE status = 'active' LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();
        let blank_ctx = collect_blank_slate_context(conn)?;

        (
            active.story_id.clone(),
            story_title,
            clock,
            post_id,
            ev_id,
            player_id,
            player_handle,
            reactor_info,
            active_beat_info,
            blank_ctx,
        )
    };

    // Phase 2: call LLM outside DB Mutex
    let mut engine_source = "offline_sim".to_string();
    let mut last_latency = None;
    let mut last_error = None;

    let reply_out = reactor_info.as_ref().map(|(_, rname, rhandle, rbeh, mem_block)| {
        let res = generate_post_reply(
            &settings,
            &story_title,
            rname,
            rhandle,
            rbeh,
            &player_handle,
            &clean_text,
            mem_block,
            &clock,
        );
        engine_source = res.meta.source.clone();
        last_latency = res.meta.latency_ms;
        last_error = res.meta.error.clone();
        res
    });

    let arc_eval = active_beat_info.as_ref().map(|(bt, obj)| {
        evaluate_arc_progress(
            &settings,
            bt,
            obj,
            &format!("@{} posted on the timeline: {}", player_handle, clean_text),
            8,
        )
    });

    let blank_update = blank_ctx.map(|ctx| {
        let text = generate_blank_slate_profile(&settings, &ctx.recent_actions, &ctx.fallback_profile);
        (ctx.player_id, text)
    });

    state.record_telemetry(&engine_source, last_latency, last_error);

    // Phase 3: commit reply, stats, memory, arc advance
    let cp_dir = state.checkpoints_dir(&story_id);
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let conn = &active.conn;

    if let (Some((rid, rname, _, _, _)), Some(rep)) = (reactor_info, reply_out) {
        conn.execute(
            "INSERT INTO post_replies (post_id, author_id, content, game_day, game_time_label, created_at_min, likes_count)
             VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![post_id, rid, rep.reply, clock.game_day, clock.display_label, clock.elapsed_minutes + 2, 8],
        )?;
        let actors = serde_json::to_string(&vec![rname.clone()])?;
        conn.execute(
            "INSERT INTO notifications (kind, actor_names_json, target_post_id, preview_text, game_day, game_time_label, created_at_min, is_read)
             VALUES ('reply', ?1, ?2, ?3, ?4, ?5, ?6, 0)",
            params![actors, post_id, format!("{}: {}", rname, rep.reply), clock.game_day, clock.display_label, clock.elapsed_minutes + 2],
        )?;
        conn.execute(
            "UPDATE characters SET aura = MIN(100.0, MAX(0.0, aura + ?1)), humor = MIN(100.0, MAX(0.0, humor + ?2)), followers = followers + 12 WHERE id = ?3",
            params![rep.aura_delta, rep.humor_delta, player_id],
        )?;
        conn.execute(
            "UPDATE relationships SET affinity = MIN(100, MAX(-100, affinity + ?1)) WHERE char_a_id = ?2 AND char_b_id = ?3",
            params![rep.affinity_delta, player_id, rid],
        )?;
        insert_memory(
            conn,
            NewMemory {
                owner_char_id: &rid,
                subject_char_id: Some(&player_id),
                clock: &clock,
                location: Some("Feed"),
                memory_kind: "episodic",
                visibility: "public",
                confidence: 1.0,
                importance: rep.importance,
                emotional_salience: 0.4,
                is_pinned: false,
                source_event_id: Some(ev_id),
                source_type: "reply",
                memory_text: &rep.memory_note,
            },
        )?;
    }

    if let Some((pid, text)) = blank_update {
        commit_blank_slate_profile(conn, &pid, &text)?;
    }

    let (delta_p, recap_b, trigger_alt) = match arc_eval {
        Some(ev) => (ev.delta_progress, ev.recap_bullet, ev.trigger_alt_path),
        None => (8, None, false),
    };
    let beat_advanced_to = check_and_advance_beat(
        conn,
        &cp_dir,
        &clock,
        delta_p,
        recap_b.as_deref(),
        trigger_alt,
    )?;

    let post = query_posts(conn, None, 1)?
        .into_iter()
        .next()
        .ok_or_else(|| AppError::NotFound("Created post missing".into()))?;

    Ok(PostActionResult {
        post,
        engine_source,
        beat_advanced_to,
    })
}

#[tauri::command]
pub fn reply_post(
    state: State<'_, AppState>,
    post_id: i64,
    content: String,
) -> AppResult<ReplyActionResult> {
    let clean_text = strip_control_tokens(&content);
    if clean_text.is_empty() {
        return Err(AppError::Validation("Reply cannot be empty.".into()));
    }
    let settings = state
        .settings
        .lock()
        .map_err(|_| AppError::Engine("Lock poisoned".into()))?
        .clone();

    // Phase 1
    let (
        story_id,
        story_title,
        clock,
        player_reply,
        player_id,
        player_handle,
        author_followup_ctx,
    ) = {
        let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
        let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
        let conn = &active.conn;

        let old_clock = current_clock(conn)?;
        let clock = set_elapsed_minutes(conn, old_clock.elapsed_minutes + 6, real_unix_now())?;
        let story_title: String = conn.query_row("SELECT title FROM story_meta LIMIT 1", [], |r| r.get(0))?;
        let (player_id, player_name, player_handle, player_gender): (String, String, String, String) =
            conn.query_row(
                "SELECT id, name, handle, gender_type FROM characters WHERE is_player = 1 LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )?;
        let (post_author_id, post_content): (String, String) = conn.query_row(
            "SELECT author_id, content FROM posts WHERE id = ?1",
            params![post_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;

        conn.execute(
            "INSERT INTO post_replies (post_id, author_id, content, game_day, game_time_label, created_at_min, likes_count)
             VALUES (?1,?2,?3,?4,?5,?6,1)",
            params![post_id, player_id, clean_text, clock.game_day, clock.display_label, clock.elapsed_minutes],
        )?;
        let reply_id = conn.last_insert_rowid();

        let ev_id = record_raw_event(
            conn,
            &clock,
            "reply",
            Some(&player_id),
            "public",
            Some("Reply Thread"),
            &serde_json::json!({ "post_id": post_id, "reply_id": reply_id, "content": clean_text }).to_string(),
        )?;

        fanout_public_memory(
            conn,
            &player_id,
            Some(&post_author_id),
            &clock,
            "Reply Thread",
            4,
            Some(ev_id),
            "reply",
            &format!("@{} replied on a post: {}", player_handle, clean_text),
        )?;

        conn.execute(
            "UPDATE characters SET humor = MIN(100.0, humor + 0.5), aura = MIN(100.0, aura + 0.3) WHERE id = ?1",
            params![player_id],
        )?;
        conn.execute("UPDATE story_meta SET player_action_count = player_action_count + 1", [])?;

        // Prepare NPC follow-up if replying to an awake NPC post
        let followup = if post_author_id != player_id {
            let avail = get_live_availability(conn, &post_author_id, &clock);
            if avail.availability != "asleep" {
                let row: Option<(String, String, String, String, String)> = conn
                    .query_row(
                        "SELECT id, name, handle, gender_type, behavior FROM characters WHERE id = ?1",
                        params![post_author_id],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
                    )
                    .ok();
                if let Some((aid, aname, ahandle, agender, abeh)) = row {
                    let mems = retrieve_scored_memories(conn, &aid, &clean_text, clock.elapsed_minutes, 3)?;
                    Some((aid, aname, ahandle, agender, abeh, format_memories_for_prompt(&mems), post_content))
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        let player_reply = PostReplyView {
            id: reply_id,
            post_id,
            author_id: player_id.clone(),
            author_name: player_name,
            author_handle: player_handle.clone(),
            author_verified: true,
            author_gender: player_gender,
            content: clean_text.clone(),
            game_day: clock.game_day,
            game_time_label: clock.display_label.clone(),
            created_at_min: clock.elapsed_minutes,
            likes_count: 1,
        };

        (active.story_id.clone(), story_title, clock, player_reply, player_id, player_handle, followup)
    };

    // Phase 2: optional NPC follow-up via LLM outside Mutex
    let mut engine_source = "offline_sim".to_string();
    let followup_out = author_followup_ctx.as_ref().map(|(_, aname, ahandle, _, abeh, mem_block, post_text)| {
        let context_text = format!("On your post \"{}\", @{} replied: {}", post_text, player_handle, clean_text);
        let res = generate_post_reply(
            &settings,
            &story_title,
            aname,
            ahandle,
            abeh,
            &player_handle,
            &context_text,
            mem_block,
            &clock,
        );
        engine_source = res.meta.source.clone();
        state.record_telemetry(&res.meta.source, res.meta.latency_ms, res.meta.error.clone());
        res
    });

    // Phase 3: commit
    let cp_dir = state.checkpoints_dir(&story_id);
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let conn = &active.conn;

    let npc_followup = if let (Some((aid, aname, ahandle, agender, _, _, _)), Some(rep)) =
        (author_followup_ctx, followup_out)
    {
        conn.execute(
            "INSERT INTO post_replies (post_id, author_id, content, game_day, game_time_label, created_at_min, likes_count)
             VALUES (?1,?2,?3,?4,?5,?6,3)",
            params![post_id, aid, rep.reply, clock.game_day, clock.display_label, clock.elapsed_minutes + 1],
        )?;
        let fid = conn.last_insert_rowid();
        let actors = serde_json::to_string(&vec![aname.clone()])?;
        conn.execute(
            "INSERT INTO notifications (kind, actor_names_json, target_post_id, preview_text, game_day, game_time_label, created_at_min, is_read)
             VALUES ('reply', ?1, ?2, ?3, ?4, ?5, ?6, 0)",
            params![actors, post_id, format!("{}: {}", aname, rep.reply), clock.game_day, clock.display_label, clock.elapsed_minutes + 1],
        )?;
        conn.execute(
            "UPDATE relationships SET affinity = MIN(100, MAX(-100, affinity + ?1)) WHERE char_a_id = ?2 AND char_b_id = ?3",
            params![rep.affinity_delta, player_id, aid],
        )?;
        Some(PostReplyView {
            id: fid,
            post_id,
            author_id: aid,
            author_name: aname,
            author_handle: ahandle,
            author_verified: true,
            author_gender: agender,
            content: rep.reply,
            game_day: clock.game_day,
            game_time_label: clock.display_label.clone(),
            created_at_min: clock.elapsed_minutes + 1,
            likes_count: 3,
        })
    } else {
        None
    };

    let beat_advanced_to = check_and_advance_beat(conn, &cp_dir, &clock, 6, None, false)?;

    Ok(ReplyActionResult {
        player_reply,
        npc_followup,
        engine_source,
        beat_advanced_to,
    })
}

#[tauri::command]
pub fn toggle_like(state: State<'_, AppState>, post_id: i64) -> AppResult<bool> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let liked: i64 = active.conn.query_row(
        "SELECT is_player_liked FROM posts WHERE id = ?1",
        params![post_id],
        |r| r.get(0),
    )?;
    let next = if liked == 1 { 0 } else { 1 };
    let delta = if next == 1 { 1 } else { -1 };
    active.conn.execute(
        "UPDATE posts SET is_player_liked = ?1, likes_count = MAX(0, likes_count + ?2) WHERE id = ?3",
        params![next, delta, post_id],
    )?;
    Ok(next == 1)
}

#[tauri::command]
pub fn toggle_repost(state: State<'_, AppState>, post_id: i64) -> AppResult<bool> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let rep: i64 = active.conn.query_row(
        "SELECT is_player_reposted FROM posts WHERE id = ?1",
        params![post_id],
        |r| r.get(0),
    )?;
    let next = if rep == 1 { 0 } else { 1 };
    let delta = if next == 1 { 1 } else { -1 };
    active.conn.execute(
        "UPDATE posts SET is_player_reposted = ?1, reposts_count = MAX(0, reposts_count + ?2) WHERE id = ?3",
        params![next, delta, post_id],
    )?;
    Ok(next == 1)
}

#[tauri::command]
pub fn toggle_bookmark(state: State<'_, AppState>, post_id: i64) -> AppResult<bool> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let bm: i64 = active.conn.query_row(
        "SELECT is_bookmarked FROM posts WHERE id = ?1",
        params![post_id],
        |r| r.get(0),
    )?;
    let next = if bm == 1 { 0 } else { 1 };
    active.conn.execute(
        "UPDATE posts SET is_bookmarked = ?1 WHERE id = ?2",
        params![next, post_id],
    )?;
    Ok(next == 1)
}

#[tauri::command]
pub fn list_dm_threads(
    state: State<'_, AppState>,
    search: Option<String>,
) -> AppResult<Vec<DmThreadView>> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let conn = &active.conn;
    let clock = current_clock(conn)?;
    let player_id: String = conn.query_row(
        "SELECT id FROM characters WHERE is_player = 1 LIMIT 1",
        [],
        |r| r.get(0),
    )?;
    let filter_lc = search.unwrap_or_default().trim().to_lowercase();

    let mut rows_data = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT t.id, t.npc_id, c.name, c.handle, c.is_verified, c.gender_type,
                    t.unread_count, t.last_message_min, t.last_preview, t.pending_reply_at_min,
                    COALESCE(r.label, 'Acquaintance')
             FROM dm_threads t
             JOIN characters c ON c.id = t.npc_id
             LEFT JOIN relationships r ON r.char_a_id = ?1 AND r.char_b_id = t.npc_id
             ORDER BY t.last_message_min DESC",
        )?;
        let rows = stmt.query_map(params![player_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)? == 1,
                r.get::<_, String>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, Option<i64>>(9)?,
                r.get::<_, String>(10)?,
            ))
        })?;
        for row in rows {
            rows_data.push(row?);
        }
    }

    let mut out = Vec::new();
    for (id, npc_id, npc_name, npc_handle, npc_verified, npc_gender, unread, last_min, preview, pending, rel_label) in rows_data {
        if !filter_lc.is_empty()
            && !npc_name.to_lowercase().contains(&filter_lc)
            && !preview.to_lowercase().contains(&filter_lc)
        {
            continue;
        }
        let avail = get_live_availability(conn, &npc_id, &clock);
        let c_last = compute_clock(&clock.start_iso, last_min, &clock.weather);
        let last_label = if c_last.game_day == clock.game_day {
            c_last.short_time
        } else {
            format!("{} {}", c_last.weekday, c_last.short_time)
        };
        out.push(DmThreadView {
            id,
            npc_id,
            npc_name,
            npc_handle,
            npc_verified,
            npc_gender,
            unread_count: unread,
            last_message_min: last_min,
            last_time_label: last_label,
            last_preview: preview,
            availability: avail.availability,
            activity: avail.activity,
            next_change_time: avail.next_change_time,
            pending_reply_at_min: pending,
            relationship_label: rel_label,
        });
    }
    Ok(out)
}

#[tauri::command]
pub fn start_dm_thread(state: State<'_, AppState>, npc_id: String) -> AppResult<String> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let clock = current_clock(&active.conn)?;
    let thread_id = format!("dm_{}", npc_id);
    active.conn.execute(
        "INSERT OR IGNORE INTO dm_threads (id, npc_id, unread_count, last_message_min, last_preview)
         VALUES (?1,?2,0,?3,'Start a conversation')",
        params![thread_id, npc_id, clock.elapsed_minutes],
    )?;
    Ok(thread_id)
}

#[tauri::command]
pub fn get_dm_messages(state: State<'_, AppState>, thread_id: String) -> AppResult<Vec<DmMessageView>> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let conn = &active.conn;
    let clock = current_clock(conn)?;
    conn.execute("UPDATE dm_threads SET unread_count = 0 WHERE id = ?1", params![thread_id])?;

    let mut stmt = conn.prepare(
        "SELECT m.id, m.thread_id, m.sender_id, c.is_player, c.name, m.content,
                m.delivery_state, m.game_day, m.game_time_label, m.created_at_min,
                m.memory_saved_label, m.memory_saved_id
         FROM dm_messages m
         JOIN characters c ON c.id = m.sender_id
         WHERE m.thread_id = ?1
         ORDER BY m.id ASC",
    )?;
    let mut out = Vec::new();
    let rows = stmt.query_map(params![thread_id], |r| {
        let created_min: i64 = r.get(9)?;
        let mc = compute_clock(&clock.start_iso, created_min, &clock.weather);
        Ok(DmMessageView {
            id: r.get(0)?,
            thread_id: r.get(1)?,
            sender_id: r.get(2)?,
            is_player: r.get::<_, i64>(3)? == 1,
            sender_name: r.get(4)?,
            content: r.get(5)?,
            delivery_state: r.get(6)?,
            game_day: r.get(7)?,
            game_time_label: r.get(8)?,
            date_header: mc.date_header,
            short_time: mc.short_time,
            created_at_min: created_min,
            memory_saved_label: r.get(10)?,
            memory_saved_id: r.get(11)?,
        })
    })?;
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

#[tauri::command]
pub fn send_dm(
    state: State<'_, AppState>,
    thread_id: String,
    content: String,
) -> AppResult<DmSendResult> {
    let clean_text = strip_control_tokens(&content);
    if clean_text.is_empty() {
        return Err(AppError::Validation("Message cannot be empty.".into()));
    }
    let settings = state
        .settings
        .lock()
        .map_err(|_| AppError::Engine("Lock poisoned".into()))?
        .clone();

    let (
        story_id,
        story_title,
        difficulty,
        player_id,
        player_handle,
        player_view,
        npc_id,
        npc_name,
        npc_handle,
        npc_gender,
        npc_desc,
        npc_behavior,
        affinity,
        trust,
        tension,
        romance_state,
        rel_label,
        clock,
        player_msg_view,
        memories_block,
        first_mem_hint,
        recent_history,
        asleep_breakthrough,
        delayed_note,
        active_beat_info,
        blank_ctx,
        story_direction_slice,
        rel_triangle_slice,
        player_action_count,
    ) = {
        let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
        let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
        let conn = &active.conn;

        let old_clock = current_clock(conn)?;
        let tick = 3 + ((clean_text.len() / 35) as i64).clamp(0, 4);
        let clock = set_elapsed_minutes(conn, old_clock.elapsed_minutes + tick, real_unix_now())?;

        let (story_title, difficulty): (String, String) = conn.query_row(
            "SELECT title, difficulty FROM story_meta LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let (player_id, player_name, player_handle, player_desc, is_blank, inferred): (
            String, String, String, String, i64, Option<String>,
        ) = conn.query_row(
            "SELECT id, name, handle, description, is_blank_slate, inferred_profile FROM characters WHERE is_player = 1 LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )?;
        let player_view = if is_blank == 1 {
            inferred.unwrap_or_else(|| "Unknown newcomer".into())
        } else {
            player_desc
        };

        let npc_id: String = conn.query_row(
            "SELECT npc_id FROM dm_threads WHERE id = ?1",
            params![thread_id],
            |r| r.get(0),
        )?;
        let (npc_name, npc_handle, npc_gender, npc_desc, npc_behavior): (
            String, String, String, String, String,
        ) = conn.query_row(
            "SELECT name, handle, gender_type, description, behavior FROM characters WHERE id = ?1",
            params![npc_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;
        let (affinity, trust, tension, romance_state, rel_label): (i64, i64, i64, String, String) = conn
            .query_row(
                "SELECT affinity, trust, tension, romance_state, label FROM relationships WHERE char_a_id = ?1 AND char_b_id = ?2",
                params![player_id, npc_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .unwrap_or((10, 8, 10, "none".into(), "Acquaintance".into()));

        let avail = get_live_availability(conn, &npc_id, &clock);
        let asleep_breakthrough = avail.availability == "asleep" && (tension >= 75 || affinity >= 80);
        let is_delayed = avail.availability == "asleep" && !asleep_breakthrough;

        let delivery = if is_delayed { "delivered" } else { "read" };
        conn.execute(
            "INSERT INTO dm_messages (thread_id, sender_id, content, delivery_state, game_day, game_time_label, created_at_min)
             VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![thread_id, player_id, clean_text, delivery, clock.game_day, clock.display_label, clock.elapsed_minutes],
        )?;
        let pmsg_id = conn.last_insert_rowid();

        record_raw_event(
            conn,
            &clock,
            "dm",
            Some(&player_id),
            "private_pair",
            Some("DM"),
            &serde_json::json!({ "thread_id": thread_id, "to": npc_id, "content": clean_text }).to_string(),
        )?;
        conn.execute("UPDATE story_meta SET player_action_count = player_action_count + 1", [])?;

        let player_msg_view = DmMessageView {
            id: pmsg_id,
            thread_id: thread_id.clone(),
            sender_id: player_id.clone(),
            is_player: true,
            sender_name: player_name,
            content: clean_text.clone(),
            delivery_state: delivery.to_string(),
            game_day: clock.game_day,
            game_time_label: clock.display_label.clone(),
            date_header: clock.date_header.clone(),
            short_time: clock.short_time.clone(),
            created_at_min: clock.elapsed_minutes,
            memory_saved_label: None,
            memory_saved_id: None,
        };

        if is_delayed {
            let wake_at = clock.elapsed_minutes + avail.minutes_until_free;
            conn.execute(
                "UPDATE dm_threads SET pending_reply_at_min = ?1, last_message_min = ?2, last_preview = ?3 WHERE id = ?4",
                params![wake_at, clock.elapsed_minutes, clean_text, thread_id],
            )?;
            let note = format!("{} is asleep until {}. Use Sleep or Wait to get their reply.", npc_name, avail.next_change_time);
            return Ok(DmSendResult {
                player_message: player_msg_view,
                npc_reply: None,
                clock,
                npc_status_note: Some(note),
                engine_source: "scheduled".to_string(),
                beat_advanced_to: None,
            });
        }

        let scored = retrieve_scored_memories(conn, &npc_id, &clean_text, clock.elapsed_minutes, 8)?;
        let dm_scored: Vec<_> = scored
            .into_iter()
            .filter(|m| m.source_type != "post")
            .collect();
        let memories_block = format_memories_for_prompt(&dm_scored);
        let first_mem_hint = dm_scored.iter().find(|m| !m.is_pinned).map(|m| m.memory_text.clone());

        let mut hist_lines = Vec::new();
        {
            let mut stmt = conn.prepare(
                "SELECT c.name, m.content FROM dm_messages m JOIN characters c ON c.id = m.sender_id
                 WHERE m.thread_id = ?1 ORDER BY m.id DESC LIMIT 14",
            )?;
            let rows = stmt.query_map(params![thread_id], |r| {
                Ok(format!("{}: {}", r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })?;
            for r in rows {
                hist_lines.push(r?);
            }
        }
        hist_lines.reverse();

        let delayed_note = if avail.availability == "busy" {
            Some(format!("Replying during {}", avail.activity))
        } else if asleep_breakthrough {
            Some("Woken up by message".to_string())
        } else {
            None
        };

        let active_beat_info: Option<(String, String)> = conn
            .query_row(
                "SELECT title, objective_text FROM beats WHERE status = 'active' LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();
        let player_action_count: i64 = conn
            .query_row("SELECT player_action_count FROM story_meta LIMIT 1", [], |r| r.get(0))
            .unwrap_or(0);
        // Only run blank slate profile update every 8th action to avoid wasting CPU passes
        let blank_ctx = if player_action_count % 8 == 0 {
            collect_blank_slate_context(conn)?
        } else {
            None
        };

        // Inject last 2 fired custom twists / active events into DM prompt (closed loop)
        let mut active_events = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT title, description FROM scheduled_events WHERE is_fired = 1 ORDER BY id DESC LIMIT 2",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok(format!("{}: {}", r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            }) {
                for r in rows.flatten() {
                    active_events.push(r);
                }
            }
        }
        let story_direction_slice = active_events.join(" | ");

        // Inject 1-hop relationship triangle edges touching this NPC
        let rel_edges = crate::db::relationships::fetch_prompt_edges(conn, &player_id, &npc_id, 6);
        let rel_triangle_slice = crate::db::relationships::format_prompt_edges_compact(&rel_edges);

        (
            active.story_id.clone(),
            story_title, difficulty, player_id, player_handle, player_view,
            npc_id, npc_name, npc_handle, npc_gender, npc_desc, npc_behavior,
            affinity, trust, tension, romance_state, rel_label, clock, player_msg_view,
            memories_block, first_mem_hint, hist_lines.join("\n"), asleep_breakthrough, delayed_note,
            active_beat_info, blank_ctx, story_direction_slice, rel_triangle_slice, player_action_count,
        )
    };

    // Phase 2: AI calls OUTSIDE DB Mutex
    let gen = generate_dm_reply(
        &settings,
        DmGenInput {
            story_title: &story_title,
            npc_name: &npc_name,
            npc_handle: &npc_handle,
            npc_gender: &npc_gender,
            npc_desc: &npc_desc,
            npc_behavior: &npc_behavior,
            player_handle: &player_handle,
            player_view: &player_view,
            relation_label: &rel_label,
            affinity,
            trust,
            difficulty: &difficulty,
            clock: &clock,
            memories_block: &memories_block,
            first_memory_hint: first_mem_hint.as_deref(),
            recent_history: &recent_history,
            player_message: &clean_text,
            was_asleep_breakthrough: asleep_breakthrough,
            story_direction_slice: &story_direction_slice,
            rel_triangle_slice: &rel_triangle_slice,
        },
    );
    let engine_source = gen.meta.source.clone();
    state.record_telemetry(&gen.meta.source, gen.meta.latency_ms, gen.meta.error.clone());

    // Throttle arc evaluation to every 4th meaningful DM turn or big emotional shift; cap delta at +10
    let big_shift = gen.affinity_delta.abs() >= 8 || gen.tension_delta.abs() >= 8;
    let arc_eval = if (player_action_count % 4 == 0 || big_shift) && gen.importance >= 5 {
        active_beat_info.as_ref().map(|(bt, obj)| {
            let mut ev = evaluate_arc_progress(&settings, bt, obj, &gen.new_memory, 6);
            ev.delta_progress = ev.delta_progress.clamp(0, 10);
            ev.trigger_alt_path = false;
            ev
        })
    } else {
        None
    };

    let blank_update = blank_ctx.map(|ctx| {
        let text = generate_blank_slate_profile(&settings, &ctx.recent_actions, &ctx.fallback_profile);
        (ctx.player_id, text)
    });

    // Phase 3: commit
    let cp_dir = state.checkpoints_dir(&story_id);
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let conn = &active.conn;

    let new_aff = (affinity + gen.affinity_delta).clamp(-100, 100);
    let new_trust = (trust + gen.trust_delta).clamp(-100, 100);
    let new_tension = (tension + gen.tension_delta).clamp(0, 100);
    let new_label = derive_relationship_label(new_aff, new_trust, new_tension, &romance_state);

    conn.execute(
        "UPDATE relationships SET affinity = ?1, trust = ?2, tension = ?3, label = ?4, last_interaction_min = ?5
         WHERE char_a_id = ?6 AND char_b_id = ?7",
        params![new_aff, new_trust, new_tension, new_label, clock.elapsed_minutes, player_id, npc_id],
    )?;
    conn.execute(
        "UPDATE characters SET aura = MIN(100.0, MAX(0.0, aura + ?1)), humor = MIN(100.0, MAX(0.0, humor + ?2)) WHERE id = ?3",
        params![gen.aura_delta, gen.humor_delta, player_id],
    )?;
    conn.execute(
        "UPDATE characters SET current_mood = ?1, last_dmed_min = ?2 WHERE id = ?3",
        params![gen.mood, clock.elapsed_minutes, npc_id],
    )?;

    let trimmed_mem = gen.new_memory.trim();
    let lower_player = clean_text
        .trim()
        .to_ascii_lowercase()
        .trim_matches(|c: char| !c.is_alphanumeric() && !c.is_whitespace())
        .to_string();
    let is_filler = lower_player.len() <= 3
        || matches!(
            lower_player.as_str(),
            "hey" | "hi" | "hello" | "yo" | "sup" | "ok" | "okay" | "yes" | "yeah" | "yep"
                | "no" | "nope" | "nah" | "really" | "seriously" | "lol" | "lmao" | "cool"
                | "nice" | "sure" | "true" | "same" | "huh" | "wait" | "what" | "wyd" | "idk"
        );
    let saved_mem_id = if gen.importance >= 4 && !trimmed_mem.is_empty() && !is_filler {
        let mid = insert_memory(
            conn,
            NewMemory {
                owner_char_id: &npc_id,
                subject_char_id: Some(&player_id),
                clock: &clock,
                location: Some("DM"),
                memory_kind: "episodic",
                visibility: "private_pair",
                confidence: 1.0,
                importance: gen.importance,
                emotional_salience: if gen.importance >= 6 { 0.7 } else { 0.35 },
                is_pinned: false,
                source_event_id: None,
                source_type: "dm",
                memory_text: &gen.new_memory,
            },
        )?;
        let _ = insert_memory(
            conn,
            NewMemory {
                owner_char_id: &player_id,
                subject_char_id: Some(&npc_id),
                clock: &clock,
                location: Some("DM"),
                memory_kind: "episodic",
                visibility: "private_pair",
                confidence: 1.0,
                importance: gen.importance,
                emotional_salience: 0.35,
                is_pinned: false,
                source_event_id: None,
                source_type: "dm",
                memory_text: &gen.new_memory,
            },
        )?;
        Some(mid)
    } else {
        None
    };

    let mem_saved_label = saved_mem_id.map(|_| {
        format!("Memory saved · Day {} {} · Private", clock.game_day, clock.short_time)
    });

    conn.execute(
        "INSERT INTO dm_messages (thread_id, sender_id, content, delivery_state, game_day, game_time_label, created_at_min, memory_saved_label, memory_saved_id)
         VALUES (?1,?2,?3,'read',?4,?5,?6,?7,?8)",
        params![
            thread_id, npc_id, gen.reply, clock.game_day, clock.display_label,
            clock.elapsed_minutes, mem_saved_label, saved_mem_id
        ],
    )?;
    let npc_msg_id = conn.last_insert_rowid();

    conn.execute(
        "UPDATE dm_threads SET last_message_min = ?1, last_preview = ?2, pending_reply_at_min = NULL WHERE id = ?3",
        params![clock.elapsed_minutes, gen.reply, thread_id],
    )?;

    // Every 10 MEANINGFUL messages in this thread (skip pure fillers), compact recent exchange
    // into a concise reflection bullet and roll old reflections so count stays <= 6.
    let meaningful_msg_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM dm_messages
             WHERE thread_id = ?1
               AND LENGTH(TRIM(content)) > 4
               AND LOWER(TRIM(content)) NOT IN ('hey','hi','hello','yo','sup','ok','okay','yes','yeah','yep','no','nope','nah','really','really?','seriously','seriously?','lol','lmao','cool','nice','sure','true','same','huh','huh?','wait','what','wyd','idk')",
            params![thread_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if !is_filler && meaningful_msg_count > 0 && meaningful_msg_count % 10 == 0 {
        let mut last_lines: Vec<String> = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT c.name, m.content FROM dm_messages m JOIN characters c ON c.id = m.sender_id
             WHERE m.thread_id = ?1 ORDER BY m.id DESC LIMIT 10",
        ) {
            if let Ok(rows) = stmt.query_map(params![thread_id], |r| {
                Ok(format!("{}: {}", r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            }) {
                for r in rows.flatten() {
                    last_lines.push(r);
                }
            }
        }
        last_lines.reverse();
        if !last_lines.is_empty() {
            let (summary_text, sum_imp) = crate::ai::engine::generate_day_reflection(
                &settings,
                &npc_name,
                clock.game_day,
                &last_lines,
            );
            let compact = format!("Chat recap ({} turns): {}", meaningful_msg_count, summary_text);
            if let Ok(new_ref_id) = insert_memory(
                conn,
                NewMemory {
                    owner_char_id: &npc_id,
                    subject_char_id: Some(&player_id),
                    clock: &clock,
                    location: Some("DM"),
                    memory_kind: "reflection",
                    visibility: "private_pair",
                    confidence: 1.0,
                    importance: sum_imp,
                    emotional_salience: 0.6,
                    is_pinned: false,
                    source_event_id: None,
                    source_type: "dm",
                    memory_text: &compact,
                },
            ) {
                // Keep at most 6 active reflection bullets per character to bound prompt tokens
                let _ = conn.execute(
                    "UPDATE character_memories
                     SET superseded_by_id = ?1
                     WHERE owner_char_id = ?2
                       AND memory_kind = 'reflection'
                       AND superseded_by_id IS NULL
                       AND id NOT IN (
                           SELECT id FROM character_memories
                           WHERE owner_char_id = ?2
                             AND memory_kind = 'reflection'
                             AND superseded_by_id IS NULL
                           ORDER BY id DESC LIMIT 6
                       )",
                    params![new_ref_id, npc_id],
                );
            }
        }
    }

    let _ = maybe_leak_rumor(
        conn,
        &player_id,
        &npc_id,
        &npc_name,
        &player_handle,
        &clock,
        gen.importance,
        &difficulty,
        &gen.new_memory,
    )?;

    if let Some((pid, text)) = blank_update {
        commit_blank_slate_profile(conn, &pid, &text)?;
    }

    let (delta_p, recap_b, trigger_alt) = match arc_eval {
        Some(ev) => (ev.delta_progress.clamp(0, 10), ev.recap_bullet, ev.trigger_alt_path),
        None => (if gen.importance >= 6 { 6 } else { 2 }, None, false),
    };
    let beat_advanced_to = check_and_advance_beat(
        conn,
        &cp_dir,
        &clock,
        delta_p,
        recap_b.as_deref(),
        trigger_alt,
    )?;

    let _ = crate::db::markdown_sync::sync_story_markdown(conn, &state.story_dir(&story_id));

    Ok(DmSendResult {
        player_message: player_msg_view,
        npc_reply: Some(DmMessageView {
            id: npc_msg_id,
            thread_id,
            sender_id: npc_id,
            is_player: false,
            sender_name: npc_name,
            content: gen.reply,
            delivery_state: "read".to_string(),
            game_day: clock.game_day,
            game_time_label: clock.display_label.clone(),
            date_header: clock.date_header.clone(),
            short_time: clock.short_time.clone(),
            created_at_min: clock.elapsed_minutes,
            memory_saved_label: mem_saved_label,
            memory_saved_id: saved_mem_id,
        }),
        clock,
        npc_status_note: delayed_note,
        engine_source,
        beat_advanced_to,
    })
}

#[tauri::command]
pub fn list_notifications(
    state: State<'_, AppState>,
    filter: Option<String>,
) -> AppResult<Vec<NotificationView>> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let f = filter.unwrap_or_else(|| "all".into());
    let sql = match f.as_str() {
        "mentions" => "SELECT id, kind, actor_names_json, target_post_id, preview_text, game_day, game_time_label, created_at_min, is_read FROM notifications WHERE kind = 'mention' ORDER BY id DESC LIMIT 60",
        "replies" => "SELECT id, kind, actor_names_json, target_post_id, preview_text, game_day, game_time_label, created_at_min, is_read FROM notifications WHERE kind = 'reply' ORDER BY id DESC LIMIT 60",
        "gossip" => "SELECT id, kind, actor_names_json, target_post_id, preview_text, game_day, game_time_label, created_at_min, is_read FROM notifications WHERE kind IN ('gossip','event') ORDER BY id DESC LIMIT 60",
        _ => "SELECT id, kind, actor_names_json, target_post_id, preview_text, game_day, game_time_label, created_at_min, is_read FROM notifications ORDER BY id DESC LIMIT 60",
    };
    let mut stmt = active.conn.prepare(sql)?;
    let mut out = Vec::new();
    let rows = stmt.query_map([], |r| {
        let actors_json: String = r.get(2)?;
        let actor_names: Vec<String> = serde_json::from_str(&actors_json).unwrap_or_default();
        Ok(NotificationView {
            id: r.get(0)?,
            kind: r.get(1)?,
            actor_names,
            target_post_id: r.get(3)?,
            preview_text: r.get(4)?,
            game_day: r.get(5)?,
            game_time_label: r.get(6)?,
            created_at_min: r.get(7)?,
            is_read: r.get::<_, i64>(8)? == 1,
        })
    })?;
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

#[tauri::command]
pub fn mark_notifications_read(state: State<'_, AppState>) -> AppResult<()> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    active.conn.execute("UPDATE notifications SET is_read = 1", [])?;
    Ok(())
}

#[tauri::command]
pub fn trigger_event(
    state: State<'_, AppState>,
    custom_prompt: Option<String>,
) -> AppResult<PostActionResult> {
    let settings = state
        .settings
        .lock()
        .map_err(|_| AppError::Engine("Lock poisoned".into()))?
        .clone();

    let adv = run_advance_time_inner(&state, &settings, 90, None)?;
    let clock = adv.clock;

    // Phase 1: gather NPC + anti-rep openers
    let (story_id, story_title, player_id, player_handle, nid, name, handle, gender, behavior, followers, aura, recent_openers, active_beat_info) = {
        let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
        let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
        let conn = &active.conn;
        let story_title: String = conn.query_row("SELECT title FROM story_meta LIMIT 1", [], |r| r.get(0))?;
        let (player_id, player_handle): (String, String) = conn.query_row(
            "SELECT id, handle FROM characters WHERE is_player = 1 LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let (nid, name, handle, gender, behavior, followers, aura): (
            String, String, String, String, String, i64, f64,
        ) = conn.query_row(
            "SELECT id, name, handle, gender_type, behavior, followers, aura FROM characters WHERE is_player = 0 ORDER BY last_posted_min ASC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
        )?;
        let recent_openers = get_recent_post_openers(conn, 6);
        let beat_info: Option<(String, String)> = conn
            .query_row("SELECT title, objective_text FROM beats WHERE status = 'active' LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .ok();
        (active.story_id.clone(), story_title, player_id, player_handle, nid, name, handle, gender, behavior, followers, aura, recent_openers, beat_info)
    };

    // Phase 2: generate event post & arc evaluation outside Mutex
    let clean_topic = custom_prompt
        .as_deref()
        .map(strip_control_tokens)
        .filter(|s| !s.is_empty());
    let post_gen = generate_social_post(
        &settings,
        &story_title,
        &name,
        &handle,
        &gender,
        &behavior,
        &player_handle,
        &clock,
        clock.elapsed_minutes + 31,
        clean_topic.as_deref(),
        &recent_openers,
    );
    let engine_source = post_gen.meta.source.clone();
    state.record_telemetry(&post_gen.meta.source, post_gen.meta.latency_ms, post_gen.meta.error.clone());

    let arc_eval = active_beat_info.as_ref().map(|(bt, obj)| {
        evaluate_arc_progress(&settings, bt, obj, &post_gen.content, 18)
    });

    // Phase 3: commit
    let cp_dir = state.checkpoints_dir(&story_id);
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let conn = &active.conn;

    let (likes, reposts) = compute_post_engagement(followers, aura, "drama", clock.elapsed_minutes + 11);
    conn.execute(
        "INSERT INTO posts (author_id, content, mood, topic_tag, target_char_id, game_day, game_time_label, created_at_min, likes_count, reposts_count, is_gossip_post)
         VALUES (?1,?2,?3,'event',?4,?5,?6,?7,?8,?9,1)",
        params![nid, post_gen.content, post_gen.mood, player_id, clock.game_day, clock.display_label, clock.elapsed_minutes, likes, reposts],
    )?;
    let event_post_id = conn.last_insert_rowid();
    conn.execute(
        "UPDATE characters SET last_posted_min = ?1 WHERE id = ?2",
        params![clock.elapsed_minutes, nid],
    )?;
    fanout_public_memory(
        conn,
        &nid,
        Some(&player_id),
        &clock,
        "Timeline Event",
        post_gen.importance.max(5),
        None,
        "event",
        &post_gen.memory_note,
    )?;

    let actors = serde_json::to_string(&vec![name])?;
    conn.execute(
        "INSERT INTO notifications (kind, actor_names_json, target_post_id, preview_text, game_day, game_time_label, created_at_min, is_read)
         VALUES ('event', ?1, ?2, ?3, ?4, ?5, ?6, 0)",
        params![actors, event_post_id, post_gen.content, clock.game_day, clock.display_label, clock.elapsed_minutes],
    )?;

    let (delta_p, recap_b, trigger_alt) = match arc_eval {
        Some(ev) => (ev.delta_progress.max(10), ev.recap_bullet.or_else(|| Some(post_gen.content.clone())), ev.trigger_alt_path),
        None => (18, Some(post_gen.content.clone()), false),
    };
    let beat_advanced_to = check_and_advance_beat(
        conn,
        &cp_dir,
        &clock,
        delta_p,
        recap_b.as_deref(),
        trigger_alt,
    )?;

    let post = query_posts(conn, None, 1)?
        .into_iter()
        .next()
        .ok_or_else(|| AppError::NotFound("Event post missing".into()))?;

    Ok(PostActionResult {
        post,
        engine_source,
        beat_advanced_to,
    })
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ActiveScenarioView {
    pub clock: crate::models::ClockState,
    pub active_beat_title: String,
    pub active_beat_objective: String,
    pub active_event: Option<crate::models::ScheduledEventView>,
    pub upcoming_events: Vec<crate::models::ScheduledEventView>,
    pub online_npc_count: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ProposeEventResult {
    pub verdict: String,
    pub director_note: String,
    pub final_title: String,
    pub final_description: String,
    pub pivoted_count: i64,
    pub fired_now: bool,
    pub engine_source: String,
}

#[tauri::command]
pub fn get_active_scenario(state: State<'_, AppState>) -> AppResult<ActiveScenarioView> {
    let guard = state
        .active
        .lock()
        .map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let conn = &active.conn;
    let clock = current_clock(conn)?;

    let (active_beat_title, active_beat_objective): (String, String) = conn
        .query_row(
            "SELECT title, objective_text FROM beats WHERE status = 'active' LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap_or_else(|_| ("Opening Act".into(), "Explore the feed and start conversations.".into()));

    let active_event = conn
        .query_row(
            "SELECT id, title, description, location, trigger_at_min, is_fired
             FROM scheduled_events WHERE is_fired = 1 ORDER BY trigger_at_min DESC, id DESC LIMIT 1",
            [],
            |r| {
                let trig: i64 = r.get(4)?;
                let day = (trig / 1440) + 1;
                let h = (trig % 1440) / 60;
                let m = trig % 60;
                Ok(crate::models::ScheduledEventView {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    description: r.get(2)?,
                    location: r.get(3)?,
                    trigger_at_min: trig,
                    trigger_label: format!("Day {day} · {:02}:{:02}", h, m),
                    is_fired: r.get::<_, i64>(5)? == 1,
                })
            },
        )
        .ok();

    let mut upcoming_events = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, title, description, location, trigger_at_min, is_fired
             FROM scheduled_events WHERE is_fired = 0 ORDER BY trigger_at_min ASC LIMIT 6",
        )?;
        let rows = stmt.query_map([], |r| {
            let trig: i64 = r.get(4)?;
            let day = (trig / 1440) + 1;
            let h = (trig % 1440) / 60;
            let m = trig % 60;
            Ok(crate::models::ScheduledEventView {
                id: r.get(0)?,
                title: r.get(1)?,
                description: r.get(2)?,
                location: r.get(3)?,
                trigger_at_min: trig,
                trigger_label: format!("Day {day} · {:02}:{:02}", h, m),
                is_fired: r.get::<_, i64>(5)? == 1,
            })
        })?;
        for r in rows {
            upcoming_events.push(r?);
        }
    }

    let mut online_npc_count = 0i64;
    {
        let mut stmt = conn.prepare("SELECT id FROM characters WHERE is_player = 0")?;
        let ids: Vec<String> = stmt
            .query_map([], |r| r.get(0))?
            .filter_map(|x| x.ok())
            .collect();
        for id in ids {
            let av = get_live_availability(conn, &id, &clock);
            {
                if av.availability == "online" {
                    online_npc_count += 1;
                }
            }
        }
    }

    Ok(ActiveScenarioView {
        clock,
        active_beat_title,
        active_beat_objective,
        active_event,
        upcoming_events,
        online_npc_count,
    })
}

#[tauri::command]
pub fn propose_user_event(
    state: State<'_, AppState>,
    title: String,
    description: String,
    location: Option<String>,
    when: String, // "now" | "later_today" | "tomorrow"
) -> AppResult<ProposeEventResult> {
    let clean_title = title.trim().to_string();
    let clean_desc = description.trim().to_string();
    if clean_title.is_empty() {
        return Err(AppError::Validation("Event title cannot be empty".into()));
    }
    let clean_loc = location
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Main Hub")
        .to_string();

    let settings = state
        .settings
        .lock()
        .map_err(|_| AppError::Engine("Lock poisoned".into()))?
        .clone();

    let (story_title, story_desc, clock, upcoming, first_npc) = {
        let guard = state
            .active
            .lock()
            .map_err(|_| AppError::Engine("Lock poisoned".into()))?;
        let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
        let conn = &active.conn;
        let clock = current_clock(conn)?;
        let (st_title, st_desc): (String, String) = conn
            .query_row("SELECT title, description FROM story_meta LIMIT 1", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap_or_else(|_| ("Story".into(), String::new()));

        let mut upcoming = Vec::new();
        {
            let mut stmt = conn.prepare(
                "SELECT id, title, description FROM scheduled_events WHERE is_fired = 0 ORDER BY trigger_at_min ASC LIMIT 5",
            )?;
            let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
            for r in rows {
                upcoming.push(r?);
            }
        }

        let first_npc: Option<(String, String)> = conn
            .query_row(
                "SELECT id, name FROM characters WHERE is_player = 0 ORDER BY rowid ASC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();

        (st_title, st_desc, clock, upcoming, first_npc)
    };

    // Phase 2: AI evaluates whether the user's event fits or pivots the 10-day script
    let eval = crate::ai::engine::evaluate_user_event(
        &settings,
        &story_title,
        &story_desc,
        clock.game_day,
        &clean_title,
        if clean_desc.is_empty() { &clean_title } else { &clean_desc },
        &upcoming,
    );

    let fired_now = when == "now";
    let trigger_min = match when.as_str() {
        "now" => clock.elapsed_minutes,
        "tomorrow" => ((clock.game_day) * 1440) + (16 * 60),
        _ => clock.elapsed_minutes + 180,
    };

    // Phase 3: Commit event, apply any 10-day script pivots, and post live NPC reaction if now
    let guard = state
        .active
        .lock()
        .map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let conn = &active.conn;

    let participants = serde_json::to_string(&first_npc.as_ref().map(|(id, _)| vec![id.clone()]).unwrap_or_default())?;
    conn.execute(
        "INSERT INTO scheduled_events (title, description, location, trigger_at_min, participants_json, is_fired)
         VALUES (?1,?2,?3,?4,?5,?6)",
        params![
            eval.final_title,
            eval.final_description,
            clean_loc,
            trigger_min,
            participants,
            if fired_now { 1 } else { 0 }
        ],
    )?;

    let mut pivoted_count = 0i64;
    for (eid, new_t, new_d) in &eval.pivot_updates {
        let changed = conn.execute(
            "UPDATE scheduled_events SET title = ?1, description = ?2 WHERE id = ?3 AND is_fired = 0",
            params![new_t, new_d, eid],
        )?;
        pivoted_count += changed as i64;
    }

    state.record_telemetry(&eval.source, None, eval.error.clone());

    let event_text = format!("{} — {}", eval.final_title, eval.final_description);
    let beat_id: i64 = conn
        .query_row("SELECT current_beat_id FROM story_meta LIMIT 1", [], |r| r.get(0))
        .unwrap_or(1);
    let _ = conn.execute(
        "INSERT INTO story_recap (beat_id, game_day, game_time_label, created_at_min, bullet_text)
         VALUES (?1,?2,?3,?4,?5)",
        params![
            beat_id,
            clock.game_day,
            clock.display_label,
            clock.elapsed_minutes,
            format!("Player Twist: {}", event_text),
        ],
    );

    // Match EVERY NPC whose full name or first name appears in title/description and pin a memory
    let lower_ev = event_text.to_ascii_lowercase();
    let mut matched_npcs: Vec<(String, String)> = Vec::new();
    if let Ok(mut stmt) = conn.prepare("SELECT id, name FROM characters WHERE is_player = 0") {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
            for (nid, nname) in rows.flatten() {
                let nl = nname.to_ascii_lowercase();
                let first = nl.split_whitespace().next().unwrap_or("");
                if (!nl.is_empty() && lower_ev.contains(&nl))
                    || (first.len() >= 3 && lower_ev.contains(first))
                {
                    matched_npcs.push((nid, nname));
                }
            }
        }
    }
    let player_id_ev: Option<String> = conn
        .query_row("SELECT id FROM characters WHERE is_player = 1 LIMIT 1", [], |r| r.get(0))
        .ok();
    // Detect explicit relationship shifts in player-created events (e.g. Friend -> Lover)
    let event_rel_shift: Option<(&str, &str, i64, i64, i64)> = if ["lover", "lovers", "dating", "girlfriend", "boyfriend", "couple", "partner", "married"]
        .iter()
        .any(|kw| lower_ev.contains(kw))
    {
        Some(("Lover", "dating", 85, 80, 15))
    } else if ["crush", "flirt", "confess"].iter().any(|kw| lower_ev.contains(kw)) {
        Some(("Crush", "crush", 58, 48, 25))
    } else if ["best friend", "ride or die"].iter().any(|kw| lower_ev.contains(kw)) {
        Some(("Best Friend", "none", 75, 78, 8))
    } else if ["breakup", "broke up", "ex "].iter().any(|kw| lower_ev.contains(kw)) {
        Some(("Ex", "ex", -20, -15, 72))
    } else if ["enemy", "enemies", "rival", "hate", "betray", "fight"].iter().any(|kw| lower_ev.contains(kw)) {
        Some(("Rival", "none", -45, -35, 78))
    } else {
        None
    };

    for (nid, _) in &matched_npcs {
        let _ = insert_memory(
            conn,
            NewMemory {
                owner_char_id: nid,
                subject_char_id: Some(nid),
                clock: &clock,
                location: Some(&clean_loc),
                memory_kind: "pinned",
                visibility: "private_pair",
                confidence: 1.0,
                importance: 9,
                emotional_salience: 0.8,
                is_pinned: true,
                source_event_id: None,
                source_type: "event",
                memory_text: &format!("Active story twist: {}", eval.final_description),
            },
        );
        if let (Some(ref pid), Some((lbl, rom, aff, tr, ten))) = (&player_id_ev, event_rel_shift) {
            let _ = crate::db::relationships::upsert_relationship_edge(
                conn,
                pid,
                nid,
                aff,
                tr,
                ten,
                Some(lbl),
                rom,
                clock.elapsed_minutes,
            );
            let _ = crate::db::relationships::upsert_relationship_edge(
                conn,
                nid,
                pid,
                aff,
                tr,
                ten,
                Some(lbl),
                rom,
                clock.elapsed_minutes,
            );
        }
    }

    if fired_now {
        let actors = serde_json::to_string(&vec!["Story Event"])?;
        conn.execute(
            "INSERT INTO notifications (kind, actor_names_json, preview_text, game_day, game_time_label, created_at_min, is_read)
             VALUES ('event', ?1, ?2, ?3, ?4, ?5, 0)",
            params![
                actors,
                event_text,
                clock.game_day,
                clock.display_label,
                clock.elapsed_minutes
            ],
        )?;

        // Only post to public feed if the event isn't a private dynamic ("listen to my orders", etc.)
        let is_private_twist = lower_ev.contains("listen to my")
            || lower_ev.contains("obey")
            || lower_ev.contains("secret")
            || lower_ev.contains("private")
            || lower_ev.contains("orders");
        if !is_private_twist {
            if let Some((npc_id, _npc_name)) = &first_npc {
                let reaction_text = format!(
                    "Heads up — {} is happening ({}): {}",
                    eval.final_title, clean_loc, eval.final_description
                );
                let _ = conn.execute(
                    "INSERT INTO posts (author_id, content, mood, topic_tag, game_day, game_time_label, created_at_min, likes_count, reposts_count, is_bookmarked, is_player_liked, is_player_reposted, is_gossip_post)
                     VALUES (?1, ?2, 'excited', 'Event', ?3, ?4, ?5, 14, 2, 0, 0, 0, 0)",
                    params![npc_id, reaction_text, clock.game_day, clock.display_label, clock.elapsed_minutes],
                );
            }
        }
    }

    let _ = crate::db::markdown_sync::sync_story_markdown(conn, &state.story_dir(&active.story_id));

    Ok(ProposeEventResult {
        verdict: eval.verdict,
        director_note: eval.director_note,
        final_title: eval.final_title,
        final_description: eval.final_description,
        pivoted_count,
        fired_now,
        engine_source: eval.source,
    })
}
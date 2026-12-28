pub mod ai;
pub mod commands;
pub mod db;
pub mod error;
pub mod models;
pub mod sim;
pub mod state;

use tauri::Manager;

use state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(ai::local_gguf::init_plugin())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .expect("failed to resolve app_data_dir");
            let app_state = AppState::new(data_dir).expect("failed to init AppState");
            app.manage(app_state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::stories::list_stories,
            commands::stories::create_story,
            commands::stories::load_story,
            commands::stories::delete_story,
            commands::stories::seed_starter_pack,
            commands::stories::generate_story_cast,
            commands::social::get_feed,
            commands::social::create_post,
            commands::social::reply_post,
            commands::social::toggle_like,
            commands::social::toggle_repost,
            commands::social::toggle_bookmark,
            commands::social::list_dm_threads,
            commands::social::start_dm_thread,
            commands::social::get_dm_messages,
            commands::social::send_dm,
            commands::social::list_notifications,
            commands::social::mark_notifications_read,
            commands::social::trigger_event,
            commands::social::get_active_scenario,
            commands::social::propose_user_event,
            commands::clock::get_clock,
            commands::clock::advance_time,
            commands::clock::sleep_to_morning,
            commands::profile::list_characters,
            commands::profile::get_profile,
            commands::profile::update_profile,
            commands::profile::set_difficulty,
            commands::profile::get_arc_state,
            commands::profile::get_all_beats,
            commands::profile::get_activity_log,
            commands::profile::get_living_story_docs,
            commands::memory::inspect_character_memory,
            commands::memory::pin_memory,
            commands::memory::edit_memory,
            commands::memory::delete_memory,
            commands::checkpoints::list_checkpoints,
            commands::checkpoints::create_checkpoint,
            commands::checkpoints::restore_checkpoint,
            commands::checkpoints::undo_last_turn,
            commands::packs::export_statuspack_base64,
            commands::packs::import_statuspack_base64,
            commands::settings::get_engine_settings,
            commands::settings::save_engine_settings,
            commands::settings::get_model_status,
            commands::settings::test_local_http,
            commands::settings::fetch_local_http_models,
            commands::settings::scan_local_models,
            commands::settings::get_image_engine_status,
            commands::settings::pick_gguf_model,
            commands::settings::load_embedded_gguf,
            commands::settings::unload_embedded_gguf,
            commands::settings::pick_story_gguf_model,
            commands::settings::load_story_gguf,
            commands::settings::unload_story_gguf,
            commands::settings::run_model_benchmark,
            commands::settings::cancel_model_generation,
            commands::settings::get_player_persona,
            commands::settings::save_player_persona,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Status Local");
}

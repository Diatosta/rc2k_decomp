//! Which Rust function runs each function the menus' items and the draw lists name (typed
//! tables, `rc2k_core::menu::tables`); `table_calls.rs` calls these. Kept by hand.

use crate::errors::{BadInput, Refused};
use crate::game_data::player;
use crate::menu::advanced_audio_loop;
use crate::menu::apply_screen_mode;
use crate::menu::arcade_levels;
use crate::menu::arcade_select_level_loop;
use crate::menu::ask_to_leave;
use crate::menu::audio_setup_loop;
use crate::menu::auto_pages;
use crate::menu::axes_items;
use crate::menu::begin_player_name;
use crate::menu::begin_replay_name;
use crate::menu::begin_savegame_name;
use crate::menu::car_buttons::Which;
use crate::menu::car_categories;
use crate::menu::car_choice;
use crate::menu::car_specification_loop;
use crate::menu::championship_new_simulation_loop;
use crate::menu::championship_standings;
use crate::menu::choose_key;
use crate::menu::clear_choice_marks;
use crate::menu::controller_items;
use crate::menu::flip_codriver;
use crate::menu::flip_gearing;
use crate::menu::flip_yes_no;
use crate::menu::go_back;
use crate::menu::in_game_options_loop;
use crate::menu::information_loop;
use crate::menu::item_actions;
use crate::menu::load_championship_loop;
use crate::menu::load_championship_table_loop;
use crate::menu::load_savegame;
use crate::menu::lower_sensitivity;
use crate::menu::net_screens::settings_loop;
use crate::menu::net_screens::start_link;
use crate::menu::network_rally_loop;
use crate::menu::new_simulation_loop;
use crate::menu::next_stage_loop;
use crate::menu::option_items::{
    self, next_audio_quality, previous_audio_quality, previous_screen_mode,
};
use crate::menu::option_steps::{
    next_screen_mode, start_pick_a, start_pick_b, step_texture_setting,
};
use crate::menu::options_loop;
use crate::menu::player_actions;
use crate::menu::player_axes_loop;
use crate::menu::player_axis_loop;
use crate::menu::player_details_loop;
use crate::menu::player_settings;
use crate::menu::raise_sensitivity;
use crate::menu::rally_results;
use crate::menu::redefine_keys;
use crate::menu::replay_items;
use crate::menu::save_championship_loop;
use crate::menu::save_setup_loop;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_loop::{Entry, screen_entry};
use crate::menu::service_area::begin_setup_name;
use crate::menu::service_area::load_setup_slot;
use crate::menu::simple_select_players_loop;
use crate::menu::slideshow_loop;
use crate::menu::stage_choice;
use crate::menu::stage_range_caption;
use crate::menu::stage_rows;
use crate::menu::stage_view_steps;
use crate::menu::start_events;
use crate::menu::start_rally_loop;
use crate::menu::step_carousel;
use crate::menu::step_items;
use crate::menu::switch_stage_group;
use crate::menu::time_trial_select_players_loop;
use crate::menu::view_best_scores_loop;
use crate::menu::view_best_times_loop;
use crate::menu::view_courses_loop;
use crate::menu::visual_options_loop;
use crate::menu::visual_preferences_loop;
use crate::owners::Owners;
use crate::platform::caps;
use crate::scene::draw_car_object;
use crate::scene::draw_highlighted_object;
use crate::scene::draw_main_menu_objects;
use crate::screens::axes_page;
use crate::screens::best_scores;
use crate::screens::car_caption;
use crate::screens::car_page_title;
use crate::screens::championship_table;
use crate::screens::controller;
use crate::screens::draw_arcade_stage_title;
use crate::screens::draw_background_band;
use crate::screens::draw_bottom_panel;
use crate::screens::draw_car_figures;
use crate::screens::draw_championship_standings;
use crate::screens::draw_class_ranking;
use crate::screens::draw_class_times_marked;
use crate::screens::draw_control_bindings;
use crate::screens::draw_duel_result;
use crate::screens::draw_event_best_scores;
use crate::screens::draw_graphics_settings;
use crate::screens::draw_highlighted_caption;
use crate::screens::draw_leave_question;
use crate::screens::draw_load_setup_list;
use crate::screens::draw_note_1fd;
use crate::screens::draw_options_checklist;
use crate::screens::draw_overall_best_scores;
use crate::screens::draw_player_details;
use crate::screens::draw_player_rally_result;
use crate::screens::draw_player_stage_result;
use crate::screens::draw_players_results;
use crate::screens::draw_players_results_points;
use crate::screens::draw_players_standings;
use crate::screens::draw_rally_stage_times;
use crate::screens::draw_redefined_keys;
use crate::screens::draw_replay_slot_names;
use crate::screens::draw_save_setup_list;
use crate::screens::draw_savegame_names;
use crate::screens::draw_savegame_preview;
use crate::screens::draw_section_best_times;
use crate::screens::draw_selected_stage_menu;
use crate::screens::draw_service_area;
use crate::screens::draw_service_boxes;
use crate::screens::draw_service_stage_info;
use crate::screens::draw_sound_settings;
use crate::screens::draw_stage_info;
use crate::screens::draw_stage_times;
use crate::screens::draw_time_trial_stage_info;
use crate::screens::draw_time_trial_stage_select;
use crate::screens::draw_two_column_panel;
use crate::screens::draw_visual_preferences;
use crate::screens::draw_volume_settings;
use crate::screens::gearing_text;
use crate::screens::itinerary;
use crate::screens::locked_notes;
use crate::screens::page_settings;
use crate::screens::player_number_text;
use crate::screens::results_pages::class_rally;
use crate::screens::results_pages::class_stage;
use crate::screens::results_pages::overall_rally;
use crate::screens::results_pages::overall_stage;
use crate::screens::savegame_page_numbers;
use crate::screens::set_stage_choice_titles;
use crate::screens::slideshow_title;
use crate::screens::stage_info;
use crate::screens::stage_results;
use crate::screens::yes_no_caption;
use crate::service::begin_edits;
use crate::service::handle_edit_keys;
use crate::service::load_setup_values;
use crate::service::next_setup_page;
use crate::service::toggle_repair_choice;
use crate::text::draw_text::GameCanvas;
use rc2k_core::menu::tables::{EventStart, ItemFn, ScreenFn};

/// Runs item function `f` with what the item hands it (`c`).
pub(super) fn item_fn(o: Owners<'static>, f: ItemFn) -> Result<(), Refused> {
    let data = o.data;
    let menus = o.menus;
    let race = o.race;
    match f {
        ItemFn::StepSetting { setting, up } => step_items::player_setting(menus, setting, up, data),
        ItemFn::Toggle(setting) => step_items::player_setting(menus, setting, true, data),
        ItemFn::Volume { which, up } => option_items::volume(o, which, up),
        ItemFn::OptionSwitch(which) => option_items::switch(o, which),
        ItemFn::StageCounter { which, up } => option_items::stage_counter(o, which, up),
        ItemFn::ChooseKey(row) => {
            choose_key::choose_key(&menus.screens, u32::from(row));
            Ok(())
        }
        ItemFn::LearnRow(slot) => {
            axes_items::learn_row(o, slot);
            Ok(())
        }
        ItemFn::DefaultControls => axes_items::reset_to_default_controls(o),
        ItemFn::AxesLoop => player_axes_loop::run(o),
        ItemFn::AdvancedLoop => crate::menu::advanced_loop::run(o),
        ItemFn::ModsLoop => crate::menu::advanced_loop::run_mods(o),
        ItemFn::SaveCodeLoop => crate::save_code::page::run(o),
        ItemFn::AdvancedStep { row, up } => crate::menu::advanced_items::step(o, row, up),
        ItemFn::ApplyAdvanced => crate::menu::advanced_items::apply(o),
        ItemFn::AdvancedTurnPage => crate::menu::advanced_items::turn_page(o),
        ItemFn::AdvancedScreen { up } => {
            crate::menu::program_page::step_screen(up);
            Ok(())
        }
        ItemFn::AdvancedPart { up } => {
            crate::menu::advanced_items::step_mods_part(o, up);
            Ok(())
        }
        ItemFn::AdvancedChoose { row } => crate::menu::advanced_items::choose(o, row),
        ItemFn::TurnControlsPage => {
            axes_items::turn_controls_page(
                &menus.screens.controls,
                axes_items::shifter_on(menus, o.input, data),
            );
            Ok(())
        }
        ItemFn::AxisStep { up } => axes_items::step(o, up),
        ItemFn::AxisOpen(axis) => {
            menus.screens.controls.axis.set(axis);
            player_axis_loop::run(o)
        }
        ItemFn::AxisPageStep { up } => axes_items::page_step(o, up),
        ItemFn::PlayerCarSpecs(n) => {
            player_actions::player_car_specs(menus, u32::from(n), &Entry::new(o))
        }
        ItemFn::ArcadeLevel(level) => arcade_levels::arcade_level(o, u32::from(level)),
        ItemFn::ModArcade => arcade_levels::mod_arcade(o),
        ItemFn::ModRallyMode => crate::menu::rally_modes::pick_entry(o),
        // A program's choice of players takes the number instead of starting the game's rally.
        ItemFn::StartEvent(EventStart::SingleRally, seats)
            if crate::menu::program_screen::players_taken(o, seats) =>
        {
            Ok(())
        }
        ItemFn::StartEvent(event, seats) => start_events::start_event_item(o, event, seats),
        ItemFn::FlipCodriver => flip_codriver::flip_codriver(menus, data).map(|_| ()),
        ItemFn::BeginPlayerName => begin_player_name::begin_player_name(menus, data).map(|_| ()),
        ItemFn::FlipGearing => Ok(flip_gearing::flip_gearing(
            o.string_owners(),
            &menus.screens,
            &menus.text_buffers,
        )?),
        ItemFn::NextGearing => {
            gearing_text::step_gearing(o.string_owners(), menus, &menus.text_buffers, true, data)
        }
        ItemFn::PreviousGearing => {
            gearing_text::step_gearing(o.string_owners(), menus, &menus.text_buffers, false, data)
        }
        ItemFn::PreviousCar => step_items::car_button(o, Which::PreviousCar),
        ItemFn::NextCar => step_items::car_button(o, Which::NextCar),
        ItemFn::PreviousSlideshowCar => step_items::car_button(o, Which::PreviousSlideshowCar),
        ItemFn::NextSlideshowCar => step_items::car_button(o, Which::NextSlideshowCar),
        ItemFn::PreviousCarPage => step_items::car_button(o, Which::PreviousPage),
        ItemFn::NextCarPage => step_items::car_button(o, Which::NextPage),
        ItemFn::PreviousSlideshowPicture => step_items::car_button(o, Which::PreviousPicture),
        ItemFn::NextSlideshowPicture => step_items::car_button(o, Which::NextPicture),
        ItemFn::NextController => {
            controller_items::next_controller(menus, o.input, data).map(|_| ())
        }
        ItemFn::PreviousController => {
            controller_items::previous_controller(menus, o.input, data).map(|_| ())
        }
        ItemFn::KeepPlayerKeys => {
            player_actions::keep_player_keys(menus, data)?;
            let current = menus.screens.event.read().current_player;
            if let Some(player) = crate::game_data::player::player(&data.slots, current) {
                crate::input::profiles::undo(o.input, current, player.get().controller);
            }
            Ok(())
        }
        ItemFn::RaiseStrength => player_actions::raise_strength(menus, data),
        ItemFn::LowerStrength => player_actions::lower_strength(menus, data),
        ItemFn::BeginGearRatioEdit => begin_edits::begin_edit(menus, begin_edits::GEAR_RATIO, data),
        ItemFn::BeginTyreEdit => begin_edits::begin_edit(menus, begin_edits::TYRE, data),
        ItemFn::OpenSteeringBox => {
            item_actions::open_service_box(&menus.screens, 3);
            Ok(())
        }
        ItemFn::OpenBrakeBox => {
            item_actions::open_service_box(&menus.screens, 4);
            Ok(())
        }
        ItemFn::BeginRideHeightEdit => {
            begin_edits::begin_edit(menus, begin_edits::RIDE_HEIGHT, data)
        }
        ItemFn::BeginSuspensionStiffnessEdit => {
            begin_edits::begin_edit(menus, begin_edits::SUSPENSION_STIFFNESS, data)
        }
        ItemFn::ToggleRepairChoice => {
            toggle_repair_choice::toggle_repair_choice(menus, data).map(|_| ())
        }
        ItemFn::NextScoresPage => {
            player_actions::next_scores_page(
                &menus.tables,
                o.system.records().stage_tables().mod_rally_count()
                    + crate::programs::series_scores::count(),
            );
            Ok(())
        }
        ItemFn::PreviousScoresPage => {
            player_actions::previous_scores_page(
                &menus.tables,
                o.system.records().stage_tables().mod_rally_count()
                    + crate::programs::series_scores::count(),
            );
            Ok(())
        }
        ItemFn::SavegamePage { up, using } => {
            step_items::step_savegame_page(&menus.tables, up, using);
            Ok(())
        }
        ItemFn::ReplayRange { up, using } => player_actions::step_replay_range(
            menus,
            &menus.tables,
            &menus.text_buffers,
            o.strings,
            up,
            using,
        )
        .map_err(Into::into),
        ItemFn::BeginSavegameName if auto_pages::savegames_on_auto_page(o) => {
            Err(BadInput("a saved game named on the read-only Auto page").into())
        }
        ItemFn::BeginSavegameName => Ok(begin_savegame_name::begin_savegame_name(
            menus, o.saves, true, data,
        )?),
        ItemFn::LoadSavegame => load_savegame::load_savegame(o),
        ItemFn::LoadChampionshipTableLoop => load_championship_table_loop::run(o),
        ItemFn::SaveSetupLoop => save_setup_loop::run(o),
        ItemFn::BeginSetupName => Ok(begin_setup_name::begin_setup_name(
            menus,
            &data.service,
            data,
        )?),
        ItemFn::LoadSetupSlot => {
            load_setup_slot::load_setup_slot(menus, &data.service, o.system, o.input, data)
                .map(|_| ())
        }
        ItemFn::NextSetupPage => {
            next_setup_page::next_setup_page(menus);
            Ok(())
        }
        ItemFn::BeginReplayName if auto_pages::replays_on_auto_page(o) => {
            Err(BadInput("a replay named on the read-only Auto page").into())
        }
        ItemFn::BeginReplayName => Ok(begin_replay_name::begin_replay_name(
            menus, o.race, true, data,
        )?),
        ItemFn::FlipYesNo => {
            flip_yes_no::flip_yes_no(&menus.tables.pages);
            Ok(())
        }
        ItemFn::PreviousStagePage => stage_view_steps::step_stage_page(o, false),
        ItemFn::NextStagePage => stage_view_steps::step_stage_page(o, true),
        ItemFn::PreviousScreenMode => previous_screen_mode::run(o),
        ItemFn::NextScreenMode => {
            next_screen_mode(&menus.options, o.gfx);
            Ok(())
        }
        ItemFn::PreviousTextureSetting => {
            step_texture_setting(&menus.options, false, race);
            Ok(())
        }
        ItemFn::NextTextureSetting => {
            step_texture_setting(&menus.options, true, race);
            Ok(())
        }
        ItemFn::PreviousFrameLimit => {
            crate::platform::pacing::step_frame_limit(false);
            Ok(())
        }
        ItemFn::NextFrameLimit => {
            crate::platform::pacing::step_frame_limit(true);
            Ok(())
        }
        ItemFn::PreviousRenderScale => {
            crate::render::step_render_scale(false);
            Ok(())
        }
        ItemFn::NextRenderScale => {
            crate::render::step_render_scale(true);
            Ok(())
        }
        ItemFn::GraphicsTurnPage => crate::menu::graphics_page::turn(menus),
        ItemFn::PreviousAnisotropy | ItemFn::NextAnisotropy => {
            crate::render::sampling::step_anisotropy(matches!(f, ItemFn::NextAnisotropy));
            Ok(())
        }
        ItemFn::PreviousAntiAliasing | ItemFn::NextAntiAliasing => {
            crate::render::sampling::step_samples(matches!(f, ItemFn::NextAntiAliasing));
            Ok(())
        }
        ItemFn::ToggleSharpScaling => {
            crate::render::sampling::toggle_sharp_scaling();
            Ok(())
        }
        ItemFn::ToggleDriverInside => {
            crate::race::cabin_view::set_driver_hidden(!crate::race::cabin_view::driver_hidden());
            Ok(())
        }
        ItemFn::PreviousHudBox | ItemFn::NextHudBox => {
            crate::hud::box_ratio::step(matches!(f, ItemFn::NextHudBox));
            Ok(())
        }
        ItemFn::PreviousGpu | ItemFn::NextGpu => {
            crate::render::gpu_choice::step(matches!(f, ItemFn::NextGpu));
            Ok(())
        }
        ItemFn::PreviousWindowMode | ItemFn::NextWindowMode => {
            use crate::platform::window_mode as wm;
            wm::set(wm::get().step(matches!(f, ItemFn::NextWindowMode)));
            #[cfg(not(handheld))]
            crate::shell::window_follow::change_window_mode(o);
            #[cfg(handheld)]
            crate::shell::screen::apply_window_mode();
            Ok(())
        }
        ItemFn::NextAudioQuality => next_audio_quality::run(o),
        ItemFn::PreviousAudioQuality => previous_audio_quality::run(o),
        ItemFn::ViewStageDetails => {
            item_actions::view_stage_details(&menus.screens, &Entry::new(o))
        }
        ItemFn::ApplyScreenMode => apply_screen_mode::apply_screen_mode(o),
        ItemFn::ToggleControllerMode => axes_items::toggle_shifter(o),
        ItemFn::PreviousButtonIcons => axes_items::step_icons(o, false),
        ItemFn::NextButtonIcons => axes_items::step_icons(o, true),
        ItemFn::ToggleEngineVibration => axes_items::toggle_engine_vibration(o),
        ItemFn::ToggleRainAndSnow => crate::menu::advanced_items::toggle_rain_and_snow(o),
        ItemFn::ReplayItemC => replay_items::replay_item_c(race, o),
        // A program's review offers the replay only of a race the program ran.
        ItemFn::ReplayItemA | ItemFn::ReplayItemB
            if crate::menu::program_screen::review_replay_refused(o) =>
        {
            Ok(())
        }
        ItemFn::ReplayItemB => replay_items::replay_item_b(race, o),
        ItemFn::ReplayItemA => replay_items::replay_item_a(race, o),
        ItemFn::ToggleCaptionChoice => player_actions::toggle_caption_choice(
            o.string_owners(),
            &menus.screens,
            &menus.text_buffers,
        )
        .map_err(Into::into),
        ItemFn::ShowIntro => item_actions::show_intro(o),
        ItemFn::RaiseSensitivity => raise_sensitivity::raise_sensitivity(menus, data).map(|_| ()),
        ItemFn::LowerSensitivity => lower_sensitivity::lower_sensitivity(menus, data).map(|_| ()),
        ItemFn::NextColourA => {
            step_items::colour(&menus.tables, start_pick_a(&menus.screens.flow), true)
        }
        ItemFn::PreviousColourA => {
            step_items::colour(&menus.tables, start_pick_a(&menus.screens.flow), false)
        }
        ItemFn::NextColourB => {
            step_items::colour(&menus.tables, start_pick_b(&menus.screens.flow), true)
        }
        ItemFn::PreviousColourB => {
            step_items::colour(&menus.tables, start_pick_b(&menus.screens.flow), false)
        }
        ItemFn::Nothing => Ok(()),
        ItemFn::GoBack => {
            // A page of a mod's pages goes one page back, as Escape does; any other screen leaves.
            if crate::menu::advanced_items::escape_goes_back(o)? {
                return Ok(());
            }
            // A program's stage choice takes the stage shown.
            if crate::menu::program_screen::stage_taken(o) {
                return Ok(());
            }
            go_back::go_back(menus);
            Ok(())
        }
        ItemFn::ChooseCar => crate::menu::car_picker::choose(o),
        ItemFn::LeaveWithCarry => {
            player_actions::leave_with_carry(menus);
            Ok(())
        }
        ItemFn::NextStageLoop => next_stage_loop::run(o),
        ItemFn::StartRallyLoop => start_rally_loop::run(o),
        // Without network play the items are not shown, and a way in that is still found does
        // nothing.
        ItemFn::NetworkRallyLoop
        | ItemFn::NetworkSettingsItem
        | ItemFn::JoinNetworkGame
        | ItemFn::HostNetworkGame
            if !caps::NETWORK =>
        {
            Ok(())
        }
        ItemFn::NetworkRallyLoop => network_rally_loop::run(o),
        ItemFn::ChampionshipNewSimulationLoop => championship_new_simulation_loop::run(o),
        ItemFn::AudioSetupLoop => audio_setup_loop::run(o),
        ItemFn::OptionsLoop => options_loop::run(o),
        ItemFn::PlayerDetailsLoop => player_details_loop::run(o),
        ItemFn::Player1DetailsLoop => screen_entry(o, ScreenId::Player1Details),
        ItemFn::Player2DetailsLoop => screen_entry(o, ScreenId::Player2Details),
        ItemFn::Player3DetailsLoop => screen_entry(o, ScreenId::Player3Details),
        ItemFn::Player4DetailsLoop => screen_entry(o, ScreenId::Player4Details),
        ItemFn::Player1ControllerLoop => screen_entry(o, ScreenId::Player1Controller),
        ItemFn::Player1ButtonsLoop => screen_entry(o, ScreenId::Player1Buttons),
        ItemFn::Player2ControllerLoop => screen_entry(o, ScreenId::Player2Controller),
        ItemFn::Player2ButtonsLoop => screen_entry(o, ScreenId::Player2Buttons),
        ItemFn::Player3ControllerLoop => screen_entry(o, ScreenId::Player3Controller),
        ItemFn::Player3ButtonsLoop => screen_entry(o, ScreenId::Player3Buttons),
        ItemFn::Player4ControllerLoop => screen_entry(o, ScreenId::Player4Controller),
        ItemFn::Player4ButtonsLoop => screen_entry(o, ScreenId::Player4Buttons),
        ItemFn::RedefineKeysPlayer1Loop => screen_entry(o, ScreenId::RedefineKeysPlayer1),
        ItemFn::RedefineKeysPlayer2Loop => screen_entry(o, ScreenId::RedefineKeysPlayer2),
        ItemFn::RedefineKeysPlayer3Loop => screen_entry(o, ScreenId::RedefineKeysPlayer3),
        ItemFn::RedefineKeysPlayer4Loop => screen_entry(o, ScreenId::RedefineKeysPlayer4),
        ItemFn::VisualPreferencesLoop => visual_preferences_loop::run(o),
        ItemFn::CarSpecificationLoop => car_specification_loop::run(o),
        ItemFn::SlideshowLoop => slideshow_loop::run(o),
        ItemFn::PreviousChoiceCar => {
            car_choice::previous_choice_car(menus, data);
            Ok(())
        }
        ItemFn::NextChoiceCar => {
            car_choice::next_choice_car(menus, data);
            Ok(())
        }
        ItemFn::PreviousCarCategory => car_categories::step(o, false),
        ItemFn::NextCarCategory => car_categories::step(o, true),
        ItemFn::InGameOptionsLoop => in_game_options_loop::run(o),
        // A program's review leaves where the program goes on, without the game's question.
        ItemFn::AskToLeave if crate::menu::program_screen::review_left(o) => Ok(()),
        ItemFn::AskToLeave => {
            ask_to_leave::ask_to_leave(menus);
            Ok(())
        }
        ItemFn::LoadChampionshipLoop => load_championship_loop::run(o),
        ItemFn::SaveChampionshipLoop => save_championship_loop::run(o),
        ItemFn::VisualOptionsLoop => visual_options_loop::run(o),
        ItemFn::AdvancedAudioLoop => advanced_audio_loop::run(o),
        ItemFn::SimpleSelectPlayersLoop => simple_select_players_loop::run(o),
        // A program's stage choice turns through its own rallies.
        ItemFn::SwitchStageGroup if crate::menu::program_screen::stage_choice_open() => {
            crate::menu::program_screen::switch_choice_set(o)
        }
        ItemFn::NextStageSub | ItemFn::PreviousStageSub
            if crate::menu::program_screen::stage_choice_open() =>
        {
            crate::menu::program_screen::step_choice_rally(o, f == ItemFn::NextStageSub)
        }
        ItemFn::SwitchStageGroup => switch_stage_group::run(o),
        ItemFn::NextStageSub => {
            stage_choice::next_stage_sub(menus, stage_choice::rallies_in_group(o), &mut || {
                stage_choice::keep_number_within(o);
                stage_choice::draw_stage_map(o)
            })
        }
        ItemFn::PreviousStageSub => {
            stage_choice::previous_stage_sub(menus, stage_choice::rallies_in_group(o), &mut || {
                stage_choice::keep_number_within(o);
                stage_choice::draw_stage_map(o)
            })
        }
        ItemFn::NextStageNumber => {
            stage_choice::next_stage_number(menus, stage_choice::stages_of_choice(o), &mut || {
                stage_choice::draw_stage_map(o)
            })
        }
        ItemFn::PreviousStageNumber => stage_choice::previous_stage_number(
            menus,
            stage_choice::stages_of_choice(o),
            &mut || stage_choice::draw_stage_map(o),
        ),
        ItemFn::ArcadeSelectLevelLoop => arcade_select_level_loop::run(o),
        ItemFn::StartArcade => item_actions::start_arcade(o),
        ItemFn::TimeTrialSelectPlayersLoop => time_trial_select_players_loop::run(o),
        ItemFn::InformationLoop => information_loop::run(o),
        ItemFn::ViewBestTimesLoop => view_best_times_loop::run(o),
        ItemFn::ViewCoursesLoop => view_courses_loop::run(o),
        ItemFn::ViewBestScoresLoop => view_best_scores_loop::run(o),
        ItemFn::PreviousStageRows | ItemFn::PreviousStageRowsOf90 => {
            stage_rows::step_rows(&menus.play.champ_view, &menus.text_buffers, false)
        }
        ItemFn::NextStageRows | ItemFn::NextStageRowsOf90 => {
            stage_rows::step_rows(&menus.play.champ_view, &menus.text_buffers, true)
        }
        ItemFn::RallyResults => rally_results::rally_results(
            &data.cars,
            &menus.screens,
            &data.slots,
            &menus.play,
            &menus.tables.pages,
            &Entry::new(o),
            &o.saves.best_tables,
        ),
        ItemFn::ChampionshipStandings => championship_standings::championship_standings(
            menus,
            &Entry::new(o),
            &o.saves.best_tables,
        ),
        ItemFn::NewSimulationIfUnlocked => item_actions::new_simulation_if_unlocked(o),
        ItemFn::NewSimulationLoop => new_simulation_loop::run(o),
        ItemFn::NetworkSettingsItem => network_screen(o, "configure", settings_loop::settings_loop),
        ItemFn::JoinNetworkGame => network_screen(o, "join", |o| {
            start_link::start_link(o, rc2k_core::net::screens::LinkMode::Join)
        }),
        ItemFn::HostNetworkGame => network_screen(o, "host", |o| {
            start_link::start_link(o, rc2k_core::net::screens::LinkMode::Host)
        }),
    }
}

/// A network screen the menu's item opens: it acts on a new press, not on the Enter that opened
/// it, and the menu does not take that Enter (or its repeats) as one that opens the screen again
/// when the screen ends (a failed join ends at once). Entry and exit go in the log.
fn network_screen(
    o: Owners<'static>,
    name: &str,
    run: impl FnOnce(Owners<'static>) -> Result<(), Refused>,
) -> Result<(), Refused> {
    crate::program_log::log(&format!(
        "menu: the network {name} screen opens ({})",
        crate::shell::events::pad_report()
    ));
    crate::system::pause::release_confirm(o);
    let result = run(o);
    // The screens ran loops of their own, through a race maybe: no button is left held.
    crate::shell::events::reset_menu_pad();
    crate::program_log::log(&format!(
        "menu: the network {name} screen ends ({})",
        crate::shell::events::pad_report()
    ));
    crate::system::pause::release_confirm(o);
    result
}

/// Runs screen function `f` (the draw lists' and the frames'; it takes nothing).
pub(super) fn screen_fn(o: Owners<'static>, f: ScreenFn) -> Result<(), Refused> {
    let data = o.data;
    let menus = o.menus;
    match f {
        ScreenFn::DrawSectionBestTimes => draw_section_best_times::draw_section_best_times(
            o,
            o.saves,
            &mut GameCanvas::new(o.gfx),
        )
        .map(|_| ()),
        ScreenFn::DrawPlayer2Details => draw_player_details::draw_player_page(
            o,
            o.input,
            draw_player_details::FULL,
            &mut GameCanvas::new(o.gfx),
        ),
        ScreenFn::DrawPlayer34Details => draw_player_details::draw_player_page(
            o,
            o.input,
            draw_player_details::SHORT,
            &mut GameCanvas::new(o.gfx),
        ),
        ScreenFn::StageOptionsTexts => page_settings::stage_options_texts(o).map(|_| ()),
        ScreenFn::SetStageChoiceTitles => {
            set_stage_choice_titles::set_stage_choice_titles(o, o.system).map(|_| ())
        }
        ScreenFn::StageChoiceTexts => page_settings::stage_choice_texts(o).map(|_| ()),
        ScreenFn::DrawHighlightedCaption => {
            // The x only matters to a measuring, in a font in measure mode (the option font): it
            // changes nothing, so 0.
            draw_highlighted_caption::draw_highlighted_caption(o, 0, &mut GameCanvas::new(o.gfx))?;
            Ok(())
        }
        ScreenFn::CarCaption2 => {
            car_caption::car_caption(o.string_owners(), menus, &menus.text_buffers, data)
                .map(|_| ())
        }
        ScreenFn::StepCarousel => Ok(step_carousel::step_carousel(&menus.screens, o.race)?),
        ScreenFn::DrawBackgroundBand => {
            draw_background_band::draw_background_band(o, &mut GameCanvas::new(o.gfx))
        }
        ScreenFn::GearingText => {
            gearing_text::gearing_text(o.string_owners(), menus, &menus.text_buffers, data)
                .map(|_| ())
        }
        ScreenFn::CarCaption => {
            car_caption::car_caption(o.string_owners(), menus, &menus.text_buffers, data)
                .map(|_| ())
        }
        ScreenFn::CarPageTitle => {
            car_page_title::car_page_title(o.string_owners(), menus, &menus.text_buffers)
                .map(|_| ())
        }
        ScreenFn::SlideshowTitle => {
            slideshow_title::slideshow_title(o.string_owners(), &menus.text_buffers).map(|_| ())
        }
        ScreenFn::PlayerNumberText => {
            player_number_text::player_number_text(o.string_owners(), menus, &menus.text_buffers)
                .map(|_| ())
        }
        ScreenFn::DrawControllerPage => {
            controller::draw_controller_page(o, o.input, &mut GameCanvas::new(o.gfx)).map(|_| ())
        }
        ScreenFn::DrawAdvanced => {
            crate::screens::advanced_page::draw_advanced(o, &mut GameCanvas::new(o.gfx))
        }
        ScreenFn::DrawAxesPage => {
            axes_page::draw_axes_page(o, o.input, &mut GameCanvas::new(o.gfx))
        }
        ScreenFn::DrawAxisPage => {
            axes_page::draw_axis_page(o, o.input, &mut GameCanvas::new(o.gfx))
        }
        ScreenFn::DrawControlBindings => {
            draw_control_bindings::draw_control_bindings(o, &mut GameCanvas::new(o.gfx), o.gfx)
                .map(|_| ())
        }
        ScreenFn::PickPlayer1 => page_settings::pick_player(menus, 0, data).map(|_| ()),
        ScreenFn::PickPlayer2 => page_settings::pick_player(menus, 1, data).map(|_| ()),
        ScreenFn::PickPlayer3 => page_settings::pick_player(menus, 2, data).map(|_| ()),
        ScreenFn::PickPlayer4 => page_settings::pick_player(menus, 3, data).map(|_| ()),
        ScreenFn::LearnAxis => controller::learn_axis(o, o.input, o.gfx),
        ScreenFn::HandleEditKeys => {
            handle_edit_keys::handle_edit_keys(menus, o.system, o.input, data).map(|_| ())
        }
        ScreenFn::BestScoresCaption => best_scores::best_scores_caption(
            o.string_owners(),
            &menus.lists,
            &menus.tables.pages,
            &o.system.records().stage_tables(),
            &menus.text_buffers,
        )
        .map(|_| ()),
        ScreenFn::DrawBestScoresPage => {
            best_scores::draw_best_scores_page(o, &mut GameCanvas::new(o.gfx)).map(|_| ())
        }
        ScreenFn::SavegamePageNumbers => savegame_page_numbers::savegame_page_numbers(
            &menus.tables.pages,
            &menus.text_buffers,
            o.strings,
        )
        .map(|_| ()),
        ScreenFn::DrawSavegameNames => {
            draw_savegame_names::draw_savegame_names(o, &mut GameCanvas::new(o.gfx)).map(|_| ())
        }
        ScreenFn::DrawSavegamePreview => draw_savegame_preview::draw_savegame_preview(
            o,
            o.saves,
            o.system,
            &mut GameCanvas::new(o.gfx),
        )
        .map(|_| ()),
        ScreenFn::DrawSaveSetupList => {
            draw_save_setup_list::draw_save_setup_list(o, &mut GameCanvas::new(o.gfx)).map(|_| ())
        }
        ScreenFn::DrawLoadSetupList => {
            draw_load_setup_list::draw_load_setup_list(o, &mut GameCanvas::new(o.gfx)).map(|_| ())
        }
        ScreenFn::DrawReplaySlotNames => {
            draw_replay_slot_names::draw_replay_slot_names(o, &mut GameCanvas::new(o.gfx))
                .map(|_| ())
        }
        ScreenFn::DrawPlayerDetails => draw_player_details::draw_player_page(
            o,
            o.input,
            draw_player_details::FULL,
            &mut GameCanvas::new(o.gfx),
        ),
        ScreenFn::YesNoCaption => {
            yes_no_caption::run(o.string_owners(), menus, &menus.text_buffers)
        }
        ScreenFn::DrawLeaveQuestion => {
            draw_leave_question::draw_leave_question(o, &mut GameCanvas::new(o.gfx))
        }
        ScreenFn::DrawGraphicsSettings => {
            draw_graphics_settings::draw_graphics_settings(o, o.gfx, &mut GameCanvas::new(o.gfx))
        }
        ScreenFn::DrawSoundSettings => {
            draw_sound_settings::draw_sound_settings(o, &mut GameCanvas::new(o.gfx))
        }
        ScreenFn::ReplayRangeCaption => Ok(best_scores::replay_range_caption(
            &menus.tables.pages,
            &menus.text_buffers,
            o.strings,
        )?),
        ScreenFn::LoadSetupValues => Ok(load_setup_values::load_setup_values(menus, data)?),
        ScreenFn::LoadAudioSettings => {
            page_settings::load_audio_settings(menus, o.audio);
            Ok(())
        }
        ScreenFn::DrawItinerary => {
            itinerary::draw_itinerary(o, o.system, &mut GameCanvas::new(o.gfx)).map(|_| ())
        }
        ScreenFn::DrawStageInfo => {
            { draw_stage_info::draw_stage_info(o, o.system, o.gfx, &mut GameCanvas::new(o.gfx)) }
                .map(|_| ())
        }
        ScreenFn::DrawVolumeSettings => {
            draw_volume_settings::draw_volume_settings(o, &mut GameCanvas::new(o.gfx)).map(|_| ())
        }
        ScreenFn::DrawVisualPreferences => {
            draw_visual_preferences::draw_visual_preferences(o, &mut GameCanvas::new(o.gfx))
                .map(|_| ())
        }
        ScreenFn::DrawClassRanking => draw_class_ranking::draw_class_ranking(
            o,
            &mut GameCanvas::new(o.gfx),
            &o.saves.best_tables,
        )
        .map(|_| ()),
        ScreenFn::DrawPageRing => crate::menu::page_ring::draw(o),
        ScreenFn::DrawProgramScreen => {
            crate::screens::program_screen::draw(o, &mut GameCanvas::new(o.gfx))
        }
        ScreenFn::DrawCarNote => crate::menu::car_picker::draw(o, &mut GameCanvas::new(o.gfx)),
        ScreenFn::DrawCarFigures => {
            draw_car_figures::draw_car_figures(o, &mut GameCanvas::new(o.gfx)).map(|_| ())
        }
        ScreenFn::DrawRedefinedKeys => {
            draw_redefined_keys::draw_redefined_keys(o, &mut GameCanvas::new(o.gfx)).map(|_| ())
        }
        ScreenFn::RedefinePlayer1Key => {
            redefine_keys::redefine_key(menus, o.input, player::player(&data.slots, 0))
        }
        ScreenFn::RedefineKey => {
            redefine_keys::redefine_key(menus, o.input, player_settings::current(menus, data).ok())
        }
        ScreenFn::DrawOptionsChecklist => {
            draw_options_checklist::draw_options_checklist(o, &mut GameCanvas::new(o.gfx))
                .map(|_| ())
        }
        ScreenFn::DrawServiceStageInfo => {
            draw_service_stage_info::draw_service_stage_info(
                o,
                o.system,
                o.gfx,
                &mut GameCanvas::new(o.gfx),
            )
        }
        .map(|_| ()),
        ScreenFn::DrawSelectedStageMenu => {
            draw_selected_stage_menu::draw_selected_stage_menu(
                o,
                o.system,
                o.gfx,
                o.race,
                &mut GameCanvas::new(o.gfx),
            )
        }
        .map(|_| ()),
        ScreenFn::DrawPlayersResultsPoints => draw_players_results_points::draw(
            o,
            o.system,
            &menus.play.results,
            &mut GameCanvas::new(o.gfx),
        ),
        ScreenFn::DrawPlayersStandings => {
            draw_players_standings::draw_players_standings(o, &mut GameCanvas::new(o.gfx))
                .map(|_| ())
        }
        ScreenFn::EmptyDrawStep => Ok(()),
        ScreenFn::DrawPlayerStageResult => draw_player_stage_result::draw_player_stage_result(
            o,
            o.system,
            &mut GameCanvas::new(o.gfx),
        )
        .map(|_| ()),
        ScreenFn::DrawDuelResult => draw_duel_result::draw_duel_result(
            o,
            o.system,
            &menus.play.results,
            &mut GameCanvas::new(o.gfx),
        )
        .map(|_| ()),
        ScreenFn::DrawTimeTrialStageInfo => {
            draw_time_trial_stage_info::draw_time_trial_stage_info(
                o,
                o.system,
                o.gfx,
                o.race,
                &mut GameCanvas::new(o.gfx),
            )
        }
        .map(|_| ()),
        ScreenFn::DrawNote1fd => draw_note_1fd::draw_note_1fd(o, &mut GameCanvas::new(o.gfx)),
        ScreenFn::DrawArcadeStageTitle => {
            draw_arcade_stage_title::draw_arcade_stage_title(o, &mut GameCanvas::new(o.gfx))
        }
        ScreenFn::DrawPlayerRallyResult => draw_player_rally_result::draw_player_rally_result(
            o,
            o.system,
            &menus.play.results,
            &mut GameCanvas::new(o.gfx),
        )
        .map(|_| ()),
        ScreenFn::DrawRallyStageInfo => {
            stage_info::draw_rally_stage_info(o, o.system, o.gfx, &mut GameCanvas::new(o.gfx))
                .map(|_| ())
        }
        ScreenFn::DrawRallyStageTimes => {
            draw_rally_stage_times::draw(o, o.system, &mut GameCanvas::new(o.gfx))
        }
        ScreenFn::DrawClassTimesMarked => {
            draw_class_times_marked::draw(o, &mut GameCanvas::new(o.gfx))
        }
        ScreenFn::NoteLockedStage => locked_notes::note_locked_stage(o),
        ScreenFn::DrawTimeTrialStageSelect => {
            draw_time_trial_stage_select::draw_time_trial_stage_select(
                o,
                o.system,
                o.gfx,
                o.race,
                &mut GameCanvas::new(o.gfx),
            )
        }
        .map(|_| ()),
        ScreenFn::DrawStageTimes => {
            draw_stage_times::draw(o, o.system, &mut GameCanvas::new(o.gfx))
        }
        ScreenFn::DrawPlayersResults => draw_players_results::draw(
            o,
            o.system,
            &menus.play.results,
            &mut GameCanvas::new(o.gfx),
        ),
        ScreenFn::DrawStageResults => {
            stage_results::draw_stage_results(o, &mut GameCanvas::new(o.gfx)).map(|_| ())
        }
        ScreenFn::DrawHighlightedObject => draw_highlighted_object::run(o),
        ScreenFn::DrawMainMenuObjects => draw_main_menu_objects::run(o),
        ScreenFn::DrawCarObject => draw_car_object::run(o),
        ScreenFn::ClearChoiceMarks => Ok(clear_choice_marks::clear_choice_marks(&menus.screens)?),
        ScreenFn::DrawServiceBoxes => draw_service_boxes::draw_service_boxes(o),
        ScreenFn::DrawBottomPanel => draw_bottom_panel::draw_bottom_panel(o),
        ScreenFn::DrawTwoColumnPanel => draw_two_column_panel::draw_two_column_panel(o),
        ScreenFn::StageRangeCaption => Ok(stage_range_caption::stage_range_caption(
            &menus.play.champ_view,
            &menus.text_buffers,
        )?),
        ScreenFn::DrawClassStageResults => class_stage::draw(o, o.system, o.gfx),
        ScreenFn::DrawOverallStageResults => overall_stage::draw(o, o.system, o.gfx),
        ScreenFn::DrawClassRallyResults => class_rally::draw(o, o.system, o.gfx),
        ScreenFn::DrawOverallRallyResults => overall_rally::draw(o, o.system, o.gfx),
        ScreenFn::DrawRecordTimes => {
            best_scores::draw_record_times(o, o.system, &mut GameCanvas::new(o.gfx)).map(|_| ())
        }
        ScreenFn::DrawChampionshipTable => championship_table::draw_championship_table(
            o,
            &mut GameCanvas::new(o.gfx),
            &o.saves.best_tables,
        )
        .map(|_| ()),
        ScreenFn::DrawChampionshipStandings => {
            draw_championship_standings::draw_championship_standings(
                o,
                o.system,
                &mut GameCanvas::new(o.gfx),
                &o.saves.best_tables,
            )
            .map(|_| ())
        }
        ScreenFn::DrawServiceArea => {
            draw_service_area::draw_service_area(o, o.gfx, o.race, &mut GameCanvas::new(o.gfx))
                .map(|_| ())
        }
        ScreenFn::DrawEventBestScores => {
            draw_event_best_scores::draw(o, &mut GameCanvas::new(o.gfx))
        }
        ScreenFn::DrawOverallBestScores => {
            draw_overall_best_scores::draw(o, &mut GameCanvas::new(o.gfx))
        }
        ScreenFn::Nothing => Ok(()),
        ScreenFn::NoteLockedItem3 => locked_notes::note_locked_item_3(o),
    }
}

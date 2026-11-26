//! The screens by name: `ScreenId` is what the flows, the debug tab and `menu::run_screen` name,
//! and `ScreenId::screen` gives the screen's description.

use crate::menu::screen_loop::Screen;

/// One of the front end's screens.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ScreenId {
    Advanced,
    AdvancedAudio,
    ArcadeBestScores,
    ArcadeBestTimes,
    ArcadeLevelEndResults,
    ArcadeNextLevelReview,
    ArcadeNextStage,
    ArcadeResults,
    ArcadeRetryReview,
    ArcadeReviewOptions,
    ArcadeSelectLevel,
    AudioSetup,
    BestClassScores,
    BestOverallScores,
    BestTimes,
    CarSpecification,
    CarSpecsDisplay,
    ChampionshipEndReview,
    ChampionshipNewSimulation,
    ChampionshipRacesReview,
    ChampionshipServiceReview,
    ChampionshipStandings,
    ChampionshipStandingsReview,
    ClassChampionshipStandings,
    ClassRallyResults,
    ClassStageResults,
    Cspecs,
    InGameOptions,
    Information,
    InspectionArea,
    LeaveQuestion,
    LoadChampionship,
    LoadChampionshipTable,
    LoadReplay,
    MainMenu,
    NetworkRally,
    NewSimulation,
    NextStage,
    Options,
    OverallRallyResults,
    OverallStageResults,
    Player1Buttons,
    Player1Controller,
    Player1Details,
    Player2Buttons,
    Player2Controller,
    Player2Details,
    Player3Buttons,
    Player3Controller,
    Player3Details,
    Player4Buttons,
    Player4Controller,
    Player4Details,
    PlayerAxes,
    PlayerAxis,
    PlayerDetails,
    RallyStages,
    RedefineKeysPlayer1,
    RedefineKeysPlayer2,
    RedefineKeysPlayer3,
    RedefineKeysPlayer4,
    SaveChampionship,
    SaveReplay,
    SaveSetup,
    SectionTimes,
    SelectCar,
    SelectStage,
    SimpleSelectPlayers,
    SingleRallyOverallResults,
    SingleRallyReview,
    SingleRallyThreeFourResults,
    SingleRallyTwoResults,
    Slideshow,
    StageResult,
    StartRally,
    TimeTrialBestTimes,
    TimeTrialResults,
    TimeTrialSelectPlayers,
    TimeTrialSelectStage,
    TimeTrialStageDetails,
    ViewBestScores,
    ViewBestTimes,
    ViewCourses,
    ViewStage,
    VisualOptions,
    VisualPreferences,
    Welcome,
    ServiceArea,
}

impl ScreenId {
    /// Whether leaving the screen saves the settings: the options pages, the players' pages and
    /// the reviews after a stage (where the options are opened from), so a crash or a killed
    /// process keeps what was changed. Saved once on leaving, not on every key.
    pub(super) fn changes_settings(self) -> bool {
        matches!(
            self,
            ScreenId::Advanced
                | ScreenId::AdvancedAudio
                | ScreenId::AudioSetup
                | ScreenId::InGameOptions
                | ScreenId::Options
                | ScreenId::Player1Buttons
                | ScreenId::Player1Controller
                | ScreenId::Player1Details
                | ScreenId::Player2Buttons
                | ScreenId::Player2Controller
                | ScreenId::Player2Details
                | ScreenId::Player3Buttons
                | ScreenId::Player3Controller
                | ScreenId::Player3Details
                | ScreenId::Player4Buttons
                | ScreenId::Player4Controller
                | ScreenId::Player4Details
                | ScreenId::PlayerAxes
                | ScreenId::PlayerAxis
                | ScreenId::PlayerDetails
                | ScreenId::RedefineKeysPlayer1
                | ScreenId::RedefineKeysPlayer2
                | ScreenId::RedefineKeysPlayer3
                | ScreenId::RedefineKeysPlayer4
                | ScreenId::VisualOptions
                | ScreenId::VisualPreferences
                | ScreenId::ArcadeNextLevelReview
                | ScreenId::ArcadeRetryReview
                | ScreenId::ArcadeReviewOptions
                | ScreenId::ChampionshipEndReview
                | ScreenId::ChampionshipRacesReview
                | ScreenId::ChampionshipServiceReview
                | ScreenId::ChampionshipStandingsReview
                | ScreenId::SingleRallyReview
        )
    }

    /// Every screen, in the order of the variants (the tests walk it).
    #[cfg(test)]
    pub const ALL: [ScreenId; 88] = [
        ScreenId::Advanced,
        ScreenId::AdvancedAudio,
        ScreenId::ArcadeBestScores,
        ScreenId::ArcadeBestTimes,
        ScreenId::ArcadeLevelEndResults,
        ScreenId::ArcadeNextLevelReview,
        ScreenId::ArcadeNextStage,
        ScreenId::ArcadeResults,
        ScreenId::ArcadeRetryReview,
        ScreenId::ArcadeReviewOptions,
        ScreenId::ArcadeSelectLevel,
        ScreenId::AudioSetup,
        ScreenId::BestClassScores,
        ScreenId::BestOverallScores,
        ScreenId::BestTimes,
        ScreenId::CarSpecification,
        ScreenId::CarSpecsDisplay,
        ScreenId::ChampionshipEndReview,
        ScreenId::ChampionshipNewSimulation,
        ScreenId::ChampionshipRacesReview,
        ScreenId::ChampionshipServiceReview,
        ScreenId::ChampionshipStandings,
        ScreenId::ChampionshipStandingsReview,
        ScreenId::ClassChampionshipStandings,
        ScreenId::ClassRallyResults,
        ScreenId::ClassStageResults,
        ScreenId::Cspecs,
        ScreenId::InGameOptions,
        ScreenId::Information,
        ScreenId::InspectionArea,
        ScreenId::LeaveQuestion,
        ScreenId::LoadChampionship,
        ScreenId::LoadChampionshipTable,
        ScreenId::LoadReplay,
        ScreenId::MainMenu,
        ScreenId::NetworkRally,
        ScreenId::NewSimulation,
        ScreenId::NextStage,
        ScreenId::Options,
        ScreenId::OverallRallyResults,
        ScreenId::OverallStageResults,
        ScreenId::Player1Buttons,
        ScreenId::Player1Controller,
        ScreenId::Player1Details,
        ScreenId::Player2Buttons,
        ScreenId::Player2Controller,
        ScreenId::Player2Details,
        ScreenId::Player3Buttons,
        ScreenId::Player3Controller,
        ScreenId::Player3Details,
        ScreenId::Player4Buttons,
        ScreenId::Player4Controller,
        ScreenId::Player4Details,
        ScreenId::PlayerAxes,
        ScreenId::PlayerAxis,
        ScreenId::PlayerDetails,
        ScreenId::RallyStages,
        ScreenId::RedefineKeysPlayer1,
        ScreenId::RedefineKeysPlayer2,
        ScreenId::RedefineKeysPlayer3,
        ScreenId::RedefineKeysPlayer4,
        ScreenId::SaveChampionship,
        ScreenId::SaveReplay,
        ScreenId::SaveSetup,
        ScreenId::SectionTimes,
        ScreenId::SelectCar,
        ScreenId::SelectStage,
        ScreenId::SimpleSelectPlayers,
        ScreenId::SingleRallyOverallResults,
        ScreenId::SingleRallyReview,
        ScreenId::SingleRallyThreeFourResults,
        ScreenId::SingleRallyTwoResults,
        ScreenId::Slideshow,
        ScreenId::StageResult,
        ScreenId::StartRally,
        ScreenId::TimeTrialBestTimes,
        ScreenId::TimeTrialResults,
        ScreenId::TimeTrialSelectPlayers,
        ScreenId::TimeTrialSelectStage,
        ScreenId::TimeTrialStageDetails,
        ScreenId::ViewBestScores,
        ScreenId::ViewBestTimes,
        ScreenId::ViewCourses,
        ScreenId::ViewStage,
        ScreenId::VisualOptions,
        ScreenId::VisualPreferences,
        ScreenId::Welcome,
        ScreenId::ServiceArea,
    ];

    /// The screen's description.
    pub fn screen(self) -> &'static Screen {
        match self {
            ScreenId::Advanced => &crate::menu::advanced_loop::SCREEN,
            ScreenId::AdvancedAudio => &crate::menu::advanced_audio_loop::SCREEN,
            ScreenId::ArcadeBestScores => &crate::menu::arcade_best_scores_loop::SCREEN,
            ScreenId::ArcadeBestTimes => &crate::menu::arcade_best_times_loop::SCREEN,
            ScreenId::ArcadeLevelEndResults => &crate::menu::arcade_level_end_results_loop::SCREEN,
            ScreenId::ArcadeNextLevelReview => &crate::menu::arcade_next_level_review_loop::SCREEN,
            ScreenId::ArcadeNextStage => &crate::menu::arcade_next_stage_loop::SCREEN,
            ScreenId::ArcadeResults => &crate::menu::arcade_results_loop::SCREEN,
            ScreenId::ArcadeRetryReview => &crate::menu::arcade_retry_review_loop::SCREEN,
            ScreenId::ArcadeReviewOptions => &crate::menu::arcade_review_options_loop::SCREEN,
            ScreenId::ArcadeSelectLevel => &crate::menu::arcade_select_level_loop::SCREEN,
            ScreenId::AudioSetup => &crate::menu::audio_setup_loop::SCREEN,
            ScreenId::BestClassScores => &crate::menu::best_class_scores_loop::SCREEN,
            ScreenId::BestOverallScores => &crate::menu::best_overall_scores_loop::SCREEN,
            ScreenId::BestTimes => &crate::menu::best_times_loop::SCREEN,
            ScreenId::CarSpecification => &crate::menu::car_specification_loop::SCREEN,
            ScreenId::CarSpecsDisplay => &crate::menu::car_specs_display_loop::SCREEN,
            ScreenId::ChampionshipEndReview => &crate::menu::championship_end_review_loop::SCREEN,
            ScreenId::ChampionshipNewSimulation => {
                &crate::menu::championship_new_simulation_loop::SCREEN
            }
            ScreenId::ChampionshipRacesReview => {
                &crate::menu::championship_races_review_loop::SCREEN
            }
            ScreenId::ChampionshipServiceReview => {
                &crate::menu::championship_service_review_loop::SCREEN
            }
            ScreenId::ChampionshipStandings => &crate::menu::championship_standings_loop::SCREEN,
            ScreenId::ChampionshipStandingsReview => {
                &crate::menu::championship_standings_review_loop::SCREEN
            }
            ScreenId::ClassChampionshipStandings => {
                &crate::menu::class_championship_standings_loop::SCREEN
            }
            ScreenId::ClassRallyResults => &crate::menu::class_rally_results_loop::SCREEN,
            ScreenId::ClassStageResults => &crate::menu::class_stage_results_loop::SCREEN,
            ScreenId::Cspecs => &crate::menu::cspecs_loop::SCREEN,
            ScreenId::InGameOptions => &crate::menu::in_game_options_loop::SCREEN,
            ScreenId::Information => &crate::menu::information_loop::SCREEN,
            ScreenId::InspectionArea => &crate::menu::inspection_area_loop::SCREEN,
            ScreenId::LeaveQuestion => &crate::menu::leave_question_loop::SCREEN,
            ScreenId::LoadChampionship => &crate::menu::load_championship_loop::SCREEN,
            ScreenId::LoadChampionshipTable => &crate::menu::load_championship_table_loop::SCREEN,
            ScreenId::LoadReplay => &crate::menu::load_replay_loop::SCREEN,
            ScreenId::MainMenu => &crate::menu::main_menu_loop::SCREEN,
            ScreenId::NetworkRally => &crate::menu::network_rally_loop::SCREEN,
            ScreenId::NewSimulation => &crate::menu::new_simulation_loop::SCREEN,
            ScreenId::NextStage => &crate::menu::next_stage_loop::SCREEN,
            ScreenId::Options => &crate::menu::options_loop::SCREEN,
            ScreenId::OverallRallyResults => &crate::menu::overall_rally_results_loop::SCREEN,
            ScreenId::OverallStageResults => &crate::menu::overall_stage_results_loop::SCREEN,
            ScreenId::Player1Buttons => &crate::menu::player_pages::PlayerPage::<0>::BUTTONS,
            ScreenId::Player1Controller => &crate::menu::player_pages::PlayerPage::<0>::CONTROLLER,
            ScreenId::Player1Details => &crate::menu::player_pages::PlayerPage::<0>::DETAILS,
            ScreenId::Player2Buttons => &crate::menu::player_pages::PlayerPage::<1>::BUTTONS,
            ScreenId::Player2Controller => &crate::menu::player_pages::PlayerPage::<1>::CONTROLLER,
            ScreenId::Player2Details => &crate::menu::player_pages::PlayerPage::<1>::DETAILS,
            ScreenId::Player3Buttons => &crate::menu::player_pages::PlayerPage::<2>::BUTTONS,
            ScreenId::Player3Controller => &crate::menu::player_pages::PlayerPage::<2>::CONTROLLER,
            ScreenId::Player3Details => &crate::menu::player_pages::PlayerPage::<2>::DETAILS,
            ScreenId::Player4Buttons => &crate::menu::player_pages::PlayerPage::<3>::BUTTONS,
            ScreenId::Player4Controller => &crate::menu::player_pages::PlayerPage::<3>::CONTROLLER,
            ScreenId::Player4Details => &crate::menu::player_pages::PlayerPage::<3>::DETAILS,
            ScreenId::PlayerAxes => &crate::menu::player_axes_loop::SCREEN,
            ScreenId::PlayerAxis => &crate::menu::player_axis_loop::SCREEN,
            ScreenId::PlayerDetails => &crate::menu::player_details_loop::SCREEN,
            ScreenId::RallyStages => &crate::menu::rally_stages_loop::SCREEN,
            ScreenId::RedefineKeysPlayer1 => {
                &crate::menu::player_pages::PlayerPage::<0>::REDEFINE_KEYS
            }
            ScreenId::RedefineKeysPlayer2 => {
                &crate::menu::player_pages::PlayerPage::<1>::REDEFINE_KEYS
            }
            ScreenId::RedefineKeysPlayer3 => {
                &crate::menu::player_pages::PlayerPage::<2>::REDEFINE_KEYS
            }
            ScreenId::RedefineKeysPlayer4 => {
                &crate::menu::player_pages::PlayerPage::<3>::REDEFINE_KEYS
            }
            ScreenId::SaveChampionship => &crate::menu::save_championship_loop::SCREEN,
            ScreenId::SaveReplay => &crate::menu::save_replay_loop::SCREEN,
            ScreenId::SaveSetup => &crate::menu::save_setup_loop::SCREEN,
            ScreenId::SectionTimes => &crate::menu::section_times_loop::SCREEN,
            ScreenId::SelectCar => &crate::menu::select_car_loop::SCREEN,
            ScreenId::SelectStage => &crate::menu::select_stage_loop::SCREEN,
            ScreenId::SimpleSelectPlayers => &crate::menu::simple_select_players_loop::SCREEN,
            ScreenId::SingleRallyOverallResults => {
                &crate::menu::single_rally_overall_results_loop::SCREEN
            }
            ScreenId::SingleRallyReview => &crate::menu::single_rally_review_loop::SCREEN,
            ScreenId::SingleRallyThreeFourResults => {
                &crate::menu::single_rally_three_four_results_loop::SCREEN
            }
            ScreenId::SingleRallyTwoResults => &crate::menu::single_rally_two_results_loop::SCREEN,
            ScreenId::Slideshow => &crate::menu::slideshow_loop::SCREEN,
            ScreenId::StageResult => &crate::menu::stage_result_loop::SCREEN,
            ScreenId::StartRally => &crate::menu::start_rally_loop::SCREEN,
            ScreenId::TimeTrialBestTimes => &crate::menu::time_trial_best_times_loop::SCREEN,
            ScreenId::TimeTrialResults => &crate::menu::time_trial_results_loop::SCREEN,
            ScreenId::TimeTrialSelectPlayers => {
                &crate::menu::time_trial_select_players_loop::SCREEN
            }
            ScreenId::TimeTrialSelectStage => &crate::menu::time_trial_select_stage_loop::SCREEN,
            ScreenId::TimeTrialStageDetails => &crate::menu::time_trial_stage_details_loop::SCREEN,
            ScreenId::ViewBestScores => &crate::menu::view_best_scores_loop::SCREEN,
            ScreenId::ViewBestTimes => &crate::menu::view_best_times_loop::SCREEN,
            ScreenId::ViewCourses => &crate::menu::view_courses_loop::SCREEN,
            ScreenId::ViewStage => &crate::menu::view_stage_loop::SCREEN,
            ScreenId::VisualOptions => &crate::menu::visual_options_loop::SCREEN,
            ScreenId::VisualPreferences => &crate::menu::visual_preferences_loop::SCREEN,
            ScreenId::Welcome => &crate::menu::welcome_loop::SCREEN,
            ScreenId::ServiceArea => &crate::menu::service_area::service_area_loop::SCREEN,
        }
    }
}

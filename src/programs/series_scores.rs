//! The best scores of the mods' series (`rc2k_core::mods::series_scores`): entered at a series'
//! end into the file of the mod whose program ran it (`var/mods/<id>/best_scores.toml`), and
//! shown on the best scores screen after the game's pages and the mods' rallies', one page for
//! each group of a table that has rows.

use crate::errors::{BadInput, Refused};
use crate::owners::Owners;
use rc2k_core::mods::series_scores::{OVERALL, ScoreRow, ScoresFile};
use rc2k_core::mods::var_files::ModFile;
use std::sync::Mutex;

fn log(text: &str) {
    crate::program_log::log(&format!("mods: best scores: {text}"));
}

/// A page of the best scores screen: one group of a mod's table.
#[derive(Clone, Debug)]
pub(crate) struct Page {
    pub title: String,
    /// 0 to 3 the classes (A8 to A5), 4 the overall.
    pub group: usize,
    pub rows: Vec<ScoreRow>,
}

/// The pages, read when the best scores screen opens.
static PAGES: Mutex<Vec<Page>> = Mutex::new(Vec::new());

fn pages() -> std::sync::MutexGuard<'static, Vec<Page>> {
    PAGES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The pages of the mods in force read again from their files, in the order of the mods page,
/// each table's groups in the order the game's pages show them (`order`, the groups of the game's
/// first pages). A file that cannot be read is told in the log and shows no page.
pub(crate) fn refresh(order: &[usize]) {
    let mut files = crate::mods::var_files::read_all(ModFile::BestScores, ScoresFile::parse);
    let mut found = Vec::new();
    for row in crate::mods::rows().into_iter().filter(|row| row.in_force) {
        let Some(at) = files.iter().position(|(id, _)| *id == row.id) else {
            continue;
        };
        let (_, file) = files.swap_remove(at);
        for table in &file.tables {
            let mut groups: Vec<usize> = table.filled_groups().collect();
            groups.sort_by_key(|g| order.iter().position(|o| o == g).unwrap_or(order.len()));
            for group in groups {
                found.push(Page {
                    title: table.title.clone(),
                    group,
                    rows: table.groups[group].clone(),
                });
            }
        }
    }
    *pages() = found;
}

/// How many pages the mods' series' best scores have.
pub(crate) fn count() -> usize {
    pages().len()
}

/// Page `k` of the mods' series' best scores.
pub(crate) fn page(k: usize) -> Option<Page> {
    pages().get(k).cloned()
}

/// The mod `id`'s file: empty when it has none. Refused in words when it cannot be read.
fn read_file(id: &str) -> Result<ScoresFile, String> {
    let path = crate::mods::var_files::file_of(id, ModFile::BestScores)?;
    match crate::files::capped_read::read_text_capped(
        &path,
        crate::files::capped_read::MOST_SETTINGS_BYTES,
    ) {
        Ok(text) => ScoresFile::parse(&text).map_err(|why| {
            format!(
                "{} is not read ({why})",
                rc2k_core::mods::var_files::mod_file_name(id, ModFile::BestScores)
            )
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(ScoresFile::default()),
        Err(e) => Err(format!(
            "{} is not read ({e})",
            rc2k_core::mods::var_files::mod_file_name(id, ModFile::BestScores)
        )),
    }
}

/// The series that runs is over: each player's points go into its mod's table, as the game's
/// championship enters its best scores (the stage points into the player's class, and the
/// overall points when the series races more than one class); the table's marks of the last
/// series are cleared first. A series that keeps no best scores enters nothing. A file that
/// cannot be read is left as it is (the scores are not entered, and the log says why).
pub(crate) fn enter_end(o: Owners<'static>) -> Result<(), Refused> {
    let Some((owner, scores, overall)) = super::series::best_scores() else {
        return Ok(());
    };
    let mut file = match read_file(&owner) {
        Ok(file) => file,
        Err(why) => {
            log(&format!(
                "{owner}: {why}; the series' scores are not entered"
            ));
            return Ok(());
        }
    };
    let table = match file.table(&scores.key, &scores.title) {
        Ok(table) => table,
        Err(why) => {
            log(&format!(
                "{owner}: {why}; the series' scores are not entered"
            ));
            return Ok(());
        }
    };
    table.clear_marks();
    let mut standings = super::game_tables::numbered_player_standings(o)
        .ok_or(BadInput("a series' end with no standings"))?;
    standings.sort_by_key(|(n, _)| *n);
    let points = |value: u32| if value == u32::MAX { 0 } else { value };
    let mut entered = Vec::new();
    for (n, standing) in &standings {
        let (bytes, length) = super::series::name_bytes_of(o, n - 1);
        let model = super::game_tables::car_number(o, &standing.car)
            .map(crate::race::active_cars::model_of)
            .ok_or(BadInput("a series player's car is not in force"))?;
        let row = |score: u32| ScoreRow {
            name: bytes[..length].to_vec(),
            score,
            nation: standing.nation,
            car: standing.car.clone(),
            model,
            new: true,
        };
        let class = standing.class as usize;
        if let Some(at) = table.enter(class, row(points(standing.stages[6]))) {
            entered.push(format!("player {n}: class {class}, place {}", at + 1));
        }
        if overall && let Some(at) = table.enter(OVERALL, row(points(standing.overall[6]))) {
            entered.push(format!("player {n}: overall, place {}", at + 1));
        }
    }
    let text = file.to_text();
    crate::mods::var_files::keep(&owner, ModFile::BestScores, Some(&text));
    log(&format!(
        "{owner}: the table {} ({}): {}",
        scores.key,
        scores.title,
        if entered.is_empty() {
            "no new entry".to_owned()
        } else {
            entered.join(", ")
        }
    ));
    Ok(())
}

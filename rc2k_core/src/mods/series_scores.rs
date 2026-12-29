//! The best scores of the mods' series (`Series::best_scores`), kept for each mod in its own
//! file, `var/mods/<id>/best_scores.toml`: for each table the series named, its title and five
//! groups of at most ten rows, as the game's own best scores (the four classes' stage points,
//! then the overall points). The game's own table is never touched.
//!
//! ```toml
//! format = 1
//!
//! [[table]]
//! key = "sample"
//! title = "Sample championship"
//! rows = [
//!     { group = 3, name = "Diatosta", score = 54, nation = 21, car = "game:11", model = 11, new = true },
//!     { group = 4, name = "Diatosta", score = 49, nation = 21, car = "game:11", model = 11, new = true },
//! ]
//! ```

use serde::{Deserialize, Serialize};

/// The file's format: a file of another is not read.
pub const FORMAT: u32 = 1;
/// The groups of a table: the four classes (A8 to A5), then the overall.
pub const GROUPS: usize = 5;
/// The group of the overall points.
pub const OVERALL: usize = 4;
/// The rows a group keeps.
pub const PER_GROUP: usize = 10;
/// The most tables a mod's file keeps.
pub const MOST_TABLES: usize = 32;
/// The most bytes of a table's key and of its title, and of a row's name and car.
const MOST_KEY_BYTES: usize = 64;
const MOST_TITLE_BYTES: usize = 128;
const MOST_NAME_BYTES: usize = 32;
const MOST_CAR_BYTES: usize = 128;

/// One row: the driver's name (the game's letters, one character each), the score, the
/// nationality (a flag's number), the car's id, the game's car model it is drawn as when no car
/// of that id is in force (a mod's car whose mod is off), and whether the last series entered
/// it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreRow {
    pub name: Vec<u8>,
    pub score: u32,
    pub nation: u32,
    pub car: String,
    pub model: u32,
    pub new: bool,
}

/// The pages a series' end shows of its table, as the game's championship shows its own best
/// scores: the page of each class a player got into (`entered`, by group), in the classes' order,
/// then whether the overall page is shown (a player got into it).
pub fn end_pages(entered: &[bool; GROUPS]) -> (Vec<usize>, bool) {
    let classes = (0..OVERALL).filter(|&g| entered[g]).collect();
    (classes, entered[OVERALL])
}

/// A series' table: its key, its title and its five groups, best first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreTable {
    pub key: String,
    pub title: String,
    pub groups: [Vec<ScoreRow>; GROUPS],
}

impl ScoreTable {
    pub fn new(key: &str, title: &str) -> ScoreTable {
        ScoreTable {
            key: key.to_owned(),
            title: title.to_owned(),
            groups: Default::default(),
        }
    }

    /// No row is new any more (a series' end clears the last one's marks before it enters its
    /// own, as the game's championship does).
    pub fn clear_marks(&mut self) {
        for row in self.groups.iter_mut().flatten() {
            row.new = false;
        }
    }

    /// Enters `row` into group `group` as the game enters a best score: into a group of fewer
    /// than ten rows always, else only when it is at least the tenth's score (which it then
    /// takes the place of); it goes above the rows of the same score. The place it took (0 the
    /// best); none when it did not make the group.
    pub fn enter(&mut self, group: usize, row: ScoreRow) -> Option<usize> {
        let rows = self.groups.get_mut(group)?;
        if rows.len() >= PER_GROUP {
            if row.score < rows[PER_GROUP - 1].score {
                return None;
            }
            rows.truncate(PER_GROUP - 1);
        }
        let at = rows
            .iter()
            .position(|kept| row.score >= kept.score)
            .unwrap_or(rows.len());
        rows.insert(at, row);
        Some(at)
    }

    /// The groups that have rows, in order.
    pub fn filled_groups(&self) -> impl Iterator<Item = usize> + '_ {
        (0..GROUPS).filter(|&g| !self.groups[g].is_empty())
    }
}

/// A mod's file: its tables, in the order they were first entered.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScoresFile {
    pub tables: Vec<ScoreTable>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    format: u32,
    #[serde(default)]
    table: Vec<RawTable>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTable {
    key: String,
    title: String,
    #[serde(default)]
    rows: Vec<RawRow>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRow {
    group: usize,
    name: String,
    score: u32,
    nation: u32,
    car: String,
    model: u32,
    #[serde(default)]
    new: bool,
}

/// `title` cut to the bytes a title keeps, at a character's end, without control characters.
fn clipped_title(title: &str) -> String {
    let mut kept = String::new();
    for c in title.chars().filter(|c| !c.is_control()) {
        if kept.len() + c.len_utf8() > MOST_TITLE_BYTES {
            break;
        }
        kept.push(c);
    }
    kept
}

impl ScoresFile {
    /// The file `text` holds; the reason when it is not a file of this format or passes its
    /// limits.
    pub fn parse(text: &str) -> Result<ScoresFile, String> {
        let raw: Raw = toml::from_str(text).map_err(|e| crate::mods::toml_error::first_line(&e))?;
        if raw.format != FORMAT {
            return Err(format!(
                "format {} is not the one this program reads ({FORMAT})",
                raw.format
            ));
        }
        if raw.table.len() > MOST_TABLES {
            return Err(format!(
                "it has {} tables, at most {MOST_TABLES}",
                raw.table.len()
            ));
        }
        let mut tables: Vec<ScoreTable> = Vec::new();
        for t in raw.table {
            let bad = |why: String| format!("the table {}: {why}", crate::mods::clip(&t.key));
            if t.key.is_empty() || t.key.len() > MOST_KEY_BYTES {
                return Err(bad(format!("its key is not 1 to {MOST_KEY_BYTES} bytes")));
            }
            if tables.iter().any(|o| o.key == t.key) {
                return Err(bad("it is there twice".into()));
            }
            if t.title.len() > MOST_TITLE_BYTES || t.title.chars().any(char::is_control) {
                return Err(bad(format!(
                    "its title is longer than {MOST_TITLE_BYTES} bytes or holds a control character"
                )));
            }
            let mut table = ScoreTable::new(&t.key, &t.title);
            for r in t.rows {
                let rows = table
                    .groups
                    .get_mut(r.group)
                    .ok_or_else(|| bad(format!("a row of group {}, not 0 to 4", r.group)))?;
                if rows.len() >= PER_GROUP {
                    return Err(bad(format!(
                        "group {} has more than {PER_GROUP} rows",
                        r.group
                    )));
                }
                if rows.last().is_some_and(|last| last.score < r.score) {
                    return Err(bad(format!("group {} is not best first", r.group)));
                }
                // A letter of another language's fonts (the game's language was changed) is a `?`.
                let name = Some(crate::strings::letters::bytes_of(&r.name))
                    .filter(|n| n.len() <= MOST_NAME_BYTES && !n.contains(&0))
                    .ok_or_else(|| {
                        bad(format!(
                            "a name that is not 0 to {MOST_NAME_BYTES} of the game's letters"
                        ))
                    })?;
                if r.model as usize >= crate::race::car_def::CARS {
                    return Err(bad(format!(
                        "a car model {}, not one of the game's {}",
                        r.model,
                        crate::race::car_def::CARS
                    )));
                }
                if r.car.len() > MOST_CAR_BYTES {
                    return Err(bad(format!("a car id longer than {MOST_CAR_BYTES} bytes")));
                }
                rows.push(ScoreRow {
                    name,
                    score: r.score,
                    nation: r.nation,
                    car: r.car,
                    model: r.model,
                    new: r.new,
                });
            }
            tables.push(table);
        }
        Ok(ScoresFile { tables })
    }

    /// The file's text.
    pub fn to_text(&self) -> String {
        let raw = Raw {
            format: FORMAT,
            table: self
                .tables
                .iter()
                .map(|t| RawTable {
                    key: t.key.clone(),
                    title: t.title.clone(),
                    rows: t
                        .groups
                        .iter()
                        .enumerate()
                        .flat_map(|(group, rows)| {
                            rows.iter().map(move |r| RawRow {
                                group,
                                name: crate::strings::letters::text_of(&r.name),
                                score: r.score,
                                nation: r.nation,
                                car: r.car.clone(),
                                model: r.model,
                                new: r.new,
                            })
                        })
                        .collect(),
                })
                .collect(),
        };
        toml::to_string(&raw).expect("plain values serialise")
    }

    /// The table `key`, made (with `title`) when the file has none; its title is `title` from
    /// now on. Refused when the file holds as many tables as it may.
    pub fn table(&mut self, key: &str, title: &str) -> Result<&mut ScoreTable, String> {
        let at = match self.tables.iter().position(|t| t.key == key) {
            Some(at) => at,
            None => {
                if self.tables.len() >= MOST_TABLES {
                    return Err(format!(
                        "the mod keeps {MOST_TABLES} tables of best scores already"
                    ));
                }
                if key.is_empty() || key.len() > MOST_KEY_BYTES {
                    return Err(format!("a table's key is not 1 to {MOST_KEY_BYTES} bytes"));
                }
                self.tables.push(ScoreTable::new(key, title));
                self.tables.len() - 1
            }
        };
        let table = &mut self.tables[at];
        table.title = clipped_title(title);
        Ok(table)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, score: u32) -> ScoreRow {
        ScoreRow {
            name: crate::strings::letters::bytes_of(name),
            score,
            nation: 3,
            car: "game:11".into(),
            model: 11,
            new: true,
        }
    }

    #[test]
    fn a_score_enters_as_the_games_do_above_equals_and_only_past_a_full_groups_tenth() {
        let mut t = ScoreTable::new("cup", "Cup");
        assert_eq!(t.enter(4, row("a", 50)), Some(0));
        assert_eq!(t.enter(4, row("b", 60)), Some(0));
        assert_eq!(t.enter(4, row("c", 50)), Some(1), "above the older 50");
        assert_eq!(t.enter(5, row("d", 1)), None, "no sixth group");
        for n in 0..7 {
            t.enter(4, row("f", 10 + n));
        }
        assert_eq!(t.groups[4].len(), PER_GROUP);
        assert_eq!(t.enter(4, row("low", 9)), None);
        // At the tenth's score it takes the tenth's place.
        assert_eq!(t.enter(4, row("tie", 10)), Some(9));
        assert_eq!(t.groups[4].len(), PER_GROUP);
        assert_eq!(t.groups[4][9].name, b"tie");
        assert_eq!(t.filled_groups().collect::<Vec<_>>(), vec![4]);
        t.clear_marks();
        assert!(t.groups[4].iter().all(|r| !r.new));
    }

    #[test]
    fn the_file_reads_back_as_written_and_odd_files_are_refused() {
        let mut file = ScoresFile::default();
        let t = file.table("cup", "Taça").unwrap();
        t.enter(3, row("Gonçalo", 54));
        t.enter(OVERALL, row("Gonçalo", 49));
        file.table("cup", "Cup").unwrap();
        assert_eq!(file.tables.len(), 1);
        assert_eq!(
            file.table("long", &"é".repeat(100)).unwrap().title.len(),
            MOST_TITLE_BYTES
        );
        file.tables.pop();
        assert!(file.table("", "t").is_err());
        assert_eq!(file.tables[0].title, "Cup");
        let mut latin = row("x", 1);
        latin.name = vec![b'G', 0xE7];
        file.table("other", "Other")
            .unwrap()
            .enter(0, latin.clone());
        let text = file.to_text();
        assert_eq!(ScoresFile::parse(&text), Ok(file.clone()));
        assert!(text.contains("Gonçalo"));
        assert_eq!(
            ScoresFile::parse(&text).unwrap().tables[1].groups[0][0],
            latin
        );
        for bad in [
            "format = 2\n",
            "format = 1\n[[table]]\nkey = \"\"\ntitle = \"t\"\n",
            "format = 1\n[[table]]\nkey = \"a\"\ntitle = \"t\"\n[[table]]\nkey = \"a\"\ntitle = \"t\"\n",
            "format = 1\n[[table]]\nkey = \"a\"\ntitle = \"t\"\nrows = [{ group = 5, name = \"x\", score = 1, nation = 0, car = \"game:0\", model = 0 }]\n",
            "format = 1\n[[table]]\nkey = \"a\"\ntitle = \"t\"\nrows = [{ group = 0, name = \"x\", score = 1, nation = 0, car = \"game:0\", model = 0 }, { group = 0, name = \"y\", score = 2, nation = 0, car = \"game:0\", model = 0 }]\n",
            "format = 1\nother = 1\n",
            "format = 1\n[[table]]\nkey = \"a\"\ntitle = \"t\"\nrows = [{ group = 0, name = \"x\", score = 1, nation = 0, car = \"game:0\", model = 99 }]\n",
        ] {
            assert!(ScoresFile::parse(bad).is_err(), "{bad}");
        }
        // A name in letters the installed fonts have not keeps its row.
        let other = "format = 1\n[[table]]\nkey = \"a\"\ntitle = \"t\"\nrows = [{ group = 0, name = \"\u{263A}\", score = 1, nation = 0, car = \"game:0\", model = 0 }]\n";
        assert_eq!(
            ScoresFile::parse(other).unwrap().tables[0].groups[0][0].name,
            b"?"
        );
        let mut full = ScoresFile::default();
        for n in 0..MOST_TABLES {
            full.table(&format!("t{n}"), "t").unwrap();
        }
        assert!(full.table("one more", "t").is_err());
    }

    #[test]
    fn a_series_end_shows_the_classes_a_player_got_into_then_the_overall() {
        assert_eq!(end_pages(&[false; GROUPS]), (Vec::new(), false));
        assert_eq!(
            end_pages(&[false, true, false, true, true]),
            (vec![1, 3], true)
        );
        assert_eq!(
            end_pages(&[true, false, false, false, false]),
            (vec![0], false)
        );
    }
}

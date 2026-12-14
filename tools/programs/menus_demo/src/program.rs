//! The game's menus as pages of a program: each page is made from what the game answers to
//! queries (rallies, stages, cars, mods, best scores, standings, ranked times) and what its events
//! tell (the results, the service), and its actions are verbs (a race, the car choice, a page).

use rc2k_program::action::{
    Action, CourseRef, Environment, MessageKind, Mode, Modifiers, Opponents, PlayerSpec, Rules,
    StartSpec,
};
use rc2k_program::block::{Block, BlockWriter, Fields};
use rc2k_program::event::Event;
use rc2k_program::guest::{Failure, query, store_get, store_put};
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, Order, Place, Visibility};
use rc2k_program::page::{
    Backdrop, Column, ColumnColour, ColumnKind, Page, PageBuildIn, PageEventIn, PageLayout,
    PageValue, PictureSource, TableRow, Widget,
};
use rc2k_program::picker::{CarOffer, CarPickedIn, CarPicker};
use rc2k_program::query::{
    CarRecord, ModRecord, QueryArgs, RallyRecord, RankingRow, RecordRow, StageRecord, StandingRow,
    Topic,
};
use rc2k_program::registration::{InitOut, Param, Registration};
use rc2k_program::results::{ResultsIn, ServiceIn};
use rc2k_program::wire::Rec;
use std::cell::{Cell, RefCell};

// Handlers.
const ENTRIES: u32 = 1;
const PICK: u32 = 2;
const BUILD: u32 = 3;
const EVENT: u32 = 4;
const CAR_PICKED: u32 = 5;
const FINISHED: u32 = 6;
const SERVICE: u32 = 7;

// Pages.
const MAIN: u32 = 1;
const RALLIES: u32 = 2;
const RALLY: u32 = 3;
const STAGES: u32 = 4;
const STAGE: u32 = 5;
const SCORES: u32 = 6;
const STANDINGS: u32 = 7;
const RESULTS: u32 = 8;
const OPTIONS: u32 = 9;
const SOUND: u32 = 10;
const VISUAL: u32 = 11;
const CONTROLS: u32 = 12;
const MODS: u32 = 13;
const SERVICE_PAGE: u32 = 14;
const NOT_THERE: u32 = 15;

// Tokens: the main menu's rows are the pages they open.
const ROW: u32 = 1000;
const PICK_CAR: u32 = 1;
const START: u32 = 2;
const GROUP: u32 = 3;
const CLASS: u32 = 4;
const VOLUME: u32 = 10;
const TICK: u32 = 20;
const SERVICE_DONE: u32 = 6;
const REPAIR: u32 = 100;
const TABLE: u32 = 2000;
const RACE_TOKEN: u64 = 77;
const ENTRY_KEY: &str = "menus";

const PARTS: [&str; 14] = [
    "Engine",
    "Body",
    "Exhaust",
    "Electrics",
    "Turbo",
    "Lights",
    "Cooling",
    "Steering",
    "Clutch",
    "Suspension",
    "Differential",
    "Brakes",
    "Gearbox",
    "Tyres",
];
const VOLUMES: [&str; 3] = ["Music", "Engine sound", "Effects"];
const TICKS: [&str; 4] = [
    "Rear view mirror",
    "Speedometer",
    "Damage on the HUD",
    "Skid marks",
];
const KEYS: [(&str, &str); 8] = [
    ("Accelerate", "Up"),
    ("Brake", "Down"),
    ("Steer left", "Left"),
    ("Steer right", "Right"),
    ("Gear up", "A"),
    ("Gear down", "Z"),
    ("Handbrake", "Space"),
    ("Look back", "L"),
];

thread_local! {
    static RALLY_AT: Cell<usize> = const { Cell::new(0) };
    static STAGE_AT: Cell<usize> = const { Cell::new(0) };
    static CAR: RefCell<String> = const { RefCell::new(String::new()) };
    static GROUP_AT: Cell<u32> = const { Cell::new(0) };
    static CLASS_AT: Cell<u32> = const { Cell::new(0) };
    static LAST: RefCell<Option<Last>> = const { RefCell::new(None) };
    static SERVICING: RefCell<Option<Servicing>> = const { RefCell::new(None) };
}

/// The player's last stage, as `stage.finished` told it.
struct Last {
    position: u8,
    total_ms: u32,
}

/// The service being worked: each part's damage and the seconds its repair takes.
struct Servicing {
    available: u32,
    used: u32,
    damage: [u32; 14],
    seconds: [u32; 14],
}

fn blocked(what: &str, e: impl std::fmt::Debug) -> Failure {
    Failure(format!("{what}: {e:?}"))
}

fn action(a: Action) -> Result<Vec<u8>, Failure> {
    a.block()
        .map_err(|e| blocked("the action does not fit a block", e))
}

fn message(text: &str) -> Result<Vec<u8>, Failure> {
    action(Action::ShowMessage {
        text: text.to_owned(),
        kind: MessageKind::Info,
    })
}

pub fn init() -> Result<InitOut, Failure> {
    let registration = |event, handler, param| Registration {
        event,
        handler,
        param,
    };
    Ok(InitOut {
        registrations: vec![
            registration(Event::MenuEntries, ENTRIES, Param::Place(Place::RallyModes)),
            registration(Event::MenuPick, PICK, Param::None),
            registration(Event::PageBuild, BUILD, Param::None),
            registration(Event::PageEvent, EVENT, Param::None),
            registration(Event::CarPicked, CAR_PICKED, Param::None),
            registration(Event::StageFinished, FINISHED, Param::None),
            registration(Event::RallyService, SERVICE, Param::None),
        ],
        ..Default::default()
    })
}

fn entries(input: &[u8]) -> Result<Vec<u8>, Failure> {
    EntriesIn::parse(input).ok_or_else(|| Failure("the entries' input does not read".into()))?;
    EntriesOut {
        add: vec![Entry {
            key: ENTRY_KEY.to_owned(),
            label: "Menus".to_owned(),
            order: Order::Last,
            enabled: true,
            visibility: Visibility::Shown,
        }],
    }
    .block()
    .map_err(|e| blocked("the entries do not fit a block", e))
}

/// The records the game answers to a query.
fn records<T>(
    topic: Topic,
    args: &QueryArgs,
    read: impl Fn(&mut Fields<'_>) -> Option<T>,
) -> Result<Vec<T>, Failure> {
    let bytes = query(
        topic.code(),
        u32::from(topic.latest_version()),
        args,
        1 << 18,
    )
    .map_err(|e| blocked(&format!("the query {topic:?} was refused"), e))?;
    let block = Block::parse(&bytes).map_err(|e| blocked("the answer does not read", e))?;
    block
        .all(topic.answer_tag())
        .map(|data| {
            let mut rec =
                Rec::open(data).ok_or_else(|| Failure("a record has no version".into()))?;
            read(&mut rec.fields).ok_or_else(|| Failure("a record does not read".into()))
        })
        .collect()
}

/// A table the game may not hold now: an empty one then.
fn held<T>(topic: Topic, ints: &[i64], read: impl Fn(&mut Fields<'_>) -> Option<T>) -> Vec<T> {
    let args = QueryArgs {
        ids: Vec::new(),
        ints: ints.to_vec(),
    };
    records(topic, &args, read).unwrap_or_default()
}

fn single_rallies() -> Result<Vec<RallyRecord>, Failure> {
    let mut all = records(Topic::Rallies, &QueryArgs::default(), RallyRecord::read)?;
    all.retain(|r| r.playable_in & Mode::SingleRally.bit() != 0);
    Ok(all)
}

fn stage_records() -> Result<Vec<StageRecord>, Failure> {
    records(Topic::Stages, &QueryArgs::default(), StageRecord::read)
}

fn column(head: &str, weight: u8, right: bool, kind: ColumnKind) -> Column {
    Column {
        kind,
        head: head.to_owned(),
        weight,
        right,
        colour: ColumnColour::Plain,
    }
}

fn row(cells: Vec<String>, highlight: bool, token: u32) -> TableRow {
    TableRow {
        cells,
        highlight,
        token,
    }
}

fn button(token: u32, label: &str) -> Widget {
    Widget::Button {
        token,
        label: label.to_owned(),
    }
}

fn fact(label: &str, value: &str) -> Widget {
    Widget::Fact {
        label: label.to_owned(),
        value: value.to_owned(),
    }
}

/// A car id's number for a `Car` cell: the id's place in the cars' list.
fn car_numbers() -> Vec<String> {
    records(Topic::Cars, &QueryArgs::default(), CarRecord::read)
        .map(|cars| cars.into_iter().map(|c| c.id).collect())
        .unwrap_or_default()
}

fn car_cell(ids: &[String], id: &str) -> String {
    ids.iter().position(|c| c == id).unwrap_or(0).to_string()
}

/// "1:02.31" from hundredths of a second.
fn clock(hundredths: u32) -> String {
    format!(
        "{}:{:02}.{:02}",
        hundredths / 6000,
        hundredths / 100 % 60,
        hundredths % 100
    )
}

fn main_page() -> Page {
    let rows = [
        (RALLIES, "Single rally"),
        (STAGES, "Time trial"),
        (NOT_THERE, "Arcade"),
        (STANDINGS, "Championship"),
        (SCORES, "Best scores"),
        (RESULTS, "Last results"),
        (OPTIONS, "Options"),
        (MODS, "Mods"),
        (NOT_THERE + 1, "Replays"),
    ];
    let mut widgets = vec![Widget::Heading("The game's menus".to_owned())];
    widgets.extend(rows.iter().map(|(page, label)| button(ROW + page, label)));
    Page {
        title: "Main menu".to_owned(),
        widgets,
    }
}

fn rallies_page() -> Result<Page, Failure> {
    let rows = single_rallies()?
        .into_iter()
        .enumerate()
        .map(|(n, r)| {
            row(
                vec![r.name, r.stages.len().to_string(), r.source],
                false,
                TABLE + n as u32 + 1,
            )
        })
        .collect();
    Ok(Page {
        title: "Single rally".to_owned(),
        widgets: vec![
            Widget::Layout(PageLayout::Results),
            Widget::Table {
                columns: vec![
                    column("Rally", 5, false, ColumnKind::Text),
                    column("Stages", 2, true, ColumnKind::Text),
                    column("From", 3, false, ColumnKind::Text),
                ],
                rows,
            },
        ],
    })
}

fn rally_page() -> Result<Page, Failure> {
    let rallies = single_rallies()?;
    let rally = rallies
        .get(RALLY_AT.get())
        .ok_or_else(|| Failure("the chosen rally is not there".into()))?;
    let stages = stage_records()?;
    let metres: u32 = rally
        .stages
        .iter()
        .filter_map(|s| stages.iter().find(|r| r.place == s.place))
        .map(|r| r.length_m)
        .sum();
    let first = rally.stages.first().map_or(0, |s| s.place);
    let car = CAR.with_borrow(|c| {
        if c.is_empty() {
            "the first of the list".to_owned()
        } else {
            c.clone()
        }
    });
    Ok(Page {
        title: rally.name.clone(),
        widgets: vec![
            Widget::Backdrop(Backdrop::Panel),
            Widget::Picture {
                source: PictureSource::Stage {
                    place: first,
                    country: true,
                },
                rows: 5,
            },
            fact("Stages", &rally.stages.len().to_string()),
            fact("Length", &format!("{:.1} km", f64::from(metres) / 1000.0)),
            fact("Car", &car),
            button(PICK_CAR, "Choose the car"),
            button(START, "Start the rally"),
        ],
    })
}

fn stages_page() -> Result<Page, Failure> {
    let rallies = single_rallies()?;
    let stages = stage_records()?;
    let mut rows = Vec::new();
    for (r, rally) in rallies.iter().enumerate() {
        for (s, stage) in rally.stages.iter().enumerate() {
            if let Some(record) = stages.iter().find(|x| x.place == stage.place) {
                rows.push(row(
                    vec![
                        record.name.clone(),
                        rally.name.clone(),
                        format!("{} m", record.length_m),
                    ],
                    false,
                    TABLE + (r * 100 + s) as u32 + 1,
                ));
            }
        }
    }
    Ok(Page {
        title: "Time trial".to_owned(),
        widgets: vec![
            Widget::Layout(PageLayout::Results),
            Widget::Table {
                columns: vec![
                    column("Stage", 4, false, ColumnKind::Text),
                    column("Rally", 4, false, ColumnKind::Text),
                    column("Length", 2, true, ColumnKind::Figures),
                ],
                rows,
            },
        ],
    })
}

fn stage_page() -> Result<Page, Failure> {
    let rallies = single_rallies()?;
    let stages = stage_records()?;
    let rally = rallies
        .get(RALLY_AT.get())
        .ok_or_else(|| Failure("the chosen rally is not there".into()))?;
    let place = rally
        .stages
        .get(STAGE_AT.get())
        .ok_or_else(|| Failure("the chosen stage is not there".into()))?
        .place;
    let record = stages.iter().find(|r| r.place == place);
    let car = CAR.with_borrow(|c| {
        if c.is_empty() {
            "the first of the list".to_owned()
        } else {
            c.clone()
        }
    });
    Ok(Page {
        title: record.map_or_else(|| "Stage".to_owned(), |r| r.name.clone()),
        widgets: vec![
            Widget::Backdrop(Backdrop::Frame),
            Widget::Picture {
                source: PictureSource::Stage {
                    place,
                    country: true,
                },
                rows: 5,
            },
            fact(
                "Length",
                &record.map_or(String::new(), |r| format!("{} m", r.length_m)),
            ),
            fact("Car", &car),
            button(PICK_CAR, "Choose the car"),
            button(START, "Start the stage"),
        ],
    })
}

fn flag_rows(rows: &[RecordRow]) -> Vec<TableRow> {
    let ids = car_numbers();
    rows.iter()
        .enumerate()
        .map(|(n, r)| {
            row(
                vec![
                    (n + 1).to_string(),
                    r.nation.to_string(),
                    r.name.clone(),
                    car_cell(&ids, &r.car),
                    r.figure.to_string(),
                ],
                r.own,
                0,
            )
        })
        .collect()
}

fn scores_page() -> Page {
    let group = GROUP_AT.get();
    let rows = held(Topic::Records, &[0, i64::from(group)], RecordRow::read);
    Page {
        title: "Best scores".to_owned(),
        widgets: vec![
            Widget::Layout(PageLayout::Results),
            Widget::Choice {
                token: GROUP,
                label: "Group".to_owned(),
                options: (1..=5).map(|n| n.to_string()).collect(),
                selected: group,
            },
            Widget::Divider,
            Widget::Table {
                columns: vec![
                    column("", 1, false, ColumnKind::Text),
                    column("", 1, false, ColumnKind::Flag),
                    column("Driver", 5, false, ColumnKind::Text),
                    column("", 2, false, ColumnKind::Car),
                    column("Score", 3, true, ColumnKind::Text),
                ],
                rows: flag_rows(&rows),
            },
        ],
    }
}

fn standings_page() -> Page {
    let class = CLASS_AT.get();
    let rows = held(Topic::Standings, &[i64::from(class)], StandingRow::read);
    let ids = car_numbers();
    let table = rows
        .iter()
        .take(32)
        .map(|r: &StandingRow| {
            row(
                vec![
                    r.position.to_string(),
                    r.nation.to_string(),
                    r.name.clone(),
                    car_cell(&ids, &r.car),
                    r.stages[6].to_string(),
                    r.overall[6].to_string(),
                ],
                r.own,
                0,
            )
        })
        .collect();
    let mut widgets = vec![
        Widget::Layout(PageLayout::Results),
        Widget::Choice {
            token: CLASS,
            label: "Class".to_owned(),
            options: (1..=4).map(|n| n.to_string()).collect(),
            selected: class,
        },
        Widget::Divider,
    ];
    if rows.is_empty() {
        widgets.push(Widget::Text(
            "The standings are held while a championship is under way.".to_owned(),
        ));
    }
    Page {
        title: "Championship".to_owned(),
        widgets: {
            widgets.push(Widget::Table {
                columns: vec![
                    column("", 1, false, ColumnKind::Text),
                    column("", 1, false, ColumnKind::Flag),
                    column("Driver", 5, false, ColumnKind::Text),
                    column("", 2, false, ColumnKind::Car),
                    column("Stages", 2, true, ColumnKind::Text),
                    column("Overall", 2, true, ColumnKind::Text),
                ],
                rows: table,
            });
            widgets
        },
    }
}

fn results_page() -> Page {
    let ranked = held(Topic::Ranking, &[], RankingRow::read);
    let ids = car_numbers();
    let table: Vec<TableRow> = ranked
        .iter()
        .take(40)
        .map(|r| {
            row(
                vec![
                    r.position.to_string(),
                    r.nation.to_string(),
                    r.name.clone(),
                    car_cell(&ids, &r.car),
                    clock(r.time),
                    clock(r.rally_time),
                ],
                r.own,
                0,
            )
        })
        .collect();
    let mut widgets = vec![Widget::Layout(PageLayout::Results)];
    let last = LAST.with_borrow(|l| {
        l.as_ref().map(|l| {
            if l.position == 0 {
                "no result".to_owned()
            } else {
                format!("place {} in {}", l.position, clock(l.total_ms / 10))
            }
        })
    });
    widgets.push(fact(
        "Your last stage",
        &last.unwrap_or_else(|| "none yet".to_owned()),
    ));
    widgets.push(Widget::Divider);
    if ranked.is_empty() {
        widgets.push(Widget::Text("No ranked times are held now.".to_owned()));
    }
    widgets.push(Widget::Table {
        columns: vec![
            column("", 1, false, ColumnKind::Text),
            column("", 1, false, ColumnKind::Flag),
            column("Driver", 4, false, ColumnKind::Text),
            column("", 2, false, ColumnKind::Car),
            column("Stage", 3, true, ColumnKind::Figures),
            column("Rally", 3, true, ColumnKind::Figures),
        ],
        rows: table,
    });
    Page {
        title: "Results".to_owned(),
        widgets,
    }
}

fn setting(name: &str, default: i32) -> i32 {
    store_get(name, 16)
        .ok()
        .flatten()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .and_then(|text| text.parse().ok())
        .unwrap_or(default)
}

fn keep(name: &str, value: i32) -> Result<(), Failure> {
    store_put(name, value.to_string().as_bytes())
        .map_err(|e| blocked("the store refused a setting", e))
}

fn options_page() -> Page {
    Page {
        title: "Options".to_owned(),
        widgets: vec![
            button(ROW + SOUND, "Sound"),
            button(ROW + VISUAL, "Visual preferences"),
            button(ROW + CONTROLS, "Controls"),
        ],
    }
}

fn sound_page() -> Page {
    let mut widgets = vec![Widget::Backdrop(Backdrop::Panel)];
    for (n, name) in VOLUMES.iter().enumerate() {
        widgets.push(Widget::Slider {
            token: VOLUME + n as u32,
            label: (*name).to_owned(),
            min: 0,
            max: 100,
            step: 10,
            value: setting(&format!("volume{n}"), 70),
        });
    }
    widgets.push(Widget::Gauge {
        label: "Loudness".to_owned(),
        value: (0..3)
            .map(|n| setting(&format!("volume{n}"), 70))
            .sum::<i32>()
            / 3,
        max: 100,
    });
    Page {
        title: "Sound".to_owned(),
        widgets,
    }
}

fn visual_page() -> Page {
    let mut widgets = Vec::new();
    for (n, name) in TICKS.iter().enumerate() {
        let token = TICK + n as u32;
        widgets.push(Widget::Toggle {
            token,
            label: (*name).to_owned(),
            on: setting(&format!("tick{n}"), 1) != 0,
        });
        widgets.push(Widget::State {
            token,
            enabled: true,
            highlight: false,
            tick: true,
            help: String::new(),
        });
    }
    widgets.push(Widget::Choice {
        token: TICK + 10,
        label: "Detail".to_owned(),
        options: ["Low", "Medium", "High"].map(str::to_owned).to_vec(),
        selected: setting("detail", 1) as u32,
    });
    Page {
        title: "Visual preferences".to_owned(),
        widgets,
    }
}

fn controls_page() -> Page {
    let mut widgets = vec![Widget::Layout(PageLayout::Columns)];
    widgets.extend(KEYS.iter().map(|(action, key)| fact(action, key)));
    Page {
        title: "Controls".to_owned(),
        widgets,
    }
}

fn mods_page() -> Page {
    let mods = held(Topic::Mods, &[], ModRecord::read);
    let table = mods
        .iter()
        .map(|m| {
            row(
                vec![
                    m.name.clone(),
                    m.version.clone(),
                    if m.in_force {
                        "on"
                    } else if m.enabled {
                        "pending"
                    } else {
                        "off"
                    }
                    .to_owned(),
                ],
                m.id == "menus_demo",
                0,
            )
        })
        .collect();
    Page {
        title: "Mods".to_owned(),
        widgets: vec![
            Widget::Layout(PageLayout::Results),
            Widget::Table {
                columns: vec![
                    column("Mod", 5, false, ColumnKind::Text),
                    column("Version", 2, false, ColumnKind::Text),
                    column("State", 2, true, ColumnKind::Text),
                ],
                rows: table,
            },
        ],
    }
}

fn service_page() -> Page {
    SERVICING.with_borrow(|servicing| {
        let Some(s) = servicing else {
            return Page {
                title: "Service area".to_owned(),
                widgets: vec![Widget::Text("No service now.".to_owned())],
            };
        };
        let mut widgets = vec![
            fact("Time available", &format!("{} s", s.available)),
            fact("Time used", &format!("{} s", s.used)),
            button(ROW + RESULTS, "Stage results"),
            Widget::Divider,
        ];
        for (n, name) in PARTS.iter().enumerate() {
            widgets.push(Widget::Gauge {
                label: (*name).to_owned(),
                value: s.damage[n].min(100) as i32,
                max: 100,
            });
        }
        for (n, name) in PARTS.iter().enumerate() {
            if s.damage[n] > 0 {
                widgets.push(button(
                    REPAIR + n as u32,
                    &format!("Repair {name} ({} s)", s.seconds[n]),
                ));
            }
        }
        widgets.push(button(SERVICE_DONE, "Leave the service"));
        Page {
            title: "Service area".to_owned(),
            widgets,
        }
    })
}

fn not_there(n: u32) -> Page {
    let text = if n == NOT_THERE {
        "The arcade cannot be started or listed by a program yet."
    } else {
        "Replays and saved games are not readable by a program yet."
    };
    Page {
        title: "Not available".to_owned(),
        widgets: vec![Widget::Text(text.to_owned())],
    }
}

fn build(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let asked = PageBuildIn::parse(input)
        .ok_or_else(|| Failure("the page.build input does not read".into()))?;
    let page = match asked.page {
        RALLIES => rallies_page()?,
        RALLY => rally_page()?,
        STAGES => stages_page()?,
        STAGE => stage_page()?,
        SCORES => scores_page(),
        STANDINGS => standings_page(),
        RESULTS => results_page(),
        OPTIONS => options_page(),
        SOUND => sound_page(),
        VISUAL => visual_page(),
        CONTROLS => controls_page(),
        MODS => mods_page(),
        SERVICE_PAGE => service_page(),
        n @ (NOT_THERE | 16) => not_there(n),
        _ => main_page(),
    };
    let mut block = BlockWriter::new();
    page.write(&mut block)
        .map_err(|e| blocked("the page does not fit a block", e))?;
    Ok(block.finish())
}

fn picker() -> Result<CarPicker, Failure> {
    let cars = records(Topic::Cars, &QueryArgs::default(), CarRecord::read)?;
    Ok(CarPicker {
        token: RACE_TOKEN,
        title: "Menus demo".to_owned(),
        start: String::new(),
        offers: cars
            .into_iter()
            .take(64)
            .map(|c| CarOffer {
                car: c.id,
                note: format!("{} bhp", c.power_hp),
                choosable: true,
                reason: String::new(),
            })
            .collect(),
    })
}

/// The car chosen on the car screen, or else the first car of the game's list.
fn chosen_car() -> Result<String, Failure> {
    let chosen = CAR.with_borrow(String::clone);
    if !chosen.is_empty() {
        return Ok(chosen);
    }
    records(Topic::Cars, &QueryArgs::default(), CarRecord::read)?
        .into_iter()
        .next()
        .map(|c| c.id)
        .ok_or_else(|| Failure("the game has no cars".into()))
}

/// A field of five rivals for a whole rally (the first cars of the list, of a middle skill); a
/// time trial has none.
fn rivals(mode: Mode) -> Result<Option<Opponents>, Failure> {
    if mode == Mode::TimeTrial {
        return Ok(None);
    }
    let cars = records(Topic::Cars, &QueryArgs::default(), CarRecord::read)?;
    Ok(Some(Opponents {
        cars: cars
            .into_iter()
            .filter(|c| c.id.starts_with("game:"))
            .take(5)
            .map(|c| c.id)
            .collect(),
        skill: 50,
    }))
}

fn start(mode: Mode) -> Result<Vec<u8>, Failure> {
    let rallies = single_rallies()?;
    let Some(rally) = rallies.get(RALLY_AT.get()) else {
        return message("The rally is not there.");
    };
    let course = match mode {
        Mode::TimeTrial => CourseRef::RallyStage {
            rally: rally.id.clone(),
            stage: STAGE_AT.get() as u32 + 1,
        },
        _ => CourseRef::Rally(rally.id.clone()),
    };
    action(Action::StartRace(Box::new(StartSpec {
        mode,
        course,
        players: vec![PlayerSpec {
            car: chosen_car()?,
            setup: Vec::new(),
            modifiers: Modifiers::NEUTRAL,
            start_state: None,
        }],
        environment: Environment::default(),
        opponents: rivals(mode)?,
        rules: Rules::default(),
        records_key: rally.records_key.clone(),
        token: RACE_TOKEN,
    })))
}

fn event(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let change = PageEventIn::parse(input)
        .ok_or_else(|| Failure("the page.event input does not read".into()))?;
    let (page, token) = (change.page, change.token);
    match (token, change.value) {
        (t, PageValue::None) if t >= ROW => {
            let target = t - ROW;
            return action(Action::OpenPage(target));
        }
        (t, PageValue::Index(n)) if page == RALLIES && t > TABLE => {
            RALLY_AT.set(n as usize);
            return action(Action::OpenPage(RALLY));
        }
        (t, PageValue::Index(_)) if page == STAGES && t > TABLE => {
            let code = t - TABLE - 1;
            RALLY_AT.set((code / 100) as usize);
            STAGE_AT.set((code % 100) as usize);
            return action(Action::OpenPage(STAGE));
        }
        (PICK_CAR, PageValue::None) => return action(Action::PickCar(Box::new(picker()?))),
        (START, PageValue::None) => {
            return start(if page == STAGE {
                Mode::TimeTrial
            } else {
                Mode::SingleRally
            });
        }
        (GROUP, PageValue::Index(n)) => GROUP_AT.set(n),
        (CLASS, PageValue::Index(n)) => CLASS_AT.set(n),
        (t, PageValue::Int(n)) if (VOLUME..VOLUME + 3).contains(&t) => {
            keep(&format!("volume{}", t - VOLUME), n)?;
        }
        (t, PageValue::Bool(on)) if (TICK..TICK + 4).contains(&t) => {
            keep(&format!("tick{}", t - TICK), i32::from(on))?;
        }
        (t, PageValue::Index(n)) if t == TICK + 10 => keep("detail", n as i32)?,
        (SERVICE_DONE, _) => return action(Action::ClosePage),
        (t, PageValue::None) if (REPAIR..REPAIR + 14).contains(&t) => {
            let part = (t - REPAIR) as usize;
            let repaired = SERVICING.with_borrow_mut(|servicing| {
                servicing.as_mut().filter(|s| s.damage[part] > 0).map(|s| {
                    s.used += s.seconds[part];
                    s.damage[part] = 0;
                })
            });
            if repaired.is_some() {
                return action(Action::RepairParts(1 << part));
            }
        }
        _ => {}
    }
    action(Action::Nothing)
}

fn car_picked(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let picked = CarPickedIn::parse(input)
        .ok_or_else(|| Failure("car.picked's input does not read".into()))?;
    if let Some(car) = picked.car {
        CAR.with_borrow_mut(|c| *c = car);
    }
    action(Action::Nothing)
}

fn finished(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let ResultsIn { results } = ResultsIn::parse(input)
        .ok_or_else(|| Failure("stage.finished's input does not read".into()))?;
    if results.token == RACE_TOKEN
        && let Some(car) = results.cars.first()
    {
        LAST.with_borrow_mut(|l| {
            *l = Some(Last {
                position: car.position,
                total_ms: car.total_ms,
            });
        });
        return action(Action::OpenPage(RESULTS));
    }
    action(Action::Nothing)
}

fn service(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let given = ServiceIn::parse(input)
        .ok_or_else(|| Failure("rally.service's input does not read".into()))?;
    SERVICING.with_borrow_mut(|s| {
        *s = Some(Servicing {
            available: given.seconds_available,
            used: 0,
            damage: given.parts.map(|p| p.damage),
            seconds: given.parts.map(|p| p.seconds),
        });
    });
    action(Action::OpenPage(SERVICE_PAGE))
}

fn pick(_input: &[u8]) -> Result<Vec<u8>, Failure> {
    action(Action::OpenPage(MAIN))
}

pub fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    match handler {
        ENTRIES => entries(input),
        PICK => pick(input),
        BUILD => build(input),
        EVENT => event(input),
        CAR_PICKED => car_picked(input),
        FINISHED => finished(input),
        SERVICE => service(input),
        other => Err(Failure(format!("no handler {other}"))),
    }
}

rc2k_program::interface_program!(init, call);

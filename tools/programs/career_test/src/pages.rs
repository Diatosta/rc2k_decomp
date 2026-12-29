//! The career's pages: what `build_page` answers for each page's number.
//!
//! A page is a title and a list of widgets, from the top of the screen down. A text that
//! begins with `text:` is a key of the mod's language files, `mods/career_test/lang/en.toml`
//! (English) and `mods/career_test/lang/pt.toml` (Portuguese): the game shows the words of the
//! player's language. Figures after `|`s go into the text's `{0}`, `{1}`: `text:terms|500|2500`
//! is the line `terms = "fee {0}, win {1}"` of en.toml, shown as "fee 500, win 2500". A button
//! and a row of a list carry a token of `crate::tokens`: `page_changed` is told the token of the
//! one picked.

use crate::career::Career;
use crate::catalog::Catalog;
use crate::rules::{self, NotRepaired};
use crate::service::Service;
use crate::tokens::*;
use crate::{LAST_RALLY, LastRally};
use rc2k_program::limits::MAX_LABEL_CHARS;
use rc2k_program::page::{ListItem, Page, Widget};
use rc2k_program::service::{SETUP_MOST, part_damages};

/// The page of a player who has no career yet: one button that begins one.
///
/// Its keys, in mods/career_test/lang/en.toml: `career = "Career"` (the title),
/// `no_career = "You have no career yet."` and `new_career = "New career ({0} to spend)"`.
pub fn no_career() -> Page {
    Page::new(
        "text:career",
        vec![
            Widget::Text("text:no_career".into()),
            Widget::Button {
                token: NEW,
                label: format!("text:new_career|{}", rules::START_MONEY),
            },
        ],
    )
}

/// The home page: the money, the car, its condition, the last race, and the ways on.
///
/// Its keys, in mods/career_test/lang/en.toml: the title `career`, the labels `money`, `car`,
/// `condition`, `last_race`, `events`, `garage`, `repair` and `start_again`, and the values
/// `as_new`, `condition_worn = "{0} parts, repairs {1}"`, `buy_first`, `nothing_to_do` and
/// `repair_page`. The last race's value is the `last_...` key `rally_finished` stored in the
/// career.
pub fn home(career: &Career, catalog: &Catalog) -> Page {
    // How many of the car's 14 parts are worn, and what repairing them all would cost.
    let damages = part_damages(&career.damage);
    let worn = damages.iter().filter(|damage| **damage > 0).count();
    let repair_cost = rules::repair_total(&damages);
    let condition = if worn == 0 {
        "text:as_new".to_owned()
    } else {
        format!("text:condition_worn|{worn}|{repair_cost}")
    };

    // The row that opens the garage's repair page: greyed, with the reason as its value,
    // while there is nothing to repair.
    let mut repair_row = ListItem::new("text:repair", GO_REPAIR);
    if career.car.is_none() {
        repair_row.value = "text:buy_first".into();
        repair_row.enabled = false;
    } else if worn == 0 {
        repair_row.value = "text:nothing_to_do".into();
        repair_row.enabled = false;
    } else {
        repair_row.value = "text:repair_page".into();
    }

    Page::new(
        "text:career",
        vec![
            // A fact is a label and a value the player cannot change.
            Widget::Fact {
                label: "text:money".into(),
                value: career.money.to_string(),
            },
            Widget::Fact {
                label: "text:car".into(),
                value: format!(
                    "{} {}/{}/{}",
                    car_name(career, catalog),
                    career.ups[0],
                    career.ups[1],
                    career.ups[2]
                ),
            },
            Widget::Fact {
                label: "text:condition".into(),
                value: condition,
            },
            Widget::Fact {
                label: "text:last_race".into(),
                value: if career.last.is_empty() {
                    "-".into()
                } else {
                    career.last.clone()
                },
            },
            Widget::Button {
                token: GO_EVENTS,
                label: "text:events".into(),
            },
            Widget::Button {
                token: GO_GARAGE,
                label: "text:garage".into(),
            },
            Widget::List(vec![repair_row]),
            Widget::Button {
                token: GO_ASK,
                label: "text:start_again".into(),
            },
        ],
    )
}

/// The garage: the dealer's button and a row for each of the three upgrades.
///
/// Its keys, in mods/career_test/lang/en.toml: the title `garage`, the labels `money`, `car`,
/// `dealer` and `back`; each upgrade's row is `upgrade_0` .. `upgrade_2` (power, grip, brakes),
/// with `_at` ("Upgrade power (level {0})") or `_to` ("Upgrade power to level {0}") after it,
/// and its value `buy_first`, `the_top` or `not_enough = "{0} - not enough money"`.
pub fn garage(career: &Career, catalog: &Catalog) -> Page {
    let mut upgrade_rows = Vec::new();
    for (upgrade, level) in career.ups.into_iter().enumerate() {
        // Each upgrade has its own texts (`upgrade_0` is the power's), so that a language
        // names it in its own word order. The row's value is the price, or why it is greyed.
        let mut row = ListItem::new("", UPGRADE + upgrade as u32);
        match rules::upgrade_price(level) {
            _ if career.car.is_none() => {
                row.label = format!("text:upgrade_{upgrade}|{level}");
                row.value = "text:buy_first".into();
                row.enabled = false;
            }
            None => {
                row.label = format!("text:upgrade_{upgrade}_at|{level}");
                row.value = "text:the_top".into();
                row.enabled = false;
            }
            Some(price) if price > career.money => {
                row.label = format!("text:upgrade_{upgrade}_to|{}", level + 1);
                row.value = format!("text:not_enough|{price}");
                row.enabled = false;
            }
            Some(price) => {
                row.label = format!("text:upgrade_{upgrade}_to|{}", level + 1);
                row.value = price.to_string();
            }
        }
        upgrade_rows.push(row);
    }

    Page::new(
        "text:garage",
        vec![
            Widget::Fact {
                label: "text:money".into(),
                value: career.money.to_string(),
            },
            Widget::Fact {
                label: "text:car".into(),
                value: car_name(career, catalog),
            },
            Widget::Button {
                token: DEALER,
                label: "text:dealer".into(),
            },
            Widget::List(upgrade_rows),
            Widget::Button {
                token: BACK,
                label: "text:back".into(),
            },
        ],
    )
}

/// The events page: a row for each event of the calendar, with its weather, fee and what a win
/// pays.
///
/// Its keys, in mods/career_test/lang/en.toml: the title `events`, the labels `money` and
/// `back`, an event's name after its weather (`event_rain = "Rain: {0}"`, `event_night`,
/// `event_snow`), and each row's value: `terms = "fee {0}, win {1}"`, `buy_first` or
/// `short_of_money = "fee {0} - not enough money"`. The events' names are the game's rallies'.
pub fn events(career: &Career, catalog: &Catalog) -> Page {
    let mut event_rows = Vec::new();
    for (number, event) in catalog.events.iter().enumerate() {
        let terms = format!(
            "text:terms|{}|{}",
            event.terms.fee,
            rules::prize(1, event.terms.fee)
        );
        // The rally's name is the game's: cut to fit beside the terms. An event in the rain, at
        // night or in snow says so before the name (`event_rain = "Rain: {0}"`).
        let name = rules::fit(&event.name, 28);
        let label = match rules::weather_key(rules::weather(number)) {
            Some(key) => format!("text:{key}|{name}"),
            None => name,
        };
        let mut row = ListItem::new(label, EVENT_AT + number as u32);
        if career.car.is_none() {
            row.value = "text:buy_first".into();
            row.enabled = false;
        } else if event.terms.fee > career.money {
            row.value = format!("text:short_of_money|{}", event.terms.fee);
            row.enabled = false;
        } else {
            row.value = terms;
        }
        event_rows.push(row);
    }

    Page::new(
        "text:events",
        vec![
            Widget::Fact {
                label: "text:money".into(),
                value: career.money.to_string(),
            },
            Widget::List(event_rows),
            Widget::Button {
                token: BACK,
                label: "text:back".into(),
            },
        ],
    )
}

/// The question before the career is deleted.
///
/// Its keys, in mods/career_test/lang/en.toml: `ask_title = "Start again?"`, `ask_text`,
/// `ask_yes = "Yes, start a new career"` and `ask_no = "No, go back"`.
pub fn ask_start_again() -> Page {
    Page::new(
        "text:ask_title",
        vec![
            Widget::Text("text:ask_text".into()),
            Widget::Button {
                token: AGAIN,
                label: "text:ask_yes".into(),
            },
            Widget::Button {
                token: BACK,
                label: "text:ask_no".into(),
            },
        ],
    )
}

/// The page after a rally: what it came to, as `rally_finished` kept it.
///
/// Its keys, in mods/career_test/lang/en.toml: the title `results`, the labels `event`,
/// `result`, `prize`, `repairs` and `money`, `why_uncounted` for a rally that does not count,
/// `no_race` when there is nothing to show, and the button
/// `back_career = "Back to the career"`.
pub fn results(career: &Career) -> Page {
    let back = Widget::Button {
        token: GO_HOME,
        label: "text:back_career".into(),
    };
    let widgets = LAST_RALLY.with_borrow(|last| match last {
        Some(LastRally {
            event,
            result,
            prize,
            counts,
            repairs,
        }) => {
            let mut widgets = vec![
                Widget::Fact {
                    label: "text:event".into(),
                    value: rules::fit(event, MAX_LABEL_CHARS),
                },
                Widget::Fact {
                    label: "text:result".into(),
                    value: result.clone(),
                },
                Widget::Fact {
                    label: "text:prize".into(),
                    value: prize.to_string(),
                },
                Widget::Fact {
                    label: "text:repairs".into(),
                    value: repairs.to_string(),
                },
                Widget::Fact {
                    label: "text:money".into(),
                    value: career.money.to_string(),
                },
            ];
            // A line of its own: a fact's value is cut to the page's column.
            if !counts {
                widgets.push(Widget::Text("text:why_uncounted".into()));
            }
            widgets.push(back.clone());
            widgets
        }
        None => vec![Widget::Text("text:no_race".into()), back.clone()],
    });
    Page::new("text:results", widgets)
}

/// The repair page of the service that is open (`crate::service`): the money, the time left and
/// the penalty; a row for "repair all" and one for each worn part; in a rally the six setups;
/// the way back.
///
/// Its keys, in mods/career_test/lang/en.toml: the title `service`, the labels `money`,
/// `time_left`, `penalty` (its value `penalty_value = "{0} s (over {1})"`) and `stage`; a part's
/// row `part_0` .. `part_13` ("Engine" .. "Tyres") with its value `figures_no_money`,
/// `figures_no_time` or `figures_nothing_to_do`; `car_sound`, `repair_all`, `nothing_fits` and
/// `repair_all_value`; a setup's label `setup_0` .. `setup_5` ("Gear ratio {0} {1}" ..
/// "Steering sensitivity") and the tyres' options `tyre_0` .. `tyre_5` ("Slicks" .. "Snow");
/// `no_service` and `back_rally = "< Back to the rally"`.
pub fn service(career: &Career, service: Option<Service>) -> Page {
    // The page asked for with no service open (the game was closed on it).
    let Some(service) = service else {
        return Page::new(
            "text:service",
            vec![
                Widget::Text("text:no_service".into()),
                Widget::Button {
                    token: BACK,
                    label: "text:back_rally".into(),
                },
            ],
        );
    };
    let mut widgets = vec![
        Widget::Fact {
            label: "text:money".into(),
            value: career.money.to_string(),
        },
        // The time still free of a penalty, of the time the service has.
        Widget::Fact {
            label: "text:time_left".into(),
            value: format!(
                "{} / {}",
                rules::seconds_clock(service.free_seconds()),
                rules::seconds_clock(service.available)
            ),
        },
    ];
    if !service.in_garage {
        // The penalty the work done so far costs, and how far over the time it is.
        let over = service.account.used().saturating_sub(service.available);
        widgets.push(Widget::Fact {
            label: "text:penalty".into(),
            value: format!(
                "text:penalty_value|{}|{}",
                service.penalty(),
                rules::seconds_clock(over)
            ),
        });
    }
    // A page too long for one screen is shown as several: what is above the divider stays on
    // every one of them.
    widgets.push(Widget::Divider);
    if !service.in_garage {
        widgets.push(Widget::Fact {
            label: "text:stage".into(),
            value: format!("{}/{}", service.stage, service.stages),
        });
    }

    // A row for each worn part: its damage, its repair time and its price; greyed, with the
    // reason, when the money or the time does not allow it.
    let parts = service.parts_now();
    let mut part_rows = Vec::new();
    for (part, state) in parts.iter().enumerate() {
        if state.damage == 0 {
            continue;
        }
        let price = rules::part_price(part, state.damage);
        let mut figures = format!(
            "{}% {} {price}",
            state.damage.min(100),
            rules::seconds_clock(state.seconds)
        );
        let mut row = ListItem::new(format!("text:part_{part}"), PART_AT + part as u32);
        match rules::repair_check(part, &parts, career.money, service.seconds_left()) {
            Ok(_) => {
                // The seconds of penalty this repair would add, shown before it is chosen.
                let mut after = service.account.clone();
                if !service.in_garage && after.repair(1 << part).is_ok() {
                    let more = after.penalty() - service.penalty();
                    if more > 0 {
                        figures.push_str(&format!(" +{more}s"));
                    }
                }
                row.value = figures;
            }
            Err(NotRepaired::NoMoney) => {
                row.value = format!("text:figures_no_money|{figures}");
                row.enabled = false;
            }
            Err(NotRepaired::NoTime) => {
                row.value = format!("text:figures_no_time|{figures}");
                row.enabled = false;
            }
            Err(NotRepaired::Sound) => {
                row.value = format!("text:figures_nothing_to_do|{figures}");
                row.enabled = false;
            }
        }
        part_rows.push(row);
    }
    if part_rows.is_empty() {
        widgets.push(Widget::Text("text:car_sound".into()));
    } else {
        // "Repair all that fit" first: the parts that fit the money and the time with no
        // penalty, the most damaged first.
        let (mask, price, seconds) = rules::plan_all(&parts, career.money, service.free_seconds());
        let mut all_row = ListItem::new("text:repair_all", REPAIR_ALL);
        if mask == 0 {
            all_row.value = "text:nothing_fits".into();
            all_row.enabled = false;
        } else {
            all_row.value = format!(
                "text:repair_all_value|{}|{}|{price}",
                mask.count_ones(),
                rules::seconds_clock(seconds)
            );
        }
        widgets.push(Widget::List(vec![all_row]));
        widgets.push(Widget::List(part_rows));
    }

    // The setups, in a rally only: each with the time and the price of changing it. `most` is
    // the highest value the game takes for the setup.
    if !service.in_garage {
        for (setup, most) in SETUP_MOST.into_iter().enumerate() {
            let token = SETUP_AT + setup as u32;
            let seconds = service.account.setup_seconds(setup);
            let price = rules::SETUP_PRICE[setup];
            let label = if seconds == 0 && price == 0 {
                format!("text:setup_{setup}")
            } else {
                format!(
                    "text:setup_{setup}|{}|{price}",
                    rules::seconds_clock(seconds)
                )
            };
            let value = service.setups[setup];
            widgets.push(match setup {
                // The gear ratio: a number stepped up and down.
                0 => Widget::Number {
                    token,
                    label,
                    min: 0,
                    max: most as i32,
                    step: 1,
                    value: value as i32,
                    decimals: 0,
                },
                // The tyre: a choice among the game's six, by name.
                1 => Widget::Choice {
                    token,
                    label,
                    options: (0..=most).map(|tyre| format!("text:tyre_{tyre}")).collect(),
                    selected: value,
                },
                // The ride height, the stiffness, the brake balance and the steering: bars,
                // as in the game's own service area.
                _ => Widget::Slider {
                    token,
                    label,
                    min: 0,
                    max: most as i32,
                    step: 1,
                    value: value as i32,
                },
            });
        }
    }
    widgets.push(Widget::Button {
        token: BACK,
        label: "text:back_rally".into(),
    });
    Page::new("text:service", widgets)
}

/// The name of the car the career has, or "-".
fn car_name(career: &Career, catalog: &Catalog) -> String {
    let Some(id) = &career.car else {
        return "-".into();
    };
    match catalog.cars.iter().find(|car| car.id == *id) {
        Some(car) => rules::fit(&car.name, MAX_LABEL_CHARS - 8),
        None => id.clone(),
    }
}

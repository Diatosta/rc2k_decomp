//! The career's service: the repair page's state and what its rows do.
//!
//! There are two services. **In a rally**, between two stages, the game tells the program the
//! parts' damage and repair times and the time the service has (`Event::RallyService`); a
//! repair is the game's to do (`Action::RepairParts`), and work past the time costs a penalty
//! on the next stage. **In the garage**, between rallies, the program works on the damage the
//! career carries, with the repair times of the car's service table, no penalty and no setups.
//!
//! The time is counted by the API's [`Account`], which adds up the work as the game's own
//! service area does; the money is the career's.
//!
//! The messages are text keys of `mods/career_test/lang/en.toml` (and `lang/pt.toml`), shown in
//! the player's language: `nothing_to_do = "nothing to do"`, `no_money = "(money)"` and
//! `no_time = "(time)"`.

use crate::career::{self, Career};
use crate::rules::{self, NotRepaired, PARTS, Part};
use rc2k_program::action::{Action, MessageKind};
use rc2k_program::guest::{self, Failure};
use rc2k_program::query::QueryArgs;
use rc2k_program::results::ServiceIn;
use rc2k_program::service::{
    Account, SETUP_MOST, SETUPS, ServiceTable, TIMES, clear_parts, part_damages,
};
use std::cell::RefCell;

/// The service the repair page is open for.
#[derive(Clone)]
pub struct Service {
    /// The garage's service, between rallies.
    pub in_garage: bool,
    /// In a rally: the stage just driven, from 1, and how many the rally has.
    pub stage: u8,
    pub stages: u8,
    /// The seconds the service allows without a penalty.
    pub available: u32,
    /// The work done so far: the API's account of the service's time.
    pub account: Account,
    /// Each part's damage (0 to 100) and the seconds its repair takes.
    pub parts: [Part; PARTS],
    /// The setups now, and as they were when the service began.
    pub setups: [u32; SETUPS],
    pub setups_at_start: [u32; SETUPS],
}

impl Service {
    /// The seconds of work still allowed: in a rally with the overrun that costs a penalty, in
    /// the garage without.
    pub fn seconds_left(&self) -> u32 {
        rules::work_limit(!self.in_garage, self.available).saturating_sub(self.account.used())
    }

    /// The seconds still free of a penalty.
    pub fn free_seconds(&self) -> u32 {
        self.available.saturating_sub(self.account.used())
    }

    /// The penalty the work done so far costs the next stage, in seconds.
    pub fn penalty(&self) -> u32 {
        if self.in_garage {
            0
        } else {
            self.account.penalty()
        }
    }

    /// The parts with the seconds each would add to the work now. That is not always the
    /// part's own time: work already counted is not counted twice (the gearbox costs nothing
    /// more once a change of gear ratio has opened it).
    pub fn parts_now(&self) -> [Part; PARTS] {
        let mut parts = self.parts;
        for (part, now) in parts.iter_mut().enumerate() {
            // Try the repair on a copy of the account and see how much time it adds.
            let mut after = self.account.clone();
            if after.repair(1 << part).is_ok() {
                now.seconds = after.used() - self.account.used();
            }
        }
        parts
    }
}

thread_local! {
    /// The service the repair page is open for, kept from one call to the next.
    static SERVICE: RefCell<Option<Service>> = const { RefCell::new(None) };
}

/// The service the repair page is open for, if there is one: a copy, for the page's builder to
/// read.
pub fn open_service() -> Option<Service> {
    SERVICE.with_borrow(|service| service.clone())
}

/// Opens the service between two stages of the career's rally, from what the game told of it.
pub fn open_in_rally(told: &ServiceIn) {
    // The repair time of each of the account's 16 items: the 14 parts, then the flat times of
    // the setup changes (the last four items, which share places with the gearbox and tyres).
    let mut times = [0; TIMES];
    for (part, state) in told.parts.iter().enumerate() {
        times[part] = state.seconds;
    }
    times[TIMES - 4..].copy_from_slice(&told.flat_seconds);

    let mut parts = [Part::default(); PARTS];
    for (part, state) in told.parts.iter().enumerate() {
        parts[part] = Part {
            damage: state.damage,
            seconds: state.seconds,
        };
    }
    SERVICE.set(Some(Service {
        in_garage: false,
        stage: told.stage,
        stages: told.stages,
        available: told.seconds_available,
        account: Account::new(times, told.seconds_available, told.setups),
        parts,
        setups: told.setups,
        setups_at_start: told.setups,
    }));
}

/// Opens the garage's service on the damage the career carries. `false`: the game has no
/// service table for the career's car, and no service is opened.
pub fn open_in_garage(career: &Career) -> Result<bool, Failure> {
    let Some(car) = &career.car else {
        return Ok(false);
    };
    // Ask the game for the car's service table (`ServiceTable` asks for it, by the car's id):
    // how long each part's repair takes at the least damage and at the most.
    let Ok(tables) = guest::query::<ServiceTable>(&QueryArgs::ids(&[car]), 1024) else {
        return Ok(false);
    };
    let Some(table) = tables.first() else {
        return Ok(false);
    };
    // The career's 51 damage gauges as the 14 parts' damage, and each part's repair time.
    let damages = part_damages(&career.damage);
    let times = table.times(&damages);
    let mut parts = [Part::default(); PARTS];
    for (part, state) in parts.iter_mut().enumerate() {
        state.damage = damages[part];
        state.seconds = times[part];
    }
    SERVICE.set(Some(Service {
        in_garage: true,
        stage: 0,
        stages: 0,
        available: rules::GARAGE_SECONDS,
        account: Account::new(times, rules::GARAGE_SECONDS, [0; SETUPS]),
        parts,
        setups: [0; SETUPS],
        setups_at_start: [0; SETUPS],
    }));
    Ok(true)
}

/// The player picked a part's row of the repair page (`Some(part)`) or "Repair all that fit"
/// (`None`). The money is paid and the time counted; the answer is what the game does next.
pub fn repair(career: &mut Career, part: Option<usize>) -> Result<Action, Failure> {
    SERVICE.with_borrow_mut(|service| {
        let Some(service) = service else {
            return Ok(Action::Nothing);
        };
        let parts = service.parts_now();

        // Which parts (a bit for each in `mask`) and what they cost.
        let (mask, price) = match part {
            Some(part) => {
                match rules::repair_check(part, &parts, career.money, service.seconds_left()) {
                    Ok(price) => (1u16 << part, price),
                    // The row was greyed for this reason; a pick that comes anyway is told why.
                    Err(why) => {
                        return Ok(Action::ShowMessage {
                            text: match why {
                                NotRepaired::Sound => "text:nothing_to_do".into(),
                                NotRepaired::NoMoney => "text:no_money".into(),
                                NotRepaired::NoTime => "text:no_time".into(),
                            },
                            kind: MessageKind::Info,
                        });
                    }
                }
            }
            None => {
                let (mask, price, _) =
                    rules::plan_all(&parts, career.money, service.free_seconds());
                (mask, price)
            }
        };
        if mask == 0 {
            return Ok(Action::Nothing);
        }

        // Count the time. The account refuses work past what the service allows.
        if service.account.repair(mask).is_err() {
            return Ok(Action::ShowMessage {
                text: "text:no_time".into(),
                kind: MessageKind::Info,
            });
        }
        career.money -= price;
        for (part, state) in service.parts.iter_mut().enumerate() {
            if mask >> part & 1 == 1 {
                state.damage = 0;
            }
        }
        if service.in_garage {
            // The garage works on the career's own gauges: those of the parts go to 0.
            clear_parts(&mut career.damage, mask);
            career::save(career)?;
            Ok(Action::Nothing)
        } else {
            // In a rally the car is the game's: the game repairs the parts.
            career::save(career)?;
            Ok(Action::RepairParts(mask))
        }
    })
}

/// The player set the setup `setup` (0 the gear ratio, 1 the tyre, 2 the ride height, 3 the
/// suspension stiffness, 4 the brake balance, 5 the steering sensitivity) to `value` on the
/// repair page of a rally's service. A setup changed from what the service began with costs
/// its price and its time once; putting it back gives both back.
pub fn set_setup(career: &mut Career, setup: usize, value: u32) -> Result<Action, Failure> {
    SERVICE.with_borrow_mut(|service| {
        let Some(service) = service else {
            return Ok(Action::Nothing);
        };
        if service.in_garage || setup >= SETUPS {
            return Ok(Action::Nothing);
        }
        let value = value.min(SETUP_MOST[setup]);

        // The time, tried on a copy of the account: kept only if the money is there too.
        let mut account = service.account.clone();
        if account.set_setup(setup, value).is_err() {
            return Ok(Action::ShowMessage {
                text: "text:no_time".into(),
                kind: MessageKind::Info,
            });
        }
        let Some(money) = rules::setup_money(
            career.money,
            rules::SETUP_PRICE[setup],
            service.setups_at_start[setup],
            service.setups[setup],
            value,
        ) else {
            return Ok(Action::ShowMessage {
                text: "text:no_money".into(),
                kind: MessageKind::Info,
            });
        };
        service.account = account;
        service.setups[setup] = value;
        career.money = money;
        career::save(career)?;
        // The game sets the car's setup for the next stage.
        Ok(Action::SetSetup {
            setup: setup as u8,
            value,
        })
    })
}

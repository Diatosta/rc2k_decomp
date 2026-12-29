//! The bodies and pictures of the cars mods add with a model of their own, in the menus: held only
//! for the few cars near the front of a ring of cars (`rc2k_core::scene::car_pool`), however many cars
//! the mods add.
//!
//! Each frame of a menu that shows cars says which cars it wants (`frame`). A wanted car that is not
//! held has its files read on a thread of its own (`prepare`): the body's file is read and its shape
//! worked out there, the pictures' files are read ahead (`files::read_ahead`) and their copies at the
//! textures' size made (`gfx::replacement_picture::make_ready`). When that is done the game's thread
//! puts the car in a place (`install`), one car a frame at most: the shape goes into the objects'
//! memory and the pictures into the place's textures, from memory. Until then the car's entry shows
//! no body, and the body and its pictures come together. A car that is no longer wanted when it is
//! ready is dropped. A car whose files cannot be used is said once in the log and stays without a
//! body; the game goes on.
//!
//! Where no thread can be started (the web build) the same work is done on the game's thread, a
//! file a frame.

use crate::errors::{BadInput, Refused};
use crate::gfx::replacement_picture::TextureNeeds;
use crate::menu::carousel_store::EntryLook;
use crate::menu::lists_store::CarListParts;
use crate::owners::Owners;
use rc2k_core::race::car_model::OwnModel;
use rc2k_core::scene::car_pool::{self as rules, PLACES, Pool};
use rc2k_core::scene::carousel::CarouselMenu;
use rc2k_core::scene::object_shape::{ALL_GROUPS, Added, Parsed, ShapeRequest, parse_shape};
use rc2k_core::scene::ring_models::{Room, Used, fits};
use std::collections::BTreeSet;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::sync::{Mutex, MutexGuard, OnceLock};

/// How far to each side of the front entry a ring's cars are wanted: the four entries in sight and
/// those that come into sight with the next turn.
const REACH: u32 = 3;

/// The most bytes of a body's file: the game's room for an object file.
const MOST_FILE_BYTES: u64 = crate::scene::objects::FILE_ROOM as u64;

/// Which ring of cars a frame draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ring {
    /// A menu's carousel, its front entry in front.
    Carousel,
    /// The car choice's page of one car, the car shown in front.
    ShownCar,
}

/// What making a car ready needs, taken on the game's thread.
struct Request {
    car: u32,
    /// The set of cars in force the car is one of.
    set: usize,
    own: OwnModel,
    /// The mod and file of the body's model.
    body: (String, String),
    /// The names of the files the game opens for the car's pictures: each picture and its second.
    pictures: Vec<(Vec<u8>, Vec<u8>)>,
    needs: TextureNeeds,
}

/// A car's body as it goes into the objects' memory.
struct Body {
    parsed: Parsed,
    added: Added,
}

/// A request and how far its work is: the body first, then a picture a step.
struct Job {
    request: Request,
    body: Option<Result<Body, String>>,
    pictures_done: usize,
}

impl Job {
    fn new(request: Request) -> Self {
        Job {
            request,
            body: None,
            pictures_done: 0,
        }
    }

    /// One file's work; true when the job is done.
    fn step(&mut self) -> bool {
        crate::files::read_ahead::as_reader(|| {
            if self.body.is_none() {
                self.body = Some(read_body(&self.request));
                return false;
            }
            // A body that cannot be used: the car has no place, so its pictures are not read.
            if matches!(self.body, Some(Err(_))) {
                return true;
            }
            let Some((name, second)) = self.request.pictures.get(self.pictures_done) else {
                return true;
            };
            read_picture(name, second, self.request.needs);
            self.pictures_done += 1;
            self.pictures_done == self.request.pictures.len()
        })
    }

    fn done(self) -> Ready {
        Ready {
            car: self.request.car,
            set: self.request.set,
            own: self.request.own,
            body: self.body.unwrap_or(Err("its body was not read".to_owned())),
        }
    }
}

/// A car made ready, or why it could not be.
struct Ready {
    car: u32,
    set: usize,
    own: OwnModel,
    body: Result<Body, String>,
}

/// The body's file read and its shape worked out, as the game loads a car's own model whole.
fn read_body(request: &Request) -> Result<Body, String> {
    let (mod_id, file) = &request.body;
    let mut bytes = crate::mods::own_file(mod_id, file, MOST_FILE_BYTES)?
        .ok_or_else(|| format!("its file {file} is not in the mod"))?;
    rc2k_core::race::car_model::patch_pictures(&mut bytes, &request.own.pictures)?;
    let shape = ShapeRequest {
        group_mask: ALL_GROUPS,
        all_points: true,
        turned: true,
        ground_drop: crate::physics::figures::GROUND_DROP,
    };
    // A fault in a mod's file ends the car's body and not the thread.
    let parsed = std::panic::catch_unwind(|| parse_shape(&bytes, shape))
        .map_err(|_| format!("its file {file} cannot be read as an object file"))?
        .map_err(|why| format!("its file {file} is not an object file: {}", why.0))?;
    let Parsed::Shape(mut shape) = parsed else {
        return Err(format!("its file {file} has no faces to show"));
    };
    shape.measure_reach(crate::math::x87::int_hypot);
    Ok(Body {
        added: shape.added(),
        parsed: Parsed::Shape(shape),
    })
}

/// A picture's files read ahead and its copy at the texture's size made, so the game's load of the
/// picture reads no disk. What cannot be read is left to that load, which says so.
fn read_picture(name: &[u8], second: &[u8], needs: TextureNeeds) {
    let _ = crate::files::read_ahead::read(name);
    let _ = crate::files::read_ahead::read(second);
    if let Some(png) = rc2k_core::gfx::big_picture::png_name(name) {
        let _ = crate::files::read_ahead::read(&png);
    }
    crate::gfx::replacement_picture::make_ready(name, second, needs);
}

/// The thread that makes cars ready, when one could be started.
struct Worker {
    requests: Sender<Request>,
    ready: Mutex<Receiver<Ready>>,
}

fn worker() -> Option<&'static Worker> {
    static WORKER: OnceLock<Option<Worker>> = OnceLock::new();
    WORKER
        .get_or_init(|| {
            let (requests, asked) = std::sync::mpsc::channel::<Request>();
            let (done, ready) = std::sync::mpsc::channel::<Ready>();
            let started = std::thread::Builder::new()
                .name("rc2k-car-bodies".to_owned())
                .spawn(move || {
                    while let Ok(request) = asked.recv() {
                        let mut job = Job::new(request);
                        while !job.step() {}
                        if done.send(job.done()).is_err() {
                            break;
                        }
                    }
                });
            match started {
                Ok(_) => Some(Worker {
                    requests,
                    ready: Mutex::new(ready),
                }),
                Err(why) => {
                    crate::program_log::log(&format!(
                        "menus: no thread for the cars' bodies ({why}): they are read on the game's own"
                    ));
                    None
                }
            }
        })
        .as_ref()
}

/// The cars held and what is on its way.
#[derive(Default)]
struct State {
    /// The set of cars in force the cars held are of.
    set: usize,
    pool: Pool,
    /// The bodies of the cars held, by place: the objects' memory after the menus' own objects is
    /// filled from them again whenever a car comes or goes.
    bodies: [Option<(OwnModel, Body)>; PLACES],
    /// What the objects' memory holds before the cars held, and its room.
    base: Option<(Used, Room)>,
    /// The car being made ready on the worker's thread.
    asked: Option<u32>,
    /// The job done on the game's thread, a step a frame, where there is no worker.
    own_job: Option<Job>,
    /// The cars whose files cannot be used: said once, not asked for again.
    refused: BTreeSet<u32>,
    /// The cars that came ready and found the cars nearer the front taking all the room: not asked
    /// for again until the ring wants other cars.
    waiting: BTreeSet<u32>,
    /// The cars wanted at the last frame.
    wanted: Vec<u32>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn state() -> MutexGuard<'static, Option<State>> {
    STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The set of cars in force, as a number that is another for another set.
fn set_in_force() -> usize {
    std::ptr::from_ref(crate::race::active_cars::active()) as usize
}

/// What the objects' memory holds now.
fn used(scene: &crate::scene::owner::Scene) -> Used {
    Used {
        points: scene.objects.tables.borrow().point_count,
        face_bytes: scene.object_work().face_cursor,
        faces: scene.texture_levels().face_count,
    }
}

/// The front end's scene was set up: the objects' memory holds the menus' own objects and has the
/// room `room`, the textures are new, and no car is held.
pub fn scene_set_up(scene: &crate::scene::owner::Scene, room: Room) {
    *state() = Some(State {
        set: set_in_force(),
        base: Some((used(scene), room)),
        ..State::default()
    });
}

/// The models of the menu's ring were loaded anew after the menus' own objects: the cars held stand
/// after them, and are put in again.
pub fn models_changed(o: Owners<'static>) -> Result<(), Refused> {
    let mut guard = state();
    let Some(state) = guard.as_mut() else {
        return Ok(());
    };
    let Some((_, room)) = state.base else {
        return Ok(());
    };
    state.base = Some((used(o.scene), room));
    // A car that has no room after the new models goes: it comes again when one of them is gone.
    while let Err(what) = fits(used(o.scene), room, &added_of(state)) {
        let Some((place, car)) = state.pool.held().last() else {
            break;
        };
        crate::program_log::log(&format!(
            "menus: the body of car {car} has no room beside the menu's models ({what}): it is not shown"
        ));
        state.pool.take_out(car);
        state.bodies[place] = None;
    }
    store_bodies(o, state)
}

/// What the bodies of the cars held take of the objects' memory.
fn added_of(state: &State) -> Vec<Added> {
    let bodies = state.bodies.iter().flatten();
    bodies.map(|(_, body)| body.added).collect()
}

/// The objects' memory after the base filled with the bodies of the cars held, each in its slot.
fn store_bodies(o: Owners<'static>, state: &State) -> Result<(), Refused> {
    let (race, scene) = (o.race, o.scene);
    let Some((base, _)) = state.base else {
        return Err(BadInput("cars' bodies before the menus' objects are loaded").into());
    };
    scene.objects.tables.borrow_mut().point_count = base.points;
    scene.texture_levels_mut().face_count = base.faces;
    scene.object_work_mut().face_cursor = base.face_bytes;
    for (place, body) in state.bodies.iter().enumerate() {
        let slot = rules::slot(place) as usize;
        {
            let mut slots = scene.objects.slots.borrow_mut();
            slots.first_point[slot] = 0;
            slots.point_counts[slot] = 0;
            slots.normal_counts[slot] = 0;
            slots.first_face[slot] = 0;
            slots.face_counts[slot] = 0;
        }
        let body = body.as_ref();
        let kind = body.map(|(own, _)| own.kinds[0]);
        scene.objects.tables.borrow_mut().object_kinds[slot] =
            kind.unwrap_or(rc2k_core::scene::textures::NONE);
        scene.texture_levels_mut().slot_kinds[slot] = kind.unwrap_or(0);
        if let Some((_, body)) = body {
            crate::scene::add_object_shape::add_object_shape(
                race,
                scene,
                slot as u32,
                &body.parsed,
            )?;
        }
    }
    let point_bytes = scene.objects.tables.borrow().point_count.wrapping_mul(12);
    let face_bytes = scene.object_work().face_cursor;
    let mut work = scene.object_work_mut();
    work.point_memory_total = point_bytes;
    work.face_memory_total = face_bytes;
    Ok(())
}

/// The place among the models of the pictures and object of car `number` in the menus: its base
/// car's, or the place the car is held in; none (`carousel::NONE`) for a car with a model of its own
/// that is not held now.
pub fn front_place_of(number: u32) -> u32 {
    if let Some(fixed) = crate::race::active_cars::active().fixed_front_place_of(number) {
        return fixed;
    }
    let guard = state();
    let held = guard
        .as_ref()
        .filter(|state| state.set == set_in_force())
        .and_then(|state| state.pool.place_of(number));
    held.map_or(rc2k_core::scene::carousel::NONE, rules::front_place)
}

/// Whether the body of the car whose object kind is `kind` is missing: a car a mod adds with a
/// model of its own that is not held now. Its entry is drawn without an object.
pub fn body_is_missing(kind: u32, object: u32) -> bool {
    object == 0 && crate::race::active_cars::active().is_own_kind(kind)
}

/// The car of the ring's entry `entry`, when it shows one.
fn car_of_entry(o: Owners<'static>, ring: Ring, entry: u32) -> Option<u32> {
    let (menus, data) = (o.menus, o.data);
    let (menu, look) = {
        let carousel = menus.screens.carousel.read();
        (carousel.menu, carousel.look_of(entry))
    };
    let list = menus.screens.carousel.list();
    if ring == Ring::Carousel
        && let Some(EntryLook::Car { number }) = look
    {
        return Some(number);
    }
    let lists_cars = match ring {
        Ring::Carousel => menu.shows_pictures(),
        Ring::ShownCar => menu == CarouselMenu::AllCars,
    };
    if !lists_cars {
        return None;
    }
    let parts = CarListParts::of(menus, data);
    let record = menus.lists.car_entry(parts, list?, entry).ok()?;
    if record == 0 || record == rc2k_core::menu::car_lists::END {
        return None;
    }
    let description = crate::game_data::cars_store::description(&data.cars.table, record);
    description.ok().map(|description| description.car)
}

/// The cars with a model of their own the ring wants held, the nearest to the front first.
fn wanted(o: Owners<'static>, ring: Ring) -> Vec<u32> {
    let (front, count) = {
        let carousel = o.menus.screens.carousel.read();
        let front = match ring {
            Ring::Carousel => carousel.front,
            Ring::ShownCar => o.menus.screens.event.read().shown.car,
        };
        (front, carousel.count)
    };
    let cars = crate::race::active_cars::active();
    rules::wanted_around(front, count, REACH, |entry| {
        car_of_entry(o, ring, entry).filter(|&car| cars.added_own_model(car).is_some())
    })
}

/// A frame of a menu that shows the ring `ring` of cars: the cars near its front are wanted; one that
/// is ready comes in; the next one missing is asked for. Nothing here waits for a file.
pub fn frame(o: Owners<'static>, ring: Ring) -> Result<(), Refused> {
    let wanted = wanted(o, ring);
    let mut guard = state();
    let Some(state) = guard.as_mut() else {
        return Ok(());
    };
    if state.base.is_none() {
        return Ok(());
    }
    // Other cars are in force (the mods were switched in the menus): none of those held is one of them.
    let set = set_in_force();
    if state.set != set {
        state.set = set;
        state.pool.clear();
        state.bodies = Default::default();
        state.refused.clear();
        state.waiting.clear();
        state.own_job = None;
        store_bodies(o, state)?;
    }
    if state.wanted != wanted {
        state.waiting.clear();
        state.wanted.clone_from(&wanted);
    }
    let next = {
        let (refused, waiting) = (&state.refused, &state.waiting);
        let can_come = |car| !refused.contains(&car) && !waiting.contains(&car);
        state.pool.want(&wanted, can_come)
    };
    if let Some(ready) = take_ready(state) {
        let wanted_still = ready.set == set && wanted.contains(&ready.car);
        if wanted_still && state.pool.place_of(ready.car).is_none() {
            install(o, state, ready, &wanted);
        }
        // The files read ahead for it were read by now, or are not needed.
        crate::files::read_ahead::let_go();
        return Ok(());
    }
    if let Some(car) = next
        && state.asked.is_none()
        && state.own_job.is_none()
    {
        ask(o, state, car, set);
    }
    Ok(())
}

/// The car made ready since the last frame, if one was. Without a worker, a step of the job is done
/// here.
fn take_ready(state: &mut State) -> Option<Ready> {
    if let Some(job) = state.own_job.as_mut() {
        if !job.step() {
            return None;
        }
        return state.own_job.take().map(Job::done);
    }
    state.asked?;
    let ready = worker()?
        .ready
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .try_recv();
    match ready {
        Ok(ready) => {
            state.asked = None;
            Some(ready)
        }
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => {
            state.asked = None;
            None
        }
    }
}

/// Car `car` is asked for: what its files are is taken here, the reading is the worker's.
fn ask(o: Owners<'static>, state: &mut State, car: u32, set: usize) {
    let request = match request_for(o, car, set) {
        Ok(request) => request,
        Err(why) => return refuse(state, car, &why),
    };
    match worker() {
        Some(worker) => {
            if worker.requests.send(request).is_ok() {
                state.asked = Some(car);
            }
        }
        None => state.own_job = Some(Job::new(request)),
    }
}

/// What making car `car` ready needs.
fn request_for(o: Owners<'static>, car: u32, set: usize) -> Result<Request, String> {
    let own = crate::race::active_cars::active()
        .added_own_model(car)
        .ok_or("it has no model of its own")?;
    let assets = crate::mods::assets();
    let body = assets
        .model(own.kinds[0])
        .ok_or("no mod in force holds its body")?;
    let course = &o.race.course;
    let mut pictures = Vec::with_capacity(own.pictures.len());
    for number in own.pictures {
        let names = crate::scene::load_texture_picture::picture_file_names(course, number);
        pictures.push(names.map_err(|why| why.0.to_owned())?);
    }
    // Every place's textures are made alike: the first place's stand for them.
    let kind = rules::picture_kinds(0).start as usize;
    let texture = o.scene.textures.first_textures()[kind];
    let record = crate::gfx::texture_upload::Record::of(texture, o.gfx)
        .map_err(|_| "the menus have no textures for the cars' pictures".to_owned())?;
    Ok(Request {
        car,
        set,
        own,
        body: (body.mod_id.to_string(), body.file.clone()),
        pictures,
        needs: TextureNeeds::of(&record),
    })
}

/// Car `car` cannot be shown with its body: said once in the log.
fn refuse(state: &mut State, car: u32, why: &str) {
    if state.refused.insert(car) {
        let name = crate::race::active_cars::active()
            .added_car(car)
            .map_or_else(|| format!("car {car}"), |added| added.id.to_string());
        crate::program_log::log(&format!(
            "menus: the car {name} is shown without its body: {why}"
        ));
    }
}

/// The car `ready`, one of the cars `wanted`, takes a place: its body and its pictures are the
/// place's from this frame on. The cars least wanted go for it, as many as its body needs the room
/// of; a car nearer the front never does, and then this one waits. A car that cannot be put in at
/// all is refused.
fn install(o: Owners<'static>, state: &mut State, ready: Ready, wanted: &[u32]) {
    let car = ready.car;
    let body = match ready.body {
        Ok(body) => body,
        Err(why) => return refuse(state, car, &why),
    };
    let Some((base, room)) = state.base else {
        return;
    };
    let mut gone = false;
    let place = loop {
        let mut all = added_of(state);
        all.push(body.added);
        let fit = fits(base, room, &all);
        if let (Ok(()), Some(place)) = (fit, state.pool.empty_place()) {
            break Some(place);
        }
        let Some(leaves) = state.pool.to_go_for(car, wanted) else {
            // Alone it has no room: it never will. Else it waits for the ring to move on.
            match fit {
                Err(what) if state.pool.held().next().is_none() => {
                    let why = no_room(what, body.added, base);
                    refuse(state, car, &why);
                }
                _ => {
                    state.waiting.insert(car);
                }
            }
            break None;
        };
        if let Some(place) = state.pool.place_of(leaves) {
            state.bodies[place] = None;
        }
        state.pool.take_out(leaves);
        gone = true;
    };
    let stored = match place {
        Some(place) => {
            state.bodies[place] = Some((ready.own, body));
            state.pool.put(place, car);
            store_bodies(o, state).and_then(|()| load_pictures(o, place, &ready.own))
        }
        None if gone => store_bodies(o, state),
        None => Ok(()),
    };
    if let Err(why) = stored {
        if let Some(place) = place {
            state.bodies[place] = None;
        }
        state.pool.take_out(car);
        refuse(state, car, &format!("{why:?}"));
        // The objects' memory as the cars still held fill it.
        if let Err(why) = store_bodies(o, state) {
            crate::program_log::log(&format!("menus: the cars' bodies: {why:?}"));
        }
    }
}

/// Why a body has no room in the menus' objects' memory, with the counts a mod's maker can act on.
fn no_room(what: &str, body: Added, base: Used) -> String {
    format!(
        "the menus' objects have no room for its body ({what}: it has {} points and {} faces; the menus' own objects take {} and {})",
        body.points + body.normals,
        body.faces,
        base.points,
        base.faces
    )
}

/// The eight pictures of the car with the model `own` loaded into the textures of `place`, and what
/// the carousel held of the place's pictures let go, so that it is copied again.
fn load_pictures(o: Owners<'static>, place: usize, own: &OwnModel) -> Result<(), Refused> {
    let scene = o.scene;
    let kinds = rules::picture_kinds(place);
    for (kind, picture) in kinds.clone().zip(own.pictures) {
        scene.texture_places_mut().kind_pictures[kind as usize] = picture;
    }
    // The menu's screen is drawn from the picture buffer: the pictures are read beside it.
    crate::gfx::picture::beside_the_screen(o.gfx, o.strings, || {
        crate::scene::reload_system_textures::reload_kinds(o, kinds)
    })?;
    // A slot of the carousel's that holds a copy of one of the place's textures holds the car that
    // was there: it is copied again.
    let cars_kind = rc2k_core::scene::ring_models::CAR_PICTURES_KIND as usize;
    let first_slot = scene.textures.kinds.borrow().kind_first_slots[cars_kind] as usize;
    let first_texture = scene.textures.first_textures()[cars_kind];
    let textures =
        rc2k_core::scene::carousel::picture_textures([rules::front_place(place); 4], first_texture);
    let mut places = scene.texture_places_mut();
    for loaded in places.slot_loaded.iter_mut().skip(first_slot).take(32) {
        if textures[..8].contains(loaded) {
            *loaded = rc2k_core::scene::textures::NONE;
        }
    }
    Ok(())
}

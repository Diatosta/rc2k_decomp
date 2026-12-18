//! The rev counter: the dial made for the car in use, and a needle turned by the engine's revs.
//!
//! Two pictures are drawn, one over the other:
//!
//! - the **dial** is a picture the program made ([`crate::dial::paint_dial`]) and handed to the game.
//!   The game keeps it and gives an id; a drawing names the id. The dial is made once for a
//!   car and made again only when the view shows a car with another scale;
//! - the **needle** is `programs/needle.png`, a file of the mod. The drawing asks the game to
//!   turn it about the dial's centre by the angle of the revs. The game reads the file once.

use crate::dial::{self, Scale};
use rc2k_program::draw::{Anchor, DrawCmd, HAnchor, Point, RectF, VAnchor};
use rc2k_program::guest::{self, Failure};
use rc2k_program::hud::HudFrameIn;
use rc2k_program::picture::{PictureId, PictureRef, Pixels};
use std::cell::RefCell;

/// The mod's needle picture, the file mods/dash_hud/programs/needle.png: 120 by 16 pixels, lying to the right, its pivot 20 pixels in from
/// its left end and in the middle of its height.
const NEEDLE_FILE: &str = "programs/needle.png";

/// Where the game draws its own rev counter, in units from the bottom left corner of the view:
/// 33 units in, its top 160 units above the bottom, 128 by 128 units. Ours takes its place.
const DIAL: RectF = RectF {
    x: 33.0,
    y: -160.0,
    w: 128.0,
    h: 128.0,
};
/// The middle of the dial: the point the needle turns about.
const CENTRE: Point = Point {
    x: DIAL.x + DIAL.w / 2.0,
    y: DIAL.y + DIAL.h / 2.0,
};
/// The dial picture is 256 pixels across and is drawn 128 units across: half a unit a pixel.
/// The needle is drawn at the same scale, so that its length fits the painted scale.
const UNITS_PER_PIXEL: f32 = 0.5;
/// The needle as it lies before it is turned: its pivot (20 pixels in, 8 down) on the centre.
const NEEDLE: RectF = RectF {
    x: CENTRE.x - 20.0 * UNITS_PER_PIXEL,
    y: CENTRE.y - 8.0 * UNITS_PER_PIXEL,
    w: 120.0 * UNITS_PER_PIXEL,
    h: 16.0 * UNITS_PER_PIXEL,
};

/// The most views a screen is split into: each player has a car, so each view has a dial.
const VIEWS: usize = 4;

/// The dial the program has made for one view: the picture's id and the scale painted on it.
#[derive(Clone, Copy)]
struct MadeDial {
    picture: PictureId,
    scale: Scale,
}

// What the program keeps between calls. A program's memory stays between the game's calls, so a
// `thread_local` (a program has one thread) holds what one call makes for the next.
thread_local! {
    /// The blank dial's pixels, read from the mod's file the first time they are needed.
    static BLANK_DIAL: RefCell<Option<Pixels>> = const { RefCell::new(None) };
    /// The dial made for each view, by the view's player.
    static DIALS: RefCell<[Option<MadeDial>; VIEWS]> = const { RefCell::new([None; VIEWS]) };
}

/// The dial picture for the view of `player` and the scale `scale`: the one made before when
/// the scale is the same, else a new one painted and handed to the game.
fn dial_for(player: usize, scale: Scale) -> Result<PictureId, Failure> {
    let made_before = DIALS.with(|dials| dials.borrow()[player]);
    if let Some(made) = made_before
        && made.scale == scale
    {
        return Ok(made.picture);
    }

    // Read the blank dial once and keep its pixels: every dial starts as a copy of them.
    let blank_is_read = BLANK_DIAL.with(|blank| blank.borrow().is_some());
    if !blank_is_read {
        let pixels = guest::read_picture(dial::DIAL_FILE)?;
        BLANK_DIAL.with(|blank| *blank.borrow_mut() = Some(pixels));
    }
    let painted = BLANK_DIAL.with(|blank| match blank.borrow().as_ref() {
        Some(blank) => dial::paint_dial(blank, &scale),
        None => Err(rc2k_program::error::Error::Unexpected),
    })?;

    // Hand the pixels to the game. A view that had a dial keeps its picture's id and gets new
    // pixels; a view without one gets a new picture.
    let picture = match made_before {
        Some(made) => {
            guest::replace_picture(made.picture, &painted)?;
            made.picture
        }
        None => guest::make_picture(&painted)?,
    };
    DIALS.with(|dials| dials.borrow_mut()[player] = Some(MadeDial { picture, scale }));
    Ok(picture)
}

/// The handler of the piece `rev_counter`. It is told the engine of each car
/// (`HudInput::Engine`): the revs now, and the figures the scale is made of.
pub fn draw(frame: HudFrameIn) -> Result<Vec<DrawCmd>, Failure> {
    // The car this view follows. Without it (or its engine) there is nothing to draw.
    let Some(engine) = frame.viewed_car().and_then(|car| car.engine) else {
        return Ok(Vec::new());
    };
    let player = usize::from(frame.view.player).min(VIEWS - 1);

    // The dial of this car: painted now if the view shows a car with another scale than last
    // time (a new race, a replay's view on another car), else the one already made.
    let scale = Scale::of(&engine);
    let dial_picture = dial_for(player, scale)?;

    Ok(vec![
        // The game keeps its rev counter to the bottom left corner of the view: so do we.
        DrawCmd::Anchor(Anchor {
            h: HAnchor::Left,
            v: VAnchor::Bottom,
        }),
        // The dial, where the game's own was.
        DrawCmd::Picture {
            picture: PictureRef::Made(dial_picture),
            rect: DIAL,
            part: None,
            turn: 0.0,
            pivot: CENTRE,
            color: [255, 255, 255, 255],
        },
        // The needle over it, turned about the dial's centre to the angle of the revs. The
        // picture lies to the right, which is angle 0, so the turn is the angle itself.
        DrawCmd::Picture {
            picture: PictureRef::File(NEEDLE_FILE.into()),
            rect: NEEDLE,
            part: None,
            turn: scale.angle(engine.rpm),
            pivot: CENTRE,
            color: [255, 255, 255, 255],
        },
    ])
}

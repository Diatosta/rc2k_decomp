//! The joins file as the join editor holds it: the file's own text, and the editor's entries (what
//! it writes for each join) between two marker lines, which it reads back and writes whole. The
//! hand-written part is never touched. Every change is kept to be undone and done again.
//!
//! The editor's entries are the file's own tables (`hide`, `corner`, `quad`, `texture`, `run`,
//! `ground`, `tree_wall`, `light`: see `joins`), so the whole text is a joins file that the builder
//! reads as it is.

use serde::Serialize;

use super::BuildError;
use super::course_joins::{Ends, ends_word};
use super::join_edit::{
    AnchorText, CornerLightText, CornerRefText, CornerText, CutText, FaceKey, FaceRef,
    FacesLookText, FacesOverText, FacesSwitchesText, FacesTextureText, HideFacesText, LayText,
    MergeAt, MergeText, MoveCornersText, QuadText, SculptText, SplitText, StanceText,
    TextureAddText, TextureText,
};
use super::joins::{GroundText, LightText, ObjectText, RunText, TreeWallText};

/// The line that begins the editor's entries.
pub const BEGIN: &str =
    "# ---- join editor: the entries below are written by the editor (edit them there) ----";
/// The line that ends them.
pub const END: &str = "# ---- end of the join editor's entries ----";

/// The most steps of undo kept.
const MOST_HISTORY: usize = 200;

/// One entry the editor writes.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Hide(FaceRef),
    Corner(CornerText),
    Quad(QuadText),
    Texture(TextureText),
    Merge(MergeText),
    CornerLight(CornerLightText),
    FacesTexture(FacesTextureText),
    FacesSwitches(FacesSwitchesText),
    FacesOver(FacesOverText),
    FacesLook(FacesLookText),
    CornerOpacity(CornerLightText),
    CornerLamp(CornerLightText),
    Run(RunText),
    Ground(GroundText),
    TreeWall(TreeWallText),
    Light(LightText),
    Object(ObjectText),
    Lay(LayText),
    Sculpt(SculptText),
    TextureAdd(TextureAddText),
    HideFaces(HideFacesText),
    MoveCorners(MoveCornersText),
    Cut(CutText),
    Split(SplitText),
    Stance(StanceText),
}

impl Entry {
    /// The entry in a few words, for the list.
    pub fn describe(&self) -> String {
        let name = |f: &FaceRef| match f.key() {
            Ok(FaceKey::Stage { stage, face, .. }) => format!("stage {stage} face {face}"),
            Ok(FaceKey::Piece {
                at, side, out, up, ..
            }) => format!(
                "road piece at {at:.1} m, {out:.1} m {}, {up:.1} high",
                if side == super::join_edit::Side::Left {
                    "left"
                } else {
                    "right"
                }
            ),
            Ok(FaceKey::Centre { at, .. }) => {
                format!("made face at ({:.1}, {:.1}, {:.1})", at[0], at[1], at[2])
            }
            Err(_) => "an unnamed face".to_owned(),
        };
        // The faces and corners of an entry: those named on their own, and how many its runs
        // hold besides.
        let in_runs = |runs: &[String]| match super::face_runs::count(runs) {
            0 => String::new(),
            n => format!("{n} face(s) in lists"),
        };
        let faces = |faces: &[FaceRef], runs: &[String]| {
            faces
                .iter()
                .map(name)
                .chain(Some(in_runs(runs)).filter(|more| !more.is_empty()))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let corners = |corners: &[CornerRefText], runs: &[String]| {
            corners
                .iter()
                .map(|k| format!("corner {} of {}", k.corner, name(&k.face)))
                .chain(
                    Some(in_runs(runs))
                        .filter(|more| !more.is_empty())
                        .map(|more| format!("corners of {more}")),
                )
                .collect::<Vec<_>>()
                .join(", ")
        };
        let side = |s: super::joins::SideText| match s {
            super::joins::SideText::Left => "left",
            super::joins::SideText::Right => "right",
        };
        match self {
            Entry::Hide(f) => format!("delete {}", name(f)),
            Entry::HideFaces(h) => format!("delete {}", faces(&h.faces, &h.runs)),
            Entry::Split(f) => format!("split off {}", faces(&f.faces, &f.runs)),
            Entry::Cut(c) => format!(
                "cut at {:.2}, {:.2}, {:.2}: {}",
                c.at[0],
                c.at[1],
                c.at[2],
                faces(&c.faces, &c.runs)
            ),
            Entry::MoveCorners(m) => format!(
                "move by {:.2}, {:.2}, {:.2}: {}",
                m.by[0],
                m.by[1],
                m.by[2],
                corners(&m.corners, &m.runs)
            ),
            Entry::Corner(c) => format!(
                "move corner {} of {} by {:.2}, {:.2}, {:.2}",
                c.corner,
                name(&c.face),
                c.by[0],
                c.by[1],
                c.by[2]
            ),
            Entry::Stance(t) => format!(
                "object {} turned {:.0} degrees, leant {:.0} about {:.0}, size {:.2}",
                name(&t.face),
                t.turn,
                t.lean,
                t.heading,
                f64::from(t.size) / 16.0
            ),
            Entry::Quad(q) => format!(
                "{} laid like {}",
                if q.corner.len() == 3 {
                    "triangle"
                } else {
                    "quad"
                },
                name(&q.like)
            ),
            Entry::Texture(t) => format!("picture of {} from {}", name(&t.face), name(&t.from)),
            Entry::Merge(m) => format!(
                "merge {}, {}",
                m.corners
                    .iter()
                    .map(|c| format!("corner {} of {}", c.corner, name(&c.face)))
                    .collect::<Vec<_>>()
                    .join(" with "),
                match m.place {
                    MergeAt::Middle => "at the middle",
                    MergeAt::First => "at the first",
                    MergeAt::Last => "at the last",
                }
            ),
            Entry::CornerLight(c) => format!(
                "light {} of {}",
                match (c.to, c.step) {
                    (Some(to), _) => format!("set to {to}"),
                    (None, Some(step)) if step < 0 => format!("darkened by {}", -step),
                    (None, Some(step)) => format!("lightened by {step}"),
                    (None, None) => "unchanged".to_owned(),
                },
                corners(&c.corners, &c.runs)
            ),
            Entry::FacesTexture(t) => format!(
                "texture {}{} on {}",
                t.texture,
                if t.first_only { " (own picture)" } else { "" },
                faces(&t.faces, &t.runs)
            ),
            Entry::FacesOver(o) => format!(
                "picture over {} on {}",
                o.texture
                    .map_or("taken off".to_owned(), |t| format!("texture {t}")),
                faces(&o.faces, &o.runs)
            ),
            Entry::FacesLook(l) => format!(
                "look of {}: type {:#04x}, texture {}, over {:#04x} texture {}, switches {:#06x}, opacity {:?}",
                faces(&l.faces, &l.runs),
                l.look.type_byte,
                l.look.texture,
                l.look.over_type_byte,
                l.look.over_texture,
                l.look.switches,
                l.look.opacity
            ),
            Entry::CornerOpacity(c) => format!(
                "opacity {} of {}",
                match (c.to, c.step) {
                    (Some(to), _) => format!("set to {to}"),
                    (None, Some(step)) if step < 0 => format!("lowered by {}", -step),
                    (None, Some(step)) => format!("raised by {step}"),
                    (None, None) => "unchanged".to_owned(),
                },
                corners(&c.corners, &c.runs)
            ),
            Entry::CornerLamp(c) => format!(
                "lamp light {} of {}",
                match (c.to, c.step) {
                    (Some(0), _) => "taken off".to_owned(),
                    (Some(to), _) => format!("set to {to}"),
                    (None, Some(step)) if step < 0 => format!("lowered by {}", -step),
                    (None, Some(step)) => format!("raised by {step}"),
                    (None, None) => "unchanged".to_owned(),
                },
                corners(&c.corners, &c.runs)
            ),
            Entry::FacesSwitches(f) => format!(
                "switches {} on {}",
                match (f.set, f.clear) {
                    (set, 0) => format!("{set:#x} put on"),
                    (0, clear) => format!("{clear:#x} taken off"),
                    (set, clear) => format!("{set:#x} put on, {clear:#x} taken off"),
                },
                faces(&f.faces, &f.runs)
            ),
            Entry::Run(r) => format!(
                "run, stage {} end, {}, {:.1} to {:.1} m",
                r.stage,
                side(r.side),
                r.from,
                r.to
            ),
            Entry::Ground(g) => format!(
                "ground, stage {} end, {}, {:.1} to {:.1} m: widen {:.1}, lower {:.1}",
                g.stage,
                side(g.side),
                g.from,
                g.to,
                g.widen,
                g.lower
            ),
            Entry::TreeWall(w) => format!(
                "tree wall {}, stage {} end, {}, {:.1} to {:.1} m",
                w.action,
                w.stage,
                side(w.side),
                w.from,
                w.to
            ),
            Entry::Object(o) => format!(
                "object {} at {:.1}, {:.1}, {:.1} m, turned {:.0} degrees",
                o.kind, o.at[0], o.at[1], o.at[2], o.turn
            ),
            Entry::TextureAdd(t) => format!(
                "texture {} added to the course's table{}",
                t.texture,
                if t.record.is_some() {
                    " (laid another way)"
                } else {
                    ""
                }
            ),
            Entry::Lay(l) => format!(
                "{} laid by a tool at {:.1}, {:.1}, {:.1} m",
                if l.corner.len() == 3 {
                    "triangle"
                } else {
                    "face"
                },
                l.corner[0][0],
                l.corner[0][1],
                l.corner[0][2]
            ),
            Entry::Sculpt(s) => match super::sculpt_edit::decode(&s.data) {
                Ok(moves) => format!("ground sculpted at {} places", moves.len()),
                Err(_) => "ground sculpted (the text is damaged)".to_owned(),
            },
            Entry::Light(l) => format!(
                "light {}, stage {} end, {}, {:.1} to {:.1} m",
                l.value,
                l.stage,
                side(l.side),
                l.from,
                l.to
            ),
        }
    }

    /// The entry as its table of the join.
    pub fn to_toml(&self) -> String {
        fn body<T: Serialize>(t: &T) -> String {
            toml::to_string(t).unwrap_or_default()
        }
        fn array(by: [f64; 3]) -> String {
            format!("[{:?}, {:?}, {:?}]", by[0], by[1], by[2])
        }
        // An entry's runs, when it has any: a line of the entry's own table, so before the
        // tables of the faces named on their own.
        fn runs(runs: &[String]) -> String {
            if runs.is_empty() {
                return String::new();
            }
            let texts: Vec<String> = runs.iter().map(|run| format!("{run:?}")).collect();
            format!("runs = [{}]\n", texts.join(", "))
        }
        match self {
            Entry::Hide(f) => format!("[[join.hide]]\n{}", body(f)),
            Entry::HideFaces(h) => {
                let mut out = format!("[[join.hide_faces]]\n{}", runs(&h.runs));
                for face in &h.faces {
                    out.push_str(&format!("[[join.hide_faces.face]]\n{}", body(face)));
                }
                out
            }
            Entry::Split(f) => {
                let mut out = format!("[[join.split]]\n{}", runs(&f.runs));
                for face in &f.faces {
                    out.push_str(&format!("[[join.split.face]]\n{}", body(face)));
                }
                out
            }
            Entry::Cut(c) => {
                let mut out = format!(
                    "[[join.knife]]\nat = {}\nacross = {}\n{}{}",
                    array(c.at),
                    array(c.across),
                    if c.exact_look {
                        "exact_look = true\n"
                    } else {
                        ""
                    },
                    runs(&c.runs)
                );
                for face in &c.faces {
                    out.push_str(&format!("[[join.knife.face]]\n{}", body(face)));
                }
                out
            }
            Entry::MoveCorners(m) => {
                let mut out = format!(
                    "[[join.move_corners]]\nby = {}\n{}",
                    array(m.by),
                    runs(&m.runs)
                );
                for c in &m.corners {
                    out.push_str(&format!(
                        "[[join.move_corners.corner]]\n{}corner = {}\n",
                        body(&c.face),
                        c.corner
                    ));
                }
                out
            }
            Entry::Corner(c) => format!(
                "[[join.corner]]\n{}corner = {}\nby = {}\n{}",
                body(&c.face),
                c.corner,
                array(c.by),
                c.turn
                    .map_or_else(String::new, |t| format!("turn = {t:?}\n"))
            ),
            Entry::Stance(t) => format!(
                "[[join.stance]]\n{}turn = {:?}\nlean = {:?}\nheading = {:?}\nsize = {}\n",
                body(&t.face),
                t.turn,
                t.lean,
                t.heading,
                t.size
            ),
            Entry::Quad(q) => {
                let mut out = String::from("[[join.quad]]\n");
                if q.flip {
                    out.push_str("flip = true\n");
                }
                if let Some(shape) = q.shape {
                    out.push_str(&format!("shape = {shape}\n"));
                }
                out.push_str(&format!("[join.quad.like]\n{}", body(&q.like)));
                for AnchorText { face, corner, by } in &q.corner {
                    out.push_str(&format!(
                        "[[join.quad.corner]]\n{}corner = {corner}\nby = {}\n",
                        body(face),
                        array(*by)
                    ));
                }
                out
            }
            Entry::Texture(t) => format!(
                "[[join.texture]]\n{}[join.texture.from]\n{}",
                body(&t.face),
                body(&t.from)
            ),
            Entry::Merge(m) => {
                let mut out = format!(
                    "[[join.merge]]\nplace = \"{}\"\n",
                    match m.place {
                        MergeAt::Middle => "middle",
                        MergeAt::First => "first",
                        MergeAt::Last => "last",
                    }
                );
                for c in &m.corners {
                    out.push_str(&format!(
                        "[[join.merge.corner]]\n{}corner = {}\n",
                        body(&c.face),
                        c.corner
                    ));
                    if let Some([x, y, z]) = c.place {
                        out.push_str(&format!("place = [{x}, {y}, {z}]\n"));
                    }
                }
                out
            }
            Entry::CornerLight(c) | Entry::CornerOpacity(c) | Entry::CornerLamp(c) => {
                let table = match self {
                    Entry::CornerLight(_) => "corner_light",
                    Entry::CornerOpacity(_) => "corner_opacity",
                    _ => "corner_lamp",
                };
                let mut out = format!("[[join.{table}]]\n");
                if let Some(to) = c.to {
                    out.push_str(&format!("to = {to}\n"));
                }
                if let Some(step) = c.step {
                    out.push_str(&format!("step = {step}\n"));
                }
                out.push_str(&runs(&c.runs));
                for k in &c.corners {
                    out.push_str(&format!(
                        "[[join.{table}.corner]]\n{}corner = {}\n",
                        body(&k.face),
                        k.corner
                    ));
                }
                out
            }
            Entry::FacesTexture(t) => {
                let mut out = format!("[[join.faces_texture]]\ntexture = {}\n", t.texture);
                if t.first_only {
                    out.push_str("first_only = true\n");
                }
                if let Some(order) = t.order {
                    out.push_str(&format!("order = {order}\n"));
                }
                if let Some(order) = t.second_order {
                    out.push_str(&format!("second_order = {order}\n"));
                }
                if let Some(record) = &t.record {
                    out.push_str(&format!("record = \"{record}\"\n"));
                }
                out.push_str(&runs(&t.runs));
                for face in &t.faces {
                    out.push_str(&format!("[[join.faces_texture.face]]\n{}", body(face)));
                }
                out
            }
            Entry::FacesOver(o) => {
                let mut out = String::from("[[join.faces_over]]\n");
                if let Some(texture) = o.texture {
                    out.push_str(&format!("texture = {texture}\n"));
                }
                out.push_str(&runs(&o.runs));
                for face in &o.faces {
                    out.push_str(&format!("[[join.faces_over.face]]\n{}", body(face)));
                }
                out
            }
            Entry::FacesLook(l) => {
                let look = &l.look;
                let mut out = format!(
                    "[[join.faces_look]]\ntype_byte = {}\ntexture = {}\nover_type_byte = {}\n\
                     over_texture = {}\nswitches = {}\nopacity = {:?}\n",
                    look.type_byte,
                    look.texture,
                    look.over_type_byte,
                    look.over_texture,
                    look.switches,
                    look.opacity
                );
                out.push_str(&runs(&l.runs));
                for face in &l.faces {
                    out.push_str(&format!("[[join.faces_look.face]]\n{}", body(face)));
                }
                out
            }
            Entry::FacesSwitches(f) => {
                let mut out = String::from("[[join.faces_switches]]\n");
                if f.set != 0 {
                    out.push_str(&format!("set = {}\n", f.set));
                }
                if f.clear != 0 {
                    out.push_str(&format!("clear = {}\n", f.clear));
                }
                out.push_str(&runs(&f.runs));
                for face in &f.faces {
                    out.push_str(&format!("[[join.faces_switches.face]]\n{}", body(face)));
                }
                out
            }
            Entry::Run(r) => format!("[[join.run]]\n{}", body(r)),
            Entry::Ground(g) => format!("[[join.ground]]\n{}", body(g)),
            Entry::TreeWall(w) => format!("[[join.tree_wall]]\n{}", body(w)),
            Entry::Light(l) => format!("[[join.light]]\n{}", body(l)),
            Entry::Object(o) => format!("[[join.object]]\n{}", body(o)),
            Entry::Lay(l) => format!("[[join.lay]]\n{}", body(l)),
            Entry::Sculpt(s) => format!("[[join.sculpt]]\n{}", body(s)),
            Entry::TextureAdd(t) => format!("[[join.texture_add]]\n{}", body(t)),
        }
    }
}

/// The `[[join]]` tables of joins' entries, each with its entries' tables: what a joins file holds
/// between the editor's markers.
pub fn tables<'a>(joins: impl Iterator<Item = &'a JoinEntries>) -> String {
    tables_numbered(joins).0
}

/// `tables`, and the line each entry's table begins at (from 1), in the order the entries are
/// written: join by join.
pub fn tables_numbered<'a>(joins: impl Iterator<Item = &'a JoinEntries>) -> (String, Vec<usize>) {
    let mut out = String::new();
    let mut starts = Vec::new();
    for join in joins {
        out.push_str(&format!(
            "[[join]]\nstages = [{}, {}]\n",
            join.stages[0], join.stages[1]
        ));
        if let Some(ends) = join.ends {
            out.push_str(&format!("ends = \"{}\"\n", ends_word(ends)));
        } else if join.backward {
            out.push_str("direction = \"backward\"\n");
        }
        for entry in &join.entries {
            starts.push(1 + out.matches('\n').count());
            out.push_str(&entry.to_toml());
        }
    }
    (out, starts)
}

/// What the editor has written for one join (in one direction).
#[derive(Clone, Debug, PartialEq)]
pub struct JoinEntries {
    pub stages: [u32; 2],
    pub backward: bool,
    /// The ends the join joins when it is named by them (`backward` then says nothing).
    pub ends: Option<Ends>,
    pub entries: Vec<Entry>,
}

/// The joins file with the editor's entries.
#[derive(Clone, Debug)]
pub struct Document {
    /// The text before the editor's block, and after it.
    head: String,
    tail: String,
    present: Vec<JoinEntries>,
    past: Vec<Vec<JoinEntries>>,
    future: Vec<Vec<JoinEntries>>,
    /// The entries as they were read or last saved.
    saved: Vec<JoinEntries>,
}

impl Document {
    /// The document of a joins file's text. Refused: markers that are not a pair, a block that is
    /// not the editor's entries.
    pub fn new(text: &str) -> Result<Self, BuildError> {
        let lines: Vec<&str> = text.split_inclusive('\n').collect();
        let begin = lines.iter().position(|l| l.trim_end() == BEGIN);
        let end = lines.iter().position(|l| l.trim_end() == END);
        let (head, block, tail) = match (begin, end) {
            (None, None) => (text.to_owned(), String::new(), String::new()),
            (Some(b), Some(e)) if b < e => (
                lines[..b].concat(),
                lines[b + 1..e].concat(),
                lines[e + 1..].concat(),
            ),
            _ => {
                return Err(BuildError::new(
                    "the joins file's join editor markers are not a begin line followed by an end line",
                ));
            }
        };
        let present = super::joins::read_entries(&block)?;
        Ok(Self {
            head,
            tail,
            saved: present.clone(),
            present,
            past: Vec::new(),
            future: Vec::new(),
        })
    }

    /// The whole file: the hand-written text and the editor's entries.
    pub fn text(&self) -> String {
        let mut out = self.head.clone();
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        let used: Vec<&JoinEntries> = self
            .present
            .iter()
            .filter(|j| !j.entries.is_empty())
            .collect();
        if used.is_empty() && self.tail.is_empty() {
            return out;
        }
        out.push_str(BEGIN);
        out.push('\n');
        out.push_str(&tables(used.into_iter()));
        out.push_str(END);
        out.push('\n');
        out.push_str(&self.tail);
        out
    }

    /// The editor's entries of every join.
    pub fn joins(&self) -> &[JoinEntries] {
        &self.present
    }

    /// The editor's entries of a join.
    pub fn entries(&self, stages: [u32; 2], backward: bool) -> &[Entry] {
        self.present
            .iter()
            .find(|j| j.stages == stages && j.backward == backward)
            .map_or(&[], |j| &j.entries)
    }

    /// How many entries the editor holds in all.
    pub fn count(&self) -> usize {
        self.present.iter().map(|j| j.entries.len()).sum()
    }

    /// Whether the entries differ from what was read or last saved.
    pub fn changed(&self) -> bool {
        self.present != self.saved
    }

    /// The document as saved: what it holds now is what a read would give.
    pub fn mark_saved(&mut self) {
        self.saved = self.present.clone();
    }

    fn change(&mut self, change: impl FnOnce(&mut Vec<JoinEntries>)) {
        self.past.push(self.present.clone());
        if self.past.len() > MOST_HISTORY {
            self.past.remove(0);
        }
        self.future.clear();
        change(&mut self.present);
        self.present.retain(|j| !j.entries.is_empty());
    }

    /// An entry added to a join's list.
    pub fn add(&mut self, stages: [u32; 2], backward: bool, entry: Entry) {
        self.change(|all| {
            match all
                .iter_mut()
                .find(|j| j.stages == stages && j.backward == backward)
            {
                Some(j) => j.entries.push(entry),
                None => all.push(JoinEntries {
                    stages,
                    backward,
                    ends: None,
                    entries: vec![entry],
                }),
            }
        });
    }

    /// Entries added to a join's list as one change (one undo).
    pub fn add_all(&mut self, stages: [u32; 2], backward: bool, entries: Vec<Entry>) {
        self.change(|all| {
            match all
                .iter_mut()
                .find(|j| j.stages == stages && j.backward == backward)
            {
                Some(j) => j.entries.extend(entries),
                None => all.push(JoinEntries {
                    stages,
                    backward,
                    ends: None,
                    entries,
                }),
            }
        });
    }

    /// Corner moves put in a join's list as one change: a move of a corner the list already moves
    /// replaces that entry, any other is added.
    pub fn put_corners(&mut self, stages: [u32; 2], backward: bool, moves: Vec<CornerText>) {
        self.change(|all| {
            let at = match all
                .iter()
                .position(|j| j.stages == stages && j.backward == backward)
            {
                Some(at) => at,
                None => {
                    all.push(JoinEntries {
                        stages,
                        backward,
                        ends: None,
                        entries: Vec::new(),
                    });
                    all.len() - 1
                }
            };
            for m in moves {
                let same = |e: &Entry| {
                    matches!(e, Entry::Corner(c) if c.face == m.face && c.corner == m.corner)
                };
                match all[at].entries.iter().position(same) {
                    Some(n) => all[at].entries[n] = Entry::Corner(m),
                    None => all[at].entries.push(Entry::Corner(m)),
                }
            }
        });
    }

    /// Entry `n` of a join's list replaced; false when there is none.
    pub fn replace(&mut self, stages: [u32; 2], backward: bool, n: usize, entry: Entry) -> bool {
        if n >= self.entries(stages, backward).len() {
            return false;
        }
        self.change(|all| {
            if let Some(j) = all
                .iter_mut()
                .find(|j| j.stages == stages && j.backward == backward)
            {
                j.entries[n] = entry;
            }
        });
        true
    }

    /// Entry `n` of a join's list taken out; false when there is none.
    pub fn remove(&mut self, stages: [u32; 2], backward: bool, n: usize) -> bool {
        if n >= self.entries(stages, backward).len() {
            return false;
        }
        self.change(|all| {
            if let Some(j) = all
                .iter_mut()
                .find(|j| j.stages == stages && j.backward == backward)
            {
                j.entries.remove(n);
            }
        });
        true
    }

    /// Every change since the file was read or last saved dropped (and the steps to undo or do
    /// again forgotten).
    pub fn revert(&mut self) {
        self.present = self.saved.clone();
        self.past.clear();
        self.future.clear();
    }

    /// The last change undone; false when there is none.
    pub fn undo(&mut self) -> bool {
        match self.past.pop() {
            Some(before) => {
                self.future
                    .push(std::mem::replace(&mut self.present, before));
                true
            }
            None => false,
        }
    }

    /// The last change undone, done again; false when there is none.
    pub fn redo(&mut self) -> bool {
        match self.future.pop() {
            Some(after) => {
                self.past.push(std::mem::replace(&mut self.present, after));
                true
            }
            None => false,
        }
    }

    /// Whether there is a change to undo, and one to do again.
    pub fn can_undo_redo(&self) -> (bool, bool) {
        (!self.past.is_empty(), !self.future.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::super::join_edit::{CornerRefText, Side};
    use super::super::joins::SideText;
    use super::*;

    fn hide(face: u32) -> Entry {
        Entry::Hide(FaceRef::of(&FaceKey::Stage {
            stage: 41,
            face,
            kind: 3,
        }))
    }

    fn all_kinds() -> Vec<Entry> {
        let key = |face| {
            FaceRef::of(&FaceKey::Stage {
                stage: 42,
                face,
                kind: 3,
            })
        };
        vec![
            hide(7),
            Entry::Hide(FaceRef::of(&FaceKey::Piece {
                at: 12.5,
                side: Side::Right,
                out: 3.25,
                up: 40.5,
                kind: 9,
            })),
            Entry::Corner(CornerText {
                face: key(5),
                corner: 2,
                by: [0.0, -1.5, 0.25],
                turn: None,
            }),
            Entry::Quad(QuadText {
                like: key(1),
                flip: true,
                shape: Some(4),
                corner: vec![
                    AnchorText {
                        face: key(1),
                        corner: 0,
                        by: [0.0; 3],
                    },
                    AnchorText {
                        face: key(2),
                        corner: 1,
                        by: [0.0, 0.5, 0.0],
                    },
                    AnchorText {
                        face: key(3),
                        corner: 3,
                        by: [0.0; 3],
                    },
                ],
            }),
            Entry::Texture(TextureText {
                face: key(5),
                from: key(6),
            }),
            Entry::Merge(MergeText {
                corners: vec![
                    CornerRefText {
                        face: key(5),
                        corner: 1,
                        place: None,
                    },
                    CornerRefText {
                        face: FaceRef::of(&FaceKey::Piece {
                            at: 3.5,
                            side: Side::Left,
                            out: 6.0,
                            up: 41.0,
                            kind: 2,
                        }),
                        corner: 3,
                        place: Some([12.0, 41.5, -3.25]),
                    },
                    CornerRefText {
                        face: key(6),
                        corner: 0,
                        place: None,
                    },
                ],
                place: MergeAt::Last,
            }),
            Entry::CornerLight(CornerLightText {
                corners: vec![
                    CornerRefText {
                        face: key(5),
                        corner: 2,
                        place: None,
                    },
                    CornerRefText {
                        face: key(6),
                        corner: 0,
                        place: None,
                    },
                ],
                to: None,
                step: Some(25),
                runs: Vec::new(),
            }),
            Entry::FacesTexture(FacesTextureText {
                faces: vec![key(5), key(6)],
                texture: 32193,
                first_only: false,
                order: None,
                second_order: None,
                record: None,
                runs: Vec::new(),
            }),
            Entry::FacesTexture(FacesTextureText {
                faces: vec![key(5)],
                texture: 32194,
                first_only: true,
                order: None,
                second_order: None,
                record: None,
                runs: Vec::new(),
            }),
            Entry::FacesSwitches(FacesSwitchesText {
                faces: vec![key(5)],
                set: 0xC00,
                clear: 0x1000,
                runs: Vec::new(),
            }),
            Entry::FacesOver(FacesOverText {
                faces: vec![key(5), key(6)],
                texture: Some(32193),
                runs: Vec::new(),
            }),
            Entry::FacesOver(FacesOverText {
                faces: vec![key(6)],
                texture: None,
                runs: Vec::new(),
            }),
            Entry::FacesLook(FacesLookText {
                faces: vec![key(5), key(6)],
                runs: Vec::new(),
                look: super::super::join_edit::FaceLook {
                    type_byte: 0x0B,
                    texture: 0,
                    over_type_byte: 3,
                    over_texture: 0x2E00,
                    switches: 0xC2,
                    opacity: [0, 0, 153, 153],
                },
            }),
            Entry::CornerOpacity(CornerLightText {
                corners: vec![CornerRefText {
                    face: key(5),
                    corner: 2,
                    place: None,
                }],
                to: Some(90),
                step: None,
                runs: Vec::new(),
            }),
            Entry::CornerLamp(CornerLightText {
                corners: vec![CornerRefText {
                    face: key(5),
                    corner: 1,
                    place: None,
                }],
                to: Some(0),
                step: None,
                runs: Vec::new(),
            }),
            Entry::Run(RunText {
                stage: 41,
                side: SideText::Left,
                from: 1.0,
                to: 30.0,
                height: Some(3.0),
                distance: None,
                picture: Some(super::super::joins::PictureText::Named("wall".to_owned())),
            }),
            Entry::Ground(GroundText {
                stage: 42,
                side: SideText::Right,
                from: 0.0,
                to: 40.0,
                widen: 4.0,
                lower: -1.0,
            }),
            Entry::TreeWall(TreeWallText {
                stage: 42,
                side: SideText::Left,
                from: 0.0,
                to: 20.0,
                action: "move".to_owned(),
                part: None,
                distance: Some(30.0),
            }),
            Entry::Light(LightText {
                stage: 41,
                side: SideText::Left,
                from: 2.0,
                to: 9.0,
                value: 200,
            }),
            Entry::Object(ObjectText {
                kind: 88,
                at: [120.5, 14.25, -300.0],
                turn: 45.0,
                record: Some("ff".repeat(64)),
                skins: vec![[18, 311], [0x80, 211]],
                pictures: vec![129, 130],
            }),
        ]
    }

    #[test]
    fn every_kind_of_entry_is_written_and_read_back_the_same() {
        let mut doc = Document::new("version = 1\n# by hand\n").unwrap();
        for entry in all_kinds() {
            doc.add([41, 42], false, entry);
        }
        doc.add([42, 43], true, hide(3));
        let text = doc.text();
        assert!(text.starts_with("version = 1\n# by hand\n"), "{text}");
        let again = Document::new(&text).unwrap();
        assert_eq!(again.entries([41, 42], false), doc.entries([41, 42], false));
        assert_eq!(again.entries([42, 43], true), doc.entries([42, 43], true));
        assert_eq!(again.count(), 21);
        assert!(!again.changed());
        // The builder reads the same text: the file is a joins file.
        assert!(text.contains("[[join.quad.corner]]") && text.contains("direction = \"backward\""));
    }

    #[test]
    fn a_faces_look_is_written_as_the_wiki_shows_it_and_read_back() {
        let mut doc = Document::new("").unwrap();
        let shaft = Entry::FacesLook(FacesLookText {
            faces: vec![FaceRef::of(&FaceKey::Stage {
                stage: 41,
                face: 40110,
                kind: 3,
            })],
            runs: Vec::new(),
            look: super::super::join_edit::FaceLook {
                type_byte: 11,
                texture: 0,
                over_type_byte: 3,
                over_texture: 11776,
                switches: 194,
                opacity: [0, 0, 153, 153],
            },
        });
        doc.add([41, 42], false, shaft.clone());
        let text = doc.text();
        let example = "[[join.faces_look]]\ntype_byte = 11\ntexture = 0\nover_type_byte = 3\n\
                       over_texture = 11776\nswitches = 194\nopacity = [0, 0, 153, 153]\n\
                       [[join.faces_look.face]]\nstage = 41\nface = 40110\nkind = 3\n";
        assert!(text.contains(example), "{text}");
        let again = Document::new(&text).unwrap();
        assert_eq!(again.entries([41, 42], false), &[shaft][..]);
    }

    #[test]
    fn entries_added_together_are_one_undo() {
        let mut doc = Document::new("").unwrap();
        doc.add_all([41, 42], false, vec![hide(1), hide(2)]);
        assert_eq!(doc.count(), 2);
        assert!(doc.undo());
        assert_eq!(doc.count(), 0);
        assert!(!doc.undo());
    }

    #[test]
    fn reverting_drops_what_is_not_saved_and_keeps_what_is() {
        let mut doc = Document::new("").unwrap();
        doc.add([41, 42], false, hide(1));
        doc.mark_saved();
        doc.add([41, 42], false, hide(2));
        assert!(doc.changed());
        doc.revert();
        assert!(!doc.changed());
        assert_eq!(doc.count(), 1);
        assert_eq!(doc.can_undo_redo(), (false, false));
    }

    #[test]
    fn corner_moves_replace_the_same_corner_and_are_one_undo() {
        let corner = |face: u32, corner: usize, y: f64| CornerText {
            face: FaceRef::of(&FaceKey::Stage {
                stage: 41,
                face,
                kind: 3,
            }),
            corner,
            by: [0.0, y, 0.0],
            turn: None,
        };
        let mut doc = Document::new("").unwrap();
        doc.put_corners([41, 42], false, vec![corner(1, 0, 1.0), corner(1, 1, 1.0)]);
        doc.put_corners([41, 42], false, vec![corner(1, 0, 2.0), corner(2, 0, 3.0)]);
        let list = doc.entries([41, 42], false);
        assert_eq!(list.len(), 3);
        assert_eq!(list[0], Entry::Corner(corner(1, 0, 2.0)));
        assert_eq!(list[2], Entry::Corner(corner(2, 0, 3.0)));
        assert!(doc.undo());
        assert_eq!(doc.entries([41, 42], false).len(), 2);
        assert!(doc.undo() && !doc.undo());
        assert_eq!(doc.count(), 0);
    }

    #[test]
    fn the_hand_written_text_before_and_after_the_block_is_kept() {
        let text = format!("version = 1\n# a\n{BEGIN}\n{END}\n[[join]]\nstages = [1, 2]\n");
        let mut doc = Document::new(&text).unwrap();
        doc.add([41, 42], false, hide(1));
        let out = doc.text();
        assert!(out.starts_with("version = 1\n# a\n"));
        assert!(out.ends_with("[[join]]\nstages = [1, 2]\n"));
        assert!(out.contains(BEGIN) && out.contains("face = 1"));
        // Taking the entry out leaves the hand-written text alone, with the markers kept.
        doc.undo();
        assert_eq!(doc.text(), text);
    }

    #[test]
    fn markers_that_are_not_a_pair_and_a_block_of_other_tables_are_refused() {
        assert!(Document::new(&format!("{BEGIN}\n")).is_err());
        assert!(Document::new(&format!("{END}\n{BEGIN}\n")).is_err());
        let block = "[[join]]\nstages = [41, 42]\n[[join.cut]]\nstage = 41\nface = 1\nkind = 3\n";
        assert!(Document::new(&format!("{BEGIN}\n{block}{END}\n")).is_err());
        assert!(Document::new(&format!("{BEGIN}\nnot toml [\n{END}\n")).is_err());
    }

    #[test]
    fn changes_are_undone_and_done_again_and_replaced_or_removed_by_number() {
        let mut doc = Document::new("").unwrap();
        doc.add([41, 42], false, hide(1));
        doc.add([41, 42], false, hide(2));
        assert!(doc.changed() && doc.count() == 2);
        assert!(doc.replace([41, 42], false, 0, hide(9)));
        assert!(!doc.replace([41, 42], false, 5, hide(9)));
        assert!(doc.remove([41, 42], false, 1));
        assert_eq!(doc.entries([41, 42], false), [hide(9)]);
        assert!(doc.undo() && doc.undo());
        assert_eq!(doc.entries([41, 42], false), [hide(1), hide(2)]);
        assert!(doc.redo());
        assert_eq!(doc.entries([41, 42], false), [hide(9), hide(2)]);
        // A change after an undo forgets what could be done again.
        doc.undo();
        doc.add([41, 42], false, hide(4));
        assert_eq!(doc.can_undo_redo(), (true, false));
        while doc.undo() {}
        assert_eq!(doc.count(), 0);
        assert!(!doc.changed());
        assert_eq!(doc.text(), "");
    }

    #[test]
    fn the_describing_words_name_the_faces() {
        let words: Vec<String> = all_kinds().iter().map(Entry::describe).collect();
        assert!(words[0].contains("stage 41 face 7"));
        assert!(words[1].contains("12.5 m") && words[1].contains("right"));
        assert!(words.iter().all(|w| !w.is_empty()));
    }
}

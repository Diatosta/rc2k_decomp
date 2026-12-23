//! Iterated snap rounding: edge pieces in, edge pieces out that meet only at shared ends.

use super::exact::{Entry, Meeting, enters_pixel, meeting};
use super::quadtree::Tree;
use super::{MAX_PASSES, MAX_PIECES, PlanError, Pt};

/// A piece of an input segment. `a < b`; `sign` is 1 where the input ran from `a` to `b`, -1 where back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Piece {
    pub a: Pt,
    pub b: Pt,
    pub src: u32,
    pub sign: i8,
}

/// Runs of equal ends in the sorted pieces: (a, b, first piece, one past the last).
type Run = (Pt, Pt, usize, usize);

fn runs(pieces: &[Piece]) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    for (i, p) in pieces.iter().enumerate() {
        match out.last_mut() {
            Some(run) if run.0 == p.a && run.1 == p.b => run.3 = i + 1,
            _ => out.push((p.a, p.b, i, i + 1)),
        }
    }
    out
}

/// Makes the pieces meet only at shared ends. The result is sorted.
pub fn settle(mut pieces: Vec<Piece>) -> Result<Vec<Piece>, PlanError> {
    for _ in 0..MAX_PASSES {
        pieces.sort_unstable();
        pieces.dedup();
        let runs = runs(&pieces);
        if runs.len() < 2 {
            return Ok(pieces);
        }
        let ends: Vec<(Pt, Pt)> = runs.iter().map(|r| (r.0, r.1)).collect();
        let tree = Tree::build(&ends);
        let mut dirty = false;
        let mut hot: Vec<Pt> = Vec::new();
        tree.for_each_pair(|i, j| {
            let ((a, b), (c, d)) = (ends[i as usize], ends[j as usize]);
            match meeting(a, b, c, d) {
                Meeting::Clean => {}
                Meeting::Crossing(p) => {
                    dirty = true;
                    hot.push(p);
                }
                Meeting::Joined => dirty = true,
            }
        });
        if !dirty {
            return Ok(pieces);
        }
        hot.extend(ends.iter().flat_map(|&(a, b)| [a, b]));
        hot.sort_unstable();
        hot.dedup();

        // For each hot point, the segments passing through its square, with where they enter it.
        let mut hits: Vec<(u32, u32, Entry)> = Vec::new();
        for (k, &v) in hot.iter().enumerate() {
            tree.for_each_near(v, |id| {
                let (a, b) = ends[id as usize];
                if let Some(entry) = enters_pixel(a, b, v) {
                    hits.push((id, k as u32, entry));
                }
            });
        }
        hits.sort_unstable_by_key(|h| (h.0, h.1));
        hits.dedup_by_key(|h| (h.0, h.1));

        let mut next: Vec<Piece> = Vec::with_capacity(pieces.len());
        let mut at = 0;
        for (id, run) in runs.iter().enumerate() {
            let mut end = at;
            while end < hits.len() && hits[end].0 as usize == id {
                end += 1;
            }
            let chain = &mut hits[at..end];
            at = end;
            chain.sort_unstable_by(|x, y| x.2.cmp(y.2));
            for pair in chain.windows(2) {
                let (u, w) = (hot[pair[0].1 as usize], hot[pair[1].1 as usize]);
                for p in &pieces[run.2..run.3] {
                    let (a, b, flip) = if u < w { (u, w, 1) } else { (w, u, -1) };
                    next.push(Piece {
                        a,
                        b,
                        src: p.src,
                        sign: p.sign * flip,
                    });
                }
            }
            if next.len() > MAX_PIECES {
                return Err(PlanError(
                    "the segments cross too often (more edges than the limit)",
                ));
            }
        }
        pieces = next;
    }
    Err(PlanError("the crossings did not settle"))
}

//! The share of a stage's route on each of the four road surfaces its page shows (tarmac, gravel,
//! mud, snow), worked out from the faces the route is driven on: the stretch from one route
//! marker to the next lies on the face the marker names, and the face's texture has a surface in
//! each of its four cells (each counts a quarter of the stretch).

use super::check::{CHECK, TIMED, route};
use super::image::{CHAIN, CourseImage, UNIT, dword};
use crate::race::faces::texture_of;
use crate::race::stage_files::KIND_RECORD;

/// Where a route marker keeps the face number of the face it lies on.
const NAMED: usize = 0x3C;
/// Where a route marker keeps its place's point number.
const PLACE: usize = 4;
/// Where a texture record keeps its four cells' surfaces.
pub(super) const CELLS: std::ops::Range<usize> = 0x20..0x24;

/// Which of the page's four surfaces (0 tarmac, 1 gravel, 2 mud, 3 snow) a surface kind (the
/// texture record's) counts as: the loose surfaces (dust, rough, a cattle grid) are gravel, every
/// kind of snow and ice is snow. Water, grass and no surface are not a road: none.
pub fn page_surface(kind: u8) -> Option<usize> {
    match kind & 0xF {
        1 => Some(0),
        2 | 6 | 8 | 10 => Some(1),
        3 => Some(2),
        4 | 9 | 11 | 12 => Some(3),
        _ => None,
    }
}

/// The surface (as `page_surface` counts it) most of a texture's four quarters `cells` are of,
/// the quarters on no road surface left out; of surfaces as many quarters are of, the one the
/// earliest such quarter is of. None when no quarter is on a road surface.
pub(super) fn main_surface(cells: &[u8]) -> Option<usize> {
    let surfaces: Vec<usize> = cells.iter().filter_map(|&c| page_surface(c)).collect();
    let count = |s: usize| surfaces.iter().filter(|&&t| t == s).count();
    let mut best: Option<usize> = None;
    for &s in &surfaces {
        if best.is_none_or(|b| count(s) > count(b)) {
            best = Some(s);
        }
    }
    best
}

/// Per cents (adding up to 100) from lengths of road on each surface: the largest remainders take
/// the cents the whole numbers leave. None when there is no length.
pub fn per_cents(lengths: [f64; 4]) -> Option<[u32; 4]> {
    let total: f64 = lengths.iter().sum();
    if total.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) || !total.is_finite() {
        return None;
    }
    let exact = lengths.map(|l| l.max(0.0) * 100.0 / total);
    let mut cents = exact.map(|e| e.floor() as u32);
    let mut left = 100 - cents.iter().sum::<u32>();
    let mut order = [0usize, 1, 2, 3];
    order.sort_by(|&a, &b| {
        let (ra, rb) = (exact[a].fract(), exact[b].fract());
        rb.total_cmp(&ra).then(a.cmp(&b))
    });
    for &k in order.iter().cycle() {
        if left == 0 {
            break;
        }
        cents[k] += 1;
        left -= 1;
    }
    Some(cents)
}

/// The metres of the route on each page surface: for each stretch between two route markers from
/// the start line to the finish, the face the first names, by its texture (`table`: the stage's
/// texture kinds by texture number; `info`: the game's texture records by kind).
pub fn route_lengths(image: &CourseImage, table: &[u32], info: &[u8]) -> [f64; 4] {
    let chain = route(image, CHAIN);
    let timed: Vec<usize> = chain
        .iter()
        .enumerate()
        .filter(|&(_, &n)| image.faces[n as usize][CHECK] == TIMED)
        .map(|(k, _)| k)
        .collect();
    let mut lengths = [0.0; 4];
    let (Some(&first), Some(&last)) = (timed.first(), timed.last()) else {
        return lengths;
    };
    let place = |n: u32| -> Option<[f64; 2]> {
        let p = image
            .points
            .get(dword(&image.faces[n as usize], PLACE) as usize)?;
        let unit = f64::from(UNIT);
        Some([f64::from(p[0]) / unit, f64::from(p[2]) / unit])
    };
    for pair in chain[first..=last].windows(2) {
        let (Some(a), Some(b)) = (place(pair[0]), place(pair[1])) else {
            continue;
        };
        let metres = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let Some(face) = image
            .faces
            .get(dword(&image.faces[pair[0] as usize], NAMED) as usize)
        else {
            continue;
        };
        let texture = usize::from(texture_of(face));
        let Some(record) = table.get(texture).and_then(|&kind| kind_record(info, kind)) else {
            continue;
        };
        let cells: Vec<usize> = record[CELLS]
            .iter()
            .filter_map(|&c| page_surface(c))
            .collect();
        for surface in &cells {
            lengths[*surface] += metres / 4.0;
        }
        // A cell on no road surface leaves its quarter out: the shares are of the road's own.
    }
    lengths
}

/// The record of the texture kind `kind` in the kinds' table `info`: none for a kind the table has
/// no room for (a kind of a mod's stage is any number; the product must not wrap on a 32-bit build).
fn kind_record(info: &[u8], kind: u32) -> Option<&[u8]> {
    let from = usize::try_from(kind).ok()?.checked_mul(KIND_RECORD)?;
    info.get(from..from.checked_add(KIND_RECORD)?)
}

/// The page's surface shares of a stage's route, in per cent: tarmac, gravel, mud, snow. None when
/// the route has no road surface to count.
pub fn route_per_cents(image: &CourseImage, table: &[u32], info: &[u8]) -> Option<[u32; 4]> {
    per_cents(route_lengths(image, table, info))
}

#[cfg(test)]
mod tests {
    use super::super::look::Look;
    use super::super::new_stage::{FlatSpec, flat};
    use super::*;

    #[test]
    fn surface_kinds_count_as_the_pages_four() {
        let by: Vec<Option<usize>> = (0..16).map(page_surface).collect();
        assert_eq!(by[1], Some(0));
        for gravel in [2, 6, 8, 10] {
            assert_eq!(by[gravel], Some(1));
        }
        assert_eq!(by[3], Some(2));
        for snow in [4, 9, 11, 12] {
            assert_eq!(by[snow], Some(3));
        }
        for none in [0, 5, 7, 13, 14, 15] {
            assert_eq!(by[none], None);
        }
        assert_eq!(page_surface(0x11), Some(0));
    }

    #[test]
    fn per_cents_add_up_to_a_hundred() {
        assert_eq!(per_cents([100.0, 0.0, 0.0, 0.0]), Some([100, 0, 0, 0]));
        assert_eq!(per_cents([1.0, 1.0, 1.0, 0.0]), Some([34, 33, 33, 0]));
        assert_eq!(per_cents([2.0, 1.0, 0.0, 0.0]), Some([67, 33, 0, 0]));
        assert_eq!(per_cents([1.0, 1.0, 1.0, 1.0]), Some([25, 25, 25, 25]));
        assert_eq!(per_cents([0.0; 4]), None);
        assert_eq!(per_cents([f64::NAN, 1.0, 0.0, 0.0]), None);
        for seed in 1..200u32 {
            let l = [
                f64::from(seed * 7 % 13),
                f64::from(seed * 3 % 11),
                f64::from(seed % 5),
                f64::from(seed * 5 % 7) + 0.3,
            ];
            assert_eq!(per_cents(l).unwrap().iter().sum::<u32>(), 100, "{l:?}");
        }
    }

    fn road(texture: u16) -> FlatSpec {
        FlatSpec {
            road: Look {
                kind: 4,
                texture,
                ..Look::default()
            },
            ground: Look {
                kind: 4,
                texture: 0x57,
                ..Look::default()
            },
            span: 40,
        }
    }

    #[test]
    fn a_texture_is_of_the_surface_most_of_its_quarters_are() {
        // Tarmac, gravel, dust (gravel), grass: gravel.
        assert_eq!(main_surface(&[1, 2, 6, 5]), Some(1));
        // Two of each: the first quarter's.
        assert_eq!(main_surface(&[3, 1, 1, 3]), Some(2));
        // Grass and water only: no road surface.
        assert_eq!(main_surface(&[5, 5, 7, 0]), None);
        // A grass quarter does not count: the tarmac quarter decides.
        assert_eq!(main_surface(&[5, 5, 5, 1]), Some(0));
    }

    #[test]
    fn a_route_on_one_texture_is_all_that_surface() {
        let image = flat(road(0x44)).unwrap();
        // Texture 0x44 is kind 7 in this table, a record of tarmac, gravel, gravel, gravel.
        let mut table = vec![0u32; 0x60];
        table[0x44] = 7;
        let mut info = vec![0u8; 8 * KIND_RECORD];
        info[7 * KIND_RECORD + 0x20..7 * KIND_RECORD + 0x24].copy_from_slice(&[1, 2, 2, 0x12]);
        let lengths = route_lengths(&image, &table, &info);
        assert!(lengths[0] > 0.0 && (lengths[1] - 3.0 * lengths[0]).abs() < 1e-6);
        assert_eq!(lengths[2] + lengths[3], 0.0);
        assert_eq!(route_per_cents(&image, &table, &info), Some([25, 75, 0, 0]));
        // A texture the table has no record for counts for nothing.
        assert_eq!(route_per_cents(&image, &table, &[]), None);
    }

    #[test]
    fn a_texture_kind_past_the_table_has_no_record() {
        let info = vec![0u8; KIND_RECORD * 3];
        assert!(kind_record(&info, 2).is_some());
        assert!(kind_record(&info, 3).is_none());
        assert!(kind_record(&info, u32::MAX).is_none());
        assert!(kind_record(&info, 0x1000_0000).is_none());
    }
}

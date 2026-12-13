//! The run of pictures laid along a road that some faces of a stage show: the faces the player picked
//! (a row of faces one after another along the road), read in order along the road, with how their
//! pictures lie.

use super::EditError;
use super::image::{CourseImage, Point, is_drawn};
use super::look::Look;
use super::look_along::order_along;
use super::road_sections::MOST_RUN;
use super::wall_columns::chain;

/// The pictures of a row of faces and how they lie.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PickedRun {
    /// The faces' textures, in order along the road.
    pub textures: Vec<u16>,
    /// The order (0 to 7) that lays every face's picture as a road line lays its road's, along the
    /// road, so the pieces meet end to end.
    pub order: u8,
}

fn plan_middle(corners: &[Point]) -> [f64; 2] {
    let n = corners.len() as f64;
    [
        corners.iter().map(|p| f64::from(p[0])).sum::<f64>() / n,
        corners.iter().map(|p| f64::from(p[2])).sum::<f64>() / n,
    ]
}

/// The run the picked road `faces` are: each face is a quad, they stand one after another along one
/// road (each shares an edge with the next), and their pictures lie in one order. `rank` gives a
/// face's place along the stage's route (the way the road goes), when it has one; with none for some
/// face the row is read from its end with the smaller x (then z).
pub fn run_of_faces(
    image: &CourseImage,
    faces: &[u32],
    rank: &dyn Fn(u32) -> Option<usize>,
) -> Result<PickedRun, EditError> {
    let mut faces: Vec<u32> = faces.to_vec();
    faces.sort_unstable();
    faces.dedup();
    if faces.is_empty() {
        return Err(EditError::new("no road faces are picked"));
    }
    if faces.len() > MOST_RUN {
        return Err(EditError::new(format!(
            "{} faces are picked, a run has {MOST_RUN} pictures at the most: pick the faces of one round of the pattern",
            faces.len()
        )));
    }
    let mut points: Vec<Vec<u32>> = Vec::new();
    for &f in &faces {
        let face = image
            .faces
            .get(f as usize)
            .filter(|b| is_drawn(b))
            .ok_or_else(|| EditError::new(format!("face {f} is not a drawn face")))?;
        let corners = image.corner_numbers(face);
        if corners.len() != 4 {
            return Err(EditError::new(format!(
                "face {f} is not a quadrilateral: a road's pieces are"
            )));
        }
        points.push(corners);
    }
    let near = |i: usize, j: usize| points[i].iter().filter(|c| points[j].contains(c)).count() >= 2;
    let row = chain(faces.len(), near).ok_or_else(|| {
        EditError::new("the faces picked are not one row of faces one after another along a road")
    })?;
    let mut row: Vec<u32> = row.into_iter().map(|i| faces[i]).collect();
    let middle = |f: u32| plan_middle(&image.corners(&image.faces[f as usize]));
    let ranks: Option<Vec<usize>> = row.iter().map(|&f| rank(f)).collect();
    let reversed = match ranks {
        Some(r) => r.first() > r.last(),
        None => {
            let (a, b) = (middle(row[0]), middle(row[row.len() - 1]));
            (b[0], b[1]) < (a[0], a[1])
        }
    };
    if reversed {
        row.reverse();
    }
    let mut orders = Vec::with_capacity(row.len());
    let mut textures = Vec::with_capacity(row.len());
    for (k, &f) in row.iter().enumerate() {
        let face = &image.faces[f as usize];
        let look = Look::of(face);
        textures.push(look.texture);
        let corners = image.corners(face);
        let quad: [Point; 4] = corners
            .try_into()
            .map_err(|_| EditError::new(format!("face {f} is not a quadrilateral")))?;
        // The way along the road at this face: from it to the next (the one before it for the last).
        let (from, to) = if k + 1 < row.len() {
            (f, row[k + 1])
        } else if k > 0 {
            (row[k - 1], f)
        } else {
            // One face: along its longer way is the road's.
            orders.push(None);
            continue;
        };
        let (a, b) = (middle(from), middle(to));
        let tangent = [b[0] - a[0], b[1] - a[1]];
        orders.push(order_along(quad, look.kind & 7, tangent));
    }
    let order = match orders.first().copied().flatten() {
        Some(first) if orders.iter().all(|o| *o == Some(first)) => first,
        None if orders.iter().all(Option::is_none) => {
            // One face has no neighbour to give the way: its picture's own order stands.
            image.faces[row[0] as usize][0] & 7
        }
        _ => {
            return Err(EditError::new(
                "the pictures of the faces picked lie in different turns along the road: pick the pieces of one pattern",
            ));
        }
    };
    Ok(PickedRun { textures, order })
}

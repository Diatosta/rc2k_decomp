//! What the maps drawn from above share: how a face is cut into triangles and which cells of a grid
//! a triangle holds (`top_view`, `map_terrain` and `map_window` fill with it).

/// The triangles (as indices into the face's corners) of a drawn face of `count` corners in the
/// file's order: a triangle is one; a quad's corners lie in a Z (going round it is 0, 1, 3, 2), so
/// it is cut along the diagonal 0 to 3. Another count has none.
pub fn face_triangles(count: usize) -> &'static [[usize; 3]] {
    match count {
        3 => &[[0, 1, 2]],
        4 => &[[0, 1, 3], [0, 3, 2]],
        _ => &[],
    }
}

/// The cells of a grid of `size` (x, y) that the triangle `a`, `b`, `c` holds, a cell's place being
/// its corner plus `centre` (0.5 for the middle of a pixel, 0 for a node), each given to `cover`
/// with the cell's weights for the corners (they add up to 1, none is negative inside the
/// triangle or on its edge, so triangles that share an edge leave no crack). Either winding; a
/// triangle with no area holds none.
pub fn cover(
    [a, b, c]: [[f64; 2]; 3],
    size: [usize; 2],
    centre: f64,
    mut cover: impl FnMut(usize, usize, [f64; 3]),
) {
    if size[0] == 0 || size[1] == 0 {
        return;
    }
    let high = [a[0].max(b[0]).max(c[0]), a[1].max(b[1]).max(c[1])];
    if high[0] < 0.0 || high[1] < 0.0 {
        return;
    }
    let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if area == 0.0 {
        return;
    }
    let low = [a[0].min(b[0]).min(c[0]), a[1].min(b[1]).min(c[1])];
    let (x0, y0) = (
        low[0].floor().max(0.0) as usize,
        low[1].floor().max(0.0) as usize,
    );
    let x1 = (high[0].ceil() as usize).min(size[0] - 1);
    let y1 = (high[1].ceil() as usize).min(size[1] - 1);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let p = [x as f64 + centre, y as f64 + centre];
            let weight = |u: [f64; 2], v: [f64; 2]| {
                ((v[0] - u[0]) * (p[1] - u[1]) - (v[1] - u[1]) * (p[0] - u[0])) / area
            };
            let (wc, wa, wb) = (weight(a, b), weight(b, c), weight(c, a));
            if wc >= 0.0 && wa >= 0.0 && wb >= 0.0 {
                cover(x, y, [wa, wb, wc]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(corners: [[f64; 2]; 3], size: [usize; 2], centre: f64) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        cover(corners, size, centre, |x, y, _| out.push((x, y)));
        out
    }

    #[test]
    fn a_quad_is_cut_along_the_diagonal_of_its_z() {
        assert_eq!(face_triangles(3), &[[0, 1, 2]]);
        assert_eq!(face_triangles(4), &[[0, 1, 3], [0, 3, 2]]);
        assert!(face_triangles(2).is_empty());
        assert!(face_triangles(5).is_empty());
    }

    #[test]
    fn a_triangle_holds_the_cells_whose_places_it_holds_either_way_round() {
        let corners = [[0.0, 0.0], [4.0, 0.0], [0.0, 4.0]];
        let one = cells(corners, [8, 8], 0.5);
        // Centres (x + 0.5, y + 0.5) with x + y + 1 <= 4: 4, 3, 2 and 1 cells in four rows.
        assert_eq!(one.len(), 10);
        let turned = cells([corners[0], corners[2], corners[1]], [8, 8], 0.5);
        let mut sorted = turned.clone();
        sorted.sort_unstable();
        let mut first = one.clone();
        first.sort_unstable();
        assert_eq!(sorted, first);
    }

    #[test]
    fn the_weights_add_up_to_one_and_a_shared_edge_leaves_no_crack() {
        let mut total = 0.0;
        cover(
            [[0.0, 0.0], [4.0, 0.0], [0.0, 4.0]],
            [8, 8],
            0.0,
            |_, _, w| {
                total += w.iter().sum::<f64>() - 1.0;
            },
        );
        assert!(total.abs() < 1.0e-9);
        let mut covered = [[0u8; 5]; 5];
        for t in [
            [[0.0, 0.0], [4.0, 0.0], [0.0, 4.0]],
            [[4.0, 0.0], [4.0, 4.0], [0.0, 4.0]],
        ] {
            cover(t, [5, 5], 0.0, |x, y, _| covered[y][x] += 1);
        }
        assert!(covered.iter().flatten().all(|&n| n >= 1));
    }

    #[test]
    fn outside_the_grid_and_with_no_area_nothing_is_held() {
        assert!(cells([[-5.0, -5.0], [-1.0, -5.0], [-5.0, -1.0]], [8, 8], 0.5).is_empty());
        assert!(cells([[1.0, 1.0], [2.0, 2.0], [3.0, 3.0]], [8, 8], 0.5).is_empty());
        assert!(cells([[0.0, 0.0], [4.0, 0.0], [0.0, 4.0]], [0, 8], 0.5).is_empty());
        // Past the far edge the cells are clipped to the grid.
        let clipped = cells([[0.0, 0.0], [40.0, 0.0], [0.0, 40.0]], [3, 3], 0.5);
        assert_eq!(clipped.len(), 9);
    }
}

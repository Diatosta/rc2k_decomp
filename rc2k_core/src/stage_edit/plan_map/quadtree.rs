//! A quadtree over segments: the broad phase that finds which segments can meet and which can pass a grid
//! point's square. Boxes are closed and a segment is listed in every box it meets, so two segments that
//! share a point share a leaf, and the tree is exact (integer tests only). A box with more than `LEAF`
//! segments splits, down to a one-unit box.

use super::Pt;
use super::exact::segment_meets_box;

/// Most segments a box holds before it splits.
const LEAF: usize = 12;
const NONE: u32 = u32::MAX;

struct Node {
    x0: i64,
    y0: i64,
    size: i64,
    children: [u32; 4],
    /// Where a leaf's segments are in `items`.
    start: u32,
    len: u32,
}

pub struct Tree {
    nodes: Vec<Node>,
    items: Vec<u32>,
}

impl Tree {
    /// The tree of `segments` (each as its two ends), `segments` not empty.
    pub fn build(segments: &[(Pt, Pt)]) -> Tree {
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
        for (a, b) in segments {
            min_x = min_x.min(a.x.min(b.x));
            min_y = min_y.min(a.y.min(b.y));
            max_x = max_x.max(a.x.max(b.x));
            max_y = max_y.max(a.y.max(b.y));
        }
        let extent = (max_x - min_x).max(max_y - min_y).max(1);
        let size = (extent as u64).next_power_of_two() as i64;
        let mut tree = Tree {
            nodes: Vec::new(),
            items: Vec::new(),
        };
        let all: Vec<u32> = (0..segments.len() as u32).collect();
        tree.grow(segments, min_x, min_y, size, all);
        tree
    }

    fn grow(&mut self, segments: &[(Pt, Pt)], x0: i64, y0: i64, size: i64, ids: Vec<u32>) -> u32 {
        let index = self.nodes.len() as u32;
        self.nodes.push(Node {
            x0,
            y0,
            size,
            children: [NONE; 4],
            start: 0,
            len: 0,
        });
        if ids.len() <= LEAF || size == 1 {
            self.nodes[index as usize].start = self.items.len() as u32;
            self.nodes[index as usize].len = ids.len() as u32;
            self.items.extend(ids);
            return index;
        }
        let half = size / 2;
        for quarter in 0..4 {
            let (cx, cy) = (x0 + half * (quarter & 1), y0 + half * (quarter >> 1));
            let inside: Vec<u32> = ids
                .iter()
                .copied()
                .filter(|&id| {
                    let (a, b) = segments[id as usize];
                    segment_meets_box(a, b, cx, cy, cx + half, cy + half)
                })
                .collect();
            if !inside.is_empty() {
                let child = self.grow(segments, cx, cy, half, inside);
                self.nodes[index as usize].children[quarter as usize] = child;
            }
        }
        index
    }

    /// Calls `f(i, j)` with `i < j` for every two segments that share a leaf (a pair can come more than once).
    pub fn for_each_pair(&self, mut f: impl FnMut(u32, u32)) {
        for node in &self.nodes {
            let items = &self.items[node.start as usize..(node.start + node.len) as usize];
            for (k, &i) in items.iter().enumerate() {
                for &j in &items[k + 1..] {
                    f(i.min(j), i.max(j));
                }
            }
        }
    }

    /// Calls `f(i)` for every segment in a leaf the square of half a unit around `v` reaches (a segment can
    /// come more than once, and one that does not reach the square can come).
    pub fn for_each_near(&self, v: Pt, mut f: impl FnMut(u32)) {
        let mut stack = vec![0u32];
        while let Some(index) = stack.pop() {
            let node = &self.nodes[index as usize];
            // The closed box against the closed square, in doubled units.
            let reaches = |centre: i64, low: i64| {
                2 * centre >= 2 * low - 1 && 2 * centre <= 2 * (low + node.size) + 1
            };
            if !reaches(v.x, node.x0) || !reaches(v.y, node.y0) {
                continue;
            }
            if node.len > 0 || node.children.iter().all(|&c| c == NONE) {
                for &id in &self.items[node.start as usize..(node.start + node.len) as usize] {
                    f(id);
                }
            }
            stack.extend(node.children.iter().copied().filter(|&c| c != NONE));
        }
    }
}

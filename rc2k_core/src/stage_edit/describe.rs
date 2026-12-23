//! What a face of a course is, in words, for the editor's panel: from its type byte, its switches,
//! how upright it stands and the surface its texture has. The words are a reading, not the game's
//! own classes: the game has none, only the bits.

use super::image::{
    CAMERA_FIRST, CAMERA_SECOND, CHAIN, CHAIN_BACK, CourseImage, FIRST_OBJECT, FaceBytes, LAMP,
    LAST_OBJECT, MARKER, SOUND, is_drawn, switches,
};

/// The surfaces' names by kind (the texture records' surface byte).
pub const SURFACE_NAMES: [&str; 16] = [
    "none",
    "tarmac",
    "gravel",
    "mud",
    "snow",
    "water",
    "dust",
    "grass",
    "rough",
    "ice",
    "cattlegrid",
    "thick snow",
    "snow gravel",
    "none",
    "none",
    "none",
];

/// The surface kinds a road has: tarmac, gravel, dust, cattle grid.
const ROAD_SURFACES: [u8; 4] = [1, 2, 6, 10];

/// A switches bit pair that makes a face a solid wall.
const WALL_BITS: u16 = 0xC00;
/// The switches bit of a face the car does not drive on.
const NOT_DRIVEN_ON: u16 = 0x80;
/// A face whose normal's height is below this share of its length stands upright.
const UPRIGHT_BELOW: f64 = 0.5;

/// What a face is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Road,
    Ground,
    Wall,
    Fence,
    /// A drawn face the car does not drive on and that does not stand upright.
    Scenery,
    /// An object standing on the course (its slot).
    Object(u8),
    Checkpoint {
        forwards: bool,
    },
    Camera,
    Lamp,
    Sound,
    /// A first byte the game neither draws nor uses.
    Unused(u8),
}

impl Class {
    /// The word for the panel.
    pub fn word(self) -> String {
        match self {
            Class::Road => "road".into(),
            Class::Ground => "ground".into(),
            Class::Wall => "wall".into(),
            Class::Fence => "fence".into(),
            Class::Scenery => "scenery surface".into(),
            Class::Object(slot) => format!("object (slot {slot})"),
            Class::Checkpoint { forwards: true } => "route checkpoint (forwards)".into(),
            Class::Checkpoint { forwards: false } => "route checkpoint (backwards)".into(),
            Class::Camera => "replay camera".into(),
            Class::Lamp => "lamp".into(),
            Class::Sound => "sound spot".into(),
            Class::Unused(kind) => format!("unused face (type {kind})"),
        }
    }
}

/// The height share of a drawn face's normal (0 upright, 1 flat), from its first three corners:
/// `None` for a face with fewer than three corners or no area.
pub fn flatness(image: &CourseImage, face: &FaceBytes) -> Option<f64> {
    let c = image.corners(face);
    if c.len() < 3 {
        return None;
    }
    let v = |a: usize, b: usize| -> [f64; 3] {
        std::array::from_fn(|k| f64::from(c[b][k]) - f64::from(c[a][k]))
    };
    let (u, w) = (v(0, 1), v(0, 2));
    let n = [
        u[1] * w[2] - u[2] * w[1],
        u[2] * w[0] - u[0] * w[2],
        u[0] * w[1] - u[1] * w[0],
    ];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    (length > 0.0).then(|| n[1].abs() / length)
}

/// What a face is. `surface` is the surface kind its texture has, when the program could read it.
pub fn classify(image: &CourseImage, face: &FaceBytes, surface: Option<u8>) -> Class {
    if face[0] == MARKER {
        return match face[1] {
            FIRST_OBJECT..=LAST_OBJECT => Class::Object(face[1]),
            CAMERA_FIRST | CAMERA_SECOND => Class::Camera,
            LAMP => Class::Lamp,
            CHAIN => Class::Checkpoint { forwards: true },
            CHAIN_BACK => Class::Checkpoint { forwards: false },
            SOUND => Class::Sound,
            other => Class::Unused(other),
        };
    }
    if !is_drawn(face) {
        return Class::Unused(face[0]);
    }
    let bits = switches(face);
    let upright = flatness(image, face).is_some_and(|f| f < UPRIGHT_BELOW);
    if bits & WALL_BITS != 0 {
        Class::Wall
    } else if bits & NOT_DRIVEN_ON != 0 {
        if upright {
            Class::Fence
        } else {
            Class::Scenery
        }
    } else if surface.is_some_and(|s| ROAD_SURFACES.contains(&s)) {
        Class::Road
    } else {
        Class::Ground
    }
}

/// The name of a surface kind.
pub fn surface_name(kind: u8) -> &'static str {
    SURFACE_NAMES[usize::from(kind & 0xF)]
}

#[cfg(test)]
mod tests {
    use super::super::image::tests::straight;
    use super::*;

    fn upright_quad() -> (CourseImage, FaceBytes) {
        let mut image = straight(1, 0, 0);
        let mut face = image.faces[0];
        // Stand the quad on its edge: raise two of its corners.
        let (a, b) = (
            u32::from_le_bytes(face[8..12].try_into().unwrap()) as usize,
            u32::from_le_bytes(face[16..20].try_into().unwrap()) as usize,
        );
        image.points[a][1] += 40 << 16;
        image.points[b][1] += 40 << 16;
        // The quad's two raised corners are the ones along z: points 1 and 3 share x, so turn it.
        face[2] = 0x80;
        (image, face)
    }

    #[test]
    fn a_flat_face_is_ground_or_road_by_its_surface() {
        let image = straight(1, 0, 0);
        let face = image.faces[0];
        assert!(flatness(&image, &face).unwrap() > 0.99);
        assert_eq!(classify(&image, &face, None), Class::Ground);
        assert_eq!(classify(&image, &face, Some(7)), Class::Ground);
        assert_eq!(classify(&image, &face, Some(1)), Class::Road);
    }

    #[test]
    fn switches_make_walls_and_fences() {
        let (image, face) = upright_quad();
        assert_eq!(classify(&image, &face, Some(1)), Class::Fence);
        let mut wall = face;
        wall[2..4].copy_from_slice(&0x0C00u16.to_le_bytes());
        assert_eq!(classify(&image, &wall, None), Class::Wall);
        let flat = straight(1, 0, 0);
        let mut scenery = flat.faces[0];
        scenery[2] = 0x80;
        assert_eq!(classify(&flat, &scenery, None), Class::Scenery);
    }

    #[test]
    fn markers_are_named_by_their_second_byte() {
        let image = straight(2, 0, 0);
        let marker = image.faces.iter().find(|f| f[0] == MARKER).unwrap();
        assert_eq!(
            classify(&image, marker, None),
            Class::Checkpoint { forwards: true }
        );
        let tree = image.faces.last().unwrap();
        assert_eq!(classify(&image, tree, None), Class::Object(5));
        assert_eq!(Class::Object(5).word(), "object (slot 5)");
        let mut odd = *tree;
        odd[1] = 0x40;
        assert_eq!(classify(&image, &odd, None), Class::Unused(0x40));
        let mut other = *tree;
        other[0] = 0x80;
        assert_eq!(classify(&image, &other, None), Class::Unused(0x80));
    }

    #[test]
    fn surface_names_follow_the_low_four_bits() {
        assert_eq!(surface_name(1), "tarmac");
        assert_eq!(surface_name(0x11), "tarmac");
        assert_eq!(surface_name(10), "cattlegrid");
    }
}

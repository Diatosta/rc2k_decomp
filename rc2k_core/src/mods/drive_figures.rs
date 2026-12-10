//! What the stage page says of a rally of one drive: the figures of the whole drive, worked out
//! from those of the stages it is built from (the rally's own are the first stage's, which would
//! say a fraction of the drive).

/// What the stage page shows of one stage (its track entry's figures).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StageFigures {
    /// Hundredths of a mile.
    pub length: u32,
    /// Minutes.
    pub duration: u32,
    /// The four road surface percentages.
    pub surfaces: [u32; 4],
}

/// The same for the whole drive.
pub type DriveFigures = StageFigures;

/// The figures of the drive of `stages`. `course_length` is the built course's length in
/// hundredths of a mile, when it is known: what it has beyond the stages' own is the roads between
/// them, driven at the pace of the stages, so they add their share of the time. The surfaces are
/// the stages' weighted by their lengths (a road has none of its own); their shares add up to 100
/// as each stage's do.
pub fn combine(stages: &[StageFigures], course_length: Option<u32>) -> DriveFigures {
    let stage_length: u64 = stages.iter().map(|s| u64::from(s.length)).sum();
    let length = course_length
        .map(u64::from)
        .filter(|&course| course >= stage_length)
        .unwrap_or(stage_length);
    let driven: u64 = stages.iter().map(|s| u64::from(s.duration)).sum();
    let roads = ((length - stage_length) * driven)
        .checked_div(stage_length)
        .unwrap_or(0);
    DriveFigures {
        length: u32::try_from(length).unwrap_or(u32::MAX),
        duration: u32::try_from(driven + roads).unwrap_or(u32::MAX),
        surfaces: weighted_surfaces(stages, stage_length),
    }
}

/// The characters a line of the description has room for, and the most lines (what is under the
/// stage page's surface and weather rows, above the record rows).
pub const DESCRIPTION_WIDTH: usize = 50;
pub const DESCRIPTION_LINES: usize = 5;

/// `text` (in the game's single-byte characters) as the page's description: lines of at most
/// `DESCRIPTION_WIDTH` characters broken at spaces, at most `DESCRIPTION_LINES` of them (the last
/// ends in `..` when the text is cut), joined by line breaks.
pub fn description_text(text: &[u8]) -> Vec<u8> {
    description_with_note(text, None)
}

/// The most lines a note after the description may have; the description keeps the rest.
const NOTE_LINES: usize = 2;

/// `description_text` with a `note` on the lines after the description (the mods whose edits the
/// drive's course is built with): the note keeps its own lines (at most `NOTE_LINES`) and the
/// description is cut to what is left of the page's lines.
pub fn description_with_note(text: &[u8], note: Option<&str>) -> Vec<u8> {
    let wrap = |plain: &str, most: usize| -> Vec<Vec<u8>> {
        crate::options::advanced::wrap_note(plain, DESCRIPTION_WIDTH, most)
            .iter()
            .map(|line| {
                line.chars()
                    .map(|c| u8::try_from(c).unwrap_or(b'?'))
                    .collect()
            })
            .collect()
    };
    let note_lines = note.map(|n| wrap(n, NOTE_LINES)).unwrap_or_default();
    let plain: String = text.iter().map(|&b| char::from(b)).collect();
    let mut lines = wrap(&plain, DESCRIPTION_LINES - note_lines.len());
    lines.extend(note_lines);
    lines.join(&b'\n')
}

/// The four surfaces weighted by length (equally when no stage has a length), the shares whole
/// numbers that add up to the stages' common total by the largest remainders.
fn weighted_surfaces(stages: &[StageFigures], stage_length: u64) -> [u32; 4] {
    if stages.is_empty() {
        return [0; 4];
    }
    let weight = |s: &StageFigures| {
        if stage_length == 0 {
            1
        } else {
            u64::from(s.length)
        }
    };
    let weights: u64 = stages.iter().map(weight).sum();
    let total = u64::from(stages[0].surfaces.iter().sum::<u32>());
    let mut sums = [0u64; 4];
    for s in stages {
        for (sum, share) in sums.iter_mut().zip(s.surfaces) {
            *sum += u64::from(share) * weight(s);
        }
    }
    let mut shares = sums.map(|sum| sum / weights);
    let mut order = [0usize, 1, 2, 3];
    order.sort_by_key(|&k| std::cmp::Reverse(sums[k] % weights));
    let given: u64 = shares.iter().sum();
    for &k in order
        .iter()
        .cycle()
        .take(total.saturating_sub(given) as usize)
    {
        shares[k] += 1;
    }
    shares.map(|share| u32::try_from(share).unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(length: u32, duration: u32, surfaces: [u32; 4]) -> StageFigures {
        StageFigures {
            length,
            duration,
            surfaces,
        }
    }

    #[test]
    fn the_stages_add_up_and_the_surfaces_follow_their_lengths() {
        let stages = [
            stage(1000, 10, [100, 0, 0, 0]),
            stage(3000, 30, [0, 100, 0, 0]),
        ];
        let drive = combine(&stages, None);
        assert_eq!((drive.length, drive.duration), (4000, 40));
        assert_eq!(drive.surfaces, [25, 75, 0, 0]);
    }

    #[test]
    fn the_roads_between_add_their_length_and_their_time_at_the_stages_pace() {
        let stages = [
            stage(1000, 10, [50, 50, 0, 0]),
            stage(1000, 20, [50, 50, 0, 0]),
        ];
        let drive = combine(&stages, Some(2500));
        assert_eq!(drive.length, 2500);
        // 500 on the road at 30 minutes in 2000.
        assert_eq!(drive.duration, 30 + 7);
        // A built length shorter than the stages' own is not believed.
        assert_eq!(combine(&stages, Some(10)).length, 2000);
    }

    #[test]
    fn a_description_is_wrapped_and_cut_to_the_room() {
        let text = "word ".repeat(80);
        let lines = description_text(text.as_bytes());
        let lines: Vec<&[u8]> = lines.split(|&b| b == b'\n').collect();
        assert_eq!(lines.len(), DESCRIPTION_LINES);
        assert!(lines.iter().all(|l| l.len() <= DESCRIPTION_WIDTH));
        assert!(lines.last().unwrap().ends_with(b".."));
        assert_eq!(description_text(b"short"), b"short");
        // Single-byte characters above the ASCII keep their byte.
        assert_eq!(description_text(&[b'a', 0xE9]), [b'a', 0xE9]);
    }

    #[test]
    fn a_note_keeps_its_lines_and_the_description_gives_way() {
        let note = "Built with the edits of: Some Mod (stages 41, 43)";
        let short = description_with_note(b"Six stages.", Some(note));
        let lines: Vec<&[u8]> = short.split(|&b| b == b'\n').collect();
        assert_eq!(lines[0], b"Six stages.");
        assert_eq!(lines[1], note.as_bytes());
        let long = "word ".repeat(80);
        let both = description_with_note(long.as_bytes(), Some(note));
        let lines: Vec<&[u8]> = both.split(|&b| b == b'\n').collect();
        assert_eq!(lines.len(), DESCRIPTION_LINES);
        assert_eq!(*lines.last().unwrap(), note.as_bytes());
        assert!(lines[DESCRIPTION_LINES - 2].ends_with(b".."));
        // No note: the description as it was.
        assert_eq!(
            description_with_note(long.as_bytes(), None),
            description_text(long.as_bytes())
        );
    }

    #[test]
    fn shares_stay_whole_and_add_up() {
        let stages = [
            stage(1, 1, [34, 33, 33, 0]),
            stage(1, 1, [33, 34, 33, 0]),
            stage(1, 1, [33, 33, 34, 0]),
        ];
        let drive = combine(&stages, None);
        assert_eq!(drive.surfaces.iter().sum::<u32>(), 100);
        assert_eq!(combine(&[], None), stage(0, 0, [0; 4]));
        // No lengths at all: the stages count alike.
        let flat = combine(
            &[stage(0, 5, [100, 0, 0, 0]), stage(0, 5, [0, 100, 0, 0])],
            None,
        );
        assert_eq!(flat.surfaces, [50, 50, 0, 0]);
    }
}

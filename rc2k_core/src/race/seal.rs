//! The race's results file: bytes packed by runs, the stage's time sealed, and a block
//! enciphered by a DES-like cipher.

use super::outcome::RaceOutcome;

/// The longest time sealed (0x22550FF).
pub(crate) const MOST_TIME: u32 = 0x0225_50FF;

/// The first block's time (held to `MOST_TIME`, or the word of its outcome when that is
/// negative) xor the key, rotated right by the key's low five bits. `time` is asked only when
/// used.
pub fn seal_time(outcome: RaceOutcome, time: impl FnOnce() -> u32, key: u32) -> u32 {
    let word = outcome.word();
    let v = if (word as i32) >= 0 {
        time().min(MOST_TIME)
    } else {
        word
    };
    (v ^ key).rotate_right(key & 0x1F)
}

/// Gathers bits by `picks` from the top down (count byte n is followed by n + 1 picks; bit 5
/// set takes bit (pick & 0x1F) of `first`, else of `second`).
pub fn permute_bits(picks: &[u8], first: u32, second: u32) -> u64 {
    picks.iter().fold(0u64, |bits, &b| {
        let from = if b & 0x20 != 0 { first } else { second };
        (bits << 1) | ((from >> (b & 0x1F)) & 1) as u64
    })
}

/// The halves of a `permute_bits` result: (high, low).
pub fn halves(bits: u64) -> (u32, u32) {
    ((bits >> 32) as u32, bits as u32)
}

/// The cipher's tables (each permutation its picks, without the count byte).
pub struct Cipher<'a> {
    /// The key's two halves (PC1).
    pub pc1: [&'a [u8]; 2],
    /// The subkeys' choice (PC2).
    pub pc2: &'a [u8],
    /// Whether each round turns the halves twice.
    pub shifts: [u8; 16],
    /// The initial permutation.
    pub initial: &'a [u8],
    /// The expansion.
    pub expansion: &'a [u8],
    /// The permutation after the S-boxes.
    pub permutation: &'a [u8],
    /// The final permutation.
    pub last: &'a [u8],
}

/// A 28-bit half rotated left by one.
fn turn28(x: u32) -> u32 {
    let top = (x >> 27) & 1;
    ((x & !(1 << 27)) << 1) | top
}

/// What `seal_block` makes: the sixteen subkeys (high, low) and the sealed block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sealed {
    pub subkeys: [[u32; 2]; 16],
    pub block: [u32; 2],
}

/// The sixteen subkeys (high, low) of `key`: its PC1 halves turned once or twice a round, each
/// chosen by PC2.
fn subkeys(key: [u32; 2], t: &Cipher) -> [[u32; 2]; 16] {
    let (_, mut c) = halves(permute_bits(t.pc1[0], key[0], key[1]));
    let (_, mut d) = halves(permute_bits(t.pc1[1], key[0], key[1]));
    let mut subkeys = [[0u32; 2]; 16];
    for (n, subkey) in subkeys.iter_mut().enumerate() {
        c = turn28(c);
        d = turn28(d);
        if t.shifts[n] != 0 {
            c = turn28(c);
            d = turn28(d);
        }
        let (hi, lo) = halves(permute_bits(t.pc2, c, d));
        *subkey = [hi, lo];
    }
    subkeys
}

/// `block` through the initial permutation, a round for each subkey in the order given, and the
/// final permutation of the halves swapped.
fn rounds<'k>(
    subkeys: impl Iterator<Item = &'k [u32; 2]>,
    block: [u32; 2],
    t: &Cipher,
    sbox: &impl Fn(usize, u32) -> u8,
) -> [u32; 2] {
    let (mut l, mut r) = halves(permute_bits(t.initial, block[0], block[1]));
    for subkey in subkeys {
        let e = permute_bits(t.expansion, r, r);
        let mut high = (e >> 32) as u32 ^ subkey[0];
        let mut low = e as u32 ^ subkey[1];
        let mut mixed = 0u32;
        for k in 0..8 {
            high = (high << 6) | (low >> 26);
            low <<= 6;
            mixed <<= 4;
            mixed |= sbox(k, (high >> 16) & 0x3F) as u32;
        }
        let f = permute_bits(t.permutation, mixed, mixed) as u32;
        (l, r) = (r, l ^ f);
    }
    let (a, b) = halves(permute_bits(t.last, r, l));
    [a, b]
}

/// `block` enciphered with `key`: PC1 halves, sixteen subkeys, initial permutation, sixteen
/// rounds, final permutation. `sbox(k, six)` is S-box k's entry `six`.
pub fn seal_block(
    key: [u32; 2],
    block: [u32; 2],
    t: &Cipher,
    sbox: impl Fn(usize, u32) -> u8,
) -> Sealed {
    let subkeys = subkeys(key, t);
    Sealed {
        subkeys,
        block: rounds(subkeys.iter(), block, t, &sbox),
    }
}

/// A block `seal_block` made with `key`, opened: the same rounds with the subkeys taken last
/// first (the final permutation undoes the initial one).
pub fn open_block(
    key: [u32; 2],
    block: [u32; 2],
    t: &Cipher,
    sbox: impl Fn(usize, u32) -> u8,
) -> [u32; 2] {
    rounds(subkeys(key, t).iter().rev(), block, t, &sbox)
}

/// `from` packed: runs of 2 ..= 0x80 equal bytes as (length - 1, byte), other stretches of up
/// to 0x80 as (-length, bytes); fewer than three bytes, or one left, as one literal
/// stretch; then the end mark 0. Returns the byte count.
pub fn pack_runs(from: &[u8]) -> Vec<u8> {
    let count = from.len() as u32;
    let src = |i: u32| from[i as usize];
    let mut out = Vec::with_capacity(from.len() + from.len() / 0x80 + 2);
    let mut s = 0u32;
    let mut left = count;
    let mut literal_all = count < 3;
    if !literal_all {
        loop {
            // A run of 0x80 that ended the data leaves nothing to pack.
            if left == 0 {
                break;
            }
            let byte = src(s);
            if (left as i32) <= 1 {
                literal_all = true;
                break;
            }
            if byte == src(s + 1) {
                let mut n = 2u32;
                let mut end = false;
                loop {
                    if n == left {
                        end = true;
                        break;
                    }
                    if byte != src(s + n) {
                        break;
                    }
                    n += 1;
                    if n >= 0x80 {
                        break;
                    }
                }
                s += n;
                out.push((n as u8).wrapping_sub(1));
                out.push(byte);
                if end {
                    break;
                }
                left -= n;
            } else {
                let mut n = 1u32;
                let mut previous = byte;
                let mut end = false;
                loop {
                    if n == left {
                        end = true;
                        break;
                    }
                    if previous == src(s + n) {
                        n -= 1;
                        break;
                    }
                    previous = src(s + n);
                    n += 1;
                    if n >= 0x81 {
                        n -= 1;
                        break;
                    }
                }
                if !end {
                    left -= n;
                }
                out.push((n as u8).wrapping_neg());
                out.extend_from_slice(&from[s as usize..(s + n) as usize]);
                s += n;
                if end {
                    break;
                }
            }
        }
    }
    if literal_all {
        out.push((left as u8).wrapping_neg());
        out.extend_from_slice(&from[s as usize..(s + left) as usize]);
    }
    out.push(0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time() {
        assert_eq!(seal_time(RaceOutcome::RACING, || 5, 0), 5);
        assert_eq!(seal_time(RaceOutcome::RACING, || u32::MAX, 0), MOST_TIME);
        assert_eq!(
            seal_time(RaceOutcome::NoResult, || unreachable!(), 0),
            u32::MAX
        );
        assert_eq!(
            seal_time(RaceOutcome::RACING, || 1, 0x21),
            (1u32 ^ 0x21).rotate_right(1)
        );
    }

    #[test]
    fn permutes() {
        // The first word's bit 0, the second's bit 31, the first's bit 31.
        assert_eq!(permute_bits(&[0x20, 0x1F, 0x3F], 1, 0x8000_0000), 0b110);
        assert_eq!(halves(0x1_0000_0002), (1, 2));
        assert_eq!(turn28(0x0800_0001), 3);
    }

    /// Picks that keep a word pair's bits in their places: the first word's from bit 31 down,
    /// then the second's.
    fn in_place() -> Vec<u8> {
        (0..64u8).map(|n| 0x3F - n).collect()
    }

    /// A sealed block opens to what was sealed, under any key, with any round function.
    #[test]
    fn a_sealed_block_opens() {
        let same = in_place();
        // Computed wide: the products pass a byte's range, the picks are reduced into it.
        let picks = |count: usize, step: usize, add: usize, modulus: usize| -> Vec<u8> {
            (0..count)
                .map(|n| ((n * step + add) % modulus) as u8)
                .collect()
        };
        let pc1_a = picks(28, 7, 3, 64);
        let pc1_b = picks(28, 5, 11, 64);
        let pc2 = picks(48, 11, 1, 56);
        let expansion = picks(48, 3, 0, 32);
        let permutation = picks(32, 13, 0, 32);
        let cipher = Cipher {
            pc1: [&pc1_a, &pc1_b],
            pc2: &pc2,
            shifts: [0, 0, 1, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 1, 0],
            initial: &same,
            expansion: &expansion,
            permutation: &permutation,
            last: &same,
        };
        let sbox = |k: usize, six: u32| ((six as usize * 37 + k * 11) % 16) as u8;
        for (key, block) in [
            ([0x666C_6168, 0x6E6F_6F6D], [0, 0]),
            ([1, 2], [0xDEAD_BEEF, 0x0123_4567]),
            ([u32::MAX, 0x8000_0001], [0x0000_0034, 0xFFFF_FFFF]),
        ] {
            let sealed = seal_block(key, block, &cipher, sbox).block;
            assert_ne!(sealed, block);
            assert_eq!(open_block(key, sealed, &cipher, sbox), block);
        }
    }

    #[test]
    fn packs() {
        assert_eq!(pack_runs(&[]), [0, 0]);
        assert_eq!(pack_runs(&[7, 7]), [0xFE, 7, 7, 0]);
        assert_eq!(pack_runs(&[5, 5, 5, 5]), [3, 5, 0]);
        assert_eq!(pack_runs(&[1, 2, 3, 3, 3]), [0xFE, 1, 2, 2, 3, 0]);
        assert_eq!(pack_runs(&[1, 2, 3]), [0xFD, 1, 2, 3, 0]);
        assert_eq!(pack_runs(&[4, 4, 4, 9]), [2, 4, 0xFF, 9, 0]);
        // Runs that end the data on a whole 0x80.
        assert_eq!(pack_runs(&[0u8; 0x100]), [0x7F, 0, 0x7F, 0, 0]);
        assert_eq!(pack_runs(&[3u8; 0x80]), [0x7F, 3, 0]);
        let long = [8u8; 0x90];
        assert_eq!(pack_runs(&long), [0x7F, 8, 0x0F, 8, 0]);
    }
}

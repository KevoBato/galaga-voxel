//! The remaster's taller field: the enemies higher up, the ship where it was,
//! and more space between them. Only what is shown is stretched, so the game
//! itself plays by the arcade's rules and times.

/// Rows below this stay as they are, so what is near the ship is where it
/// looks to be.
const STILL: f32 = 236.0;
/// The top of the field, below the score.
pub const TOP: f32 = 16.0;
/// Rows and how much of the stretching is done there. Less among the waiting
/// enemies, to keep them together.
const KNOTS: [(f32, f32); 4] = [(110.0, 0.35), (140.0, 1.0), (205.0, 1.0), (STILL, 0.0)];
/// Most rows to add.
pub const MOST: f32 = 260.0;

/// A field with this many more rows than the arcade's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tall(pub f32);

/// How much stretching is done at a row.
fn share(y: f32) -> f32 {
    if y <= KNOTS[0].0 {
        return KNOTS[0].1;
    }
    KNOTS.windows(2).find(|k| y < k[1].0).map_or(0.0, |k| {
        let ((from, a), (to, b)) = (k[0], k[1]);
        a + (b - a) * (y - from) / (to - from)
    })
}

/// All of it from a row down.
fn below(y: f32) -> f32 {
    let mut sum = (KNOTS[0].0 - y).max(0.0) * KNOTS[0].1;
    for k in KNOTS.windows(2) {
        let from = y.max(k[0].0);
        if from < k[1].0 {
            sum += (k[1].0 - from) * (share(from) + k[1].1) / 2.0;
        }
    }
    sum
}

impl Tall {
    /// Where a row of the arcade's field is shown.
    pub fn row(self, y: f32) -> f32 {
        if self.0 == 0.0 { y } else { y - self.0 * below(y) / below(TOP) }
    }

    /// How many times farther apart rows are here.
    pub fn stretch(self, y: f32) -> f32 {
        1.0 + self.0 * share(y) / below(TOP)
    }

    /// Something flying at this angle, clockwise from up, points where it is
    /// going when the way is stretched.
    pub fn turn(self, turn: f32, y: f32) -> f32 {
        if self.0 == 0.0 {
            return turn;
        }
        let (s, c) = turn.sin_cos();
        s.atan2(c * self.stretch(y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_keep_their_order_and_the_ship_its_place() {
        for extra in [0.0, 60.0, 130.0, MOST] {
            let tall = Tall(extra);
            assert!((tall.row(TOP) - (TOP - extra)).abs() < 0.01);
            assert_eq!(tall.row(257.0), 257.0);
            let mut last = tall.row(-20.0);
            for i in -39..600 {
                let y = i as f32 / 2.0;
                let row = tall.row(y);
                let step = (row - last) * 2.0;
                assert!(step >= 0.999, "{y}: {step}");
                assert!((step - tall.stretch(y - 0.25)).abs() < 0.03, "{y}: {step}");
                last = row;
            }
        }
    }

    #[test]
    fn turns_follow_the_stretched_way() {
        let tall = Tall(120.0);
        assert!(tall.turn(0.0, 150.0).abs() < 1e-6);
        assert!((tall.turn(std::f32::consts::PI, 150.0).abs() - std::f32::consts::PI).abs() < 1e-5);
        let slanted = tall.turn(0.8, 150.0);
        assert!(slanted > 0.0 && slanted < 0.8, "steeper: {slanted}");
    }
}

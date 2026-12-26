//! Coins, credits and the players' controls.

/// What is held down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Buttons {
    pub left: bool,
    pub right: bool,
    pub fire: bool,
    pub coin: bool,
    pub start: [bool; 2],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stick {
    pub left: bool,
    pub right: bool,
}

/// What the game sees of them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    pub credits: u8,
    pub stick: Stick,
    /// The button was just pressed.
    pub fire: bool,
}

/// A button that must be let go of for two ticks, then held for two.
#[derive(Clone, Copy, Debug, Default)]
struct Pressed(u8);

impl Pressed {
    fn now(&mut self, down: bool) -> bool {
        self.0 = self.0 << 1 | u8::from(down);
        self.0 & 15 == 0b0011
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Panel {
    credits: u8,
    playing: bool,
    coin: Pressed,
    fire: Pressed,
    start: [Pressed; 2],
    seen: Controls,
}

const MOST_CREDITS: u8 = 99;

impl Panel {
    pub fn read(&mut self, b: Buttons) -> Controls {
        if self.coin.now(b.coin) {
            self.credits = (self.credits + 1).min(MOST_CREDITS);
        }
        let start = [self.start[0].now(b.start[0]), self.start[1].now(b.start[1])];
        let fire = self.fire.now(b.fire);
        if self.playing {
            self.seen = Controls { credits: 0, stick: Stick { left: b.left, right: b.right }, fire };
        } else {
            let cost = if start[0] { 1 } else if start[1] { 2 } else { 0 };
            if cost > 0 && self.credits >= cost {
                self.credits -= cost;
                self.playing = true;
            }
        }
        Controls { credits: self.credits, ..self.seen }
    }

    /// The game is over: start works again.
    pub fn game_over(&mut self) {
        self.playing = false;
        self.seen = Controls::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(panel: &mut Panel, b: Buttons) -> u8 {
        (0..8).for_each(|_| _ = panel.read(b));
        (0..8).map(|_| panel.read(Buttons::default()).credits).last().unwrap()
    }

    #[test]
    fn coins_and_starts_count_once() {
        let mut panel = Panel::default();
        let coin = Buttons { coin: true, ..Buttons::default() };
        let start = |n: usize| Buttons { start: [n == 0, n == 1], ..Buttons::default() };
        assert_eq!(press(&mut panel, start(0)), 0);
        assert_eq!(press(&mut panel, coin), 1);
        assert_eq!(press(&mut panel, start(1)), 1);
        assert_eq!(press(&mut panel, coin), 2);
        assert_eq!(press(&mut panel, start(1)), 0);
        assert_eq!(press(&mut panel, coin), 1);
        assert_eq!(press(&mut panel, start(0)), 1, "a game is on");
        panel.game_over();
        assert_eq!(press(&mut panel, start(0)), 0);
        (0..120).for_each(|_| _ = press(&mut panel, coin));
        assert_eq!(panel.credits, 99);
    }
}

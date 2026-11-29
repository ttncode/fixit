//! Ctrl+F F detection for the popup. Pure: the keyboard hook feeds it events and acts on the answer.

pub const VK_F: u32 = 0x46;
const CTRL_KEYS: [u32; 3] = [0x11, 0xA2, 0xA3];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Down(u32),
    Up(u32),
    Timeout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Pass,
    Swallow,
    /// Swallowed; the caller starts the 300 ms timer.
    Arm,
    /// Swallowed; the caller kills the timer and opens the popup.
    Trigger,
    /// Swallow the current event, then inject F down, F up and, when `reinject`, the current event.
    Replay { reinject: bool },
}

#[derive(Debug, Default)]
pub struct DoubleTap {
    armed: bool,
    f_down: bool,
    swallow_f_up: bool,
}

impl DoubleTap {
    pub fn new() -> Self {
        Self::default()
    }

    /// Not waiting for a second tap and no F held: the next fresh Ctrl+F would arm.
    pub fn is_idle(&self) -> bool {
        !self.armed && !self.f_down
    }

    /// `ctrl_only`: Ctrl is down and Alt, Shift and Win are up at the time of `event`.
    pub fn on(&mut self, event: Event, ctrl_only: bool) -> Action {
        match event {
            Event::Timeout if self.armed => self.replay(false),
            Event::Timeout => Action::Pass,
            Event::Down(VK_F) => self.on_f_down(ctrl_only),
            Event::Up(VK_F) => {
                self.f_down = false;
                if std::mem::take(&mut self.swallow_f_up) { Action::Swallow } else { Action::Pass }
            }
            // Held Ctrl repeats its key-down; that is still the same chord, not another key.
            Event::Down(vk) if CTRL_KEYS.contains(&vk) => Action::Pass,
            _ if self.armed => self.replay(true),
            _ => Action::Pass,
        }
    }

    fn on_f_down(&mut self, ctrl_only: bool) -> Action {
        // F already down: this is keyboard autorepeat, never a second tap. Repeats of an F fixit
        // swallowed (the first tap, or the second after a trigger) are swallowed too.
        if self.f_down {
            return if self.swallow_f_up { Action::Swallow } else { Action::Pass };
        }
        self.f_down = true;
        match (self.armed, ctrl_only) {
            (false, true) => {
                self.armed = true;
                self.swallow_f_up = true;
                Action::Arm
            }
            (true, true) => {
                self.armed = false;
                self.swallow_f_up = true;
                Action::Trigger
            }
            (false, false) => Action::Pass,
            (true, false) => self.replay(true),
        }
    }

    /// After a replay the app has seen F down and up, so the real F up must reach it too.
    fn replay(&mut self, reinject: bool) -> Action {
        self.armed = false;
        self.swallow_f_up = false;
        Action::Replay { reinject }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;
    use Event::*;

    const VK_S: u32 = 0x53;
    const VK_LCTRL: u32 = 0xA2;
    const VK_LSHIFT: u32 = 0xA0;

    fn run(tap: &mut DoubleTap, events: &[(Event, bool)]) -> Vec<Action> {
        events.iter().map(|&(e, ctrl_only)| tap.on(e, ctrl_only)).collect()
    }

    #[test]
    fn double_tap_triggers_and_swallows_second_up() {
        let mut t = DoubleTap::new();
        let got = run(&mut t, &[(Down(VK_F), true), (Up(VK_F), true), (Down(VK_F), true), (Up(VK_F), true)]);
        assert_eq!(got, [Arm, Swallow, Trigger, Swallow]);
    }

    #[test]
    fn single_tap_times_out() {
        let mut t = DoubleTap::new();
        let got = run(&mut t, &[(Down(VK_F), true), (Up(VK_F), true), (Timeout, true)]);
        assert_eq!(got, [Arm, Swallow, Replay { reinject: false }]);
    }

    #[test]
    fn other_key_replays_and_reinjects() {
        let mut t = DoubleTap::new();
        let got = run(&mut t, &[(Down(VK_F), true), (Up(VK_F), true), (Down(VK_S), true), (Up(VK_S), true)]);
        assert_eq!(got, [Arm, Swallow, Replay { reinject: true }, Pass]);
    }

    #[test]
    fn ctrl_release_replays() {
        let mut t = DoubleTap::new();
        let got = run(&mut t, &[(Down(VK_F), true), (Up(VK_F), true), (Up(VK_LCTRL), false)]);
        assert_eq!(got, [Arm, Swallow, Replay { reinject: true }]);
    }

    #[test]
    fn held_ctrl_f_replays_once_then_passes_repeats() {
        let mut t = DoubleTap::new();
        let got = run(
            &mut t,
            &[(Down(VK_F), true), (Timeout, true), (Down(VK_F), true), (Down(VK_F), true), (Up(VK_F), true)],
        );
        assert_eq!(got, [Arm, Replay { reinject: false }, Pass, Pass, Pass]);
    }

    #[test]
    fn fast_repeat_never_triggers() {
        let mut t = DoubleTap::new();
        let got = run(&mut t, &[(Down(VK_F), true), (Down(VK_F), true), (Down(VK_F), true), (Timeout, true)]);
        assert_eq!(got, [Arm, Swallow, Swallow, Replay { reinject: false }]);
    }

    #[test]
    fn ctrl_repeat_while_armed_passes() {
        let mut t = DoubleTap::new();
        let got = run(&mut t, &[(Down(VK_F), true), (Up(VK_F), true), (Down(VK_LCTRL), true), (Down(VK_F), true)]);
        assert_eq!(got, [Arm, Swallow, Pass, Trigger]);
    }

    #[test]
    fn shift_ctrl_f_passes() {
        let mut t = DoubleTap::new();
        assert_eq!(run(&mut t, &[(Down(VK_F), false), (Up(VK_F), false)]), [Pass, Pass]);
    }

    #[test]
    fn shift_added_while_armed_replays() {
        let mut t = DoubleTap::new();
        let got = run(&mut t, &[(Down(VK_F), true), (Up(VK_F), true), (Down(VK_LSHIFT), false)]);
        assert_eq!(got, [Arm, Swallow, Replay { reinject: true }]);
    }

    #[test]
    fn f_alone_passes() {
        let mut t = DoubleTap::new();
        assert_eq!(run(&mut t, &[(Down(VK_F), false), (Up(VK_F), false), (Down(VK_S), false)]), [Pass, Pass, Pass]);
    }

    #[test]
    fn triple_tap_triggers_once_then_rearms() {
        let mut t = DoubleTap::new();
        let f = [(Down(VK_F), true), (Up(VK_F), true)];
        let got = run(&mut t, &[f[0], f[1], f[0], f[1], f[0], f[1]]);
        assert_eq!(got, [Arm, Swallow, Trigger, Swallow, Arm, Swallow]);
    }

    #[test]
    fn held_second_f_repeats_are_swallowed() {
        let mut t = DoubleTap::new();
        let got = run(
            &mut t,
            &[(Down(VK_F), true), (Up(VK_F), true), (Down(VK_F), true), (Down(VK_F), true), (Down(VK_F), true), (Up(VK_F), true)],
        );
        assert_eq!(got, [Arm, Swallow, Trigger, Swallow, Swallow, Swallow]);
    }

    #[test]
    fn f_without_ctrl_while_armed_replays() {
        let mut t = DoubleTap::new();
        let got = run(&mut t, &[(Down(VK_F), true), (Up(VK_F), true), (Down(VK_F), false), (Up(VK_F), false)]);
        assert_eq!(got, [Arm, Swallow, Replay { reinject: true }, Pass]);
    }

    #[test]
    fn timeout_when_idle_is_noop() {
        let mut t = DoubleTap::new();
        assert_eq!(run(&mut t, &[(Timeout, true), (Down(VK_F), true)]), [Pass, Arm]);
    }
}

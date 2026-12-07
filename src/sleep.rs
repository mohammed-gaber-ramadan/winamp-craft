//! Sleep timer: stop after a chosen time or when the current track ends, with an optional fade.
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode { Off, After(Instant), EndOfTrack }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    /// Timer off: use the person's own volume.
    Idle,
    /// Timer running: multiply the person's volume by this (1.0 until the fade starts).
    Volume(f32),
    /// Time is up: stop playback now.
    Stop,
}

#[derive(Clone, Debug)]
pub struct SleepTimer { pub mode: Mode, pub fade: bool, pub fade_secs: f32, pub minutes: f32 }
impl Default for SleepTimer { fn default() -> Self { Self { mode: Mode::Off, fade: true, fade_secs: 20., minutes: 30. } } }

impl SleepTimer {
    pub fn active(&self) -> bool { self.mode != Mode::Off }
    pub fn start_minutes(&mut self, now: Instant) {
        self.minutes = self.minutes.clamp(1., 600.);
        self.mode = Mode::After(now + Duration::from_secs_f32(self.minutes * 60.));
    }
    pub fn start_end_of_track(&mut self) { self.mode = Mode::EndOfTrack; }
    pub fn cancel(&mut self) { self.mode = Mode::Off; }
    /// Seconds left before playback stops, when that is known.
    pub fn remaining(&self, now: Instant, position: f32, duration: f32) -> Option<f32> {
        match self.mode {
            Mode::Off => None,
            Mode::After(deadline) => Some(deadline.saturating_duration_since(now).as_secs_f32()),
            Mode::EndOfTrack => (duration > 0.).then(|| (duration - position).max(0.)),
        }
    }
    /// Advance the timer. `finished` means the current track reached its end.
    pub fn tick(&mut self, now: Instant, position: f32, duration: f32, finished: bool) -> Step {
        if self.mode == Mode::Off { return Step::Idle; }
        let left = self.remaining(now, position, duration);
        let due = match self.mode { Mode::EndOfTrack => finished || left.is_some_and(|l| self.fade && l <= 0.15), _ => left.is_some_and(|l| l <= 0.) };
        if due { self.mode = Mode::Off; return Step::Stop; }
        match left {
            Some(left) if self.fade && self.fade_secs > 0. && left < self.fade_secs => {
                // Equal-loudness feel: fade along a squared curve so the end is gentle.
                let x = (left / self.fade_secs).clamp(0., 1.);
                Step::Volume(x * x)
            }
            _ => Step::Volume(1.),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn minutes_timer_fades_then_stops() {
        let start = Instant::now();
        let mut timer = SleepTimer { minutes: 1., fade_secs: 20., fade: true, ..Default::default() };
        timer.start_minutes(start);
        assert_eq!(timer.tick(start, 0., 0., false), Step::Volume(1.));
        let Step::Volume(v) = timer.tick(start + Duration::from_secs(50), 0., 0., false) else { panic!() };
        assert!(v > 0.2 && v < 0.3, "half-way through the fade: {v}");
        assert_eq!(timer.tick(start + Duration::from_secs(61), 0., 0., false), Step::Stop);
        assert!(!timer.active());
        assert_eq!(timer.tick(start + Duration::from_secs(62), 0., 0., false), Step::Idle);
    }
    #[test]
    fn end_of_track_without_fade_waits_for_the_end() {
        let now = Instant::now();
        let mut timer = SleepTimer { fade: false, ..Default::default() };
        timer.start_end_of_track();
        assert_eq!(timer.tick(now, 179.9, 180., false), Step::Volume(1.));
        assert_eq!(timer.remaining(now, 170., 180.), Some(10.));
        assert_eq!(timer.tick(now, 180., 180., true), Step::Stop);
    }
    #[test]
    fn end_of_track_with_fade_stops_before_silence_cuts_in() {
        let now = Instant::now();
        let mut timer = SleepTimer { fade: true, fade_secs: 10., ..Default::default() };
        timer.start_end_of_track();
        assert_eq!(timer.tick(now, 100., 200., false), Step::Volume(1.));
        let Step::Volume(v) = timer.tick(now, 195., 200., false) else { panic!() };
        assert!((v - 0.25).abs() < 0.01);
        assert_eq!(timer.tick(now, 199.9, 200., false), Step::Stop);
        timer.start_end_of_track();
        timer.cancel();
        assert_eq!(timer.tick(now, 199.9, 200., true), Step::Idle);
    }
}

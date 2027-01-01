//! The loop behind Stats. One thread that sleeps until something is showing numbers,
//! and lets go of every sensor the moment nothing is.

use engine::live::{Busy, Meter, Reading};
use serde::Serialize;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

/// Who is looking at numbers right now. With nobody looking, nothing runs.
#[derive(Clone, Copy, Default, PartialEq, Serialize)]
pub struct Wanted {
    /// The Stats page, switched on and in view.
    pub page: bool,
    pub overlay: bool,
    /// The menu is open.
    pub menu: bool,
}

impl Wanted {
    fn any(self) -> bool {
        self.page || self.overlay || self.menu
    }
}

#[derive(Clone, Copy, Default, Serialize)]
pub struct Range {
    low: f32,
    high: f32,
    average: f32,
    count: u32,
}

impl Range {
    fn add(&mut self, value: Option<f32>) {
        let Some(v) = value else { return };
        (self.low, self.high) = if self.count == 0 { (v, v) } else { (self.low.min(v), self.high.max(v)) };
        self.count += 1;
        self.average += (v - self.average) / self.count as f32;
    }
}

/// How things went while the overlay was on, for looking back after a game.
#[derive(Clone, Default, Serialize)]
pub struct Game {
    pub playing: bool,
    pub seconds: u32,
    pub fps: Range,
    pub cpu: Range,
    pub gpu: Range,
    pub temperature: Range,
    /// Battery when it started, and now.
    pub battery: Option<(u8, u8)>,
}

impl Game {
    fn add(&mut self, r: &Reading, screen: u32) {
        self.seconds += 1;
        self.fps.add(r.fps.get(&screen).copied());
        self.cpu.add(Some(r.cpu));
        self.gpu.add(r.gpu);
        self.temperature.add(r.temperature);
        if let Some(b) = &r.battery {
            self.battery = Some((self.battery.map_or(b.percent, |(from, _)| from), b.percent));
        }
    }
}

#[derive(Default)]
pub struct Live {
    wanted: Mutex<Wanted>,
    changed: Condvar,
    /// The last time the overlay was on, or this time.
    pub game: Mutex<Option<Game>>,
    /// The screen with the overlay on it.
    pub screen: AtomicU32,
}

/// What the page gets each second.
#[derive(Clone, Serialize)]
struct Tick<'a> {
    reading: &'a Reading,
    busy: &'a [Busy],
}

impl Live {
    pub fn wanted(&self) -> Wanted {
        *self.wanted.lock().unwrap()
    }

    pub fn change(&self, edit: impl FnOnce(&mut Wanted)) {
        let mut wanted = self.wanted.lock().unwrap();
        let before = wanted.overlay;
        edit(&mut wanted);
        if wanted.overlay != before {
            let game = &mut *self.game.lock().unwrap();
            if wanted.overlay {
                *game = Some(Game { playing: true, ..Game::default() });
            } else if let Some(g) = game {
                g.playing = false;
            }
        }
        self.changed.notify_all();
    }

    /// Sleep, but wake early if someone starts or stops looking.
    fn pause(&self, time: Duration) -> Wanted {
        let before = self.wanted();
        *self.changed.wait_timeout_while(self.wanted.lock().unwrap(), time, |w| *w == before).unwrap().0
    }

    /// `show` runs on this thread for every new reading.
    pub fn start(self: &Arc<Self>, app: AppHandle, show: impl Fn(&AppHandle, &Reading, Wanted) + Send + 'static) {
        let live = self.clone();
        std::thread::spawn(move || loop {
            drop(live.changed.wait_while(live.wanted.lock().unwrap(), |w| !w.any()).unwrap());
            let mut meter = Meter::new();
            let mut wanted = live.pause(Duration::from_millis(400));
            let (mut busy, mut turn) = (Vec::new(), 0);
            while wanted.any() {
                let reading = meter.read();
                if let (true, Some(game)) = (wanted.overlay, live.game.lock().unwrap().as_mut()) {
                    game.add(&reading, live.screen.load(Relaxed));
                }
                if wanted.page {
                    // Asking about every program is the costly part, so do it less often.
                    if turn < 2 || turn % 3 == 0 {
                        busy = meter.busiest();
                    }
                    turn += 1;
                    let _ = app.emit("live", Tick { reading: &reading, busy: &busy });
                }
                show(&app, &reading, wanted);
                wanted = live.pause(Duration::from_secs(1));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(fps: f32) -> Reading {
        Reading { fps: [(7, fps)].into(), ..Reading::default() }
    }

    #[test]
    fn each_game_is_summed_up_on_its_own() {
        let live = Live::default();
        for _ in 0..2 {
            live.change(|w| w.overlay = true);
            for i in 0..310 {
                live.game.lock().unwrap().as_mut().unwrap().add(&at(30.0 + (i % 31) as f32), 7);
            }
            live.change(|w| w.overlay = false);
        }
        let game = live.game.lock().unwrap();
        let g = game.as_ref().unwrap();
        assert_eq!((g.fps.low, g.fps.high, g.seconds, g.playing, g.gpu.count), (30.0, 60.0, 310, false, 0));
        assert!((g.fps.average - 45.0).abs() < 0.1);
    }
}

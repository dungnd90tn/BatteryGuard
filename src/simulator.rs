//! Deterministic virtual battery. No operating system or device access.
use std::collections::VecDeque;
pub struct Sim {
    pub soc: f64,
    pub low: u8,
    pub high: u8,
    pub ac: bool,
    pub paused: bool,
    charging: bool,
    pub elapsed: f64,
    pub history: VecDeque<(f64, f64)>,
    pub discharged: f64,
    pub load: f64,
    pub capacity: f64,
}
impl Default for Sim {
    fn default() -> Self {
        Self {
            soc: 62.,
            low: 50,
            high: 80,
            ac: true,
            paused: false,
            charging: true,
            elapsed: 0.,
            history: VecDeque::from([(0., 62.)]),
            discharged: 0.,
            load: 18.,
            capacity: 60.,
        }
    }
}
impl Sim {
    pub fn sync(&mut self) {
        if !self.ac || self.paused || self.soc >= self.high as f64 {
            self.charging = false
        } else if self.soc <= self.low as f64 {
            self.charging = true
        }
    }
    pub fn pause(&mut self) {
        self.paused = !self.paused;
        self.charging = !self.paused && self.ac;
        self.sync()
    }
    pub fn power(&self) -> f64 {
        if self.charging {
            36.
        } else if !self.ac && self.soc > 0. {
            -self.load
        } else {
            0.
        }
    }
    pub fn state(&self) -> &'static str {
        if !self.ac {
            if self.soc <= 0. {
                "Cạn pin"
            } else {
                "Đang xả"
            }
        } else if self.paused {
            "Đã tạm dừng"
        } else if self.charging {
            "Đang sạc"
        } else if self.soc >= self.high as f64 {
            "Đạt giới hạn"
        } else {
            "Chờ ngưỡng sạc"
        }
    }
    pub fn advance(&mut self, seconds: f64) {
        self.sync();
        let old = self.soc;
        let change = self.power() * seconds / 36. / self.capacity;
        self.soc = if change > 0. {
            (old + change).min(self.high as f64)
        } else {
            (old + change).max(0.)
        };
        self.discharged += (old - self.soc).max(0.) * self.capacity / 100.;
        self.elapsed += seconds;
        self.sync();
        if self.elapsed - self.history.back().unwrap().0 >= 1. {
            self.history.push_back((self.elapsed, self.soc));
            while self.history.len() > 1801 || self.history[1].0 < self.elapsed - 1800. {
                self.history.pop_front();
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits() {
        let mut s = Sim::default();
        s.advance(3600.);
        assert_eq!(s.soc, 80.);
        assert_eq!(s.power(), 0.);
        s.high = 70;
        s.advance(60.);
        assert_eq!(s.soc, 80.);
    }
    #[test]
    fn hysteresis() {
        let mut s = Sim::default();
        s.ac = false;
        s.advance(60.);
        s.ac = true;
        s.advance(60.);
        assert_eq!(s.power(), 0.);
        s.ac = false;
        s.advance(1800.);
        s.ac = true;
        s.advance(1.);
        assert!(s.power() > 0.);
    }
    #[test]
    fn pause_resume() {
        let mut s = Sim::default();
        s.pause();
        s.advance(600.);
        assert_eq!(s.soc, 62.);
        s.pause();
        s.advance(60.);
        assert_eq!(s.soc, 63.);
    }
    #[test]
    fn empty() {
        let mut s = Sim::default();
        s.ac = false;
        s.advance(36000.);
        assert_eq!(s.soc, 0.);
        assert!((s.discharged - 37.2).abs() < 1e-6);
        s.advance(100.);
        assert_eq!(s.power(), 0.);
    }
}

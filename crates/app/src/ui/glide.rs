use std::time::{Duration, Instant};

const LONG: Duration = Duration::from_millis(170);

pub struct Glide {
    from: f32,
    to: f32,
    since: Option<Instant>,
}

impl Glide {
    pub fn at(place: f32) -> Self {
        Self { from: place, to: place, since: None }
    }

    pub fn between(from: f32, to: f32) -> Self {
        Self { from, to, since: Some(Instant::now()) }
    }

    pub fn go(&mut self, to: f32) {
        *self = Self::between(self.now(), to);
    }

    pub fn now(&self) -> f32 {
        self.after(self.since.map_or(LONG, |since| since.elapsed()))
    }

    pub fn is_moving(&self) -> bool {
        self.since.is_some_and(|since| since.elapsed() < LONG)
    }

    fn after(&self, time: Duration) -> f32 {
        let part = (time.as_secs_f32() / LONG.as_secs_f32()).min(1.);
        self.from + (self.to - self.from) * (1. - (1. - part).powi(3))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_fast_and_ends_exactly() {
        let glide = Glide::between(10., 20.);
        assert_eq!(glide.after(Duration::ZERO), 10.);
        assert!(glide.after(LONG / 2) > 18.);
        assert_eq!(glide.after(LONG * 3), 20.);
        assert_eq!(Glide::at(4.).now(), 4.);
    }
}

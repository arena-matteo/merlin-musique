//! One monotonic clock for the whole core (ms since the first call). MIDI events,
//! phrase starts and UI clock pings use it, so taps from any source can be placed
//! on the same timeline as the audio.

use std::sync::OnceLock;
use std::time::Instant;

fn origin() -> Instant {
    static T0: OnceLock<Instant> = OnceLock::new();
    *T0.get_or_init(Instant::now)
}

/// Milliseconds on the core clock.
pub fn mono_ms() -> f64 {
    origin().elapsed().as_secs_f64() * 1000.0
}

#[cfg(test)]
mod tests {
    #[test]
    fn clock_is_monotonic() {
        let a = super::mono_ms();
        std::thread::sleep(std::time::Duration::from_millis(2));
        let b = super::mono_ms();
        assert!(b > a && b - a < 1000.0);
    }
}

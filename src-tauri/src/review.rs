//! Spaced repetition with FSRS (D-05): own implementation of the FSRS-5 model
//! from the Open Spaced Repetition formulas [S63], default parameters, desired
//! retention 0.9. No crate: the scheduler is a handful of formulas, and this
//! keeps the bundle free of extra licences (fsrs-rs also pulls a training stack).
//!
//! Model: retrievability R(t, S) = (1 + F·t/S)^D with D = −0.5 and F = 19/81, so
//! R = 0.9 exactly when t = S. A review updates difficulty D (1…10) and stability
//! S (days); the next interval is the time until R falls to the desired retention.

use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};

/// FSRS-5 default weights w0…w18.
pub const DEFAULT_W: [f64; 19] = [
    0.40255, 1.18385, 3.173, 15.69105, 7.1949, 0.5345, 1.4604, 0.0046, 1.54575, 0.1192, 1.01925,
    1.9395, 0.11, 0.29605, 2.2698, 0.2315, 2.9898, 0.51655, 0.6621,
];
pub const DESIRED_RETENTION: f64 = 0.9;
const DECAY: f64 = -0.5;
const FACTOR: f64 = 19.0 / 81.0;
const MAX_INTERVAL_DAYS: f64 = 365.0;
/// Learning / relearning steps inside a session.
const AGAIN_STEP: Duration = Duration::minutes(5);
const HARD_STEP: Duration = Duration::minutes(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Rating {
    Again = 1,
    Hard = 2,
    Good = 3,
    Easy = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum CardState {
    #[default]
    New,
    Learning,
    Review,
    Relearning,
}

/// One review item (SPEC §7 `review.json` items).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub stability: f64,
    pub difficulty: f64,
    /// RFC 3339
    pub due: String,
    pub last_review: Option<String>,
    pub reps: u32,
    pub lapses: u32,
    pub state: CardState,
}

impl Card {
    pub fn new(now: OffsetDateTime) -> Self {
        Self {
            stability: 0.0,
            difficulty: 0.0,
            due: fmt(now),
            last_review: None,
            reps: 0,
            lapses: 0,
            state: CardState::New,
        }
    }

    pub fn due_at(&self) -> OffsetDateTime {
        parse(&self.due).unwrap_or(OffsetDateTime::UNIX_EPOCH)
    }
}

pub fn fmt(t: OffsetDateTime) -> String {
    t.format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default()
}

pub fn parse(s: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(s, &time::format_description::well_known::Rfc3339).ok()
}

#[derive(Debug, Clone)]
pub struct Fsrs {
    pub w: [f64; 19],
    pub retention: f64,
}

impl Default for Fsrs {
    fn default() -> Self {
        Self {
            w: DEFAULT_W,
            retention: DESIRED_RETENTION,
        }
    }
}

impl Fsrs {
    pub fn from_params(params: &[f64], retention: f64) -> Self {
        let mut w = DEFAULT_W;
        if params.len() == w.len() {
            w.copy_from_slice(params);
        }
        Self {
            w,
            retention: retention.clamp(0.7, 0.97),
        }
    }

    pub fn retrievability(&self, elapsed_days: f64, stability: f64) -> f64 {
        if stability <= 0.0 {
            return 0.0;
        }
        (1.0 + FACTOR * elapsed_days.max(0.0) / stability).powf(DECAY)
    }

    /// Days until retrievability drops to the desired retention.
    pub fn interval_days(&self, stability: f64) -> f64 {
        let i = stability / FACTOR * (self.retention.powf(1.0 / DECAY) - 1.0);
        i.clamp(1.0, MAX_INTERVAL_DAYS)
    }

    fn init_stability(&self, r: Rating) -> f64 {
        self.w[r as usize - 1].max(0.1)
    }

    fn init_difficulty(&self, r: Rating) -> f64 {
        (self.w[4] - (self.w[5] * (r as i32 as f64 - 1.0)).exp() + 1.0).clamp(1.0, 10.0)
    }

    fn next_difficulty(&self, d: f64, r: Rating) -> f64 {
        let delta = -self.w[6] * (r as i32 as f64 - 3.0);
        // linear damping, then mean reversion towards D0(Easy)
        let damped = d + delta * (10.0 - d) / 9.0;
        let reverted = self.w[7] * self.init_difficulty(Rating::Easy) + (1.0 - self.w[7]) * damped;
        reverted.clamp(1.0, 10.0)
    }

    fn recall_stability(&self, d: f64, s: f64, r: f64, rating: Rating) -> f64 {
        let hard = if rating == Rating::Hard {
            self.w[15]
        } else {
            1.0
        };
        let easy = if rating == Rating::Easy {
            self.w[16]
        } else {
            1.0
        };
        s * (self.w[8].exp()
            * (11.0 - d)
            * s.powf(-self.w[9])
            * ((self.w[10] * (1.0 - r)).exp() - 1.0)
            * hard
            * easy
            + 1.0)
    }

    fn forget_stability(&self, d: f64, s: f64, r: f64) -> f64 {
        let f = self.w[11]
            * d.powf(-self.w[12])
            * ((s + 1.0).powf(self.w[13]) - 1.0)
            * (self.w[14] * (1.0 - r)).exp();
        f.min(s).max(0.1)
    }

    /// Reviews within the same day (learning steps) use the short-term formula.
    fn short_term_stability(&self, s: f64, rating: Rating) -> f64 {
        (s * (self.w[17] * (rating as i32 as f64 - 3.0 + self.w[18])).exp()).max(0.1)
    }

    /// Apply a review at `now`.
    pub fn review(&self, card: &mut Card, rating: Rating, now: OffsetDateTime) {
        let elapsed_days = card
            .last_review
            .as_deref()
            .and_then(parse)
            .map(|t| (now - t).as_seconds_f64() / 86_400.0)
            .unwrap_or(0.0);
        match card.state {
            CardState::New => {
                card.stability = self.init_stability(rating);
                card.difficulty = self.init_difficulty(rating);
            }
            _ if elapsed_days < 1.0 => {
                card.stability = self.short_term_stability(card.stability, rating);
                card.difficulty = self.next_difficulty(card.difficulty, rating);
            }
            _ => {
                let r = self.retrievability(elapsed_days, card.stability);
                card.stability = if rating == Rating::Again {
                    self.forget_stability(card.difficulty, card.stability, r)
                } else {
                    self.recall_stability(card.difficulty, card.stability, r, rating)
                };
                card.difficulty = self.next_difficulty(card.difficulty, rating);
            }
        }
        let (state, wait) = match (card.state, rating) {
            (CardState::Review, Rating::Again) => {
                card.lapses += 1;
                (CardState::Relearning, AGAIN_STEP)
            }
            (CardState::Review, _) => (CardState::Review, self.wait(card.stability)),
            (s, Rating::Again) => (
                if s == CardState::Relearning {
                    s
                } else {
                    CardState::Learning
                },
                AGAIN_STEP,
            ),
            (s, Rating::Hard) => (
                if s == CardState::Relearning {
                    s
                } else {
                    CardState::Learning
                },
                HARD_STEP,
            ),
            (_, _) => (CardState::Review, self.wait(card.stability)),
        };
        card.state = state;
        card.reps += 1;
        card.last_review = Some(fmt(now));
        card.due = fmt(now + wait);
    }

    fn wait(&self, stability: f64) -> Duration {
        Duration::seconds_f64(self.interval_days(stability).round() * 86_400.0)
    }
}

/// Answer → rating (research/05, D-05): wrong → Again; correct but slow, partial
/// or only within the "ok" timing window → Hard; correct → Good; correct, fast and
/// (for timing items) "perfect" → Easy.
pub fn rating_for(
    correct: bool,
    accuracy: f64,
    elapsed_ms: Option<f64>,
    timing: Option<&str>,
) -> Rating {
    const SLOW_MS: f64 = 8_000.0;
    const FAST_MS: f64 = 2_500.0;
    if !correct {
        return Rating::Again;
    }
    let slow = elapsed_ms.is_some_and(|e| e > SLOW_MS);
    if slow || accuracy < 1.0 || timing == Some("ok") {
        return Rating::Hard;
    }
    let fast = elapsed_ms.is_some_and(|e| e < FAST_MS);
    match timing {
        Some("perfect") => Rating::Easy,
        Some(_) => Rating::Good,
        None if fast => Rating::Easy,
        None => Rating::Good,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t0() -> OffsetDateTime {
        parse("2026-12-01T10:00:00Z").unwrap()
    }

    #[test]
    fn review_retrievability_is_retention_at_one_stability() {
        let f = Fsrs::default();
        assert!((f.retrievability(10.0, 10.0) - 0.9).abs() < 1e-12);
        assert!((f.retrievability(0.0, 3.0) - 1.0).abs() < 1e-12);
        assert!(f.retrievability(30.0, 3.0) < f.retrievability(3.0, 3.0));
        // at 0.9 retention the interval equals the stability
        assert!((f.interval_days(12.0) - 12.0).abs() < 1e-9);
        let strict = Fsrs::from_params(&[], 0.95);
        assert!(strict.interval_days(12.0) < 12.0);
    }

    #[test]
    fn review_first_ratings_set_initial_state() {
        let f = Fsrs::default();
        for (rating, s, state) in [
            (Rating::Again, DEFAULT_W[0], CardState::Learning),
            (Rating::Hard, DEFAULT_W[1], CardState::Learning),
            (Rating::Good, DEFAULT_W[2], CardState::Review),
            (Rating::Easy, DEFAULT_W[3], CardState::Review),
        ] {
            let mut c = Card::new(t0());
            f.review(&mut c, rating, t0());
            assert!((c.stability - s).abs() < 1e-9, "{rating:?}");
            assert_eq!(c.state, state);
            assert!((1.0..=10.0).contains(&c.difficulty));
            assert_eq!(c.reps, 1);
        }
        // easier first answers give lower difficulty
        let d = |r| {
            let mut c = Card::new(t0());
            f.review(&mut c, r, t0());
            c.difficulty
        };
        assert!(d(Rating::Again) > d(Rating::Good) && d(Rating::Good) > d(Rating::Easy));
        // Good on a new card: due after round(3.17) = 3 days
        let mut c = Card::new(t0());
        f.review(&mut c, Rating::Good, t0());
        assert_eq!(c.due_at() - t0(), Duration::days(3));
        // Again: back in 5 minutes
        let mut c = Card::new(t0());
        f.review(&mut c, Rating::Again, t0());
        assert_eq!(c.due_at() - t0(), Duration::minutes(5));
    }

    #[test]
    fn review_intervals_grow_on_success_and_shrink_on_lapse() {
        let f = Fsrs::default();
        let mut c = Card::new(t0());
        let mut now = t0();
        f.review(&mut c, Rating::Good, now);
        let mut last = c.stability;
        for _ in 0..4 {
            now = c.due_at();
            f.review(&mut c, Rating::Good, now);
            assert!(
                c.stability > last,
                "stability grows: {} → {}",
                last,
                c.stability
            );
            assert_eq!(c.state, CardState::Review);
            last = c.stability;
        }
        let before = c.stability;
        now = c.due_at();
        f.review(&mut c, Rating::Again, now);
        assert!(c.stability < before);
        assert_eq!((c.state, c.lapses), (CardState::Relearning, 1));
        assert_eq!(c.due_at() - now, Duration::minutes(5));
        // relearning: Good the same day sends it back to review
        let soon = now + Duration::minutes(6);
        f.review(&mut c, Rating::Good, soon);
        assert_eq!(c.state, CardState::Review);
        assert!(c.due_at() - soon >= Duration::days(1));
        // Easy beats Good beats Hard from the same review state
        let next = |r| {
            let mut x = c.clone();
            let at = x.due_at();
            f.review(&mut x, r, at);
            x.stability
        };
        assert!(next(Rating::Easy) > next(Rating::Good) && next(Rating::Good) > next(Rating::Hard));
    }

    #[test]
    fn review_rating_mapping_follows_the_pedagogy() {
        assert_eq!(rating_for(false, 0.9, Some(1000.0), None), Rating::Again);
        assert_eq!(rating_for(true, 1.0, Some(9000.0), None), Rating::Hard);
        assert_eq!(
            rating_for(true, 0.85, Some(3000.0), Some("good")),
            Rating::Hard
        );
        assert_eq!(rating_for(true, 1.0, None, Some("ok")), Rating::Hard);
        assert_eq!(rating_for(true, 1.0, Some(4000.0), None), Rating::Good);
        assert_eq!(rating_for(true, 1.0, None, None), Rating::Good);
        assert_eq!(rating_for(true, 1.0, Some(1500.0), None), Rating::Easy);
        assert_eq!(
            rating_for(true, 1.0, Some(5000.0), Some("perfect")),
            Rating::Easy
        );
        assert_eq!(
            rating_for(true, 1.0, Some(1500.0), Some("good")),
            Rating::Good
        );
    }
}

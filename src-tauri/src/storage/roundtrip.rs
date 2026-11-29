//! `cargo test storage::roundtrip`: learner data survives a restart (AC4).

use super::learner::*;
use super::{DataDir, read_json};
use crate::review::{self, CardState, Rating};
use std::fs;
use tempfile::tempdir;
use time::{Duration, OffsetDateTime};

fn data(dir: &std::path::Path) -> DataDir {
    DataDir {
        path: dir.to_path_buf(),
        portable: true,
    }
}

fn t0() -> OffsetDateTime {
    review::parse("2026-12-01T10:00:00Z").unwrap()
}

fn attempt(session: &str, key: &str, correct: bool, min: i64) -> Attempt {
    Attempt {
        ts: review::fmt(t0() + Duration::minutes(min)),
        session: session.into(),
        lesson_id: "ear-l2-u1-l1".into(),
        exercise_id: "thirds".into(),
        item_key: key.into(),
        correct,
        offsets_ms: None,
        answer: serde_json::json!({"type": "choice", "id": "m3"}),
        expected: serde_json::json!({"type": "choice", "id": "M3"}),
        rating: Some(if correct { Rating::Good } else { Rating::Again }),
    }
}

#[test]
fn learner_files_survive_a_restart() {
    let dir = tempdir().unwrap();
    let d = data(dir.path());
    let (mut l, warnings) = Learner::load(&d).unwrap();
    assert!(warnings.is_empty());
    assert_eq!(
        l,
        Learner {
            profile: l.profile.clone(),
            ..Default::default()
        }
    );
    l.profile.xp_total = 120;
    l.profile.streak.current = 3;
    l.profile.daily.insert("2026-12-01".into(), 40);
    l.progress.content_version = "0.2.0".into();
    l.progress.record_lesson("rhythm-l1-u1-l1", 0.8, true, t0());
    l.progress
        .record_lesson("rhythm-l1-u1-l1", 0.6, false, t0());
    l.progress
        .units
        .insert("rhythm-l1-u1".into(), UnitState::Done);
    l.review.record("interval:m3", Rating::Good, t0());
    l.review.record("cell:e-off", Rating::Again, t0());
    l.save_all(&d).unwrap();
    append_attempt(&d, &attempt("s1", "interval:m3", true, 0)).unwrap();
    append_attempt(&d, &attempt("s1", "cell:e-off", false, 1)).unwrap();

    // "restart"
    let (back, warnings) = Learner::load(&d).unwrap();
    assert!(warnings.is_empty());
    assert_eq!(back, l);
    let p = &back.progress.lessons["rhythm-l1-u1-l1"];
    assert_eq!(
        (p.attempts, p.best_accuracy, p.passed),
        (2, 0.8, true),
        "best result kept"
    );
    assert_eq!(back.review.items["interval:m3"].state, CardState::Review);
    assert_eq!(read_attempts(&d).unwrap().len(), 2);
    // files carry their schema
    let raw: serde_json::Value = read_json(&d.file(REVIEW_FILE)).unwrap().unwrap();
    assert_eq!(
        (raw["schema"].as_u64(), raw["scheduler"].as_str()),
        (Some(2), Some("fsrs"))
    );
}

#[test]
fn corrupt_or_newer_files_are_kept_aside_not_lost() {
    let dir = tempdir().unwrap();
    let d = data(dir.path());
    fs::write(d.file(PROGRESS_FILE), b"{ not json").unwrap();
    fs::write(d.file(PROFILE_FILE), br#"{"schema": 9, "xpTotal": 5}"#).unwrap();
    let (l, warnings) = Learner::load(&d).unwrap();
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert_eq!(l.progress, Progress::default());
    assert!(d.file("progress.json.corrupt").is_file());
    assert!(d.file("profile.json.newer").is_file());
    assert!(!d.file(PROGRESS_FILE).exists());
}

#[test]
fn review_schema_1_migrates_to_fsrs_cards() {
    let dir = tempdir().unwrap();
    let d = data(dir.path());
    fs::write(
        d.file(REVIEW_FILE),
        br#"{"schema": 1, "scheduler": "leitner", "boxes": 5, "items": {"interval:m3": {"box": 3}, "feel:shuffle": {"box": 1}}}"#,
    )
    .unwrap();
    let (l, warnings) = Learner::load(&d).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(l.review.schema, 2);
    assert_eq!(l.review.scheduler, "fsrs");
    assert_eq!(l.review.items.len(), 2);
    assert!(l.review.items.values().all(|c| c.state == CardState::New));
    // files without schema get schema 1
    fs::write(
        d.file(PROGRESS_FILE),
        br#"{"lessons": {"x": {"bestAccuracy": 1.0, "passed": true, "attempts": 1}}}"#,
    )
    .unwrap();
    let (l, _) = Learner::load(&d).unwrap();
    assert_eq!(l.progress.schema, 1);
    assert!(l.progress.lessons["x"].passed);
}

#[test]
fn torn_attempt_line_is_skipped() {
    let dir = tempdir().unwrap();
    let d = data(dir.path());
    append_attempt(&d, &attempt("s1", "interval:m3", true, 0)).unwrap();
    let mut f = fs::OpenOptions::new()
        .append(true)
        .open(d.file(ATTEMPTS_FILE))
        .unwrap();
    std::io::Write::write_all(&mut f, br#"{"ts":"2026-12-01T10:0"#).unwrap();
    assert_eq!(read_attempts(&d).unwrap().len(), 1);
}

#[test]
fn review_queue_takes_due_and_struggling_items() {
    let mut r = ReviewFile::default();
    r.record("interval:m3", Rating::Good, t0()); // due in 3 days
    r.record("interval:P5", Rating::Easy, t0()); // due in ~16 days
    r.record("cell:e-off", Rating::Good, t0());
    // attempts.jsonl is chronological: s0 is the oldest session
    let attempts = vec![
        attempt("s0", "meter:7-8-223", false, -600),
        attempt("s0", "meter:7-8-223", false, -599),
        attempt("s1", "chord:m7", false, 0),
        attempt("s2", "chord:m7", false, 60),
        attempt("s3", "feel:shuffle", false, 120),
    ];
    // today: nothing due yet; chord:m7 has 2 errors in the last 3 sessions (s1–s3),
    // meter:7-8-223's errors are in s0, the 4th most recent session
    assert_eq!(
        review_queue(&r, &attempts, t0() + Duration::hours(2), 10),
        ["chord:m7"]
    );
    // in 4 days both 3-day items are due, least retrievable first, then struggling items
    let q = review_queue(&r, &attempts, t0() + Duration::days(4), 10);
    assert_eq!(q, ["cell:e-off", "interval:m3", "chord:m7"]);
    assert!(
        review_queue(&r, &attempts, t0() + Duration::days(40), 1).len() == 1,
        "limit"
    );
}

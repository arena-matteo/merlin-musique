//! `metronome.*` generators: click on 2 & 4, muted bars, tempo trainer,
//! subdivision switch and tempo estimate (4/4, quarter pulse).

use super::{Answer, Ctx, GenError, Generated, Material, Question};

const BEATS: u32 = 4;

fn taps(target: &str, onsets_ms: Vec<f64>, beat_ms: f64) -> (Question, Answer) {
    (
        Question::Taps {
            target: target.into(),
            expected: onsets_ms.len(),
        },
        Answer::taps(onsets_ms, beat_ms),
    )
}

pub fn click_2_4(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let bpm = ctx.bpm("bpmMin", "bpmMax", (72, 84));
    let beat_ms = 60_000.0 / bpm;
    let bars = ctx.params.int_or("bars", 8) as u32;
    // bars 1–2 are a count-in with a click on every beat
    let count_in = 2u32.min(bars.saturating_sub(1));
    let scored = bars - count_in;
    let target = ctx.params.str_or("tapTarget", "quarters");
    let beats: &[u32] = if target == "backbeat" {
        &[1, 3]
    } else {
        &[0, 1, 2, 3]
    };
    let onsets: Vec<f64> = (0..scored)
        .flat_map(|b| {
            beats
                .iter()
                .map(move |x| ((b * BEATS + x) as f64) * beat_ms)
        })
        .collect();
    let mut m = Material {
        bpm: Some(bpm),
        meter: Some("4-4".into()),
        groove: Some("click-24".into()),
        bars: Some(scored),
        count_in_bars: Some(count_in),
        ..Default::default()
    };
    m.set("sound", ctx.params.str_or("sound", "click"));
    let (question, answer) = taps(&target, onsets, beat_ms);
    Ok(Generated {
        skill: Some(format!("click-2-4:{target}")),
        question: Some(question),
        answer,
        material: m,
    })
}

/// Which bars are muted: periodic (play X / mute Y) or random with a cap on
/// consecutive muted bars; bar 1 always plays.
pub fn mute_schedule(ctx: &mut Ctx, bars: u32) -> Vec<bool> {
    let mode = ctx.params.str_or("mode", "periodic");
    let play = ctx.params.int_or("playBars", 3).max(1) as u32;
    let mute = ctx.params.int_or("muteBars", 1).max(1) as u32;
    let p = ctx.params.num_or("probability", 0.3);
    let max_run = ctx.params.int_or("maxConsecutive", 1).max(1) as u32;
    let mut out = Vec::with_capacity(bars as usize);
    let mut run = 0;
    for b in 0..bars {
        let muted = if b == 0 {
            false
        } else if mode == "random" {
            run < max_run && ctx.rng.chance(p)
        } else {
            b % (play + mute) >= play
        };
        run = if muted { run + 1 } else { 0 };
        out.push(muted);
    }
    out
}

pub fn muted_bars(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let bars = ctx.params.int_or("bars", 12) as u32;
    let bpm = ctx.params.int_or("bpm", 90) as f64;
    let beat_ms = 60_000.0 / bpm;
    let schedule = mute_schedule(ctx, bars);
    let onsets: Vec<f64> = (0..bars * BEATS).map(|b| b as f64 * beat_ms).collect();
    let mut m = Material {
        bpm: Some(bpm),
        meter: Some("4-4".into()),
        groove: ctx.params.opt_str("sound"),
        bars: Some(bars),
        count_in_bars: Some(1),
        ..Default::default()
    };
    let muted: Vec<usize> = schedule
        .iter()
        .enumerate()
        .filter(|(_, m)| **m)
        .map(|(i, _)| i)
        .collect();
    m.set("mutedBars", muted);
    let muted_ms: Vec<(f64, f64)> = schedule
        .iter()
        .enumerate()
        .filter(|(_, m)| **m)
        .map(|(b, _)| {
            let b = b as u32;
            (
                (b * BEATS) as f64 * beat_ms,
                ((b + 1) * BEATS) as f64 * beat_ms,
            )
        })
        .collect();
    let (question, _) = taps("quarters", onsets.clone(), beat_ms);
    let answer = Answer::Taps {
        onsets_ms: onsets,
        beat_ms,
        feel_shift: Vec::new(),
        muted_ms,
    };
    Ok(Generated {
        skill: Some(format!(
            "muted-bars:{}",
            ctx.params.str_or("mode", "periodic")
        )),
        question: Some(question),
        answer,
        material: m,
    })
}

pub fn trainer(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let start = ctx.params.int_or("startBpm", 80);
    let end = ctx.params.int_or("endBpm", 100).max(start);
    let step = ctx.params.int_or("stepBpm", 5).max(1);
    let every = ctx.params.int_or("everyBars", 4).max(1) as u32;
    let mut stages = Vec::new();
    let mut bpm = start;
    while bpm <= end {
        stages.push(bpm);
        bpm += step;
    }
    let mut onsets = Vec::new();
    let mut t = 0.0;
    for &s in &stages {
        let beat = 60_000.0 / s as f64;
        for _ in 0..every * BEATS {
            onsets.push(t);
            t += beat;
        }
    }
    let mut m = Material {
        bpm: Some(start as f64),
        meter: Some("4-4".into()),
        groove: ctx.params.opt_str("sound"),
        bars: Some(every * stages.len() as u32),
        count_in_bars: Some(1),
        ..Default::default()
    };
    m.set("stages", stages.clone());
    m.set("everyBars", every);
    // the strictest (fastest) stage sizes the windows
    let beat_ms = 60_000.0 / end as f64;
    let (question, answer) = taps("quarters", onsets, beat_ms);
    Ok(Generated {
        skill: Some(format!("trainer:{start}-{end}")),
        question: Some(question),
        answer,
        material: m,
    })
}

fn per_beat(sub: &str) -> u32 {
    match sub {
        "eighth" => 2,
        "triplet" => 3,
        "sixteenth" => 4,
        _ => 1,
    }
}

pub fn subdivision_switch(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let mut subs = ctx.params.strs("subdivisions");
    if subs.is_empty() {
        subs = vec!["quarter".into(), "eighth".into()];
    }
    ctx.rng.shuffle(&mut subs);
    let each = ctx.params.int_or("barsEach", 2).max(1) as u32;
    let bpm = ctx.params.int_or("bpm", 72) as f64;
    let beat_ms = 60_000.0 / bpm;
    let mut onsets = Vec::new();
    let mut beat = 0u32;
    for s in &subs {
        let n = per_beat(s);
        for _ in 0..each * BEATS {
            for k in 0..n {
                onsets.push((beat as f64 + k as f64 / n as f64) * beat_ms);
            }
            beat += 1;
        }
    }
    let mut m = Material {
        bpm: Some(bpm),
        meter: Some("4-4".into()),
        groove: Some("click-quarters".into()),
        bars: Some(each * subs.len() as u32),
        count_in_bars: Some(1),
        ..Default::default()
    };
    m.set("sequence", subs.clone());
    m.set("barsEach", each);
    // SPEC §6.3 windows are already a share of the beat's 16th
    let (question, answer) = taps("subdivision", onsets, beat_ms);
    Ok(Generated {
        skill: Some(format!("subdivision:{}", subs.join("-"))),
        question: Some(question),
        answer,
        material: m,
    })
}

pub fn tempo_estimate(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let grooves = ctx.params.strs("grooves");
    let groove = ctx
        .rng
        .pick(&grooves)
        .cloned()
        .ok_or_else(|| GenError("no grooves".into()))?;
    let lo = ctx.params.int_or("bpmMin", 70);
    let hi = ctx.params.int_or("bpmMax", 130);
    let bpm = ctx.rng.range(lo, hi) as f64;
    let tolerance = ctx.params.int_or("toleranceBpm", 8) as f64;
    let m = Material {
        bpm: Some(bpm),
        meter: Some("4-4".into()),
        groove: Some(groove),
        bars: Some(2),
        ..Default::default()
    };
    Ok(Generated {
        skill: Some(format!("tempo-estimate:{}", tolerance as i64)),
        question: Some(Question::Number {
            min: (lo - 20).max(30) as f64,
            max: (hi + 20).min(300) as f64,
            unit: "BPM".into(),
        }),
        answer: Answer::Number {
            value: bpm,
            tolerance,
        },
        material: m,
    })
}

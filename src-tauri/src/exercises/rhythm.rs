//! `rhythm.*` and `groove.loop` generators. A "beat" is the meter's pulse (a
//! quarter, or an eighth in x/8 meters); BPM counts that pulse. Tap answer keys
//! are in ms from the first scored downbeat. S6 adds feel offsets from settings,
//! calibrated latency per tap source and the C-01…C-06 groove checks.

use super::content::{MeterDef, PatternDef};
use super::pitch::loc;
use super::{Answer, Ctx, GenError, Generated, Material, Opt, Question, gen_err};
use serde_json::json;
use std::collections::BTreeMap;

/// Pulses of each bar: changing meters ("4-4+3-4") alternate their groups.
pub fn bar_pulses(m: &MeterDef, bars: u32) -> Vec<u32> {
    (0..bars as usize)
        .map(|b| {
            if m.kind == "changing" {
                m.grouping[b % m.grouping.len()]
            } else {
                m.pulses()
            }
        })
        .collect()
}

pub fn meter<'a>(ctx: &'a Ctx, id: &str) -> Result<&'a MeterDef, GenError> {
    ctx.data()
        .meters
        .get(id)
        .ok_or_else(|| GenError(format!("unknown meter {id}")))
}

pub fn pattern<'a>(ctx: &'a Ctx, id: &str) -> Result<&'a PatternDef, GenError> {
    ctx.data()
        .patterns
        .get(id)
        .ok_or_else(|| GenError(format!("unknown groove pattern {id}")))
}

/// Swing ratio of the offbeat: param `swing` (50–75 %) if set, else a default per feel.
pub fn swing_ratio(feel: &str, swing_pct: f64) -> f64 {
    if swing_pct > 50.0 {
        return swing_pct / 100.0;
    }
    match feel {
        "swing8" | "swing" => 0.62,
        "swing16" => 0.58,
        _ => 0.5,
    }
}

/// Position (in beats) of an attack at `slot` of a cell with `len` slots, with swing.
pub fn slot_time(slot: usize, len: usize, feel: &str, ratio: f64) -> f64 {
    match (len, feel) {
        (4, "swing8") => [0.0, ratio / 2.0, ratio, ratio + (1.0 - ratio) / 2.0][slot],
        (4, "swing16") => [0.0, ratio / 2.0, 0.5, 0.5 + ratio / 2.0][slot],
        (2, "swing8") => [0.0, ratio][slot],
        _ => slot as f64 / len as f64,
    }
}

/// A rhythm built from cells: one cell per pulse, with attacks in beats.
#[derive(Debug, Clone, Default)]
pub struct CellRhythm {
    pub cells: Vec<String>,
    /// Attack times in beats (pulses) from the downbeat of bar 1.
    pub onsets: Vec<f64>,
    /// 16th-grid (or cell-grid) attack slots, for dictation.
    pub slots: Vec<u32>,
    pub slots_per_beat: u32,
    pub tied: Vec<usize>,
    pub beats: u32,
}

/// Cells generator rules (rhythm.json `cells`).
pub fn build_cells(
    ctx: &mut Ctx,
    pool: &[String],
    focus: &[String],
    pulses: &[u32],
    tie_anticipations: bool,
    feel: &str,
    ratio: f64,
) -> Result<CellRhythm, GenError> {
    if pool.is_empty() {
        return gen_err("empty cell pool");
    }
    let defs: Vec<_> = pool
        .iter()
        .map(|id| {
            ctx.data()
                .cells
                .get(id)
                .cloned()
                .map(|d| (id.clone(), d))
                .ok_or_else(|| GenError(format!("unknown cell {id}")))
        })
        .collect::<Result<_, _>>()?;
    let offbeat_only = defs.iter().all(|(_, d)| !d.slots.starts_with('x'));
    let weights: Vec<f64> = defs
        .iter()
        .map(|(id, _)| if focus.contains(id) { 2.0 } else { 1.0 })
        .collect();
    let mut cells: Vec<usize> = Vec::new();
    let mut bar_starts = Vec::new();
    for &n in pulses {
        bar_starts.push(cells.len());
        for _ in 0..n {
            let mut pick = ctx.rng.weighted(&weights);
            // no more than 2 identical cells in a row
            let len = cells.len();
            if len >= 2 && cells[len - 1] == pick && cells[len - 2] == pick && defs.len() > 1 {
                pick = (pick + 1 + ctx.rng.below(defs.len() - 1)) % defs.len();
            }
            cells.push(pick);
        }
    }
    // bar 1 starts with an attack on beat 1 unless the pool is offbeat-only
    if !offbeat_only && !defs[cells[0]].1.slots.starts_with('x') {
        let starters: Vec<usize> = (0..defs.len())
            .filter(|i| defs[*i].1.slots.starts_with('x'))
            .collect();
        cells[0] = *ctx.rng.pick(&starters).unwrap_or(&0);
    }
    // at least one focus cell per bar
    let focus_idx: Vec<usize> = (0..defs.len())
        .filter(|i| focus.contains(&defs[*i].0))
        .collect();
    if !focus_idx.is_empty() {
        for (b, &start) in bar_starts.iter().enumerate() {
            let n = pulses[b] as usize;
            if !(start..start + n).any(|i| focus_idx.contains(&cells[i])) {
                // keep beat 1 of bar 1 as it is
                let lo = if b == 0 && n > 1 { start + 1 } else { start };
                let at = lo + ctx.rng.below(start + n - lo);
                cells[at] = *ctx.rng.pick(&focus_idx).unwrap_or(&focus_idx[0]);
            }
        }
    }
    // repair pass: the fixes above may create three identical cells in a row
    if defs.len() > 1 {
        let bar_of = |i: usize| bar_starts.iter().rposition(|s| *s <= i).unwrap_or(0);
        for _ in 0..4 {
            let mut changed = false;
            for i in 2..cells.len() {
                if cells[i] != cells[i - 1] || cells[i] != cells[i - 2] {
                    continue;
                }
                // change the middle cell unless it is beat 1 of bar 1; keep a focus cell per bar
                let at = if i - 1 == 0 { i } else { i - 1 };
                let b = bar_of(at);
                let end = bar_starts.get(b + 1).copied().unwrap_or(cells.len());
                let focus_left = (bar_starts[b]..end)
                    .filter(|j| *j != at && focus_idx.contains(&cells[*j]))
                    .count();
                let need_focus = !focus_idx.is_empty() && focus_left == 0;
                let alts: Vec<usize> = (0..defs.len())
                    .filter(|c| *c != cells[at])
                    .filter(|c| !need_focus || focus_idx.contains(c))
                    .filter(|c| at != 0 || offbeat_only || defs[*c].1.slots.starts_with('x'))
                    .collect();
                if let Some(&c) = ctx.rng.pick(&alts) {
                    cells[at] = c;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
    }
    let mut out = CellRhythm {
        beats: pulses.iter().sum(),
        ..Default::default()
    };
    let spb = defs[cells[0]].1.slots.len() as u32;
    out.slots_per_beat = spb;
    let mut tie_next = false;
    for (beat, &ci) in cells.iter().enumerate() {
        let (id, d) = &defs[ci];
        out.cells.push(id.clone());
        let chars: Vec<char> = d.slots.chars().collect();
        let len = chars.len();
        for (slot, c) in chars.iter().enumerate() {
            if *c != 'x' && *c != '>' {
                continue;
            }
            if slot == 0 && tie_next {
                out.tied.push(beat);
                continue;
            }
            out.onsets
                .push(beat as f64 + slot_time(slot, len, feel, ratio));
            out.slots
                .push(beat as u32 * spb + (slot as u32 * spb / len as u32));
        }
        // anticipation ('...x' / '..>x' ending on "a"): tie into the next downbeat
        tie_next = tie_anticipations && len == 4 && chars[3] == 'x';
    }
    Ok(out)
}

fn feel_of(ctx: &Ctx) -> (String, f64) {
    let feel = ctx.params.str_or("feel", "straight");
    let ratio = swing_ratio(&feel, ctx.params.num_or("swing", 50.0));
    (feel, ratio)
}

fn rhythm_item(ctx: &mut Ctx, show_notation: bool) -> Result<Generated, GenError> {
    let pool = ctx.params.strs("pool");
    let focus = ctx.params.strs("focus");
    let bars = ctx.params.int_or("bars", 1) as u32;
    let meter_id = ctx.params.str_or("meter", "4-4");
    let pulses = bar_pulses(meter(ctx, &meter_id)?, bars);
    let (feel, ratio) = feel_of(ctx);
    let tie = ctx.params.bool_or("tieAnticipations", false);
    let r = build_cells(ctx, &pool, &focus, &pulses, tie, &feel, ratio)?;
    let bpm = ctx.bpm("bpmMin", "bpmMax", (80, 96));
    let beat_ms = 60_000.0 / bpm;
    let skill = r
        .cells
        .iter()
        .find(|c| focus.contains(c))
        .or_else(|| r.cells.iter().find(|c| *c != "q"))
        .or(r.cells.first())
        .map(|c| format!("cell:{c}"));
    let mut m = Material {
        bpm: Some(bpm),
        meter: Some(meter_id),
        feel: Some(feel),
        swing: (ratio > 0.5).then_some((ratio * 1000.0).round() / 10.0),
        groove: ctx.params.opt_str("backing"),
        bars: Some(bars),
        count_in_bars: Some(ctx.params.int_or("countInBars", 1) as u32),
        rhythm: r.cells.clone(),
        ..Default::default()
    };
    m.set(
        "showNotation",
        show_notation && ctx.params.bool_or("showNotation", true),
    );
    m.set("onsetsBeats", r.onsets.clone());
    m.set("tiedBeats", r.tied.clone());
    m.set("barPulses", pulses);
    m.set("poolSize", pool.len());
    Ok(Generated {
        skill,
        question: Some(Question::Taps {
            target: "rhythm".into(),
            expected: r.onsets.len(),
        }),
        answer: Answer::Taps {
            onsets_ms: r.onsets.iter().map(|b| b * beat_ms).collect(),
            beat_ms,
        },
        material: m,
    })
}

pub fn cells(ctx: &mut Ctx) -> Result<Generated, GenError> {
    rhythm_item(ctx, true)
}

pub fn listen_repeat(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let mut g = rhythm_item(ctx, false)?;
    g.material.set("plays", 1);
    Ok(g)
}

/// Lanes of a pattern after the groove.loop variation (0 exact, 1 ghosts/kick, 2 + fill).
pub fn vary_lanes(ctx: &mut Ctx, p: &PatternDef, variation: i64) -> BTreeMap<String, String> {
    let mut lanes = p.lanes.clone();
    if variation <= 0 || p.style == "click" {
        return lanes;
    }
    let n = lanes.values().next().map(|s| s.len()).unwrap_or(0);
    let hit = |lanes: &BTreeMap<String, String>, lane: &str, i: usize| {
        lanes.get(lane).and_then(|s| s.as_bytes().get(i).copied()) == Some(b'x')
    };
    let set = |lanes: &mut BTreeMap<String, String>, lane: &str, i: usize, on: bool| {
        let s = lanes
            .entry(lane.to_string())
            .or_insert_with(|| ".".repeat(n));
        let mut b = s.clone().into_bytes();
        b[i] = if on { b'x' } else { b'.' };
        *s = String::from_utf8(b).unwrap_or_default();
    };
    let per_beat = if p.grid == "triplet" {
        3
    } else if p.grid == "8th" {
        1
    } else {
        4
    };
    // up to 2 ghost changes on free, non-backbeat, non-downbeat slots (C-04 ≤ 6 ghosts)
    for _ in 0..ctx.rng.range(0, 2) {
        let free: Vec<usize> = (1..n)
            .filter(|i| i % per_beat != 0 && !hit(&lanes, "snare", *i))
            .collect();
        if let Some(&i) = ctx.rng.pick(&free) {
            let ghosts = lanes
                .get("ghost")
                .map(|s| s.matches('x').count())
                .unwrap_or(0);
            let on = !hit(&lanes, "ghost", i) && ghosts < 6;
            set(&mut lanes, "ghost", i, on);
        }
    }
    // one extra kick on a non-downbeat slot (the kick on 1 stays, C-03)
    if ctx.rng.chance(0.5) {
        let free: Vec<usize> = (1..n).filter(|i| !hit(&lanes, "snare", *i)).collect();
        if let Some(&i) = ctx.rng.pick(&free) {
            set(&mut lanes, "kick", i, true);
        }
    }
    lanes
}

pub fn groove_loop(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let pid = ctx.params.str("pattern")?;
    let p = pattern(ctx, &pid)?.clone();
    let variation = ctx.params.int_or("variation", 0);
    let lanes = vary_lanes(ctx, &p, variation);
    let feel = ctx.params.str_or("feel", "straight");
    let ratio = swing_ratio(&feel, ctx.params.num_or("swing", 50.0));
    let mut m = Material {
        bpm: Some(ctx.params.int_or("bpm", 90) as f64),
        meter: Some(p.meter.clone()),
        feel: Some(feel),
        swing: (ratio > 0.5).then_some((ratio * 1000.0).round() / 10.0),
        groove: Some(pid),
        bars: Some(2),
        ..Default::default()
    };
    m.set("lanes", json!(lanes));
    m.set("variation", variation);
    Ok(Generated {
        material: m,
        ..Default::default()
    })
}

pub fn dictation(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let part = ctx.params.str_or("part", "rhythm");
    let grooves = ctx.params.strs("grooves");
    let gid = ctx
        .rng
        .pick(&grooves)
        .cloned()
        .ok_or_else(|| GenError("no grooves".into()))?;
    let p = pattern(ctx, &gid)?.clone();
    let bars = ctx.params.int_or("bars", 1) as u32;
    let bpm = ctx.bpm("bpmMin", "bpmMax", (80, 96));
    let mut m = Material {
        bpm: Some(bpm),
        meter: Some(p.meter.clone()),
        groove: Some(gid.clone()),
        bars: Some(bars),
        ..Default::default()
    };
    m.set("part", part.as_str());
    m.set("plays", 3);
    let (slots, steps_per_beat, steps) = if part == "snare-ghosts" {
        let lanes = vary_lanes(ctx, &p, 1);
        let n = lanes.values().next().map(|s| s.len()).unwrap_or(16);
        let mut slots = Vec::new();
        for b in 0..bars as usize {
            for lane in ["snare", "ghost"] {
                if let Some(s) = lanes.get(lane) {
                    for (i, c) in s.chars().enumerate() {
                        if c == 'x' {
                            slots.push((b * n + i) as u32);
                        }
                    }
                }
            }
        }
        slots.sort_unstable();
        m.set("lanes", json!(lanes));
        let per_beat = if p.grid == "triplet" { 3 } else { 4 };
        (slots, per_beat, n * bars as usize)
    } else {
        let pool = ctx.params.strs("pool");
        let pulses = bar_pulses(meter(ctx, &p.meter)?, bars);
        let mut r = build_cells(ctx, &pool, &[], &pulses, false, "straight", 0.5)?;
        if ctx.params.bool_or("callResponse", false) && bars >= 2 {
            // bar 2 answers bar 1: same first half, new second half
            let half = (pulses[0] / 2) as usize;
            let first: Vec<String> = r.cells[..half].to_vec();
            let again = build_cells(ctx, &pool, &[], &pulses, false, "straight", 0.5)?;
            let mut cells = r.cells.clone();
            let b2 = pulses[0] as usize;
            for (i, c) in first.iter().enumerate() {
                cells[b2 + i] = c.clone();
            }
            let from = b2 + half;
            cells[from..].clone_from_slice(&again.cells[from..]);
            r = rebuild(ctx, &cells, &pulses)?;
        }
        m.rhythm = r.cells.clone();
        (
            r.slots.clone(),
            r.slots_per_beat,
            (r.beats * r.slots_per_beat) as usize,
        )
    };
    Ok(Generated {
        skill: Some(format!("dictation:{part}")),
        question: Some(Question::Slots {
            steps,
            steps_per_beat,
            bars,
        }),
        answer: Answer::Slots { slots },
        material: m,
    })
}

/// Attack slots of a fixed cell sequence.
fn rebuild(ctx: &mut Ctx, cells: &[String], pulses: &[u32]) -> Result<CellRhythm, GenError> {
    let mut out = CellRhythm {
        beats: pulses.iter().sum(),
        ..Default::default()
    };
    for (beat, id) in cells.iter().enumerate() {
        let d = ctx
            .data()
            .cells
            .get(id)
            .ok_or_else(|| GenError(format!("unknown cell {id}")))?;
        let len = d.slots.len();
        out.slots_per_beat = len as u32;
        for (slot, c) in d.slots.chars().enumerate() {
            if c == 'x' || c == '>' {
                out.onsets.push(beat as f64 + slot as f64 / len as f64);
                out.slots.push((beat * len + slot) as u32);
            }
        }
        out.cells.push(id.clone());
    }
    Ok(out)
}

/// Steps per pulse of a pattern grid.
fn steps_per_pulse(grid: &str) -> u32 {
    match grid {
        "triplet" => 3,
        "8th" => 1,
        _ => 4,
    }
}

pub fn find_the_one(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let grooves = ctx.params.strs("grooves");
    let gid = ctx
        .rng
        .pick(&grooves)
        .cloned()
        .ok_or_else(|| GenError("no grooves".into()))?;
    let p = pattern(ctx, &gid)?.clone();
    let mdef = meter(ctx, &p.meter)?.clone();
    let spp = steps_per_pulse(&p.grid);
    let steps = mdef.pulses() * spp;
    let unit = match (
        ctx.params.str_or("startOffsets", "beats").as_str(),
        p.grid.as_str(),
    ) {
        ("beats", _) => spp,
        ("eighths", "16th") => 2,
        ("eighths", _) => 1.max(spp / 2),
        _ => 1,
    };
    let choices: Vec<u32> = (1..steps).filter(|s| s % unit == 0).collect();
    let offset = *ctx
        .rng
        .pick(&choices)
        .ok_or_else(|| GenError("no start offsets".into()))?;
    let bpm = ctx.bpm("bpmMin", "bpmMax", (88, 100));
    let beat_ms = 60_000.0 / bpm;
    let bars = 4u32;
    // playback starts at `offset`: the first "one" comes after the rest of the bar
    let first = (steps - offset) as f64 / spp as f64;
    let onsets: Vec<f64> = (0..bars)
        .map(|k| (first + (k * mdef.pulses()) as f64) * beat_ms)
        .collect();
    let mut m = Material {
        bpm: Some(bpm),
        meter: Some(p.meter.clone()),
        groove: Some(gid),
        bars: Some(bars),
        count_in_bars: Some(0),
        ..Default::default()
    };
    m.set("startStep", offset);
    m.set("withBass", ctx.params.bool_or("withBass", false));
    m.set("tapsFromPlaybackStart", true);
    Ok(Generated {
        skill: Some(format!("find-the-one:{}", p.meter)),
        question: Some(Question::Taps {
            target: "one".into(),
            expected: onsets.len(),
        }),
        answer: Answer::Taps {
            onsets_ms: onsets,
            beat_ms,
        },
        material: m,
    })
}

pub fn feel_label(id: &str) -> Option<super::content::Localized> {
    Some(match id {
        "straight" => loc("Dritto", "Straight"),
        "swing" => loc("Swing", "Swing"),
        "shuffle" => loc("Shuffle", "Shuffle"),
        "laidback" => loc("Laid-back (dietro al beat)", "Laid-back (behind the beat)"),
        "ontop" => loc("Sul beat", "On top of the beat"),
        "pushed" => loc("Pushed (davanti al beat)", "Pushed (ahead of the beat)"),
        _ => return None,
    })
}

pub fn identify_feel(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let options = ctx.params.strs("options");
    let feel = ctx
        .rng
        .pick(&options)
        .cloned()
        .ok_or_else(|| GenError("no feel options".into()))?;
    let grooves = ctx.params.strs("grooves");
    // a shuffle feel needs the triplet pattern; others use a straight-grid one
    let fitting: Vec<String> = grooves
        .iter()
        .filter(|g| {
            ctx.data()
                .patterns
                .get(*g)
                .is_some_and(|p| (p.grid == "triplet") == (feel == "shuffle"))
        })
        .cloned()
        .collect();
    let gid = ctx
        .rng
        .pick(if fitting.is_empty() {
            &grooves
        } else {
            &fitting
        })
        .cloned()
        .ok_or_else(|| GenError("no grooves".into()))?;
    let ex = ctx.params.int_or("exaggeration", 2).clamp(1, 3);
    let ratio = match feel.as_str() {
        "swing" => [0.57, 0.62, 0.67][(ex - 1) as usize],
        _ => 0.5,
    };
    let offset_ms = match feel.as_str() {
        "laidback" => 10.0 * ex as f64,
        "pushed" => -8.0 * ex as f64,
        _ => 0.0,
    };
    let mut m = Material {
        bpm: Some(ctx.bpm("bpmMin", "bpmMax", (84, 96))),
        meter: Some("4-4".into()),
        feel: Some(feel.clone()),
        swing: (ratio > 0.5).then_some(ratio * 100.0),
        groove: Some(gid),
        bars: Some(2),
        ..Default::default()
    };
    m.set("offsetMs", offset_ms);
    m.set("exaggeration", ex);
    Ok(Generated {
        skill: Some(format!("feel:{feel}")),
        question: Some(Question::Choice {
            options: options
                .iter()
                .map(|o| Opt::labelled(o.clone(), feel_label(o)))
                .collect(),
        }),
        answer: Answer::Choice { id: feel },
        material: m,
    })
}

fn meter_text(m: &MeterDef, grouping: bool) -> String {
    if grouping && m.kind != "changing" && m.grouping.len() > 1 {
        let g: Vec<String> = m.grouping.iter().map(u32::to_string).collect();
        format!("{} ({})", m.signature, g.join("+"))
    } else {
        m.signature.replace('|', " + ")
    }
}

pub fn identify_meter(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let ids = ctx.params.strs("meters");
    let id = ctx
        .rng
        .pick(&ids)
        .cloned()
        .ok_or_else(|| GenError("no meters".into()))?;
    let grouping = ctx.params.bool_or("askGrouping", false);
    let groove = ctx
        .data()
        .patterns
        .iter()
        .find(|(_, p)| p.meter == id && p.style != "click")
        .map(|(k, _)| k.clone())
        .unwrap_or_else(|| "backbeat-basic".into());
    let m = Material {
        bpm: Some(ctx.bpm(
            "bpmMin",
            "bpmMax",
            if id.contains("-8") {
                (140, 160)
            } else {
                (84, 100)
            },
        )),
        meter: Some(id.clone()),
        groove: Some(groove),
        bars: Some(4),
        ..Default::default()
    };
    let mut options = Vec::new();
    for i in &ids {
        options.push(Opt::text(meter_text(meter(ctx, i)?, grouping)).with_id(i));
    }
    Ok(Generated {
        skill: Some(format!("meter:{id}")),
        question: Some(Question::Choice { options }),
        answer: Answer::Choice { id },
        material: m,
    })
}

/// Target pulses inside one bar for a tap target.
pub fn targets_in_bar(target: &str, pulses: u32, m: &MeterDef) -> Vec<f64> {
    match target {
        "backbeat" if pulses == 4 => vec![1.0, 3.0],
        "backbeat" => vec![1.0],
        "eighths" => (0..pulses * 2).map(|i| i as f64 / 2.0).collect(),
        "groups" => {
            let mut at = 0u32;
            let mut v = Vec::new();
            for g in &m.grouping {
                v.push(at as f64);
                at += g;
            }
            v
        }
        _ => (0..pulses).map(|i| i as f64).collect(),
    }
}

pub fn hold_time(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let groove = ctx.params.str_or("groove", "backbeat-basic");
    let meter_id = ctx.params.opt_str("meter").unwrap_or_else(|| {
        pattern(ctx, &groove)
            .map(|p| p.meter.clone())
            .unwrap_or_else(|_| "4-4".into())
    });
    let mdef = meter(ctx, &meter_id)?.clone();
    let target = ctx.params.str_or("tapTarget", "quarters");
    let play = ctx.params.int_or("playBars", 2) as u32;
    let mute = ctx.params.int_or("muteBars", 1) as u32;
    let cycles = ctx.params.int_or("cycles", 2) as u32;
    let bars = (play + mute) * cycles;
    let bpm = ctx.params.int_or("bpm", 90) as f64;
    let beat_ms = 60_000.0 / bpm;
    let pulses = bar_pulses(&mdef, bars);
    let mut onsets = Vec::new();
    let mut muted = Vec::new();
    let mut at = 0.0;
    for (b, &n) in pulses.iter().enumerate() {
        if (b as u32 % (play + mute)) >= play {
            muted.push(b);
        }
        let grouping_meter = MeterDef {
            grouping: if mdef.kind == "changing" {
                vec![n]
            } else {
                mdef.grouping.clone()
            },
            ..mdef.clone()
        };
        for t in targets_in_bar(&target, n, &grouping_meter) {
            onsets.push((at + t) * beat_ms);
        }
        at += n as f64;
    }
    let mut m = Material {
        bpm: Some(bpm),
        meter: Some(meter_id),
        groove: Some(groove),
        bars: Some(bars),
        count_in_bars: Some(1),
        ..Default::default()
    };
    m.set("mutedBars", muted);
    m.set("barPulses", pulses);
    m.set("tapTarget", target.as_str());
    Ok(Generated {
        skill: Some(format!("hold-time:{target}")),
        question: Some(Question::Taps {
            target,
            expected: onsets.len(),
        }),
        answer: Answer::Taps {
            onsets_ms: onsets,
            beat_ms,
        },
        material: m,
    })
}

impl Opt {
    pub fn with_id(mut self, id: &str) -> Self {
        self.id = id.to_string();
        self
    }
}

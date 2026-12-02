//! Music theory primitives: spelled pitch classes and notes, intervals, scale
//! degrees, keys, Roman numerals and chord spelling.
//!
//! Spelling is letter-based: transposing by an interval of number *n* always moves
//! the letter by *n − 1* steps, and the accidental is whatever makes the semitone
//! size right. So E + m3 = G, F + m7 = Eb, Bb + A4 = E, and a dim7 on C# is
//! C#–E–G–Bb (C-23 spelling by function, not by the nearest black key).
//! Names are English letters (`C`, `Eb`, `F#3`); the UI turns them into Do-Re-Mi.

use std::fmt;

const LETTERS: [char; 7] = ['C', 'D', 'E', 'F', 'G', 'A', 'B'];
const LETTER_PC: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
/// Semitones of the major-scale degree for numbers 1…7.
const MAJOR_STEPS: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("theory: {0}")]
pub struct TheoryError(pub String);

fn err<T>(msg: impl Into<String>) -> Result<T, TheoryError> {
    Err(TheoryError(msg.into()))
}

/// A spelled pitch class: letter index (0 = C … 6 = B) and alteration in semitones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PitchClass {
    pub letter: u8,
    pub alter: i8,
}

impl PitchClass {
    pub fn new(letter: u8, alter: i8) -> Self {
        Self {
            letter: letter % 7,
            alter,
        }
    }

    /// "C", "Eb", "F#", "Bbb", "Cx" or "C##".
    pub fn parse(s: &str) -> Result<Self, TheoryError> {
        let mut chars = s.chars();
        let l = chars
            .next()
            .ok_or_else(|| TheoryError("empty note".into()))?;
        let letter = LETTERS
            .iter()
            .position(|c| *c == l.to_ascii_uppercase())
            .ok_or_else(|| TheoryError(format!("bad letter in {s}")))? as u8;
        let mut alter = 0i8;
        for c in chars {
            match c {
                'b' => alter -= 1,
                '#' => alter += 1,
                'x' => alter += 2,
                _ => return err(format!("bad accidental in {s}")),
            }
        }
        Ok(Self { letter, alter })
    }

    /// Pitch class number 0…11.
    pub fn pc(&self) -> i32 {
        (LETTER_PC[self.letter as usize] + self.alter as i32).rem_euclid(12)
    }

    pub fn name(&self) -> String {
        let acc = match self.alter {
            a if a < 0 => "b".repeat((-a) as usize),
            a => "#".repeat(a as usize),
        };
        format!("{}{acc}", LETTERS[self.letter as usize])
    }

    pub fn letter_char(&self) -> char {
        LETTERS[self.letter as usize]
    }

    /// Transpose by an interval (number ≥ 1, size in semitones), up or down.
    pub fn transpose(&self, iv: Interval, up: bool) -> Self {
        let steps = (iv.number - 1).rem_euclid(7) as u8;
        let letter = if up {
            (self.letter + steps) % 7
        } else {
            (self.letter + 7 - steps) % 7
        };
        let target = if up {
            self.pc() + iv.semitones
        } else {
            self.pc() - iv.semitones
        };
        Self {
            letter,
            alter: nearest_alter(target, LETTER_PC[letter as usize]),
        }
    }

    /// Same pitch class, different letter (enharmonic respelling).
    pub fn enharmonic_with_letter(&self, letter: u8) -> Self {
        Self {
            letter,
            alter: nearest_alter(self.pc(), LETTER_PC[letter as usize]),
        }
    }
}

/// Alteration (−6…+6) that turns `natural` into `target` modulo 12.
fn nearest_alter(target: i32, natural: i32) -> i8 {
    let d = (target - natural).rem_euclid(12);
    (if d > 6 { d - 12 } else { d }) as i8
}

impl fmt::Display for PitchClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name())
    }
}

/// A spelled note with scientific octave (C4 = middle C = MIDI 60).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Note {
    pub pc: PitchClass,
    pub octave: i32,
}

impl Note {
    pub fn new(pc: PitchClass, octave: i32) -> Self {
        Self { pc, octave }
    }

    /// "E2", "Eb3", "F#-1".
    pub fn parse(s: &str) -> Result<Self, TheoryError> {
        let split = s
            .find(|c: char| c.is_ascii_digit() || c == '-')
            .ok_or_else(|| TheoryError(format!("no octave in {s}")))?;
        let pc = PitchClass::parse(&s[..split])?;
        let octave = s[split..]
            .parse()
            .map_err(|_| TheoryError(format!("bad octave in {s}")))?;
        Ok(Self { pc, octave })
    }

    /// Octave is that of the letter, so Cb4 = B3 in sound (MIDI 59) and B#3 = C4 (60).
    pub fn midi(&self) -> i32 {
        12 * (self.octave + 1) + LETTER_PC[self.pc.letter as usize] + self.pc.alter as i32
    }

    pub fn name(&self) -> String {
        format!("{}{}", self.pc.name(), self.octave)
    }

    /// Diatonic position (letters counted from C0), used for staff lines and leaps.
    pub fn diatonic(&self) -> i32 {
        self.octave * 7 + self.pc.letter as i32
    }

    pub fn transpose(&self, iv: Interval, up: bool) -> Self {
        let steps = iv.number - 1;
        let d = if up {
            self.diatonic() + steps
        } else {
            self.diatonic() - steps
        };
        let letter = d.rem_euclid(7) as u8;
        let octave = d.div_euclid(7);
        let target = if up {
            self.midi() + iv.semitones
        } else {
            self.midi() - iv.semitones
        };
        let natural = 12 * (octave + 1) + LETTER_PC[letter as usize];
        Self {
            pc: PitchClass {
                letter,
                alter: (target - natural) as i8,
            },
            octave,
        }
    }

    /// The note with pitch class `pc` whose MIDI number is closest to `around`
    /// (ties go down), keeping the spelling of `pc`.
    pub fn place(pc: PitchClass, around: i32) -> Self {
        let mut best = Note::new(pc, 4);
        let mut best_d = i32::MAX;
        for octave in -1..=9 {
            let n = Note::new(pc, octave);
            let d = (n.midi() - around).abs();
            if d < best_d {
                best = n;
                best_d = d;
            }
        }
        best
    }

    /// Lowest note with pitch class `pc` at or above `low`.
    pub fn at_or_above(pc: PitchClass, low: i32) -> Self {
        let mut n = Note::place(pc, low);
        while n.midi() < low {
            n.octave += 1;
        }
        n
    }

    pub fn freq(&self, a4: f32) -> f32 {
        a4 * 2f32.powf((self.midi() - 69) as f32 / 12.0)
    }
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name())
    }
}

/// Interval: number (1 = unison, 3 = third, 9 = ninth…) and size in semitones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Interval {
    pub number: i32,
    pub semitones: i32,
}

impl Interval {
    pub const fn new(number: i32, semitones: i32) -> Self {
        Self { number, semitones }
    }

    /// Short name from number and size: "m3", "P5", "A4", "d5", "M9".
    pub fn name(&self) -> String {
        let base = (self.number - 1).rem_euclid(7) as usize;
        let oct = (self.number - 1).div_euclid(7);
        let major = MAJOR_STEPS[base] + 12 * oct;
        let diff = self.semitones - major;
        let perfect = matches!(base, 0 | 3 | 4);
        let q = match (perfect, diff) {
            (true, 0) => "P".to_string(),
            (true, d) if d > 0 => "A".repeat(d as usize),
            (true, d) => "d".repeat((-d) as usize),
            (false, 0) => "M".to_string(),
            (false, -1) => "m".to_string(),
            (false, d) if d > 0 => "A".repeat(d as usize),
            (false, d) => "d".repeat((-d - 1) as usize),
        };
        format!("{q}{}", self.number)
    }

    /// Parse "m3", "P5", "A4", "d7", "M13".
    pub fn parse(s: &str) -> Result<Self, TheoryError> {
        let split = s
            .find(|c: char| c.is_ascii_digit())
            .ok_or_else(|| TheoryError(format!("bad interval {s}")))?;
        let (q, n) = s.split_at(split);
        let number: i32 = n
            .parse()
            .map_err(|_| TheoryError(format!("bad interval {s}")))?;
        if number < 1 || q.is_empty() {
            return err(format!("bad interval {s}"));
        }
        let base = ((number - 1) % 7) as usize;
        let major = MAJOR_STEPS[base] + 12 * ((number - 1) / 7);
        let perfect = matches!(base, 0 | 3 | 4);
        let count = q.len() as i32;
        let semitones = match (q.chars().next().unwrap_or('?'), perfect) {
            ('P', true) if q == "P" => major,
            ('M', false) if q == "M" => major,
            ('m', false) if q == "m" => major - 1,
            ('A', _) if q.chars().all(|c| c == 'A') => major + count,
            ('d', true) if q.chars().all(|c| c == 'd') => major - count,
            ('d', false) if q.chars().all(|c| c == 'd') => major - 1 - count,
            _ => return err(format!("bad interval {s}")),
        };
        Ok(Self { number, semitones })
    }
}

/// Scale degree relative to a tonic: "1", "b3", "#4", "b7", "9", "b13".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Degree {
    pub number: i32,
    pub alter: i32,
}

impl Degree {
    pub fn parse(s: &str) -> Result<Self, TheoryError> {
        let digits = s.trim_start_matches(['b', '#']);
        let prefix = &s[..s.len() - digits.len()];
        let number: i32 = digits
            .parse()
            .map_err(|_| TheoryError(format!("bad degree {s}")))?;
        if !(1..=15).contains(&number) {
            return err(format!("bad degree {s}"));
        }
        let alter = prefix.chars().map(|c| if c == '#' { 1 } else { -1 }).sum();
        Ok(Self { number, alter })
    }

    /// Interval above the tonic, measured against the major scale.
    pub fn interval(&self) -> Interval {
        let base = ((self.number - 1) % 7) as usize;
        let oct = (self.number - 1) / 7;
        Interval::new(self.number, MAJOR_STEPS[base] + 12 * oct + self.alter)
    }

    pub fn name(&self) -> String {
        let acc = if self.alter < 0 {
            "b".repeat((-self.alter) as usize)
        } else {
            "#".repeat(self.alter as usize)
        };
        format!("{acc}{}", self.number)
    }

    /// Spelled pitch class of this degree in a key.
    pub fn in_key(&self, tonic: PitchClass) -> PitchClass {
        tonic.transpose(self.interval(), true)
    }

    /// Degree (within one octave) of `pc` in the key of `tonic`, from its letter distance.
    pub fn of(pc: PitchClass, tonic: PitchClass) -> Self {
        let number = ((pc.letter as i32 - tonic.letter as i32).rem_euclid(7)) + 1;
        let major = MAJOR_STEPS[(number - 1) as usize];
        let size = (pc.pc() - tonic.pc()).rem_euclid(12);
        let mut alter = size - major;
        if alter > 6 {
            alter -= 12;
        }
        if alter < -6 {
            alter += 12;
        }
        Self { number, alter }
    }
}

/// How a chord built on a numeral sounds (its quality id in harmony.json).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Numeral {
    /// Accidental before the numeral (bVII → −1).
    pub alter: i32,
    /// Degree 1…7.
    pub degree: i32,
    pub upper: bool,
    pub suffix: String,
    /// Secondary target ("V7/ii" → the ii numeral).
    pub of: Option<Box<Numeral>>,
}

const ROMAN: [(&str, i32); 7] = [
    ("VII", 7),
    ("VI", 6),
    ("IV", 4),
    ("V", 5),
    ("III", 3),
    ("II", 2),
    ("I", 1),
];

impl Numeral {
    pub fn parse(s: &str) -> Result<Self, TheoryError> {
        if let Some((main, target)) = s.split_once('/') {
            let mut n = Self::parse(main)?;
            n.of = Some(Box::new(Self::parse(target)?));
            return Ok(n);
        }
        let body = s.trim_start_matches(['b', '#']);
        let prefix = &s[..s.len() - body.len()];
        let alter = prefix.chars().map(|c| if c == '#' { 1 } else { -1 }).sum();
        for (r, degree) in ROMAN {
            for upper in [true, false] {
                let pat = if upper {
                    r.to_string()
                } else {
                    r.to_lowercase()
                };
                if let Some(rest) = body.strip_prefix(&pat) {
                    // "IV" must not be read as "I" + "V…": the table is longest-first
                    return Ok(Self {
                        alter,
                        degree,
                        upper,
                        suffix: rest.to_string(),
                        of: None,
                    });
                }
            }
        }
        err(format!("bad numeral {s}"))
    }

    /// Quality id (harmony.json `qualities`) implied by case and suffix.
    pub fn quality(&self) -> Result<&'static str, TheoryError> {
        Ok(match (self.suffix.as_str(), self.upper) {
            ("", true) => "maj",
            ("", false) => "min",
            ("7", true) => "dom7",
            ("7", false) => "m7",
            ("maj7", _) => "maj7",
            ("maj9", _) => "maj9",
            ("9", true) => "dom9",
            ("9", false) => "m9",
            ("11", true) => "dom11",
            ("11", false) => "m11",
            ("13", _) => "dom13",
            ("6", true) => "6",
            ("6", false) => "m6",
            ("7#9", _) => "7s9",
            ("7b9", _) => "7b9",
            ("7sus4", _) => "7sus4",
            ("9sus4", _) => "9sus4",
            ("sus2", _) => "sus2",
            ("sus4", _) => "sus4",
            ("ø7", _) => "m7b5",
            ("°7", _) => "dim7",
            ("°", _) => "dim",
            ("+", _) => "aug",
            (s, _) => return err(format!("unknown numeral suffix {s}")),
        })
    }

    /// Root of the chord in the key of `tonic` (major-scale reference, explicit accidentals).
    pub fn root(&self, tonic: PitchClass) -> PitchClass {
        let base = match &self.of {
            Some(target) => target.root(tonic),
            None => tonic,
        };
        let deg = Degree {
            number: self.degree,
            alter: self.alter,
        };
        base.transpose(deg.interval(), true)
    }
}

/// A chord spelled in a key: root, quality, tones and optional slash bass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chord {
    pub root: PitchClass,
    pub quality: String,
    /// Spelled chord tones in interval order (root first).
    pub tones: Vec<PitchClass>,
    pub bass: Option<PitchClass>,
}

impl Chord {
    /// `intervals` are the quality's interval ids ("P1", "m3", "P5", "m7"…).
    pub fn build(
        root: PitchClass,
        quality: &str,
        intervals: &[String],
        bass: Option<PitchClass>,
    ) -> Result<Self, TheoryError> {
        let tones = intervals
            .iter()
            .map(|i| Interval::parse(i).map(|iv| root.transpose(iv, true)))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            root,
            quality: quality.to_string(),
            tones,
            bass,
        })
    }

    /// Lead-sheet symbol from the quality suffix: "Cm7", "F#7", "Bbmaj7/D".
    pub fn symbol(&self, suffix: &str) -> String {
        match self.bass {
            Some(b) if b != self.root => format!("{}{suffix}/{}", self.root.name(), b.name()),
            _ => format!("{}{suffix}", self.root.name()),
        }
    }

    /// Spelling for a sounding pitch class: the chord tone with that pitch class, if any.
    pub fn spell(&self, pc: i32) -> Option<PitchClass> {
        self.tones
            .iter()
            .chain(self.bass.iter())
            .find(|t| t.pc() == pc.rem_euclid(12))
            .copied()
    }
}

/// Spell a pitch class that is not a chord or scale tone: sharps in sharp keys,
/// flats in flat keys.
pub fn spell_pc(pc: i32, prefer_flats: bool) -> PitchClass {
    const SHARPS: [(u8, i8); 12] = [
        (0, 0),
        (0, 1),
        (1, 0),
        (1, 1),
        (2, 0),
        (3, 0),
        (3, 1),
        (4, 0),
        (4, 1),
        (5, 0),
        (5, 1),
        (6, 0),
    ];
    const FLATS: [(u8, i8); 12] = [
        (0, 0),
        (1, -1),
        (1, 0),
        (2, -1),
        (2, 0),
        (3, 0),
        (4, -1),
        (4, 0),
        (5, -1),
        (5, 0),
        (6, -1),
        (6, 0),
    ];
    let (l, a) = if prefer_flats { FLATS } else { SHARPS }[pc.rem_euclid(12) as usize];
    PitchClass::new(l, a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pc(s: &str) -> PitchClass {
        PitchClass::parse(s).unwrap()
    }
    fn iv(s: &str) -> Interval {
        Interval::parse(s).unwrap()
    }

    #[test]
    fn notes_parse_and_map_to_midi() {
        assert_eq!(Note::parse("C4").unwrap().midi(), 60);
        assert_eq!(Note::parse("A4").unwrap().midi(), 69);
        assert_eq!(Note::parse("E1").unwrap().midi(), 28);
        assert_eq!(Note::parse("B0").unwrap().midi(), 23);
        assert_eq!(Note::parse("Eb2").unwrap().midi(), 39);
        assert_eq!(Note::parse("Cb4").unwrap().midi(), 59);
        assert_eq!(Note::parse("B#3").unwrap().midi(), 60);
        assert_eq!(Note::parse("F#3").unwrap().name(), "F#3");
        assert!((Note::parse("A4").unwrap().freq(440.0) - 440.0).abs() < 1e-3);
        assert!(Note::parse("H2").is_err() && Note::parse("C").is_err());
    }

    #[test]
    fn intervals_parse_and_name_round_trip() {
        for (s, n, st) in [
            ("P1", 1, 0),
            ("m2", 2, 1),
            ("M3", 3, 4),
            ("P4", 4, 5),
            ("A4", 4, 6),
            ("d5", 5, 6),
            ("A5", 5, 8),
            ("d7", 7, 9),
            ("m7", 7, 10),
            ("P8", 8, 12),
            ("m9", 9, 13),
            ("A9", 9, 15),
            ("P11", 11, 17),
            ("A11", 11, 18),
            ("M13", 13, 21),
        ] {
            let i = iv(s);
            assert_eq!((i.number, i.semitones), (n, st), "{s}");
            assert_eq!(i.name(), s);
        }
        assert!(Interval::parse("M5").is_err() && Interval::parse("P3").is_err());
    }

    #[test]
    fn transposition_spells_by_letter() {
        assert_eq!(pc("E").transpose(iv("m3"), true).name(), "G");
        assert_eq!(pc("F").transpose(iv("m7"), true).name(), "Eb");
        assert_eq!(pc("Bb").transpose(iv("A4"), true).name(), "E");
        assert_eq!(pc("C").transpose(iv("d5"), true).name(), "Gb");
        assert_eq!(pc("C").transpose(iv("A4"), true).name(), "F#");
        assert_eq!(pc("C#").transpose(iv("d7"), true).name(), "Bb");
        assert_eq!(pc("G#").transpose(iv("M3"), true).name(), "B#");
        assert_eq!(pc("Db").transpose(iv("m3"), true).name(), "Fb");
        assert_eq!(pc("A").transpose(iv("P5"), false).name(), "D");
        assert_eq!(pc("E").transpose(iv("M2"), false).name(), "D");
        // notes keep octave bookkeeping across C
        let b3 = Note::parse("B3").unwrap();
        assert_eq!(b3.transpose(iv("m2"), true).name(), "C4");
        assert_eq!(b3.transpose(iv("A1"), true).name(), "B#3");
        assert_eq!(
            Note::parse("C4").unwrap().transpose(iv("m2"), false).name(),
            "B3"
        );
        assert_eq!(
            Note::parse("E2").unwrap().transpose(iv("M9"), true).name(),
            "F#3"
        );
        assert_eq!(
            Note::parse("D4").unwrap().transpose(iv("P8"), false).name(),
            "D3"
        );
    }

    #[test]
    fn degrees_in_keys_use_the_right_letters() {
        let names = |tonic: &str, degs: &[&str]| {
            degs.iter()
                .map(|d| Degree::parse(d).unwrap().in_key(pc(tonic)).name())
                .collect::<Vec<_>>()
        };
        let penta = ["1", "b3", "4", "5", "b7"];
        assert_eq!(names("E", &penta), ["E", "G", "A", "B", "D"]);
        assert_eq!(names("F", &penta), ["F", "Ab", "Bb", "C", "Eb"]);
        assert_eq!(names("C#", &penta), ["C#", "E", "F#", "G#", "B"]);
        assert_eq!(
            names("Eb", &["1", "b3", "4", "b5", "5", "b7"]),
            ["Eb", "Gb", "Ab", "Bbb", "Bb", "Db"]
        );
        assert_eq!(
            names("F#", &["1", "2", "3", "4", "5", "6", "7"]),
            ["F#", "G#", "A#", "B", "C#", "D#", "E#"]
        );
        assert_eq!(
            names("Bb", &["1", "2", "b3", "4", "5", "6", "b7"]),
            ["Bb", "C", "Db", "Eb", "F", "G", "Ab"]
        );
        assert_eq!(
            Degree::parse("b13").unwrap().interval(),
            Interval::new(13, 20)
        );
        assert_eq!(
            Degree::of(pc("G"), pc("E")),
            Degree {
                number: 3,
                alter: -1
            }
        );
        assert_eq!(
            Degree::of(pc("D#"), pc("E")),
            Degree {
                number: 7,
                alter: 0
            }
        );
        assert_eq!(Degree::of(pc("Db"), pc("Eb")).name(), "b7");
        assert!(Degree::parse("x3").is_err());
    }

    #[test]
    fn numerals_give_roots_and_qualities() {
        let c = pc("C");
        let chord = |s: &str, t: PitchClass| {
            let n = Numeral::parse(s).unwrap();
            (n.root(t).name(), n.quality().unwrap())
        };
        assert_eq!(chord("ii7", c), ("D".into(), "m7"));
        assert_eq!(chord("V7", c), ("G".into(), "dom7"));
        assert_eq!(chord("Imaj7", c), ("C".into(), "maj7"));
        assert_eq!(chord("bVII7", c), ("Bb".into(), "dom7"));
        assert_eq!(chord("bVImaj7", c), ("Ab".into(), "maj7"));
        assert_eq!(chord("bIIImaj7", c), ("Eb".into(), "maj7"));
        assert_eq!(chord("iv7", c), ("F".into(), "m7"));
        assert_eq!(chord("#i°7", c), ("C#".into(), "dim7"));
        assert_eq!(chord("#iv°7", c), ("F#".into(), "dim7"));
        assert_eq!(chord("iiø7", c), ("D".into(), "m7b5"));
        assert_eq!(chord("I7#9", pc("E")), ("E".into(), "7s9"));
        assert_eq!(chord("i9", pc("A")), ("A".into(), "m9"));
        // secondary dominants: V7/ii in C = A7, V7/IV = C7, V7/V = D7
        assert_eq!(chord("V7/ii", c), ("A".into(), "dom7"));
        assert_eq!(chord("V7/IV", c), ("C".into(), "dom7"));
        assert_eq!(chord("V7/V", c), ("D".into(), "dom7"));
        // flat keys keep flat spellings
        assert_eq!(chord("bVII", pc("F")), ("Eb".into(), "maj"));
        assert_eq!(chord("VI7", pc("Eb")), ("C".into(), "dom7"));
        assert_eq!(chord("IV", c), ("F".into(), "maj"));
        assert_eq!(chord("vii", c), ("B".into(), "min"));
        assert!(Numeral::parse("X7").is_err());
    }

    #[test]
    fn chords_are_spelled_by_function() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let dim7 = Chord::build(pc("C#"), "dim7", &s(&["P1", "m3", "d5", "d7"]), None).unwrap();
        assert_eq!(
            dim7.tones.iter().map(|t| t.name()).collect::<Vec<_>>(),
            ["C#", "E", "G", "Bb"]
        );
        let s9 = Chord::build(pc("E"), "7s9", &s(&["P1", "M3", "P5", "m7", "A9"]), None).unwrap();
        // the #9 of E is F## (augmented ninth), not G
        assert_eq!(
            s9.tones.iter().map(|t| t.name()).collect::<Vec<_>>(),
            ["E", "G#", "B", "D", "F##"]
        );
        assert_eq!(s9.symbol("7#9"), "E7#9");
        let ab = Chord::build(pc("Ab"), "m7", &s(&["P1", "m3", "P5", "m7"]), None).unwrap();
        assert_eq!(
            ab.tones.iter().map(|t| t.name()).collect::<Vec<_>>(),
            ["Ab", "Cb", "Eb", "Gb"]
        );
        let slash = Chord::build(pc("F"), "maj", &s(&["P1", "M3", "P5"]), Some(pc("G"))).unwrap();
        assert_eq!(slash.symbol(""), "F/G");
        assert_eq!(slash.spell(9).unwrap().name(), "A");
        assert_eq!(slash.spell(7).unwrap().name(), "G");
        assert!(slash.spell(1).is_none());
    }

    #[test]
    fn note_placement_and_fallback_spelling() {
        assert_eq!(Note::place(pc("E"), 30).name(), "E1");
        assert_eq!(Note::at_or_above(pc("C"), 48).name(), "C3");
        assert_eq!(Note::at_or_above(pc("C#"), 48).name(), "C#3");
        assert_eq!(spell_pc(10, true).name(), "Bb");
        assert_eq!(spell_pc(10, false).name(), "A#");
        assert_eq!(pc("Gb").enharmonic_with_letter(3).name(), "F#");
    }
}

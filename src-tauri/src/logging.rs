//! Local activity log (D-16, SPEC §9).
//!
//! * One JSON object per line in `<data>/logs/activity-YYYY-MM-DD.jsonl` (UTC date).
//! * A dedicated writer thread owns the files; callers only send messages.
//! * Real-time threads (audio callback) never touch this channel: they push
//!   `RtLog` values (no allocation) into an `rtrb` ring that the writer drains.
//! * Retention: 14 days or 100 MB for activity files, 30 days for crash reports.
//! * Nothing is ever transmitted; export writes a zip where the user chooses.

use crate::storage::LogLevel;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use time::{Date, OffsetDateTime, format_description::well_known::Rfc3339};

pub const KEEP_DAYS: i64 = 14;
pub const MAX_TOTAL_BYTES: u64 = 100 * 1024 * 1024;
pub const CRASH_KEEP_DAYS: i64 = 30;
/// Serialized `data` larger than this is replaced by a truncation marker.
pub const MAX_DATA_BYTES: usize = 8 * 1024;
const RETENTION_EVERY_LINES: u64 = 2_000;
const DRAIN_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Ui,
    Core,
    Audio,
    Midi,
    Storage,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub ts: String,
    pub mono_ms: u64,
    pub session: String,
    pub level: LogLevel,
    pub source: Source,
    pub event: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub view: Option<String>,
    pub data: Value,
}

/// Event sent by the webview (batched by `src/lib/log/track.ts`).
#[derive(Debug, Clone, Deserialize)]
pub struct UiEvent {
    pub event: String,
    #[serde(default)]
    pub level: Option<LogLevel>,
    #[serde(default)]
    pub view: Option<String>,
    #[serde(default)]
    pub data: Option<Value>,
    /// How long the event waited in the webview queue (batching, retries):
    /// its timestamp is moved back by this much so it sorts where it happened.
    #[serde(default, rename = "ageMs")]
    pub age_ms: Option<u64>,
}

/// Allocation-free log record for real-time threads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtLog {
    pub level: LogLevel,
    pub source: Source,
    pub event: &'static str,
    pub a: f64,
    pub b: f64,
}

/// Producer half handed to a real-time thread. `push` never blocks or allocates.
pub struct RtLogProducer {
    inner: rtrb::Producer<RtLog>,
    dropped: Arc<AtomicU64>,
}

impl RtLogProducer {
    #[inline]
    pub fn push(&mut self, rec: RtLog) {
        if self.inner.push(rec).is_err() {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}

enum Msg {
    Event(Box<Event>),
    RegisterRt(rtrb::Consumer<RtLog>),
    Flush(mpsc::Sender<()>),
    Shutdown,
}

pub fn is_valid_event_name(name: &str) -> bool {
    let parts: Vec<&str> = name.split('.').collect();
    parts.len() >= 2
        && name.len() <= 64
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        })
}

fn level_to_u8(l: LogLevel) -> u8 {
    match l {
        LogLevel::Error => 0,
        LogLevel::Warn => 1,
        LogLevel::Info => 2,
        LogLevel::Debug => 3,
    }
}

pub fn now_rfc3339() -> String {
    ago_rfc3339(0)
}

/// Wall-clock time `ago_ms` milliseconds before now, RFC 3339 with millisecond precision.
pub fn ago_rfc3339(ago_ms: u64) -> String {
    let now = OffsetDateTime::now_utc() - time::Duration::milliseconds(ago_ms as i64);
    // millisecond precision keeps lines short and sortable
    let now = now
        .replace_nanosecond(now.nanosecond() / 1_000_000 * 1_000_000)
        .unwrap_or(now);
    now.format(&Rfc3339).unwrap_or_default()
}

pub fn activity_file_name(date: Date) -> String {
    format!(
        "activity-{:04}-{:02}-{:02}.jsonl",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

fn parse_activity_date(name: &str) -> Option<Date> {
    let d = name.strip_prefix("activity-")?.strip_suffix(".jsonl")?;
    parse_ymd(d)
}

fn parse_crash_date(name: &str) -> Option<Date> {
    // crash-YYYYMMDDTHHMMSSZ.txt
    let d = name.strip_prefix("crash-")?.get(0..8)?;
    parse_ymd(&format!("{}-{}-{}", &d[0..4], &d[4..6], &d[6..8]))
}

fn parse_ymd(s: &str) -> Option<Date> {
    let mut it = s.split('-');
    let y: i32 = it.next()?.parse().ok()?;
    let m: u8 = it.next()?.parse().ok()?;
    let d: u8 = it.next()?.parse().ok()?;
    if it.next().is_some() {
        return None;
    }
    Date::from_calendar_date(y, time::Month::try_from(m).ok()?, d).ok()
}

/// Delete expired files; then delete oldest activity files until the total
/// fits `max_bytes`. The file for `today` is never deleted.
pub fn enforce_retention(
    dir: &Path,
    today: Date,
    keep_days: i64,
    max_bytes: u64,
    crash_keep_days: i64,
) -> std::io::Result<Vec<PathBuf>> {
    let mut removed = Vec::new();
    let mut activity: Vec<(Date, PathBuf, u64)> = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(removed);
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        if let Some(date) = parse_activity_date(&name) {
            if (today - date).whole_days() >= keep_days {
                fs::remove_file(&path)?;
                removed.push(path);
            } else {
                activity.push((date, path, size));
            }
        } else if let Some(date) = parse_crash_date(&name)
            && (today - date).whole_days() >= crash_keep_days
        {
            fs::remove_file(&path)?;
            removed.push(path);
        }
    }
    activity.sort_by_key(|(d, _, _)| *d);
    let mut total: u64 = activity.iter().map(|(_, _, s)| s).sum();
    for (date, path, size) in activity {
        if total <= max_bytes || date >= today {
            break;
        }
        fs::remove_file(&path)?;
        total -= size;
        removed.push(path);
    }
    Ok(removed)
}

struct Writer {
    dir: PathBuf,
    date: Option<Date>,
    out: Option<BufWriter<File>>,
    lines: u64,
}

impl Writer {
    fn write(&mut self, ev: &Event) {
        let date = OffsetDateTime::parse(&ev.ts, &Rfc3339)
            .map(|t| t.date())
            .unwrap_or_else(|_| OffsetDateTime::now_utc().date());
        if self.date != Some(date) || self.out.is_none() {
            if let Some(mut o) = self.out.take() {
                let _ = o.flush();
            }
            let _ = fs::create_dir_all(&self.dir);
            let path = self.dir.join(activity_file_name(date));
            self.out = OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .ok()
                .map(BufWriter::new);
            self.date = Some(date);
            let _ = enforce_retention(&self.dir, date, KEEP_DAYS, MAX_TOTAL_BYTES, CRASH_KEEP_DAYS);
        }
        if let Some(o) = self.out.as_mut()
            && let Ok(line) = serde_json::to_string(ev)
        {
            let _ = writeln!(o, "{line}");
            self.lines += 1;
            if self.lines.is_multiple_of(RETENTION_EVERY_LINES) {
                let _ = o.flush();
                let _ =
                    enforce_retention(&self.dir, date, KEEP_DAYS, MAX_TOTAL_BYTES, CRASH_KEEP_DAYS);
            }
        }
    }
    fn flush(&mut self) {
        if let Some(o) = self.out.as_mut() {
            let _ = o.flush();
        }
    }
}

pub struct Logger {
    tx: Mutex<mpsc::Sender<Msg>>,
    level: AtomicU8,
    session: String,
    start: Instant,
    dir: PathBuf,
    rt_dropped: Arc<AtomicU64>,
    handle: Mutex<Option<JoinHandle<()>>>,
}

impl Logger {
    /// Start the writer thread. Logging never fails the app: I/O errors are swallowed.
    pub fn start(dir: PathBuf, level: LogLevel) -> Arc<Logger> {
        let (tx, rx) = mpsc::channel::<Msg>();
        let session = uuid::Uuid::new_v4().to_string();
        let start = Instant::now();
        let rt_dropped = Arc::new(AtomicU64::new(0));
        let thread_dir = dir.clone();
        let thread_session = session.clone();
        let thread_dropped = rt_dropped.clone();
        let handle = std::thread::Builder::new()
            .name("activity-log".into())
            .spawn(move || {
                let mut w = Writer {
                    dir: thread_dir,
                    date: None,
                    out: None,
                    lines: 0,
                };
                let mut rt: Vec<rtrb::Consumer<RtLog>> = Vec::new();
                let mut reported_drops = 0u64;
                loop {
                    let msg = rx.recv_timeout(DRAIN_INTERVAL);
                    // drain real-time rings first so ordering stays roughly chronological
                    for c in rt.iter_mut() {
                        while let Ok(r) = c.pop() {
                            w.write(&Event {
                                ts: now_rfc3339(),
                                mono_ms: start.elapsed().as_millis() as u64,
                                session: thread_session.clone(),
                                level: r.level,
                                source: r.source,
                                event: r.event.to_string(),
                                view: None,
                                data: json!({"a": r.a, "b": r.b}),
                            });
                        }
                    }
                    let drops = thread_dropped.load(Ordering::Relaxed);
                    if drops > reported_drops {
                        w.write(&Event {
                            ts: now_rfc3339(),
                            mono_ms: start.elapsed().as_millis() as u64,
                            session: thread_session.clone(),
                            level: LogLevel::Warn,
                            source: Source::Core,
                            event: "log.rt_dropped".into(),
                            view: None,
                            data: json!({"count": drops - reported_drops}),
                        });
                        reported_drops = drops;
                    }
                    match msg {
                        Ok(Msg::Event(ev)) => w.write(&ev),
                        Ok(Msg::RegisterRt(c)) => rt.push(c),
                        Ok(Msg::Flush(done)) => {
                            w.flush();
                            let _ = done.send(());
                        }
                        Ok(Msg::Shutdown) | Err(RecvTimeoutError::Disconnected) => {
                            w.flush();
                            break;
                        }
                        Err(RecvTimeoutError::Timeout) => w.flush(),
                    }
                }
            })
            .ok();
        Arc::new(Logger {
            tx: Mutex::new(tx),
            level: AtomicU8::new(level_to_u8(level)),
            session,
            start,
            dir,
            rt_dropped,
            handle: Mutex::new(handle),
        })
    }

    pub fn session(&self) -> &str {
        &self.session
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn set_level(&self, level: LogLevel) {
        self.level.store(level_to_u8(level), Ordering::Relaxed);
    }

    pub fn enabled(&self, level: LogLevel) -> bool {
        level_to_u8(level) <= self.level.load(Ordering::Relaxed)
    }

    fn send(&self, msg: Msg) {
        if let Ok(tx) = self.tx.lock() {
            let _ = tx.send(msg);
        }
    }

    pub fn log(
        &self,
        level: LogLevel,
        source: Source,
        event: &str,
        view: Option<&str>,
        data: Value,
    ) {
        self.log_aged(level, source, event, view, data, 0);
    }

    /// Like [`Logger::log`] for an event that happened `age_ms` milliseconds ago.
    fn log_aged(
        &self,
        level: LogLevel,
        source: Source,
        event: &str,
        view: Option<&str>,
        data: Value,
        age_ms: u64,
    ) {
        if !self.enabled(level) {
            return;
        }
        let data = cap_data(data);
        let mono = self.start.elapsed().as_millis() as u64;
        let age_ms = age_ms.min(mono); // never before the session started
        self.send(Msg::Event(Box::new(Event {
            ts: ago_rfc3339(age_ms),
            mono_ms: mono - age_ms,
            session: self.session.clone(),
            level,
            source,
            event: event.to_string(),
            view: view.map(str::to_string),
            data,
        })));
    }

    pub fn info(&self, source: Source, event: &str, data: Value) {
        self.log(LogLevel::Info, source, event, None, data);
    }
    pub fn warn(&self, source: Source, event: &str, data: Value) {
        self.log(LogLevel::Warn, source, event, None, data);
    }
    pub fn error(&self, source: Source, event: &str, data: Value) {
        self.log(LogLevel::Error, source, event, None, data);
    }
    pub fn debug(&self, source: Source, event: &str, data: Value) {
        self.log(LogLevel::Debug, source, event, None, data);
    }

    /// Ingest a batch from the webview. Invalid names are logged, not dropped.
    pub fn ingest_ui(&self, batch: Vec<UiEvent>) -> usize {
        let n = batch.len();
        for e in batch {
            let level = e.level.unwrap_or(LogLevel::Info);
            let data = e.data.unwrap_or(Value::Object(Map::new()));
            let age = e.age_ms.unwrap_or(0);
            if is_valid_event_name(&e.event) {
                self.log_aged(level, Source::Ui, &e.event, e.view.as_deref(), data, age);
            } else {
                let name: String = e.event.chars().take(64).collect();
                self.log_aged(
                    LogLevel::Warn,
                    Source::Ui,
                    "log.invalid_event",
                    e.view.as_deref(),
                    json!({"name": name, "data": data}),
                    age,
                );
            }
        }
        n
    }

    /// Create a ring for one real-time thread.
    pub fn rt_producer(&self, capacity: usize) -> RtLogProducer {
        let (p, c) = rtrb::RingBuffer::new(capacity);
        self.send(Msg::RegisterRt(c));
        RtLogProducer {
            inner: p,
            dropped: self.rt_dropped.clone(),
        }
    }

    /// Block until everything sent so far is on disk (bounded wait).
    pub fn flush(&self) {
        let (tx, rx) = mpsc::channel();
        self.send(Msg::Flush(tx));
        let _ = rx.recv_timeout(Duration::from_secs(2));
    }

    pub fn shutdown(&self) {
        self.send(Msg::Shutdown);
        if let Ok(mut h) = self.handle.lock()
            && let Some(h) = h.take()
        {
            let _ = h.join();
        }
    }
}

fn cap_data(data: Value) -> Value {
    match serde_json::to_string(&data) {
        Ok(s) if s.len() > MAX_DATA_BYTES => {
            json!({"truncated": true, "bytes": s.len(), "head": s.chars().take(512).collect::<String>()})
        }
        _ => data,
    }
}

// ---------------------------------------------------------------- crash reports

pub fn crash_file_name(now: OffsetDateTime) -> String {
    format!(
        "crash-{:04}{:02}{:02}T{:02}{:02}{:02}Z.txt",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second()
    )
}

/// Write a crash report synchronously (the writer thread may be the one panicking).
pub fn write_crash_report(
    dir: &Path,
    session: &str,
    message: &str,
    location: &str,
) -> Option<PathBuf> {
    let _ = fs::create_dir_all(dir);
    let path = dir.join(crash_file_name(OffsetDateTime::now_utc()));
    let backtrace = std::backtrace::Backtrace::force_capture();
    let body = format!(
        "Merlin Musique crash report\nversion: {}\nos: {} {}\ntime: {}\nsession: {session}\nthread: {}\nlocation: {location}\nmessage: {message}\n\nbacktrace:\n{backtrace}\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        now_rfc3339(),
        std::thread::current().name().unwrap_or("?"),
    );
    fs::write(&path, body).ok().map(|_| path)
}

/// Install a panic hook that writes a crash report and an `app.panic` event,
/// then calls the previous hook.
pub fn install_panic_hook(logger: Arc<Logger>) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "<non-string panic payload>".into());
        let location = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_default();
        let crash = write_crash_report(logger.dir(), logger.session(), &message, &location);
        logger.error(
            Source::Core,
            "app.panic",
            json!({"message": message, "location": location,
                   "crashFile": crash.map(|p| p.display().to_string())}),
        );
        logger.flush();
        previous(info);
    }));
}

// ---------------------------------------------------------------- export

/// Zip the activity and crash files of the last `days` days into `dest`.
pub fn export_logs(dir: &Path, dest: &Path, today: Date, days: i64) -> std::io::Result<usize> {
    use zip::write::SimpleFileOptions;
    let file = File::create(dest)?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut names: Vec<(String, PathBuf)> = fs::read_dir(dir)?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let date = parse_activity_date(&name).or_else(|| parse_crash_date(&name))?;
            ((today - date).whole_days() < days).then(|| (name, e.path()))
        })
        .collect();
    names.sort();
    for (name, path) in &names {
        zip.start_file(name.as_str(), opts)
            .map_err(std::io::Error::other)?;
        zip.write_all(&fs::read(path)?)?;
    }
    zip.finish().map_err(std::io::Error::other)?;
    Ok(names.len())
}

// ---------------------------------------------------------------- tracing bridge

/// Forwards `tracing` events (our crate and warnings from dependencies) into the activity log.
pub struct TracingBridge {
    pub logger: Arc<Logger>,
}

struct FieldVisitor(Map<String, Value>);

impl tracing::field::Visit for FieldVisitor {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        self.0.insert(
            field.name().to_string(),
            Value::String(format!("{value:?}")),
        );
    }
    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        self.0
            .insert(field.name().to_string(), Value::String(value.into()));
    }
    fn record_i64(&mut self, field: &tracing::field::Field, value: i64) {
        self.0.insert(field.name().to_string(), value.into());
    }
    fn record_u64(&mut self, field: &tracing::field::Field, value: u64) {
        self.0.insert(field.name().to_string(), value.into());
    }
    fn record_f64(&mut self, field: &tracing::field::Field, value: f64) {
        self.0.insert(field.name().to_string(), value.into());
    }
    fn record_bool(&mut self, field: &tracing::field::Field, value: bool) {
        self.0.insert(field.name().to_string(), value.into());
    }
}

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for TracingBridge {
    fn on_event(
        &self,
        event: &tracing::Event<'_>,
        _ctx: tracing_subscriber::layer::Context<'_, S>,
    ) {
        let meta = event.metadata();
        let level = match *meta.level() {
            tracing::Level::ERROR => LogLevel::Error,
            tracing::Level::WARN => LogLevel::Warn,
            tracing::Level::INFO => LogLevel::Info,
            _ => LogLevel::Debug,
        };
        let mut v = FieldVisitor(Map::new());
        event.record(&mut v);
        v.0.insert("target".into(), meta.target().into());
        self.logger
            .log(level, Source::Core, "core.trace", None, Value::Object(v.0));
    }
}

/// Install the global tracing subscriber: our crate at debug, others at warn.
pub fn install_tracing(logger: Arc<Logger>) {
    use tracing_subscriber::prelude::*;
    let filter = tracing_subscriber::EnvFilter::new("warn,merlin_musique_lib=debug");
    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(TracingBridge { logger })
        .try_init();
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use time::macros::date;

    fn read_events(dir: &Path) -> Vec<Event> {
        let mut out = Vec::new();
        let mut files: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("activity-"))
            .map(|e| e.path())
            .collect();
        files.sort();
        for f in files {
            for line in fs::read_to_string(f).unwrap().lines() {
                out.push(serde_json::from_str(line).unwrap());
            }
        }
        out
    }

    #[test]
    fn event_names() {
        assert!(is_valid_event_name("nav.tab_open"));
        assert!(is_valid_event_name("metronome.bpm_change"));
        assert!(!is_valid_event_name("nav"));
        assert!(!is_valid_event_name("Nav.Open"));
        assert!(!is_valid_event_name("a..b"));
        assert!(!is_valid_event_name("a.b c"));
    }

    #[test]
    fn writes_jsonl_with_schema_fields() {
        let dir = tempdir().unwrap();
        let log = Logger::start(dir.path().to_path_buf(), LogLevel::Info);
        log.log(
            LogLevel::Info,
            Source::Core,
            "app.start",
            Some("home"),
            json!({"version": "0.1.0"}),
        );
        log.debug(Source::Core, "debug.hidden", json!({}));
        log.flush();
        let ev = read_events(dir.path());
        assert_eq!(ev.len(), 1, "debug event must be filtered at info level");
        let e = &ev[0];
        assert_eq!(e.event, "app.start");
        assert_eq!(e.view.as_deref(), Some("home"));
        assert_eq!(e.session, log.session());
        assert!(OffsetDateTime::parse(&e.ts, &Rfc3339).is_ok());
        log.shutdown();
    }

    #[test]
    fn level_can_be_raised_to_debug() {
        let dir = tempdir().unwrap();
        let log = Logger::start(dir.path().to_path_buf(), LogLevel::Info);
        log.set_level(LogLevel::Debug);
        log.debug(Source::Core, "debug.shown", json!({}));
        log.flush();
        assert_eq!(read_events(dir.path()).len(), 1);
        log.shutdown();
    }

    #[test]
    fn ui_event_age_moves_its_timestamp_back() {
        let dir = tempdir().unwrap();
        let log = Logger::start(dir.path().to_path_buf(), LogLevel::Info);
        std::thread::sleep(std::time::Duration::from_millis(400));
        let batch: Vec<UiEvent> = serde_json::from_value(json!([
            {"event": "ui.click", "ageMs": 300},
            {"event": "ui.click", "ageMs": 999_999}
        ]))
        .unwrap();
        log.ingest_ui(batch);
        log.info(Source::Core, "core.now", json!({}));
        log.flush();
        let ev = read_events(dir.path());
        let ts = |i: usize| OffsetDateTime::parse(&ev[i].ts, &Rfc3339).unwrap();
        let gap = (ts(2) - ts(0)).whole_milliseconds();
        assert!((290..400).contains(&gap), "aged by ~300 ms, got {gap}");
        assert!(ev[0].mono_ms + 290 <= ev[2].mono_ms);
        assert_eq!(ev[1].mono_ms, 0, "age is capped at the session start");
        log.shutdown();
    }

    #[test]
    fn ui_batch_ingestion_keeps_order_and_flags_invalid_names() {
        let dir = tempdir().unwrap();
        let log = Logger::start(dir.path().to_path_buf(), LogLevel::Info);
        let batch: Vec<UiEvent> = serde_json::from_value(json!([
            {"event": "nav.view_open", "view": "metronomo"},
            {"event": "metronome.bpm_change", "data": {"from": 100, "to": 104}},
            {"event": "BAD NAME"}
        ]))
        .unwrap();
        assert_eq!(log.ingest_ui(batch), 3);
        log.flush();
        let ev = read_events(dir.path());
        let names: Vec<&str> = ev.iter().map(|e| e.event.as_str()).collect();
        assert_eq!(
            names,
            ["nav.view_open", "metronome.bpm_change", "log.invalid_event"]
        );
        assert!(ev.iter().all(|e| e.source == Source::Ui));
        assert_eq!(ev[1].data["to"], 104);
        log.shutdown();
    }

    #[test]
    fn oversized_data_is_truncated() {
        let dir = tempdir().unwrap();
        let log = Logger::start(dir.path().to_path_buf(), LogLevel::Info);
        log.info(
            Source::Core,
            "big.payload",
            json!({"s": "x".repeat(MAX_DATA_BYTES * 2)}),
        );
        log.flush();
        let ev = read_events(dir.path());
        assert_eq!(ev[0].data["truncated"], true);
        log.shutdown();
    }

    #[test]
    fn realtime_ring_is_drained_and_overflow_reported() {
        let dir = tempdir().unwrap();
        let log = Logger::start(dir.path().to_path_buf(), LogLevel::Debug);
        let mut p = log.rt_producer(4);
        std::thread::sleep(Duration::from_millis(120)); // let the writer register the ring
        for i in 0..10 {
            p.push(RtLog {
                level: LogLevel::Warn,
                source: Source::Audio,
                event: "audio.underrun",
                a: i as f64,
                b: 0.0,
            });
        }
        std::thread::sleep(Duration::from_millis(150));
        log.flush();
        let ev = read_events(dir.path());
        let underruns = ev.iter().filter(|e| e.event == "audio.underrun").count();
        assert_eq!(underruns, 4);
        let dropped = ev.iter().find(|e| e.event == "log.rt_dropped").unwrap();
        assert_eq!(dropped.data["count"], 6);
        log.shutdown();
    }

    #[test]
    fn retention_by_age_and_size() {
        let dir = tempdir().unwrap();
        let today = date!(2026 - 11 - 28);
        let mk = |d: Date, bytes: usize| {
            fs::write(dir.path().join(activity_file_name(d)), vec![b'x'; bytes]).unwrap();
        };
        mk(date!(2026 - 11 - 01), 10); // 27 days old → expired
        mk(date!(2026 - 11 - 20), 60);
        mk(date!(2026 - 11 - 25), 60);
        mk(today, 60);
        fs::write(dir.path().join("crash-20261020T101010Z.txt"), b"old").unwrap(); // 39 days
        fs::write(dir.path().join("crash-20261120T101010Z.txt"), b"new").unwrap();
        fs::write(dir.path().join("notes.txt"), b"keep").unwrap();
        let removed =
            enforce_retention(dir.path(), today, KEEP_DAYS, 130, CRASH_KEEP_DAYS).unwrap();
        let mut left: Vec<String> = fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [
                "activity-2026-11-25.jsonl",
                "activity-2026-11-28.jsonl",
                "crash-20261120T101010Z.txt",
                "notes.txt"
            ]
        );
        assert_eq!(removed.len(), 3);
    }

    #[test]
    fn retention_never_deletes_today() {
        let dir = tempdir().unwrap();
        let today = date!(2026 - 11 - 28);
        fs::write(dir.path().join(activity_file_name(today)), vec![b'x'; 500]).unwrap();
        enforce_retention(dir.path(), today, KEEP_DAYS, 10, CRASH_KEEP_DAYS).unwrap();
        assert!(dir.path().join(activity_file_name(today)).exists());
    }

    #[test]
    fn crash_report_contains_context() {
        let dir = tempdir().unwrap();
        let p = write_crash_report(dir.path(), "sess-1", "boom", "src/x.rs:1").unwrap();
        let body = fs::read_to_string(p).unwrap();
        assert!(body.contains("message: boom"));
        assert!(body.contains("session: sess-1"));
        assert!(body.contains("backtrace:"));
    }

    #[test]
    fn panic_hook_writes_crash_and_event() {
        let dir = tempdir().unwrap();
        let log = Logger::start(dir.path().to_path_buf(), LogLevel::Info);
        install_panic_hook(log.clone());
        let r = std::thread::spawn(|| panic!("test panic")).join();
        let _ = std::panic::take_hook(); // restore default for other tests
        assert!(r.is_err());
        log.flush();
        let ev = read_events(dir.path());
        let p = ev
            .iter()
            .find(|e| e.event == "app.panic")
            .expect("app.panic event");
        assert_eq!(p.data["message"], "test panic");
        let crash = fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("crash-"));
        assert!(crash);
        log.shutdown();
    }

    #[test]
    fn export_zips_recent_files_only() {
        let dir = tempdir().unwrap();
        let today = date!(2026 - 11 - 28);
        fs::write(dir.path().join(activity_file_name(today)), b"{}\n").unwrap();
        fs::write(
            dir.path().join(activity_file_name(date!(2026 - 11 - 10))),
            b"{}\n",
        )
        .unwrap();
        fs::write(dir.path().join("crash-20261127T000000Z.txt"), b"c").unwrap();
        let out = tempdir().unwrap();
        let dest = out.path().join("logs.zip");
        let n = export_logs(dir.path(), &dest, today, 7).unwrap();
        assert_eq!(n, 2);
        let z = zip::ZipArchive::new(File::open(&dest).unwrap()).unwrap();
        let mut names: Vec<_> = z.file_names().map(str::to_string).collect();
        names.sort();
        assert_eq!(
            names,
            ["activity-2026-11-28.jsonl", "crash-20261127T000000Z.txt"]
        );
    }
}

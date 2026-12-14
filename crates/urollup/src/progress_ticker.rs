//! Background ticker thread and single-owner stderr line guard for progress frames.
//!
//! Adapted from fdu `crates/fdu/src/progress_ticker.rs` at `bd7de58de`; see PROVENANCE.md.
//!
//! A [`Ticker`] polls [`urollup_core::progress::Progress`] on a dedicated background
//! thread and redraws a single line on stderr until stopped. It waits out a 500 ms
//! first-frame delay on an `mpsc` stop channel so fast runs show no flicker and pay zero
//! shutdown latency; once visible, it redraws every 100 ms (one braille spinner cell per
//! tick). [`Ticker::stop`] (and its [`Drop`] guard on unwind) stops the thread, joins it,
//! and erases the line with `\r\x1b[2K` before any report output or diagnostic is written.

use std::env;
use std::io::{self, Write};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use urollup_core::progress::Progress;

use crate::progress_line::{ProgressPlan, frame_facts, render_frame};

/// Move to the start of the line and clear the entire line.
///
/// Every frame begins with it, and stopping a visible frame writes it last so no residue
/// remains even if the terminal narrowed mid-run.
pub(crate) const ERASE_LINE: &str = "\r\x1b[2K";

/// Delay before the first frame appears, avoiding flicker on quick invocations.
const FIRST_FRAME_DELAY: Duration = Duration::from_millis(500);

/// Redraw interval once visible, advancing the spinner one cell per frame.
const REDRAW_INTERVAL: Duration = Duration::from_millis(100);

/// Default terminal width when `COLUMNS` is unset or invalid.
const FALLBACK_WIDTH: usize = 80;

/// Timing knobs for the ticker thread; tests override them for deterministic redraws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Timing {
    /// How long a run may take before drawing the first frame.
    pub delay: Duration,
    /// Interval between subsequent redraws once visible.
    pub tick: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self { delay: FIRST_FRAME_DELAY, tick: REDRAW_INTERVAL }
    }
}

/// Process resources the ticker uses, injected so tests can supply an in-memory buffer,
/// zero delay, and a deterministic terminal width.
pub(crate) struct ProgressIo {
    /// Destination stream for progress frames (`io::stderr()` in production).
    pub out: Box<dyn Write + Send>,
    /// Delay and redraw cadence.
    pub timing: Timing,
    /// Width probe called before each frame.
    pub width: fn() -> usize,
}

impl ProgressIo {
    /// Production resources: process stderr, shipped 500 ms / 100 ms timings, and `COLUMNS`
    /// width detection with Unix `stty size` probing on stderr's terminal and an 80-column
    /// fallback.
    pub(crate) fn for_process() -> Self {
        Self { out: Box::new(io::stderr()), timing: Timing::default(), width: stderr_width }
    }
}

/// Terminal column width from `COLUMNS` when valid, probed from stderr's terminal via
/// `stty size` on Unix when `COLUMNS` is unset, or [`FALLBACK_WIDTH`] (`80`).
pub(crate) fn stderr_width() -> usize {
    if let Some(width) = env::var("COLUMNS")
        .ok()
        .and_then(|value| value.trim().parse::<usize>().ok())
        .filter(|width| *width > 0)
    {
        return width;
    }
    probe_terminal_width().unwrap_or(FALLBACK_WIDTH)
}

#[cfg(unix)]
fn probe_terminal_width() -> Option<usize> {
    use std::io::IsTerminal as _;
    use std::os::fd::AsFd as _;

    if !io::stderr().is_terminal() {
        return None;
    }
    let tty = io::stderr().as_fd().try_clone_to_owned().ok()?;
    let output = std::process::Command::new("stty")
        .arg("size")
        .stdin(std::process::Stdio::from(tty))
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = std::str::from_utf8(&output.stdout).ok()?;
    parse_stty_size(text)
}

#[cfg(any(unix, test))]
fn parse_stty_size(text: &str) -> Option<usize> {
    let mut parts = text.split_whitespace();
    let _rows = parts.next()?;
    parts.next()?.parse::<usize>().ok().filter(|width| *width > 0)
}

#[cfg(not(unix))]
fn probe_terminal_width() -> Option<usize> {
    None
}

/// State of the single progress line on stderr.
pub(crate) struct LineState {
    /// Set once stopped (or after a write error); prevents any further draws.
    pub stopped: bool,
    /// Whether a frame is currently on screen and must be erased on stop.
    pub frame_on_screen: bool,
    /// Output stream for the line.
    pub out: Box<dyn Write + Send>,
    /// Reusable buffer so erase and frame are emitted in one `write_all` syscall.
    buffer: String,
}

impl LineState {
    /// Draws `frame` over the current line; stops silently on the first write failure.
    pub(crate) fn draw(&mut self, frame: &str) {
        self.buffer.clear();
        self.buffer.reserve(ERASE_LINE.len() + frame.len());
        self.buffer.push_str(ERASE_LINE);
        self.buffer.push_str(frame);
        let written = self.out.write_all(self.buffer.as_bytes()).and_then(|()| self.out.flush());
        match written {
            Ok(()) => self.frame_on_screen = true,
            Err(_) => self.stopped = true,
        }
    }

    /// Marks the line stopped and erases it if a frame is currently visible. Idempotent.
    pub(crate) fn stop(&mut self) {
        self.stopped = true;
        if self.frame_on_screen {
            self.frame_on_screen = false;
            let _ = self.out.write_all(ERASE_LINE.as_bytes()).and_then(|()| self.out.flush());
        }
    }
}

/// Synchronized single owner of the progress line.
pub(crate) struct Line {
    state: Mutex<LineState>,
}

impl Line {
    /// Creates an empty line drawing to `out`.
    pub(crate) fn new(out: Box<dyn Write + Send>) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(LineState {
                stopped: false,
                frame_on_screen: false,
                out,
                buffer: String::new(),
            }),
        })
    }

    /// Locks the line state, recovering cleanly if poisoned so cleanup still runs.
    pub(crate) fn lock(&self) -> MutexGuard<'_, LineState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Background redraw thread and RAII cleanup guard.
pub(crate) struct Ticker {
    line: Arc<Line>,
    stop: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Ticker {
    /// Starts polling `progress` and drawing frames according to `plan` and `io`.
    ///
    /// If spawning the background thread fails, the run proceeds cleanly without drawing.
    pub(crate) fn start(
        plan: ProgressPlan,
        progress: Progress,
        started: Instant,
        io: ProgressIo,
    ) -> Self {
        let line = Line::new(io.out);
        let (stop, stopped) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("urollup-progress".to_owned())
            .spawn({
                let line = Arc::clone(&line);
                move || {
                    redraw_until_stopped(
                        &line, &plan, &progress, started, &stopped, io.timing, io.width,
                    );
                }
            })
            .ok();
        Self { line, stop: Some(stop), thread }
    }

    /// Stops the ticker thread, joins it, and erases any visible frame. Idempotent.
    pub(crate) fn stop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        self.line.lock().stop();
    }

    #[cfg(test)]
    pub(crate) fn line(&self) -> &Arc<Line> {
        &self.line
    }

    /// Blocks until at least one frame has been drawn on screen, the line stops, or
    /// `timeout` elapses. Used by CLI tests so assertions never depend on scheduler timing.
    #[cfg(test)]
    pub(crate) fn wait_for_frame(&self, timeout: Duration) -> bool {
        if self.thread.is_none() {
            return false;
        }
        let deadline = Instant::now() + timeout;
        loop {
            {
                let state = self.line.lock();
                if state.frame_on_screen {
                    return true;
                }
                if state.stopped {
                    return false;
                }
            }
            if Instant::now() >= deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(1));
        }
    }
}

impl Drop for Ticker {
    fn drop(&mut self) {
        self.stop();
    }
}

fn redraw_until_stopped(
    line: &Line,
    plan: &ProgressPlan,
    progress: &Progress,
    started: Instant,
    stopped: &Receiver<()>,
    timing: Timing,
    width: fn() -> usize,
) {
    let mut wait = timing.delay;
    let mut spinner_step = 0_usize;
    let mut cached_width = 0_usize;
    loop {
        match stopped.recv_timeout(wait) {
            Err(RecvTimeoutError::Timeout) => {}
            Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
        }
        wait = timing.tick;
        let Some(facts) = frame_facts(&progress.snapshot()) else {
            continue;
        };
        // Probe terminal width on the first visible frame and once per 10 ticks (~1 s)
        // so resizes take effect without spawning a width probe on every 100 ms redraw.
        if cached_width == 0 || spinner_step.is_multiple_of(10) {
            cached_width = width();
        }
        let frame = render_frame(&facts, started.elapsed(), spinner_step, cached_width, plan.color);
        let mut state = line.lock();
        if state.stopped {
            return;
        }
        state.draw(&frame);
        if state.stopped {
            return;
        }
        spinner_step = spinner_step.wrapping_add(1);
    }
}

/// Shared in-memory byte buffer for tests verifying ticker and diagnostic ordering.
#[cfg(test)]
#[derive(Clone, Default)]
pub(crate) struct SharedBuffer(Arc<Mutex<Vec<u8>>>);

#[cfg(test)]
impl SharedBuffer {
    pub(crate) fn contents(&self) -> Vec<u8> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub(crate) fn text(&self) -> String {
        String::from_utf8(self.contents()).expect("shared buffer contains UTF-8")
    }
}

#[cfg(test)]
impl Write for SharedBuffer {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).extend_from_slice(buffer);
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use urollup_core::progress::ProgressPhase;
    use urollup_core::selection::Agent;

    use super::*;

    fn plan() -> ProgressPlan {
        ProgressPlan { draw: true, color: false }
    }

    fn test_io(out: &SharedBuffer, timing: Timing) -> ProgressIo {
        ProgressIo { out: Box::new(out.clone()), timing, width: || 120 }
    }

    fn erases(bytes: &[u8]) -> usize {
        bytes.windows(ERASE_LINE.len()).filter(|window| *window == ERASE_LINE.as_bytes()).count()
    }

    fn wait_for(out: &SharedBuffer, condition: impl Fn(&[u8]) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !condition(&out.contents()) {
            assert!(Instant::now() < deadline, "ticker did not reach condition in time");
            thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn fast_run_inside_delay_writes_nothing_and_stops_immediately() {
        let progress = Progress::new();
        progress.enter(ProgressPhase::Discovering);
        let out = SharedBuffer::default();
        let timing = Timing { delay: Duration::from_secs(60), tick: Duration::from_secs(60) };
        let started = Instant::now();
        let mut ticker = Ticker::start(plan(), progress, started, test_io(&out, timing));
        ticker.stop();
        assert!(started.elapsed() < Duration::from_secs(10));
        assert!(out.contents().is_empty(), "{:?}", out.text());
        assert!(ticker.line().lock().stopped);
        assert!(!ticker.line().lock().frame_on_screen);
    }

    #[test]
    fn draws_advancing_spinner_frames_and_erases_cleanly_on_stop() {
        let progress = Progress::new();
        progress.set_agent_scope(Agent::Codex, 0, 2);
        progress.begin_decoding(10);
        progress.add_decoded(4, 4_096, 120);
        progress.enter(ProgressPhase::Decoding);

        let out = SharedBuffer::default();
        let timing = Timing { delay: Duration::ZERO, tick: Duration::from_millis(1) };
        let mut ticker = Ticker::start(plan(), progress, Instant::now(), test_io(&out, timing));
        wait_for(&out, |bytes| erases(bytes) >= 3);
        ticker.stop();

        let text = out.text();
        let frames: Vec<&str> = text.split(ERASE_LINE).collect();
        assert_eq!(frames[0], "");
        assert!(
            frames[1].starts_with("⠋ codex (1/2)       · Decoding    ·  40% ·  4 / 10 files"),
            "{frames:?}"
        );
        assert!(frames[2].starts_with('⠙'));
        assert!(frames[3].starts_with('⠹'));
        assert_eq!(frames[frames.len() - 1], "");
        assert!(text.ends_with(ERASE_LINE));
        assert!(!text.contains("\x1b[?25l"), "cursor is never hidden");

        // Idempotent second stop and drop.
        let snapshot = out.contents();
        ticker.stop();
        drop(ticker);
        assert_eq!(out.contents(), snapshot);
    }

    #[test]
    fn drop_erases_visible_frame_on_unwind() {
        let progress = Progress::new();
        progress.enter(ProgressPhase::Summarizing);
        let out = SharedBuffer::default();
        let timing = Timing { delay: Duration::ZERO, tick: Duration::from_millis(1) };
        let ticker = Ticker::start(plan(), progress, Instant::now(), test_io(&out, timing));
        wait_for(&out, |bytes| !bytes.is_empty());
        let line = Arc::clone(ticker.line());
        drop(ticker);
        assert!(line.lock().stopped);
        assert!(!line.lock().frame_on_screen);
        assert!(out.text().ends_with(ERASE_LINE));
    }

    struct FailsAfterOneFrame {
        accepted: SharedBuffer,
        writes: usize,
    }

    impl Write for FailsAfterOneFrame {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            if self.writes >= 1 {
                return Err(io::Error::other("stderr closed"));
            }
            self.writes += 1;
            self.accepted.write(buffer)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn failed_write_stops_ticker_silently() {
        let progress = Progress::new();
        progress.enter(ProgressPhase::Discovering);
        let accepted = SharedBuffer::default();
        let out = FailsAfterOneFrame { accepted: accepted.clone(), writes: 0 };
        let timing = Timing { delay: Duration::ZERO, tick: Duration::from_millis(1) };
        let io = ProgressIo { out: Box::new(out), timing, width: || 100 };
        let mut ticker = Ticker::start(plan(), progress, Instant::now(), io);
        wait_for(&accepted, |bytes| !bytes.is_empty());
        let deadline = Instant::now() + Duration::from_secs(10);
        while !ticker.line().lock().stopped {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(accepted.text().matches(ERASE_LINE).count(), 1);
        ticker.stop();
        assert!(!ticker.line().lock().frame_on_screen);
    }

    struct RecordingWrites(Arc<Mutex<Vec<Vec<u8>>>>);

    impl Write for RecordingWrites {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap_or_else(PoisonError::into_inner).push(buffer.to_vec());
            Ok(buffer.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn draw_emits_erase_and_frame_in_a_single_write() {
        let writes = Arc::new(Mutex::new(Vec::new()));
        let line = Line::new(Box::new(RecordingWrites(Arc::clone(&writes))));
        line.lock().draw("⠋ codex · Decoding");
        line.lock().draw("⠙ codex · Decoding");

        let recorded = writes.lock().unwrap_or_else(PoisonError::into_inner);
        assert_eq!(recorded.len(), 2);
        assert_eq!(recorded[0], format!("{ERASE_LINE}⠋ codex · Decoding").as_bytes());
        assert_eq!(recorded[1], format!("{ERASE_LINE}⠙ codex · Decoding").as_bytes());
    }

    #[test]
    fn parse_stty_size_extracts_positive_column_count() {
        assert_eq!(parse_stty_size("40 132\n"), Some(132));
        assert_eq!(parse_stty_size("24  80"), Some(80));
        assert_eq!(parse_stty_size("40 0\n"), None);
        assert_eq!(parse_stty_size("40\n"), None);
        assert_eq!(parse_stty_size("not a size"), None);
    }
}

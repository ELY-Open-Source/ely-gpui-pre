use std::{
    cell::Cell,
    sync::mpsc,
    thread::Builder,
    time::{Duration, Instant},
};

/// A recovery takes under a second; a driver whose device died may never return from it.
const HANG_LIMIT: Duration = Duration::from_secs(30);
/// Recoveries without a presented frame since end the app past both of these.
const MAX_ATTEMPTS: u32 = 60;
const MIN_SPAN: Duration = Duration::from_secs(20);
/// No window trying for this long, as while all are hidden, begins a new series.
const PAUSE: Duration = Duration::from_secs(30);
/// What the app's panic hook gets before the process ends regardless.
const LAST_WORDS: Duration = Duration::from_secs(5);

/// The attempts of every window, which share one device and take turns.
#[derive(Clone, Copy, Default)]
struct Series {
    number: u32,
    last: Option<Instant>,
}

thread_local! {
    static SERIES: Cell<Series> = Cell::default();
}

/// One window's attempts to replace a lost GPU device.
#[derive(Default)]
pub(crate) struct GpuRecovery {
    series: u32,
    attempts: u32,
    since: Option<Instant>,
}

impl GpuRecovery {
    /// Runs one attempt. Ends the process when it hangs or attempts go on without a frame.
    pub(crate) fn attempt(&mut self, recover: impl FnOnce() -> anyhow::Result<()>) {
        let mut series = SERIES.get();
        if self.is_spent(Instant::now(), &mut series) {
            end(
                Builder::new(),
                format!("the GPU was lost and {MAX_ATTEMPTS} recoveries brought no frame"),
            );
        }
        within(HANG_LIMIT, || {
            if let Err(error) = recover() {
                log::warn!("GPU recovery failed, will retry on next frame: {error}");
            }
        });
        series.last = Some(Instant::now());
        SERIES.set(series);
    }

    /// Counts an attempt at `now`, and tells whether the ones before it were enough.
    fn is_spent(&mut self, now: Instant, series: &mut Series) -> bool {
        if series
            .last
            .is_none_or(|last| now.duration_since(last) >= PAUSE)
        {
            series.number += 1;
        }
        if self.series != series.number {
            *self = Self {
                series: series.number,
                ..Self::default()
            };
        }
        let since = *self.since.get_or_insert(now);
        self.attempts += 1;
        self.attempts > MAX_ATTEMPTS && now.duration_since(since) >= MIN_SPAN
    }

    /// Forgets the attempts: a frame was presented on a device that still works.
    pub(crate) fn presented(&mut self) {
        *self = Self::default();
    }
}

/// Runs `work` on this thread, ending the process if it takes longer than `limit`.
fn within<T>(limit: Duration, work: impl FnOnce() -> T) -> T {
    let (_done, watched) = mpsc::channel::<()>();
    let watch = move || {
        if watched.recv_timeout(limit) == Err(mpsc::RecvTimeoutError::Timeout) {
            end(
                Builder::new(),
                format!("the GPU was lost and its recovery hung for {limit:?}"),
            );
        }
    };
    if Builder::new().spawn(watch).is_err() {
        // Unwatched, a hang would never end.
        std::process::abort();
    }
    work()
}

/// Aborts, once the app's panic hook has heard `reason` on a thread of `reporter`'s or had its time.
/// ElyOffice's `graphics_lost.rs` knows this end by the file name and the reason's first words.
fn end(reporter: Builder, reason: String) -> ! {
    if let Ok(told) = reporter.spawn(move || panic!("{reason}")) {
        let started = Instant::now();
        while !told.is_finished() && started.elapsed() < LAST_WORDS {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    std::process::abort()
}

#[cfg(test)]
mod tests {
    use std::{os::unix::process::ExitStatusExt as _, process::Command};

    use super::*;

    const CASE_ENV: &str = "GPUI_TEST_GPU_RECOVERY";

    /// Runs `case` in a child with the panic hook `hook`.
    fn child(case: fn(), hook: fn(&std::panic::PanicHookInfo)) -> std::process::ExitStatus {
        if std::env::var_os(CASE_ENV).is_some() {
            std::panic::set_hook(Box::new(hook));
            case();
            std::process::exit(0);
        }
        let name = std::thread::current().name().unwrap().to_owned();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &name])
            .env(CASE_ENV, "1")
            .spawn()
            .unwrap();
        let started = Instant::now();
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                return status;
            }
            if started.elapsed() > Duration::from_secs(30) {
                child.kill().unwrap();
                panic!("the process went on");
            }
            std::thread::yield_now();
        }
    }

    /// Expects an abort though the hook never returns.
    fn ends_the_process(case: fn()) {
        let status = child(case, |_| {
            loop {
                std::thread::park();
            }
        });
        assert_eq!(status.signal(), Some(libc::SIGABRT));
    }

    fn spent() -> GpuRecovery {
        SERIES.set(Series {
            number: 1,
            last: Some(Instant::now()),
        });
        GpuRecovery {
            series: 1,
            attempts: MAX_ATTEMPTS,
            since: Instant::now().checked_sub(MIN_SPAN),
        }
    }

    #[test]
    fn a_hung_recovery_ends_the_process_though_the_hook_blocks() {
        ends_the_process(|| {
            within(Duration::from_millis(50), || {
                loop {
                    std::hint::spin_loop();
                }
            })
        });
    }

    #[test]
    fn giving_up_ends_the_process_though_the_hook_blocks() {
        ends_the_process(|| spent().attempt(|| Ok(())));
    }

    /// Turns `windows` take, each `long`, until one is spent.
    fn turns(
        windows: &mut [GpuRecovery],
        now: &mut Instant,
        series: &mut Series,
        long: f32,
    ) -> usize {
        let count = windows.len();
        (0..1000)
            .take_while(|turn| {
                let spent = windows[turn % count].is_spent(*now, series);
                *now += Duration::from_secs_f32(long);
                series.last = Some(*now);
                !spent
            })
            .count()
    }

    #[test]
    fn windows_taking_slow_turns_are_no_pause() {
        let mut windows: [GpuRecovery; 3] = Default::default();
        let turns = turns(
            &mut windows,
            &mut Instant::now(),
            &mut Series::default(),
            16.,
        );
        assert_eq!(turns, 3 * MAX_ATTEMPTS as usize);
    }

    #[test]
    fn a_pause_of_every_window_gives_each_a_new_series() {
        let mut windows: [GpuRecovery; 2] = Default::default();
        let (mut now, mut series) = (Instant::now(), Series::default());
        let all = 2 * MAX_ATTEMPTS as usize;
        assert_eq!(turns(&mut windows, &mut now, &mut series, 0.35), all);
        now += PAUSE;
        assert_eq!(turns(&mut windows, &mut now, &mut series, 0.35), all);
    }

    /// Exits as the app's hook would know the end.
    fn known(info: &std::panic::PanicHookInfo) {
        let file = info.location().unwrap().file();
        let named = std::path::Path::new(file).file_name() == Some("gpu_recovery.rs".as_ref());
        let worded = info
            .payload_as_str()
            .unwrap()
            .starts_with("the GPU was lost");
        std::process::exit(if named && worded { 42 } else { 43 });
    }

    #[test]
    fn the_app_knows_a_hang_by_file_and_words() {
        let hang = || within(Duration::from_millis(50), std::thread::park);
        assert_eq!(child(hang, known).code(), Some(42));
    }

    #[test]
    fn the_app_knows_giving_up_by_file_and_words() {
        assert_eq!(child(|| spent().attempt(|| Ok(())), known).code(), Some(42));
    }

    #[test]
    fn the_process_ends_though_no_thread_can_report() {
        ends_the_process(|| end(Builder::new().stack_size(1 << 60), "unheard".into()));
    }

    #[test]
    fn a_recovery_in_time_is_left_alone() {
        assert_eq!(within(Duration::from_millis(50), || 7), 7);
        std::thread::sleep(Duration::from_millis(200));
    }

    #[test]
    fn recoveries_without_a_frame_add_up_and_a_frame_forgets_them() {
        let mut recovery = GpuRecovery::default();
        for _ in 0..3 {
            recovery.attempt(|| Ok(()));
            recovery.attempt(|| anyhow::bail!("no adapter"));
        }
        assert_eq!(recovery.attempts, 6);
        recovery.presented();
        assert!(recovery.attempts == 0 && recovery.since.is_none());
    }

    #[test]
    fn many_quick_failures_are_not_the_end() {
        let mut recovery = GpuRecovery::default();
        for _ in 0..MAX_ATTEMPTS * 2 {
            recovery.attempt(|| anyhow::bail!("no adapter"));
        }
    }
}

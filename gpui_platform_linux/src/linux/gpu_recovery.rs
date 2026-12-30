use std::{
    sync::mpsc,
    thread::Builder,
    time::{Duration, Instant},
};

/// A recovery takes under a second; a driver whose device died may never return from it.
const HANG_LIMIT: Duration = Duration::from_secs(30);
/// Recoveries without a presented frame since end the app past both of these.
const MAX_ATTEMPTS: u32 = 60;
const MIN_SPAN: Duration = Duration::from_secs(20);
/// What the app's panic hook gets before the process ends regardless.
const LAST_WORDS: Duration = Duration::from_secs(5);

/// One window's attempts to replace a lost GPU device.
#[derive(Default)]
pub(crate) struct GpuRecovery {
    attempts: u32,
    since: Option<Instant>,
}

impl GpuRecovery {
    /// Runs one attempt. Ends the process when it hangs or attempts go on without a frame.
    pub(crate) fn attempt(&mut self, recover: impl FnOnce() -> anyhow::Result<()>) {
        let since = *self.since.get_or_insert_with(Instant::now);
        self.attempts += 1;
        if self.attempts > MAX_ATTEMPTS && since.elapsed() >= MIN_SPAN {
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

    /// Runs `case` in a child whose panic hook never returns, and expects an abort.
    fn ends_the_process(case: fn()) {
        if std::env::var_os(CASE_ENV).is_some() {
            std::panic::set_hook(Box::new(|_| {
                loop {
                    std::thread::park();
                }
            }));
            return case();
        }
        let name = std::thread::current().name().unwrap().to_owned();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &name])
            .env(CASE_ENV, "1")
            .spawn()
            .unwrap();
        let started = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if started.elapsed() > Duration::from_secs(30) {
                child.kill().unwrap();
                panic!("the process went on");
            }
            std::thread::yield_now();
        };
        assert_eq!(status.signal(), Some(libc::SIGABRT));
    }

    fn spent() -> GpuRecovery {
        GpuRecovery {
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

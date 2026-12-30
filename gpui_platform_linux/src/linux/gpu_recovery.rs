use std::{sync::mpsc, time::Duration};

/// A recovery takes under a second; a driver whose device died may never return from it.
const HANG_LIMIT: Duration = Duration::from_secs(30);
/// About twenty seconds of attempts, each of which holds the main thread.
const MAX_FAILURES: u32 = 60;

/// One window's attempts to replace a lost GPU device.
#[derive(Default)]
pub(crate) struct GpuRecovery {
    failures: u32,
}

impl GpuRecovery {
    /// Runs one attempt. Ends the process when it hangs, and panics when attempts keep failing.
    pub(crate) fn attempt(&mut self, recover: impl FnOnce() -> anyhow::Result<()>) {
        match within(HANG_LIMIT, recover) {
            Ok(()) => self.failures = 0,
            Err(error) => {
                self.failures += 1;
                if self.failures >= MAX_FAILURES {
                    panic!(
                        "GPU recovery failed {} times. Last error: {error}",
                        self.failures
                    );
                }
                log::warn!("GPU recovery failed, will retry on next frame: {error}");
            }
        }
    }
}

/// Runs `work` on this thread, aborting the process if it takes longer than `limit`.
fn within<T>(limit: Duration, work: impl FnOnce() -> T) -> T {
    let (_done, watched) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        if watched.recv_timeout(limit) == Err(mpsc::RecvTimeoutError::Timeout) {
            log::error!("GPU recovery hung for {limit:?}, ending the process");
            std::process::abort();
        }
    });
    work()
}

#[cfg(test)]
mod tests {
    use std::{os::unix::process::ExitStatusExt as _, process::Command, time::Instant};

    use super::*;

    const HUNG_ENV: &str = "GPUI_TEST_HUNG_RECOVERY";

    #[test]
    fn a_hung_recovery_ends_the_process() {
        if std::env::var_os(HUNG_ENV).is_some() {
            within(Duration::from_millis(50), || {
                loop {
                    std::hint::spin_loop();
                }
            });
        }
        let name = std::thread::current().name().unwrap().to_owned();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &name])
            .env(HUNG_ENV, "1")
            .spawn()
            .unwrap();
        let started = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if started.elapsed() > Duration::from_secs(30) {
                child.kill().unwrap();
                panic!("the hung recovery went on");
            }
            std::thread::yield_now();
        };
        assert_eq!(status.signal(), Some(libc::SIGABRT));
    }

    #[test]
    fn a_recovery_in_time_is_left_alone() {
        assert_eq!(within(Duration::from_millis(50), || 7), 7);
        std::thread::sleep(Duration::from_millis(200));
    }

    #[test]
    fn a_success_forgets_earlier_failures() {
        let mut recovery = GpuRecovery::default();
        for _ in 0..3 {
            for _ in 1..MAX_FAILURES {
                recovery.attempt(|| anyhow::bail!("no adapter"));
            }
            recovery.attempt(|| Ok(()));
        }
    }

    #[test]
    #[should_panic(expected = "GPU recovery failed 60 times. Last error: no adapter")]
    fn attempts_that_keep_failing_end() {
        let mut recovery = GpuRecovery::default();
        for _ in 0..MAX_FAILURES {
            recovery.attempt(|| anyhow::bail!("no adapter"));
        }
    }
}

//! Time checks that depend on the load of other processes (ADR 0258): a test measures
//! the load of the machine by other processes while it measures its times. Up to 50 %
//! its time limits hold; above, it checks only the behaviour and says in its output
//! that the time check was left out, with the measured load.
//!
//! On Windows the load comes from the processor counters (CIM), on macOS from `top` and
//! `ps` (ADR 0298, the meter of the tests of `kb-mcp`); elsewhere it is not measured and
//! the limits hold.

#[cfg(any(windows, target_os = "macos"))]
use std::process::Command;
use std::time::{Duration, Instant};

#[cfg(target_os = "macos")]
use meter_macos::Meter;
#[cfg(not(any(windows, target_os = "macos")))]
use meter_none::Meter;
#[cfg(windows)]
use meter_windows::Meter;

/// Load of other processes up to which the time limits hold, in percent of the machine.
pub const LOAD_LIMIT: f64 = 50.0;

/// Upper bound of a wait in a test whose time limit may be left out, so that it never
/// hangs (README, ADR 0258).
pub const HANG: Duration = Duration::from_secs(120);

#[cfg(windows)]
mod meter_windows {
    use super::*;

    /// CPU counters of the machine and of this process, in units of 100 ns.
    #[derive(Debug, Clone, Copy)]
    struct Sample {
        /// Idle time of the average processor (`PercentProcessorTime` of `_Total`, raw).
        idle: f64,
        /// Time stamp of the counters.
        stamp: f64,
        /// Processor time of this process, all threads.
        own: f64,
    }

    /// Reads the counters through PowerShell (CIM, names not localised). `None` if that
    /// fails.
    fn sample() -> Option<Sample> {
        let script = format!(
            "$p = Get-CimInstance Win32_PerfRawData_PerfOS_Processor -Filter \"Name='_Total'\"; \
         $o = (Get-Process -Id {}).TotalProcessorTime.Ticks; \
         \"$($p.PercentProcessorTime) $($p.Timestamp_Sys100NS) $o\"",
            std::process::id()
        );
        let output = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&output.stdout);
        let mut values = text.split_whitespace().map(|v| v.parse::<f64>().ok());
        Some(Sample {
            idle: values.next()??,
            stamp: values.next()??,
            own: values.next()??,
        })
    }

    /// Measures the load of other processes between [`Meter::start`] and
    /// [`Meter::foreign_load`].
    pub struct Meter {
        start: Option<Sample>,
    }

    impl Meter {
        pub fn start() -> Self {
            Self { start: sample() }
        }

        /// The load of other processes since the start, in percent of the machine.
        pub fn foreign_load(self) -> Option<f64> {
            let (start, end) = (self.start?, sample()?);
            let span = end.stamp - start.stamp;
            if span <= 0.0 {
                return None;
            }
            let total = (1.0 - (end.idle - start.idle) / span) * 100.0;
            let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
            let own = (end.own - start.own) / span / cores * 100.0;
            Some((total - own).clamp(0.0, 100.0))
        }
    }
}

/// macOS has no machine-wide CPU counter on the command line: a thread asks `top` for
/// the load of the last second, again and again until the end, and the processor time
/// of this process (`ps`) over the same span is taken off.
#[cfg(target_os = "macos")]
mod meter_macos {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread::JoinHandle;

    /// Busy share of the machine in percent over one second (`top`, last sample).
    fn busy_last_second() -> Option<f64> {
        let output = Command::new("top")
            .args(["-l", "2", "-n", "0", "-s", "1"])
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&output.stdout);
        // "CPU usage: 12.53% user, 7.76% sys, 79.70% idle"; the first sample has no span.
        let line = text
            .lines()
            .filter(|l| l.starts_with("CPU usage:"))
            .nth(1)?;
        let idle = line.split(',').find(|part| part.contains("idle"))?;
        let idle: f64 = idle
            .trim()
            .trim_end_matches("idle")
            .trim()
            .trim_end_matches('%')
            .parse()
            .ok()?;
        Some(100.0 - idle)
    }

    /// Processor time of this process in seconds (`ps -o time=`, `[[dd-]hh:]mm:ss.cc`).
    fn own_seconds() -> Option<f64> {
        let output = Command::new("ps")
            .args(["-o", "time=", "-p", &std::process::id().to_string()])
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&output.stdout);
        let (days, clock) = match text.trim().split_once('-') {
            Some((days, clock)) => (days.parse::<f64>().ok()?, clock.to_owned()),
            None => (0.0, text.trim().to_owned()),
        };
        let mut seconds = 0.0;
        for part in clock.split(':') {
            seconds = seconds * 60.0 + part.parse::<f64>().ok()?;
        }
        Some(days * 86_400.0 + seconds)
    }

    pub struct Meter {
        stop: Arc<AtomicBool>,
        sampler: JoinHandle<Vec<f64>>,
        own: Option<f64>,
        started: Instant,
    }

    impl Meter {
        pub fn start() -> Self {
            let stop = Arc::new(AtomicBool::new(false));
            let stop_sampler = Arc::clone(&stop);
            let own = own_seconds();
            let started = Instant::now();
            let sampler = std::thread::spawn(move || {
                let mut samples = Vec::new();
                loop {
                    if let Some(busy) = busy_last_second() {
                        samples.push(busy);
                    }
                    if stop_sampler.load(Ordering::SeqCst) {
                        break samples;
                    }
                }
            });
            Self {
                stop,
                sampler,
                own,
                started,
            }
        }

        /// The load of other processes since the start, in percent of the machine: the mean
        /// of the samples of `top` minus the share of this process.
        pub fn foreign_load(self) -> Option<f64> {
            self.stop.store(true, Ordering::SeqCst);
            let samples = self.sampler.join().ok()?;
            let span = self.started.elapsed().as_secs_f64();
            let own = own_seconds()? - self.own?;
            if samples.is_empty() || span <= 0.0 {
                return None;
            }
            let total = samples.iter().sum::<f64>() / samples.len() as f64;
            let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
            let own = own / span / cores * 100.0;
            Some((total - own).clamp(0.0, 100.0))
        }
    }
}

/// Other platforms: the load is not measured, the limits hold.
#[cfg(not(any(windows, target_os = "macos")))]
mod meter_none {
    pub struct Meter;

    impl Meter {
        pub fn start() -> Self {
            Self
        }

        pub fn foreign_load(self) -> Option<f64> {
            None
        }
    }
}

/// The time checks of one test: times with their limits, decided at the end by the
/// load of other processes meanwhile.
pub struct TimeChecks {
    name: &'static str,
    meter: Meter,
    checks: Vec<(String, Duration, Duration)>,
}

impl TimeChecks {
    /// Starts measuring the load.
    pub fn start(name: &'static str) -> Self {
        Self {
            name,
            meter: Meter::start(),
            checks: Vec::new(),
        }
    }

    /// Notes a measured time and its limit.
    pub fn record(&mut self, what: &str, took: Duration, limit: Duration) {
        self.checks.push((what.to_owned(), took, limit));
    }

    /// Waits until `check` holds, at most [`HANG`]; notes the time against `limit`.
    /// Returns `false` if it never held.
    pub fn wait_for(
        &mut self,
        what: &str,
        limit: Duration,
        mut check: impl FnMut() -> bool,
    ) -> bool {
        let start = Instant::now();
        while start.elapsed() < HANG {
            if check() {
                self.record(what, start.elapsed(), limit);
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    }

    /// Checks the times against their limits if the load of other processes was at most
    /// [`LOAD_LIMIT`]; otherwise says that the time check was left out.
    pub fn finish(self) {
        let load = self.meter.foreign_load();
        let times: Vec<String> = self
            .checks
            .iter()
            .map(|(what, took, limit)| format!("{what} {took:?} (limit {limit:?})"))
            .collect();
        match load {
            Some(load) if load > LOAD_LIMIT => println!(
                "{}: time check left out, load of other processes {load:.0} % > {LOAD_LIMIT:.0} %: {}",
                self.name,
                times.join(", ")
            ),
            _ => {
                let load = load.map_or("not measured".to_owned(), |l| format!("{l:.0} %"));
                println!(
                    "{}: time check, load of other processes {load}: {}",
                    self.name,
                    times.join(", ")
                );
                for (what, took, limit) in &self.checks {
                    assert!(
                        took <= limit,
                        "{}: {what} took {took:?}, limit {limit:?}",
                        self.name
                    );
                }
            }
        }
    }
}

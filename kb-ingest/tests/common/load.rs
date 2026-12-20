//! Time checks that depend on the load of other processes (ADR 0258): a test measures
//! the load of the machine by other processes while it measures its times. Up to 50 %
//! its time limits hold; above, it checks only the behaviour and says in its output
//! that the time check was left out, with the measured load.

use std::process::Command;
use std::time::{Duration, Instant};

/// Load of other processes up to which the time limits hold, in percent of the machine.
pub const LOAD_LIMIT: f64 = 50.0;

/// Upper bound of a wait in a test whose time limit may be left out, so that it never
/// hangs (README, ADR 0258).
pub const HANG: Duration = Duration::from_secs(120);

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

/// The time checks of one test: waits and times with their limits, decided at the end
/// by the load of other processes meanwhile.
pub struct TimeChecks {
    name: &'static str,
    start: Option<Sample>,
    checks: Vec<(String, Duration, Duration)>,
}

impl TimeChecks {
    /// Starts measuring the load.
    pub fn start(name: &'static str) -> Self {
        Self {
            name,
            start: sample(),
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

    /// The load of other processes since the start, in percent of the machine.
    fn foreign_load(&self) -> Option<f64> {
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

    /// Checks the times against their limits if the load of other processes was at most
    /// [`LOAD_LIMIT`]; otherwise says that the time check was left out.
    pub fn finish(self) {
        let load = self.foreign_load();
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

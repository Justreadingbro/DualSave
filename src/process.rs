use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use sysinfo::{Pid, System};

pub trait ProcessProbe: Send + Sync {
    fn running_matches(&self, names: &[String]) -> Vec<String>;
    fn pid_alive(&self, pid: u32) -> bool;
}

pub struct SysProbe;

impl ProcessProbe for SysProbe {
    fn running_matches(&self, names: &[String]) -> Vec<String> {
        let mut sys = System::new();
        sys.refresh_processes();
        let mut found: Vec<String> = sys
            .processes()
            .values()
            .map(|p| p.name().to_string())
            .filter(|n| names.iter().any(|w| w.eq_ignore_ascii_case(n)))
            .collect();
        found.sort();
        found.dedup();
        found
    }

    fn pid_alive(&self, pid: u32) -> bool {
        let mut sys = System::new();
        sys.refresh_processes();
        sys.process(Pid::from_u32(pid)).is_some()
    }
}

pub struct Monitor {
    running: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
}

impl Monitor {
    pub fn spawn(
        names: Vec<String>,
        probe: Arc<dyn ProcessProbe>,
        notify: Box<dyn Fn() + Send + 'static>,
    ) -> Self {
        let running = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let (r, s) = (running.clone(), stop.clone());
        std::thread::spawn(move || {
            let mut first = true;
            while !s.load(Ordering::Relaxed) {
                let now = !probe.running_matches(&names).is_empty();
                let previous = r.swap(now, Ordering::Relaxed);
                if previous != now || first {
                    notify();
                    first = false;
                }
                for _ in 0..20 {
                    if s.load(Ordering::Relaxed) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        });
        Self { running, stop }
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

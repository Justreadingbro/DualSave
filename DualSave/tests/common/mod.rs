#![allow(dead_code)]

use dualsave::config::AppConfig;
use dualsave::context::GameContext;
use dualsave::games::{GameAdapter, Gta5Legacy};
use dualsave::process::ProcessProbe;
use dualsave::storage::AppPaths;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tempfile::TempDir;

pub struct FakeProbe {
    pub running: Arc<AtomicBool>,
}

impl ProcessProbe for FakeProbe {
    fn running_matches(&self, _names: &[String]) -> Vec<String> {
        if self.running.load(Ordering::SeqCst) {
            vec!["GTA5.exe".to_string()]
        } else {
            Vec::new()
        }
    }

    fn pid_alive(&self, pid: u32) -> bool {
        pid == std::process::id()
    }
}

pub struct Env {
    pub tmp: TempDir,
    pub ctx: GameContext,
    pub target: PathBuf,
    pub running: Arc<AtomicBool>,
}

pub const IDENTITY: &str = "ABCD1234";

pub fn env() -> Env {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path().join("appdata");
    let target = tmp.path().join("Profiles").join(IDENTITY);
    fs::create_dir_all(&target).unwrap();
    let paths = AppPaths::new(root);
    paths.ensure_dirs().unwrap();
    let running = Arc::new(AtomicBool::new(false));
    let probe = Arc::new(FakeProbe {
        running: running.clone(),
    });
    let adapter: Arc<dyn GameAdapter> = Arc::new(Gta5Legacy::new());
    let ctx = GameContext::new(paths, adapter, probe, &AppConfig::default());
    ctx.set_target(&target).unwrap();
    Env {
        tmp,
        ctx,
        target,
        running,
    }
}

pub fn write_saves(dir: &Path, files: &[(&str, &str)]) {
    fs::create_dir_all(dir).unwrap();
    for (name, content) in files {
        fs::write(dir.join(name), content).unwrap();
    }
}

pub fn clear_saves(dir: &Path) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        if entry.file_name().to_string_lossy().starts_with("SGTA") {
            fs::remove_file(entry.path()).unwrap();
        }
    }
}

pub fn read_set(dir: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("SGTA") {
            out.insert(name, fs::read_to_string(entry.path()).unwrap());
        }
    }
    out
}

pub fn work_dirs(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.starts_with(".dualsave-"))
        .collect()
}

pub fn set(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

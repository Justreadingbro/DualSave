use crate::fsutil::safe_file_name;
use chrono::{DateTime, Utc};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub enum LauncherKind {
    Steam { app_id: u32 },
    Rockstar,
    Epic { app_name: String },
    Gog { game_id: String },
    Xbox { package_family: String },
    Executable { path: PathBuf },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IsolationStrategy {
    SwapFiles,
}

#[derive(Clone, Debug)]
pub struct GameAction {
    pub program: String,
    pub args: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct SaveRules {
    pub prefix: String,
    pub max_file_bytes: u64,
    pub allowed_extensions: Vec<String>,
}

impl SaveRules {
    pub fn matches(&self, name: &str) -> bool {
        if safe_file_name(name).is_err() {
            return false;
        }
        if !name
            .to_ascii_uppercase()
            .starts_with(&self.prefix.to_ascii_uppercase())
        {
            return false;
        }
        if self.allowed_extensions.is_empty() {
            return true;
        }
        match Path::new(name).extension().and_then(|e| e.to_str()) {
            Some(ext) => self
                .allowed_extensions
                .iter()
                .any(|a| a.eq_ignore_ascii_case(ext)),
            None => false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct GameDefinition {
    pub id: String,
    pub name: String,
    pub launcher: LauncherKind,
    pub process_names: Vec<String>,
    pub executable_name: Option<String>,
    pub save_rules: SaveRules,
    pub config_paths: Vec<PathBuf>,
    pub mod_config_paths: Vec<PathBuf>,
    pub isolation: IsolationStrategy,
    pub pre_launch: Vec<GameAction>,
    pub post_exit: Vec<GameAction>,
}

pub trait GameAdapter: Send + Sync {
    fn definition(&self) -> &GameDefinition;
    fn discover_save_roots(&self) -> Vec<PathBuf>;
    fn discover_install(&self) -> Option<PathBuf>;
    fn identity_of(&self, save_dir: &Path) -> Option<String> {
        save_dir
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_string())
    }
}

pub struct Gta5Legacy {
    definition: GameDefinition,
}

impl Gta5Legacy {
    pub const ID: &'static str = "gta5-legacy";
    pub const STEAM_APP_ID: u32 = 271590;

    pub fn new() -> Self {
        Self {
            definition: GameDefinition {
                id: Self::ID.to_string(),
                name: "Grand Theft Auto V Legacy".to_string(),
                launcher: LauncherKind::Steam {
                    app_id: Self::STEAM_APP_ID,
                },
                process_names: vec!["GTA5.exe".to_string()],
                executable_name: Some("GTA5.exe".to_string()),
                save_rules: SaveRules {
                    prefix: "SGTA".to_string(),
                    max_file_bytes: 64 * 1024 * 1024,
                    allowed_extensions: Vec::new(),
                },
                config_paths: Vec::new(),
                mod_config_paths: Vec::new(),
                isolation: IsolationStrategy::SwapFiles,
                pre_launch: Vec::new(),
                post_exit: Vec::new(),
            },
        }
    }
}

impl Default for Gta5Legacy {
    fn default() -> Self {
        Self::new()
    }
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from)
}

impl GameAdapter for Gta5Legacy {
    fn definition(&self) -> &GameDefinition {
        &self.definition
    }

    fn discover_save_roots(&self) -> Vec<PathBuf> {
        let mut documents = Vec::new();
        if let Some(home) = env_path("USERPROFILE") {
            documents.push(home.join("Documents"));
            documents.push(home.join("OneDrive").join("Documents"));
        }
        if let Some(one_drive) = env_path("OneDrive") {
            documents.push(one_drive.join("Documents"));
        }
        let mut roots: Vec<PathBuf> = documents
            .into_iter()
            .map(|d| d.join("Rockstar Games").join("GTA V").join("Profiles"))
            .filter(|p| p.is_dir())
            .collect();
        roots.sort();
        roots.dedup();
        roots
    }

    fn discover_install(&self) -> Option<PathBuf> {
        let mut candidates = Vec::new();
        for var in ["ProgramFiles(x86)", "ProgramFiles"] {
            if let Some(base) = env_path(var) {
                candidates.push(
                    base.join("Steam")
                        .join("steamapps")
                        .join("common")
                        .join("Grand Theft Auto V"),
                );
            }
        }
        for drive in ['C', 'D', 'E', 'F', 'G', 'H'] {
            let root = PathBuf::from(format!("{drive}:\\"));
            candidates.push(
                root.join("SteamLibrary")
                    .join("steamapps")
                    .join("common")
                    .join("Grand Theft Auto V"),
            );
            candidates.push(
                root.join("Steam")
                    .join("steamapps")
                    .join("common")
                    .join("Grand Theft Auto V"),
            );
        }
        let exe = self.definition.executable_name.clone()?;
        candidates.into_iter().find(|c| c.join(&exe).is_file())
    }
}

#[derive(Clone, Debug)]
pub struct RockstarProfileDir {
    pub id: String,
    pub path: PathBuf,
    pub save_files: usize,
    pub modified: Option<DateTime<Utc>>,
}

pub fn discover_profile_dirs(roots: &[PathBuf], rules: &SaveRules) -> Vec<RockstarProfileDir> {
    let mut found = Vec::new();
    for root in roots {
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() || !meta.is_dir() {
                continue;
            }
            let Some(id) = path.file_name().and_then(|n| n.to_str()).map(String::from) else {
                continue;
            };
            let mut save_files = 0usize;
            let mut newest: Option<std::time::SystemTime> = None;
            if let Ok(inner) = fs::read_dir(&path) {
                for file in inner.flatten() {
                    let name = file.file_name().to_string_lossy().to_string();
                    if !rules.matches(&name) {
                        continue;
                    }
                    save_files += 1;
                    if let Ok(modified) = file.metadata().and_then(|m| m.modified()) {
                        newest = Some(match newest {
                            Some(current) if current > modified => current,
                            _ => modified,
                        });
                    }
                }
            }
            found.push(RockstarProfileDir {
                id,
                path,
                save_files,
                modified: newest.map(DateTime::<Utc>::from),
            });
        }
    }
    found.sort_by(|a, b| a.id.cmp(&b.id));
    found.dedup_by(|a, b| a.path == b.path);
    found
}

pub struct GameRegistry {
    adapters: Vec<Arc<dyn GameAdapter>>,
}

impl GameRegistry {
    pub fn builtin() -> Self {
        Self {
            adapters: vec![Arc::new(Gta5Legacy::new())],
        }
    }

    pub fn register(&mut self, adapter: Arc<dyn GameAdapter>) {
        self.adapters.push(adapter);
    }

    pub fn all(&self) -> &[Arc<dyn GameAdapter>] {
        &self.adapters
    }

    pub fn get(&self, id: &str) -> Option<Arc<dyn GameAdapter>> {
        self.adapters
            .iter()
            .find(|a| a.definition().id == id)
            .cloned()
    }
}

use crate::error::{DualSaveError, Result};
use crate::games::{GameAction, GameDefinition, LauncherKind};
use std::path::PathBuf;
use std::process::Command;

pub trait Launcher: Send + Sync {
    fn describe(&self) -> String;
    fn launch(&self) -> Result<()>;
}

pub struct SteamLauncher {
    pub app_id: u32,
}

impl Launcher for SteamLauncher {
    fn describe(&self) -> String {
        format!("Steam (App ID {})", self.app_id)
    }

    fn launch(&self) -> Result<()> {
        open_uri(&format!("steam://rungameid/{}", self.app_id))
    }
}

pub struct ExecutableLauncher {
    pub label: String,
    pub path: PathBuf,
}

impl Launcher for ExecutableLauncher {
    fn describe(&self) -> String {
        format!("{} ({})", self.label, self.path.display())
    }

    fn launch(&self) -> Result<()> {
        if !self.path.is_file() {
            return Err(DualSaveError::Other(format!(
                "executable not found: {}",
                self.path.display()
            )));
        }
        let mut command = Command::new(&self.path);
        if let Some(parent) = self.path.parent() {
            command.current_dir(parent);
        }
        command.spawn().map(|_| ()).map_err(|e| {
            DualSaveError::Other(format!("could not start {}: {e}", self.path.display()))
        })
    }
}

#[cfg(windows)]
fn open_uri(uri: &str) -> Result<()> {
    use std::os::windows::process::CommandExt;
    Command::new("cmd")
        .args(["/C", "start", "", uri])
        .creation_flags(0x0800_0000)
        .spawn()
        .map(|_| ())
        .map_err(|e| DualSaveError::Other(format!("could not open {uri}: {e}")))
}

#[cfg(not(windows))]
fn open_uri(uri: &str) -> Result<()> {
    Command::new("xdg-open")
        .arg(uri)
        .spawn()
        .map(|_| ())
        .map_err(|e| DualSaveError::Other(format!("could not open {uri}: {e}")))
}

fn rockstar_launcher_path() -> Option<PathBuf> {
    ["ProgramFiles", "ProgramFiles(x86)"]
        .iter()
        .filter_map(|v| std::env::var_os(v).map(PathBuf::from))
        .map(|b| {
            b.join("Rockstar Games")
                .join("Launcher")
                .join("Launcher.exe")
        })
        .find(|p| p.is_file())
}

pub fn describe_kind(kind: &LauncherKind) -> String {
    match kind {
        LauncherKind::Steam { app_id } => format!("Steam (App ID {app_id})"),
        LauncherKind::Rockstar => "Rockstar Games Launcher".to_string(),
        LauncherKind::Epic { app_name } => format!("Epic Games ({app_name})"),
        LauncherKind::Gog { game_id } => format!("GOG Galaxy ({game_id})"),
        LauncherKind::Xbox { package_family } => format!("Xbox app ({package_family})"),
        LauncherKind::Executable { path } => format!("Executable ({})", path.display()),
    }
}

pub fn launcher_for(definition: &GameDefinition) -> Result<Box<dyn Launcher>> {
    match &definition.launcher {
        LauncherKind::Steam { app_id } => Ok(Box::new(SteamLauncher { app_id: *app_id })),
        LauncherKind::Rockstar => {
            let path = rockstar_launcher_path().ok_or_else(|| {
                DualSaveError::Other("Rockstar Games Launcher was not found".to_string())
            })?;
            Ok(Box::new(ExecutableLauncher {
                label: "Rockstar Games Launcher".to_string(),
                path,
            }))
        }
        LauncherKind::Executable { path } => Ok(Box::new(ExecutableLauncher {
            label: definition.name.clone(),
            path: path.clone(),
        })),
        other => Err(DualSaveError::Other(format!(
            "{} support is not implemented yet",
            describe_kind(other)
        ))),
    }
}

pub fn run_actions(actions: &[GameAction]) -> Result<()> {
    for action in actions {
        let status = Command::new(&action.program)
            .args(&action.args)
            .status()
            .map_err(|e| DualSaveError::Other(format!("could not run {}: {e}", action.program)))?;
        if !status.success() {
            return Err(DualSaveError::Other(format!(
                "{} exited with {status}",
                action.program
            )));
        }
    }
    Ok(())
}

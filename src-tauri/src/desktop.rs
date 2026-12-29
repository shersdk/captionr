//! Desktop-entry helpers for XDG desktop portals.
//!
//! The GlobalShortcuts portal identifies unsandboxed applications by their
//! desktop file name. A `.deb` install ships that file, but AppImages and
//! development builds do not, so make sure a hidden user-level entry exists
//! before the portal is asked to bind a shortcut.

use std::path::{Path, PathBuf};

fn quote_exec(path: &Path) -> String {
    let value = path.to_string_lossy();
    let needs_quotes = value
        .chars()
        .any(|character| character.is_whitespace() || "\"`$\\".contains(character));
    if !needs_quotes {
        return value.into_owned();
    }
    let escaped = value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('`', "\\`")
        .replace('$', "\\$");
    format!("\"{escaped}\"")
}

fn entry_contents(path: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Captionr\nComment=Real-time, on-device captions\nExec={}\nIcon=captionr\nTerminal=false\nCategories=Utility;\nStartupWMClass=captionr\nNoDisplay=true\n",
        quote_exec(path)
    )
}

fn user_data_home() -> Option<PathBuf> {
    if let Some(value) = std::env::var_os("XDG_DATA_HOME")
        && !value.is_empty()
    {
        return Some(PathBuf::from(value));
    }
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
}

fn system_data_dirs() -> Vec<PathBuf> {
    std::env::var("XDG_DATA_DIRS")
        .unwrap_or_else(|_| "/usr/local/share:/usr/share".into())
        .split(':')
        .filter(|entry| !entry.is_empty())
        .map(PathBuf::from)
        .collect()
}

fn entry_exists(data_home: &Path, data_dirs: &[PathBuf], file_name: &str) -> bool {
    data_home.join("applications").join(file_name).is_file()
        || data_dirs
            .iter()
            .any(|dir| dir.join("applications").join(file_name).is_file())
}

fn write_entry(data_home: &Path, file_name: &str, launcher: &Path) -> std::io::Result<PathBuf> {
    let applications = data_home.join("applications");
    std::fs::create_dir_all(&applications)?;
    let destination = applications.join(file_name);
    let temporary = applications.join(format!(".{file_name}.tmp-{}", std::process::id()));
    std::fs::write(&temporary, entry_contents(launcher))?;
    std::fs::rename(&temporary, &destination)?;
    Ok(destination)
}

fn refresh_desktop_database(applications: &Path) {
    match std::process::Command::new("update-desktop-database")
        .arg(applications)
        .output()
    {
        Ok(output) if output.status.success() => {}
        Ok(output) => log::debug!(
            "update-desktop-database failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ),
        Err(error) => log::debug!("update-desktop-database unavailable: {error}"),
    }
}

/// Make sure a desktop file named after `identifier` exists where the portal
/// can find it. Returns the newly written path when one was installed.
pub fn ensure_portal_desktop_entry(identifier: &str) -> Result<Option<PathBuf>, String> {
    if !cfg!(target_os = "linux") {
        return Ok(None);
    }
    let data_home = user_data_home().ok_or_else(|| "no user data directory".to_string())?;
    let data_dirs = system_data_dirs();
    let file_name = format!("{identifier}.desktop");
    if entry_exists(&data_home, &data_dirs, &file_name) {
        return Ok(None);
    }
    let launcher = std::env::var_os("APPIMAGE")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok())
        .ok_or_else(|| "could not determine the Captionr executable".to_string())?;
    let path = write_entry(&data_home, &file_name, &launcher)
        .map_err(|error| format!("could not install a desktop entry: {error}"))?;
    refresh_desktop_database(&data_home.join("applications"));
    log::info!("installed portal desktop entry at {}", path.display());
    Ok(Some(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_paths_for_desktop_exec() {
        assert_eq!(
            quote_exec(Path::new("/usr/bin/captionr")),
            "/usr/bin/captionr"
        );
        assert_eq!(
            quote_exec(Path::new("/home/me/My Apps/captionr")),
            "\"/home/me/My Apps/captionr\""
        );
        assert_eq!(
            quote_exec(Path::new("/home/me/a$b`c\"d")),
            "\"/home/me/a\\$b\\`c\\\"d\""
        );
    }

    #[test]
    fn installs_a_hidden_entry_only_when_missing() {
        let root =
            std::env::temp_dir().join(format!("captionr-desktop-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let data_home = root.join("data");
        let system = root.join("system");
        std::fs::create_dir_all(system.join("applications")).unwrap();
        let identifier = "io.github.test.captionr";
        let file_name = format!("{identifier}.desktop");
        let launcher = Path::new("/opt/Test App/captionr");

        assert!(!entry_exists(
            &data_home,
            std::slice::from_ref(&system),
            &file_name
        ));
        let path = write_entry(&data_home, &file_name, launcher).unwrap();
        assert_eq!(path, data_home.join("applications").join(&file_name));
        let contents = std::fs::read_to_string(&path).unwrap();
        assert!(contents.contains("Exec=\"/opt/Test App/captionr\""));
        assert!(contents.contains("NoDisplay=true"));
        assert!(entry_exists(&data_home, &[], &file_name));

        let _ = std::fs::remove_dir_all(&root);
    }
}

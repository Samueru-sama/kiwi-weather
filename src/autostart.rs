//! "Start on Login": an XDG autostart entry that starts the app hidden, with `--background`.

use std::{fs, io, path::Path, path::PathBuf};

fn file(config: &Path) -> PathBuf {
    config.join("autostart").join(format!("{}.desktop", crate::APP_ID))
}

/// The program to start. From an AppImage that is the AppImage file, since its mount
/// point changes on every run. `APPIMAGE` alone isn't proof: a terminal inside another
/// AppImage (an editor, say) passes on that one's, so our binary must be inside `APPDIR`.
fn program() -> io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    Ok(match (std::env::var_os("APPIMAGE"), std::env::var_os("APPDIR")) {
        (Some(image), Some(dir)) if exe.starts_with(&dir) => PathBuf::from(image),
        _ => exe,
    })
}

/// Write or remove the entry in `config` (the XDG config folder). Writing again refreshes the
/// program path, for an AppImage that has moved.
pub fn set(config: &Path, on: bool) -> io::Result<()> {
    let path = file(config);
    if !on {
        return match fs::remove_file(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(path, entry(&program()?))
}

fn entry(program: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName={}\nExec={} --background\nIcon={}\nX-GNOME-Autostart-enabled=true\n",
        crate::APP_NAME,
        exec_quote(program),
        crate::APP_ID
    )
}

/// Quote a path for the Exec key. Per the desktop entry spec, `"`, `` ` ``, `$` and `\` are
/// escaped inside quotes, then string escaping doubles every backslash, and `%` doubles.
fn exec_quote(p: &Path) -> String {
    let mut quoted = String::new();
    for c in p.to_string_lossy().chars() {
        match c {
            '"' | '`' | '$' | '\\' => {
                quoted.push_str("\\\\");
                if c == '\\' {
                    quoted.push_str("\\\\");
                } else {
                    quoted.push(c);
                }
            }
            '%' => quoted.push_str("%%"),
            c => quoted.push(c),
        }
    }
    format!("\"{quoted}\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_quoted_for_exec() {
        assert_eq!(exec_quote(Path::new("/home/a/Applications/Kiwi Weather")), r#""/home/a/Applications/Kiwi Weather""#);
        assert_eq!(exec_quote(Path::new("/x/$y/50%")), r#""/x/\\$y/50%%""#);
        assert_eq!(exec_quote(Path::new(r"/x\y")), r#""/x\\\\y""#);
    }

    #[test]
    fn entry_is_written_and_removed() {
        let dir = std::env::temp_dir().join(format!("kiwi-autostart-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        set(&dir, true).unwrap();
        let text = fs::read_to_string(file(&dir)).unwrap();
        assert!(text.contains(" --background\n") && text.contains("Name=Kiwi Weather"));
        set(&dir, false).unwrap();
        assert!(!file(&dir).exists());
        set(&dir, false).unwrap();
        let _ = fs::remove_dir_all(&dir);
    }
}

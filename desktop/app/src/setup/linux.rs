//! Linux: the program installs itself for you alone, as the Windows one does, with no
//! administrator: itself in `~/.local/share/ssheesh/ssheesh`, an entry with the logo in the
//! applications menu, and `ssheesh` in `~/.local/bin`. Updates then replace the installed copy
//! (`update::swap`), and the copy you downloaded stays a portable one.
//!
//! - **`ssheesh-<v>-linux-x64-setup`**, the program under its installer's name, asks in the
//!   setup window ("Install") and opens the installed app.
//! - **`ssheesh --install`** does the same from a terminal, and says each step there.
//! - **`ssheesh --uninstall`** takes the program, its menu entry, its icon and its link away;
//!   your settings, servers and keys stay.
//!
//! The places follow the XDG base directories (`$XDG_DATA_HOME`, else `~/.local/share`). The
//! steps are plain functions on paths, so they're tested on any system.

use std::path::{Path, PathBuf};

/// The logo the menu shows, 256 pixels square.
pub const ICON: &[u8] = include_bytes!("../../linux/ssheesh.png");

/// The menu entry's file name: the app's id, as the desktop names it.
pub const DESKTOP_FILE: &str = "io.github.footprintsntrails.ssheesh.desktop";

/// Where an install puts things, under one home.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Places {
    /// `~/.local/share/ssheesh`: the program lives here.
    pub dir: PathBuf,
    pub program: PathBuf,
    pub entry: PathBuf,
    pub icon: PathBuf,
    /// `~/.local/bin/ssheesh`, a link to the program.
    pub link: PathBuf,
}

impl Places {
    /// The places for `home`, with `data_home` as `$XDG_DATA_HOME` says (ignored unless absolute,
    /// as the spec asks).
    pub fn of(home: &Path, data_home: Option<&Path>) -> Places {
        let data = data_home.filter(|d| d.is_absolute()).map_or_else(|| home.join(".local/share"), Path::to_path_buf);
        let dir = data.join("ssheesh");
        Places {
            program: dir.join("ssheesh"),
            dir,
            entry: data.join("applications").join(DESKTOP_FILE),
            icon: data.join("icons/hicolor/256x256/apps/ssheesh.png"),
            link: home.join(".local/bin/ssheesh"),
        }
    }

    /// This user's places, from the environment.
    pub fn here() -> Option<Places> {
        let home = std::env::var_os("HOME").map(PathBuf::from).filter(|h| h.is_absolute())?;
        let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
        Some(Places::of(&home, data.as_deref()))
    }
}

/// A path as an `Exec` key's argument: quoted, with what the spec reserves escaped, and `%`
/// doubled (the Desktop Entry Specification, "The Exec key").
pub fn exec_arg(path: &Path) -> String {
    let mut out = String::from("\"");
    for c in path.to_string_lossy().chars() {
        match c {
            '"' | '`' | '$' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '%' => out.push_str("%%"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The menu entry for the program at `program`, its icon at `icon`. A path with a line break
/// can't be written in one: `None`.
pub fn entry(program: &Path, icon: &Path) -> Option<String> {
    let lines = |p: &Path| p.to_string_lossy().contains(['\n', '\r']);
    if lines(program) || lines(icon) {
        return None;
    }
    Some(format!(
        "[Desktop Entry]\nType=Application\nVersion=1.5\nName=SSHeesh\nGenericName=SSH client\nComment=Servers, terminals and files that don't fall over\nExec={} %U\nIcon={}\nTerminal=false\nCategories=Network;RemoteAccess;System;\nKeywords=ssh;terminal;server;sftp;tmux;\nStartupWMClass=ssheesh\n",
        exec_arg(program),
        icon.to_string_lossy()
    ))
}

/// One step's words, for the window's bar or the terminal.
pub type Say<'a> = &'a dyn Fn(&str, f32);

/// Installs `from` (this program) at `p`: each file written beside its place and moved in, so
/// a copy cut short never takes the place of a whole one. `from` may be the installed program
/// itself (its entry and icon are written again).
pub fn install(from: &Path, p: &Places, say: Say) -> Result<(), String> {
    let fail = |what: &str, path: &Path, e: std::io::Error| format!("Couldn't {what} {}: {e}", path.display());
    say("Copying SSHeesh…", 0.15);
    std::fs::create_dir_all(&p.dir).map_err(|e| fail("make", &p.dir, e))?;
    if !same_file(from, &p.program) {
        let bytes = std::fs::read(from).map_err(|e| fail("read", from, e))?;
        put(&p.program, &bytes, 0o755).map_err(|e| fail("write", &p.program, e))?;
    }
    say("Adding it to your applications…", 0.6);
    put(&p.icon, ICON, 0o644).map_err(|e| fail("write", &p.icon, e))?;
    let text = entry(&p.program, &p.icon).ok_or("The folder's name has a line break in it.")?;
    put(&p.entry, text.as_bytes(), 0o644).map_err(|e| fail("write", &p.entry, e))?;
    say("Adding the ssheesh command…", 0.85);
    // Only our own link, or no file there: someone else's `ssheesh` stays.
    let ours = std::fs::read_link(&p.link).is_ok_and(|to| to == p.program);
    if ours || std::fs::symlink_metadata(&p.link).is_err() {
        if let Some(parent) = p.link.parent() {
            std::fs::create_dir_all(parent).map_err(|e| fail("make", parent, e))?;
        }
        let _ = std::fs::remove_file(&p.link);
        std::os::unix::fs::symlink(&p.program, &p.link).map_err(|e| fail("link", &p.link, e))?;
    }
    Ok(())
}

/// Takes away what [`install`] put, and nothing else: your settings stay.
pub fn uninstall(p: &Places) -> Result<(), String> {
    if std::fs::read_link(&p.link).is_ok_and(|to| to == p.program) {
        let _ = std::fs::remove_file(&p.link);
    }
    for file in [&p.entry, &p.icon, &p.program] {
        match std::fs::remove_file(file) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Couldn't remove {}: {e}", file.display())),
        }
    }
    // The folder goes if nothing else is in it (an update's leftovers are).
    let _ = std::fs::remove_dir(&p.dir);
    Ok(())
}

/// `bytes` at `path`, with `mode`: written to a new file beside it, then moved over it.
fn put(path: &Path, bytes: &[u8], mode: u32) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let parent = path.parent().ok_or_else(|| std::io::Error::other("no folder"))?;
    std::fs::create_dir_all(parent)?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let temp = parent.join(format!(".{name}.{}.new", std::process::id()));
    let _ = std::fs::remove_file(&temp);
    let written = (|| {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(mode).open(&temp)?;
        f.write_all(bytes)?;
        f.sync_all()
    })();
    match written.and_then(|()| std::fs::rename(&temp, path)) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&temp);
            Err(e)
        }
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (std::fs::metadata(a), std::fs::metadata(b)) {
        (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
        _ => false,
    }
}

/// What this start is for, on Linux: `None` for the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The installer's window.
    Window,
    /// `--install`, in a terminal.
    Install,
    Uninstall,
}

/// The role of a start of a program named `exe_name` with `args`.
pub fn role(exe_name: &str, args: &[std::ffi::OsString]) -> Option<Role> {
    match args.first().and_then(|a| a.to_str()) {
        Some("--install") => Some(Role::Install),
        Some("--uninstall") => Some(Role::Uninstall),
        None if exe_name.ends_with("-setup") => Some(Role::Window),
        _ => None,
    }
}

#[cfg(target_os = "linux")]
pub fn main(args: &[std::ffi::OsString]) -> Option<i32> {
    use sshee_ui::setup::{Phase, Progress};
    let exe = std::env::current_exe().ok()?;
    let role = role(&exe.file_name()?.to_string_lossy(), args)?;
    let Some(places) = Places::here() else {
        eprintln!("ssheesh: no home folder to install into (HOME isn't set)");
        return Some(1);
    };
    let version = env!("CARGO_PKG_VERSION");
    match role {
        Role::Install => {
            let said = |words: &str, _: f32| println!("{words}");
            match install(&exe, &places, &said) {
                Ok(()) => {
                    println!("SSHeesh {version} is installed: it's in your applications, and `ssheesh` starts it ({}).", places.program.display());
                    Some(0)
                }
                Err(e) => {
                    eprintln!("ssheesh: {e}");
                    Some(1)
                }
            }
        }
        Role::Uninstall => match uninstall(&places) {
            Ok(()) => {
                println!("SSHeesh is removed. Your settings, servers and keys are still there, for the next time.");
                Some(0)
            }
            Err(e) => {
                eprintln!("ssheesh: {e}");
                Some(1)
            }
        },
        Role::Window => {
            let installed = places.program.exists();
            let title = if installed { "Update SSHeesh" } else { "Install SSHeesh" };
            let ask = Phase::Ask {
                title: title.into(),
                about: format!("Servers, terminals and files that don't fall over. Version {version}."),
                place: Some(("For you only, no administrator needed".into(), places.dir.display().to_string())),
                choice: None,
                go: if installed { "Update" } else { "Install" }.into(),
                destructive: false,
            };
            let failed_title = if installed { "SSHeesh couldn't be updated" } else { "SSHeesh couldn't be installed" };
            sshee_ui::setup::run(
                ask,
                Box::new(move |_, progress: Progress| {
                    let shown = progress.clone();
                    let say = move |words: &str, at: f32| shown.show(Phase::Working { title: title.into(), words: words.into(), at });
                    match install(&exe, &places, &say) {
                        Ok(()) => {
                            let started = std::process::Command::new(&places.program)
                                .stdin(std::process::Stdio::null())
                                .stdout(std::process::Stdio::null())
                                .stderr(std::process::Stdio::null())
                                .spawn();
                            let line = match started {
                                Ok(_) => "It's in your applications. Opening it now…".to_owned(),
                                Err(_) => "It's in your applications.".to_owned(),
                            };
                            progress.show(Phase::Done { title: "SSHeesh is installed".into(), line, closes: true });
                        }
                        Err(line) => progress.show(Phase::Failed { title: failed_title.into(), line }),
                    }
                }),
            );
            Some(0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    #[test]
    fn the_places_follow_xdg_and_ignore_a_relative_data_home() {
        let p = Places::of(Path::new("/home/me"), None);
        assert_eq!(p.program, Path::new("/home/me/.local/share/ssheesh/ssheesh"));
        assert_eq!(p.entry, Path::new("/home/me/.local/share/applications/io.github.footprintsntrails.ssheesh.desktop"));
        assert_eq!(p.link, Path::new("/home/me/.local/bin/ssheesh"));
        assert_eq!(Places::of(Path::new("/home/me"), Some(Path::new("/data"))).program, Path::new("/data/ssheesh/ssheesh"));
        assert_eq!(Places::of(Path::new("/home/me"), Some(Path::new("data"))), p);
    }

    #[test]
    fn the_entry_quotes_its_paths_as_the_spec_says() {
        assert_eq!(exec_arg(Path::new("/home/a b/$x/100%/\"q\"")), r#""/home/a b/\$x/100%%/\"q\"""#);
        let text = entry(Path::new("/home/me/.local/share/ssheesh/ssheesh"), Path::new("/i.png")).unwrap();
        assert!(text.starts_with("[Desktop Entry]\n") && text.contains("\nExec=\"/home/me/.local/share/ssheesh/ssheesh\" %U\n") && text.contains("\nIcon=/i.png\n"));
        assert_eq!(entry(Path::new("/home/x\nExec=evil"), Path::new("/i.png")), None);
    }

    #[test]
    fn a_role_comes_from_the_flag_or_the_installers_name() {
        let none: [OsString; 0] = [];
        assert_eq!(role("ssheesh", &none), None);
        assert_eq!(role("ssheesh-1.1.0-linux-x64-setup", &none), Some(Role::Window));
        assert_eq!(role("ssheesh", &[OsString::from("--install")]), Some(Role::Install));
        assert_eq!(role("ssheesh", &[OsString::from("--uninstall")]), Some(Role::Uninstall));
        assert_eq!(role("ssheesh-1.1.0-linux-x64-setup", &[OsString::from("--demo")]), None, "the setup file can still start the demo");
    }

    #[test]
    fn installs_updates_and_uninstalls_leaving_what_isnt_its_own() {
        use std::os::unix::fs::PermissionsExt;
        let home = tempfile::tempdir().unwrap();
        let p = Places::of(home.path(), None);
        let from = home.path().join("Downloads/ssheesh-1.1.0-linux-x64-setup");
        std::fs::create_dir_all(from.parent().unwrap()).unwrap();
        std::fs::write(&from, b"\x7fELF one").unwrap();
        let steps = std::cell::RefCell::new(Vec::new());
        let say = |w: &str, _: f32| steps.borrow_mut().push(w.to_owned());
        install(&from, &p, &say).unwrap();
        assert_eq!(std::fs::read(&p.program).unwrap(), b"\x7fELF one");
        assert_eq!(std::fs::metadata(&p.program).unwrap().permissions().mode() & 0o777, 0o755);
        assert_eq!(std::fs::read_link(&p.link).unwrap(), p.program);
        assert_eq!(std::fs::read(&p.icon).unwrap(), ICON);
        assert!(std::fs::read_to_string(&p.entry).unwrap().contains("Name=SSHeesh"));
        assert_eq!(steps.borrow().len(), 3);
        // Again with a newer one; and from the installed copy itself.
        std::fs::write(&from, b"\x7fELF two").unwrap();
        install(&from, &p, &say).unwrap();
        install(&p.program.clone(), &p, &say).unwrap();
        assert_eq!(std::fs::read(&p.program).unwrap(), b"\x7fELF two");
        assert_eq!(std::fs::read_dir(&p.dir).unwrap().count(), 1, "nothing left beside it");
        // Settings beside it stay; someone else's ssheesh command stays.
        let settings = p.dir.parent().unwrap().join("sshee-settings.json");
        std::fs::write(&settings, "{}").unwrap();
        uninstall(&p).unwrap();
        assert!(!p.program.exists() && !p.entry.exists() && !p.icon.exists() && std::fs::symlink_metadata(&p.link).is_err());
        assert!(settings.exists());
        std::fs::write(&p.link, "#!/bin/sh\n").unwrap();
        install(&from, &p, &say).unwrap();
        assert_eq!(std::fs::read_to_string(&p.link).unwrap(), "#!/bin/sh\n");
        uninstall(&p).unwrap();
        assert!(p.link.exists());
    }
}

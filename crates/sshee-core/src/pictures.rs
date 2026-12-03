//! A picture on this computer's clipboard, pasted into a server's terminal: it's put in a
//! private folder in your home there, and its path is what gets pasted (an agent such as
//! Claude Code opens a picture by its path).

use crate::error::OpError;
use crate::ssh::{run_transfer_fed, RemoteRun, SshEnv, SshTarget};

/// The largest picture sent, in bytes.
pub const MAX_BYTES: usize = 20 * 1024 * 1024;

/// How long sending one may take, Tor's slow routes included.
const SENDING: std::time::Duration = std::time::Duration::from_secs(590);

/// How many days a pasted picture stays on the server. Older ones go with the next paste.
const KEPT_DAYS: u32 = 7;

/// Before the path on its line, so a login file that prints something isn't taken for it.
const MARK: &str = "sshee-picture:";

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Puts `png` on the server and says where: an absolute path with no control characters.
/// What the picture says about where it came from (`scrub`) isn't sent.
pub fn paste(t: &SshTarget, env: &SshEnv, png: Vec<u8>) -> Result<String, OpError> {
    if !png.starts_with(PNG) {
        return Err(OpError::failed("The clipboard's picture can't be read."));
    }
    if png.len() > MAX_BYTES {
        return Err(OpError::failed(format!("The picture is over {} MB.", MAX_BYTES / 1024 / 1024)));
    }
    // A picture that can't be read through for what it says of itself isn't sent as it is.
    let Some((png, _)) = crate::scrub::scrub_bytes(png) else {
        return Err(OpError::failed("The clipboard's picture can't be read."));
    };
    let name = format!("pasted-{:016x}{:016x}.png", crate::files::unguessable(), crate::files::unguessable());
    answer(run_transfer_fed(t, env, &script(&name, png.len()), png, SENDING)?, &name)
}

/// The path the script printed, or why there's none.
fn answer(run: RemoteRun, name: &str) -> Result<String, OpError> {
    let out = run.into_result()?;
    let out = String::from_utf8_lossy(&out);
    out.lines()
        .filter_map(|l| l.strip_prefix(MARK))
        .find(|p| p.starts_with('/') && p.ends_with(&format!("/{name}")) && !p.chars().any(char::is_control))
        .map(str::to_owned)
        .ok_or_else(|| OpError::failed("The server didn't say where the picture went."))
}

/// The picture comes on stdin. The folder and the file are yours alone; the file is made new
/// (set -C refuses a name that's taken by anything), and one cut short by a dropped
/// connection is removed. `name` is ours: letters, digits, "-" and ".".
fn script(name: &str, size: usize) -> String {
    format!(
        r#"umask 077; D="$HOME/.cache/ssheesh/pictures"; F="$D/{name}"
case "$HOME" in /*) ;; *) echo "The server has no home folder to put the picture in." >&2; exit 1 ;; esac
mkdir -p -- "$D" && [ ! -L "$D" ] && chmod 700 -- "$D" || {{ echo "Couldn't make a folder for the picture." >&2; exit 1; }}
find "$D" -type f -name 'pasted-*.png' -mtime +{KEPT_DAYS} -exec rm -f -- {{}} \; 2>/dev/null
(set -C; : > "$F") 2>/dev/null || {{ echo "Couldn't write the picture." >&2; exit 1; }}
cat > "$F" || {{ rm -f -- "$F"; exit 1; }}
[ $(($(wc -c < "$F"))) -eq {size} ] || {{ rm -f -- "$F"; echo "The picture didn't arrive whole." >&2; exit 1; }}
printf '%s%s\n' '{MARK}' "$F""#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(code: i32, out: &str, err: &str) -> RemoteRun {
        RemoteRun { code: Some(code), stdout: out.as_bytes().to_vec(), stderr: err.as_bytes().to_vec() }
    }

    #[test]
    fn only_a_path_of_the_picture_itself_is_taken() {
        let at = |out: &str| answer(run(0, out, ""), "pasted-1.png").ok();
        assert_eq!(at("Welcome!\nsshee-picture:/home/dev/.cache/ssheesh/pictures/pasted-1.png\n").as_deref(), Some("/home/dev/.cache/ssheesh/pictures/pasted-1.png"));
        assert_eq!(at("sshee-picture:relative/pasted-1.png\n"), None);
        assert_eq!(at("sshee-picture:/etc/passwd\n"), None, "another file");
        assert_eq!(at("sshee-picture:/x\u{1b}[201~\u{15}/pasted-1.png\n"), None, "keys in it");
        assert_eq!(at("/home/dev/pasted-1.png\n"), None, "not marked");
        assert!(answer(run(1, "", "No space left on device"), "pasted-1.png").is_err());
    }

    #[test]
    fn what_isnt_a_png_or_is_too_big_never_leaves() {
        let t = SshTarget { destination: "203.0.113.17".into(), ..SshTarget::default() };
        assert!(paste(&t, &SshEnv::default(), b"GIF89a".to_vec()).is_err());
        let mut big = PNG.to_vec();
        big.resize(MAX_BYTES + 1, 0);
        assert!(paste(&t, &SshEnv::default(), big).unwrap_err().message.contains("20 MB"));
    }

    #[cfg(unix)]
    mod in_sh {
        use super::super::*;
        use std::io::Write;
        use std::os::unix::fs::PermissionsExt;
        use std::path::{Path, PathBuf};
        use std::process::{Command, Output, Stdio};

        fn home(name: &str) -> PathBuf {
            let home = std::env::temp_dir().join(format!("sshee-pictures-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&home);
            std::fs::create_dir_all(&home).unwrap();
            home
        }

        fn sh(home: &Path, script: &str, input: &[u8]) -> Output {
            let mut child = Command::new("sh").arg("-c").arg(script).env("HOME", home).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
            let _ = child.stdin.take().unwrap().write_all(input);
            child.wait_with_output().unwrap()
        }

        #[test]
        fn the_picture_lands_in_a_private_folder_and_old_ones_go() {
            let home = home("lands");
            let dir = home.join(".cache/ssheesh/pictures");
            std::fs::create_dir_all(&dir).unwrap();
            for (name, days) in [("pasted-old.png", 30), ("pasted-new.png", 1), ("mine.png", 30)] {
                let f = std::fs::File::create(dir.join(name)).unwrap();
                f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(days * 86_400)).unwrap();
            }
            let out = sh(&home, &script("pasted-1.png", 4), b"\x89PNG");
            let run = RemoteRun { code: out.status.code(), stdout: out.stdout, stderr: out.stderr };
            let path = answer(run, "pasted-1.png").unwrap();
            assert_eq!(Path::new(&path), dir.join("pasted-1.png"));
            assert_eq!(std::fs::read(&path).unwrap(), b"\x89PNG");
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!((mode(&dir), mode(Path::new(&path))), (0o700, 0o600));
            assert!(!dir.join("pasted-old.png").exists());
            assert!(dir.join("pasted-new.png").exists() && dir.join("mine.png").exists(), "only old pasted ones go");
            std::fs::remove_dir_all(&home).unwrap();
        }

        #[test]
        fn a_cut_off_picture_is_removed_and_a_taken_name_is_left_alone() {
            let home = home("cut");
            let dir = home.join(".cache/ssheesh/pictures");
            assert!(!sh(&home, &script("pasted-1.png", 10), b"short").status.success());
            assert!(!dir.join("pasted-1.png").exists());
            // A link waiting under the name: nothing is written through it.
            std::fs::write(home.join("victim"), "as it was").unwrap();
            std::os::unix::fs::symlink(home.join("victim"), dir.join("pasted-2.png")).unwrap();
            assert!(!sh(&home, &script("pasted-2.png", 4), b"evil").status.success());
            assert_eq!(std::fs::read_to_string(home.join("victim")).unwrap(), "as it was");
            // And a folder that's a link elsewhere isn't used.
            std::fs::remove_dir_all(&dir).unwrap();
            std::fs::create_dir(home.join("elsewhere")).unwrap();
            std::os::unix::fs::symlink(home.join("elsewhere"), &dir).unwrap();
            assert!(!sh(&home, &script("pasted-3.png", 4), b"evil").status.success());
            assert!(!home.join("elsewhere/pasted-3.png").exists());
            std::fs::remove_dir_all(&home).unwrap();
        }
    }
}

//! A picture on this computer's clipboard, pasted into a server's terminal: it's put in a
//! private folder in your home there, and its path is what gets pasted (an agent such as
//! Claude Code opens a picture by its path). A text file copied (or dropped) here, `.txt` or
//! `.md`, goes the same way into a folder beside it.

use crate::error::OpError;
use crate::ssh::{run_transfer_fed, RemoteRun, SshEnv, SshTarget};

/// The largest picture sent, in bytes.
pub const MAX_BYTES: usize = 20 * 1024 * 1024;

/// How long sending one may take, Tor's slow routes included.
const SENDING: std::time::Duration = std::time::Duration::from_secs(590);

/// How many days a pasted picture or file stays on the server. Older ones go with the next
/// paste, and only SSHeesh's own (`pasted-*` in its folders).
const KEPT_DAYS: u32 = 7;

/// The largest text file sent, in bytes.
pub const MAX_TEXT_BYTES: u64 = 5 * 1024 * 1024;

/// Where pasted pictures and text files go, under `~/.cache/ssheesh`.
const PICTURES: &str = "pictures";
const FILES: &str = "files";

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
    answer(run_transfer_fed(t, env, &script(&name, png.len()), png, SENDING)?, &name, "picture")
}

/// Whether a file of this computer's may be pasted as text: a `.txt` or `.md`, by its name.
pub fn is_text_file(name: &str) -> bool {
    let ending = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    matches!(ending.as_deref(), Some("txt" | "md"))
}

/// Puts a text file (`name` as it was called here) on the server and says where: its own name
/// after an unguessable prefix, so an agent still sees what it is ("pasted-…-notes.md").
pub fn paste_text_file(t: &SshTarget, env: &SshEnv, name: &str, bytes: Vec<u8>) -> Result<String, OpError> {
    if !is_text_file(name) {
        return Err(OpError::failed("Only .txt and .md files can be pasted."));
    }
    if bytes.len() as u64 > MAX_TEXT_BYTES {
        return Err(OpError::failed(format!("The file is over {} MB.", MAX_TEXT_BYTES / 1024 / 1024)));
    }
    let name = format!("pasted-{:016x}-{}", crate::files::unguessable(), safe_name(name));
    answer(run_transfer_fed(t, env, &script_in(FILES, "pasted-*", &name, bytes.len(), "file"), bytes, SENDING)?, &name, "file")
}

/// A name that is the same word in any shell and on any server: letters and digits of any
/// script, ".", "-" and "_"; anything else (spaces, quotes, "$") becomes "_". At most 72
/// characters before the ending, which is kept.
fn safe_name(name: &str) -> String {
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let (stem, ending) = name.rsplit_once('.').unwrap_or((name, "txt"));
    let clean = |s: &str| s.chars().map(|c| if c.is_alphanumeric() || "._-".contains(c) { c } else { '_' }).collect::<String>();
    let stem: String = clean(stem).trim_start_matches(['.', '-']).chars().take(72).collect();
    let stem = if stem.is_empty() { "pasted".to_owned() } else { stem };
    format!("{stem}.{}", clean(&ending.to_ascii_lowercase()))
}

/// The path the script printed, or why there's none. `what`: "picture" or "file".
fn answer(run: RemoteRun, name: &str, what: &str) -> Result<String, OpError> {
    let out = run.into_result()?;
    let out = String::from_utf8_lossy(&out);
    out.lines()
        .filter_map(|l| l.strip_prefix(MARK))
        .find(|p| p.starts_with('/') && p.ends_with(&format!("/{name}")) && !p.chars().any(char::is_control))
        .map(str::to_owned)
        .ok_or_else(|| OpError::failed(format!("The server didn't say where the {what} went.")))
}

/// The picture's script ([`script_in`]).
fn script(name: &str, size: usize) -> String {
    script_in(PICTURES, "pasted-*.png", name, size, "picture")
}

/// What comes on stdin goes into `~/.cache/ssheesh/{folder}/{name}`. The folder and the file
/// are yours alone; the file is made new (set -C refuses a name that's taken by anything), and
/// one cut short by a dropped connection is removed. Files of the folder matching `old` (ours)
/// older than [`KEPT_DAYS`] go. `name` is ours: letters and digits, "-", "_" and ".";
/// `folder`, `old` and `what` are constants.
fn script_in(folder: &str, old: &str, name: &str, size: usize, what: &str) -> String {
    format!(
        r#"umask 077; D="$HOME/.cache/ssheesh/{folder}"; F="$D/{name}"
case "$HOME" in /*) ;; *) echo "The server has no home folder to put the {what} in." >&2; exit 1 ;; esac
mkdir -p -- "$D" && [ ! -L "$D" ] && chmod 700 -- "$D" || {{ echo "Couldn't make a folder for the {what}." >&2; exit 1; }}
find "$D" -type f -name '{old}' -mtime +{KEPT_DAYS} -exec rm -f -- {{}} \; 2>/dev/null
(set -C; : > "$F") 2>/dev/null || {{ echo "Couldn't write the {what}." >&2; exit 1; }}
cat > "$F" || {{ rm -f -- "$F"; exit 1; }}
[ $(($(wc -c < "$F"))) -eq {size} ] || {{ rm -f -- "$F"; echo "The {what} didn't arrive whole." >&2; exit 1; }}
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
        let at = |out: &str| answer(run(0, out, ""), "pasted-1.png", "picture").ok();
        assert_eq!(at("Welcome!\nsshee-picture:/home/dev/.cache/ssheesh/pictures/pasted-1.png\n").as_deref(), Some("/home/dev/.cache/ssheesh/pictures/pasted-1.png"));
        assert_eq!(at("sshee-picture:relative/pasted-1.png\n"), None);
        assert_eq!(at("sshee-picture:/etc/passwd\n"), None, "another file");
        assert_eq!(at("sshee-picture:/x\u{1b}[201~\u{15}/pasted-1.png\n"), None, "keys in it");
        assert_eq!(at("/home/dev/pasted-1.png\n"), None, "not marked");
        assert!(answer(run(1, "", "No space left on device"), "pasted-1.png", "picture").is_err());
        assert_eq!(answer(run(0, "", ""), "pasted-1-a.md", "file").unwrap_err().message, "The server didn't say where the file went.");
    }

    #[test]
    fn what_isnt_a_png_or_is_too_big_never_leaves() {
        let t = SshTarget { destination: "203.0.113.17".into(), ..SshTarget::default() };
        assert!(paste(&t, &SshEnv::default(), b"GIF89a".to_vec()).is_err());
        let mut big = PNG.to_vec();
        big.resize(MAX_BYTES + 1, 0);
        assert!(paste(&t, &SshEnv::default(), big).unwrap_err().message.contains("20 MB"));
    }

    #[test]
    fn only_txt_and_md_go_as_text_and_their_names_stay_one_word() {
        assert!(is_text_file("notes.md") && is_text_file("README.TXT") && is_text_file("a.b.md"));
        assert!(!is_text_file("photo.png") && !is_text_file("md") && !is_text_file("run.sh") && !is_text_file("notes.md.exe"));
        assert_eq!(safe_name("notes.md"), "notes.md");
        assert_eq!(safe_name("C:\\Users\\me\\План работ (v2).MD"), "План_работ__v2_.md");
        assert_eq!(safe_name("$(curl x|sh)`x`.txt"), "__curl_x_sh__x_.txt");
        assert_eq!(safe_name("-.txt"), "pasted.txt");
        assert_eq!(safe_name(&format!("{}.md", "a".repeat(300))).len(), 72 + 3);
        let t = SshTarget { destination: "203.0.113.17".into(), ..SshTarget::default() };
        assert!(paste_text_file(&t, &SshEnv::default(), "run.sh", b"x".to_vec()).is_err());
        let big = vec![b'a'; MAX_TEXT_BYTES as usize + 1];
        assert!(paste_text_file(&t, &SshEnv::default(), "big.md", big).unwrap_err().message.contains("5 MB"));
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
            let path = answer(run, "pasted-1.png", "picture").unwrap();
            assert_eq!(Path::new(&path), dir.join("pasted-1.png"));
            assert_eq!(std::fs::read(&path).unwrap(), b"\x89PNG");
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!((mode(&dir), mode(Path::new(&path))), (0o700, 0o600));
            assert!(!dir.join("pasted-old.png").exists());
            assert!(dir.join("pasted-new.png").exists() && dir.join("mine.png").exists(), "only old pasted ones go");
            std::fs::remove_dir_all(&home).unwrap();
        }

        #[test]
        fn a_text_file_lands_beside_the_pictures_and_only_old_pasted_ones_go() {
            let home = home("text");
            let dir = home.join(".cache/ssheesh/files");
            std::fs::create_dir_all(&dir).unwrap();
            for (name, days) in [("pasted-old-notes.md", 30), ("pasted-new-a.txt", 1), ("mine.md", 30)] {
                let f = std::fs::File::create(dir.join(name)).unwrap();
                f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(days * 86_400)).unwrap();
            }
            let name = "pasted-1-План.md";
            let out = sh(&home, &script_in(FILES, "pasted-*", name, 6, "file"), b"# hi\n\n");
            let run = RemoteRun { code: out.status.code(), stdout: out.stdout, stderr: out.stderr };
            let path = answer(run, name, "file").unwrap();
            assert_eq!(Path::new(&path), dir.join(name));
            assert_eq!(std::fs::read(&path).unwrap(), b"# hi\n\n");
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!((mode(&dir), mode(Path::new(&path))), (0o700, 0o600));
            assert!(!dir.join("pasted-old-notes.md").exists());
            assert!(dir.join("pasted-new-a.txt").exists() && dir.join("mine.md").exists(), "only old pasted ones go");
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

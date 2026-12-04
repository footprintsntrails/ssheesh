//! What 0.10 had around a terminal and 1.0 gained from it: "Browse files in this folder",
//! "Not kept", a program's progress, a sleeping tab's moon, a terminal opened from Files beside
//! it, paths opened at their lines, and files dropped on a server's terminal asking where they
//! go. Same harness as the tests above.

use std::path::PathBuf;

use sshee_app::files::{Answer, Clock, Entry, EntryKind, Listing, Reply, Stamp, TextFile, Want};
use sshee_app::workbench::TabId;

use super::*;
use crate::terminal::overlays::{Answer as LinkAnswer, Ask, Reply as LinkReply};

/// A session in tmux on a server whose shell is in `cwd`: tmux answers where it is.
struct TmuxIn {
    seen: Arc<Mutex<Seen>>,
    cwd: String,
}

impl TermLink for TmuxIn {
    fn open(&mut self, model: Arc<Model>, size: Size, status: StatusSink) {
        let mut seen = self.seen.lock().unwrap();
        model.connected(true, 1_000);
        seen.model = Some(model);
        seen.size = Some(size);
        status(LinkStatus::Connected { durable: true });
        seen.status = Some(status);
    }
    fn write(&self, bytes: &[u8]) {
        self.seen.lock().unwrap().written.extend_from_slice(bytes);
    }
    fn resize(&self, _: Size) {}
    fn reconnect(&self) {}
    fn close(&self) {}
    fn ask(&self, ask: Ask, done: LinkAnswer) -> bool {
        // Never answered.
        if matches!(&ask, Ask::Picture(p) if p.0.len() == 500) {
            self.seen.lock().unwrap().written.extend_from_slice(b"<picture>");
            return true;
        }
        done(match ask {
            Ask::Cwd => Some(LinkReply::Cwd(self.cwd.clone())),
            Ask::Picture(p) if p.0.len() == 900 => Some(LinkReply::Picture(Err("Connection to 203.0.113.17 closed".into()))),
            Ask::Picture(p) if p.0.len() > 1_000 => Some(LinkReply::Picture(Err("No space left on device".into()))),
            Ask::Picture(_) => Some(LinkReply::Picture(Ok("/home/deploy/.cache/ssheesh/pictures/pasted-1.png".into()))),
            // As the server names them: a picture in its folder, a text file under its own name.
            Ask::Files(files) => Some(LinkReply::Files(Ok(files
                .iter()
                .enumerate()
                .map(|(i, f)| match f.kind {
                    sshee_app::dropped::Pasted::Picture => format!("/home/deploy/.cache/ssheesh/pictures/pasted-{}.png", i + 1),
                    sshee_app::dropped::Pasted::Text => format!("/home/deploy/.cache/ssheesh/files/pasted-{}-{}", i + 1, f.name.replace(' ', "_")),
                })
                .collect()))),
            _ => None,
        });
        true
    }
}

struct TmuxBackend(Arc<Mutex<World>>);

impl Backend for TmuxBackend {
    fn terminal(&mut self, _: Option<&Server>, tab: &Tab) -> Box<dyn TermLink> {
        let seen = Arc::new(Mutex::new(Seen::default()));
        self.0.lock().unwrap().sessions.push((tab.server.clone(), seen.clone()));
        Box::new(TmuxIn { seen, cwd: "/srv/www".into() })
    }
    fn files(&mut self, ask: sshee_app::files::Ask) {
        self.0.lock().unwrap().files.push(ask);
    }
    fn replays(&self) -> bool {
        true
    }
}

/// A window whose servers have tmux, every shell in /srv/www.
fn in_tmux() -> Window {
    crate::fonts::declare();
    let world = Arc::new(Mutex::new(World::default()));
    let posted: Queue = Arc::new(Mutex::new(Vec::new()));
    let queue = posted.clone();
    let post: Post = Arc::new(move |f| queue.lock().unwrap().push(f));
    let options = Options { pane: PaneOptions { blink: false, ..Options::default().pane }, frame: Frame::Linux, mac_keys: false, ..Options::default() };
    let shell = Shell::new(Workbench::new(servers()), Box::new(TmuxBackend(world.clone())), options, Some(Remote::new(post)));
    let text = rune::text::TextSystem::new(crate::fonts::FONTS, crate::fonts::FAMILIES);
    let mut rt = Runtime::with_text(shell, view, (1280.0, 800.0), Env::new(true, 1.0), text);
    rt.poll = Some(|s, clock, tx| s.poll(clock, tx));
    rt.on_key = Some(|s, ev, tx| s.key(ev, tx));
    let mut w = Window { rt, world, posted };
    w.settle();
    w
}

impl Window {
    fn secondary_at(&mut self, key: &str) {
        let [x, y, w, h] = self.rect(key).unwrap_or_else(|| panic!("no element {key}"));
        let (x, y) = (x + w / 2.0, y + h / 2.0);
        self.rt.secondary_down(x, y);
        self.rt.frame(1.0 / 60.0);
        self.rt.secondary_up(x, y);
        self.settle();
    }

    /// The tab on screen.
    fn shown_tab(&self) -> &Tab {
        self.rt.state.bench.active().expect("a tab on screen")
    }

    /// The folder the Files tab `tab` shows, or is on its way to.
    fn files_at(&self, tab: TabId) -> String {
        self.rt.state.screens.files.get(&tab).map(|st| st.browser.asked().to_owned()).expect("Files was made")
    }

    /// What Files tabs asked the backend for since the last look.
    fn wants(&self) -> Vec<Want> {
        std::mem::take(&mut self.world.lock().unwrap().files).into_iter().map(|a| a.want).collect()
    }

    /// Files tab `tab` listed `path` (the last folder it asked for) with these files in it.
    fn list(&mut self, tab: TabId, path: &str, names: &[&str]) {
        let Some((ticket, asked)) = self.wants().into_iter().rev().find_map(|w| match w {
            Want::List { ticket, path } => Some((ticket, path)),
            _ => None,
        }) else {
            panic!("Files asked for no folder")
        };
        let entries = names.iter().map(|n| Entry { name: (*n).into(), kind: EntryKind::File, is_link: false, size: 100, modified: 1_700_000_000, mode: "-rw-r--r--".into() }).collect();
        let listing = Listing { path: path.into(), entries };
        self.rt.update(|s, _| crate::screens::files::deliver(s, Reply { tab, server: WEB.into(), answer: Answer::Listed { ticket, asked, result: Ok((listing, Clock::default())) } }));
        self.settle();
    }

    /// Files tab `tab` read the file it asked for: `text`.
    fn read(&mut self, tab: TabId, text: &str) {
        let Some((ticket, path)) = self.wants().into_iter().find_map(|w| match w {
            Want::Read { ticket, path } => Some((ticket, path)),
            _ => None,
        }) else {
            panic!("Files read no file")
        };
        let file = TextFile { path: path.clone(), content: Some(text.into()), binary: false, size: text.len() as u64, lossy: false, crlf: false };
        let stamp = Stamp { size: text.len() as u64, modified: 1_700_000_000, sha256: None };
        self.rt.update(|s, _| crate::screens::files::deliver(s, Reply { tab, server: WEB.into(), answer: Answer::Read { ticket, path, result: Ok((file, stamp)) } }));
        self.settle();
    }
}

#[test]
fn browse_files_in_this_folder_opens_files_where_the_shell_is() {
    let mut w = in_tmux();
    w.click("server-1");
    let term = w.shown_tab().id;
    // From the terminal's own menu: tmux says the shell is in /srv/www.
    w.secondary_at("term");
    assert!(w.tree().contains("Browse files in this folder"), "{}", w.tree());
    w.click("menu-browse");
    let files = w.shown_tab().id;
    assert_eq!(w.shown_tab().kind, TabKind::Files);
    assert_eq!(w.files_at(files), "/srv/www");
    // From the tab's menu too, and only a terminal's menu has it.
    w.rt.update(|s, tx| s.open_tab_menu(files, [300.0, 30.0], tx));
    w.settle();
    assert!(w.rt.find("tab-browse").is_none());
    w.key(Key::Escape, "");
    w.rt.update(|s, tx| s.open_tab_menu(term, [200.0, 30.0], tx));
    w.settle();
    w.click("tab-browse");
    assert_eq!(w.shown_tab().id, files);
    assert_eq!(w.files_at(files), "/srv/www");
}

#[test]
fn without_tmux_browse_files_follows_the_shell_or_says_why_it_cant() {
    let mut w = linux();
    w.click("server-1");
    let term = w.shown_tab().id;
    // No tmux and the shell said nothing: home, and why.
    w.rt.update(|s, tx| s.active_pane().unwrap().browse_files_here(tx));
    w.settle();
    let files = w.shown_tab().id;
    assert_eq!(w.files_at(files), "~");
    let tree = w.tree();
    assert!(tree.contains("Opened your home folder") && tree.contains("Following the terminal's folder needs tmux on the server."), "{tree}");
    // The shell said where it is (OSC 7): there.
    w.rt.update(|s, tx| s.focus_tab(term, tx));
    w.settle();
    w.feed(0, b"\x1b]7;file://web-7731/var/log/nginx\x07");
    w.rt.update(|s, tx| s.active_pane().unwrap().browse_files_here(tx));
    w.settle();
    assert_eq!(w.shown_tab().id, files);
    assert_eq!(w.files_at(files), "/var/log/nginx");
}

#[test]
fn a_server_shell_outside_tmux_says_it_is_not_kept() {
    let mut w = linux();
    w.click("server-1");
    let id = w.shown_tab().id;
    let key = format!("not-kept-{}", id.0);
    assert!(w.rt.find(&key).is_some(), "no Not kept");
    assert!(w.tree().contains("Not kept. Install tmux on the server to keep sessions alive through disconnects"), "{}", w.tree());
    // Beside another tab it's in the pane's own header.
    w.click("server-2");
    let db = w.shown_tab().id;
    w.rt.update(|s, tx| s.show_beside(id, sshee_app::workbench::layout::Dir::Row, tx));
    w.settle();
    let [_, head_y, _, head_h] = w.rect(&format!("side-head-{}", id.0)).expect("its header");
    let [_, y, ..] = w.rect(&key).expect("Not kept in its header");
    assert!(y >= head_y && y < head_y + head_h, "Not kept isn't in the header");
    assert!(w.rt.find(&format!("not-kept-{}", db.0)).is_some());
    // In tmux it's kept: nothing said.
    let mut w = in_tmux();
    w.click("server-1");
    assert!(!w.tree().contains("Not kept"), "{}", w.tree());
}

#[test]
fn a_programs_progress_shows_on_its_tab_and_along_the_top_of_its_terminal() {
    let mut w = linux();
    w.click("server-1");
    let id = w.shown_tab().id;
    let line = format!("progress-{}", id.0);
    assert!(w.rt.find(&line).is_none());
    w.feed(0, b"\x1b]9;4;1;42\x07");
    w.settle();
    let tree = w.tree();
    assert!(tree.contains("Terminal, web-7731, 42% done"), "the tab doesn't say it: {tree}");
    // The line runs along the top of the terminal, under the top row, 42% of the way.
    let [x, y, width, h] = w.rect(&line).expect("the progress line");
    let [tx, ty, tw, _] = w.rect(&format!("pane-{}", id.0)).expect("the pane");
    assert_eq!((x, y, width, h), (tx, ty, tw, 2.0));
    // It can't tell how far: "Working"; it stops: gone from both.
    w.feed(0, b"\x1b]9;4;3;0\x07");
    w.settle();
    assert!(w.tree().contains("Terminal, web-7731, Working"), "{}", w.tree());
    w.feed(0, b"\x1b]9;4;0;0\x07");
    w.settle();
    assert!(w.rt.find(&line).is_none() && !w.tree().contains("Working"));
}

#[test]
fn a_sleeping_tab_is_a_quiet_moon_and_a_click_wakes_it_unless_settings_ask() {
    let mut w = linux();
    w.click("server-1");
    let web = w.shown_tab().id;
    w.click("server-2");
    let sink = w.session(0).lock().unwrap().status.clone().expect("the session opened");
    sink(LinkStatus::Asleep);
    w.settle();
    let tab = w.rt.state.bench.tab(web).unwrap();
    assert_eq!((tab.link, tab.badge()), (Link::Asleep, Some(Badge::Asleep)));
    let tree = w.tree();
    assert!(tree.contains("Terminal, web-7731, Asleep") && !tree.contains("Disconnected"), "{tree}");
    // The moon alone: no words in the row.
    let [_, _, width, _] = w.rect("badge").expect("its mark");
    assert!(width < 16.0, "the mark has words: {width}");
    // "Ask me", as it comes: going to it, by a click or the keys, waits for its Reconnect.
    w.click(&format!("tab-{}", web.0));
    w.key(Key::Tab, "c");
    w.key(Key::Tab, "cs");
    assert_eq!(w.shown_tab().id, web);
    assert_eq!(w.written(0), "");
    w.click("card-reconnect");
    assert_eq!(w.written(0), "<reconnect>");
    // "Reconnect": a click wakes it.
    w.click("server-2");
    w.rt.update(|s, tx| s.change_settings(tx, |st| st.set(|s| s.reconnect_mode = sshee_app::model::ReconnectMode::Auto)));
    w.click(&format!("tab-{}", web.0));
    assert_eq!(w.written(0), "<reconnect><reconnect>");
}

#[test]
fn copying_in_a_dropped_terminal_doesnt_reconnect_and_typing_does() {
    let mut w = linux();
    w.click("server-1");
    let sink = w.session(0).lock().unwrap().status.clone().expect("the session opened");
    sink(LinkStatus::Waiting { note: "disconnected".into() });
    w.settle();
    w.key(Key::Command('c'), "cs");
    assert_eq!(w.written(0), "");
    w.key(Key::Text("l".into()), "");
    assert!(w.written(0).starts_with("<reconnect>"), "{}", w.written(0));
}

#[test]
fn a_frame_drawn_over_the_list_selects_files_and_del_then_return_deletes_them() {
    let mut w = linux();
    w.click("server-1");
    let mut files = TabId(0);
    w.rt.update(|s, tx| files = s.open_files_on(WEB, Some("/home/deploy"), tx));
    w.settle();
    w.list(files, "/home/deploy", &["a.txt", "b.txt", "c.txt", "d.txt", "e.txt"]);
    let picked = |w: &Window| w.rt.state.screens.files[&files].browser.selected().to_vec();
    let mid = |w: &Window, i: usize| {
        let [x, y, rw, h] = w.rect(&format!("row-{i}")).unwrap();
        (x + 24.0, x + rw - 30.0, y + h / 2.0)
    };
    // From the space past a name, down over three rows: the frame shows, then they're selected.
    let ((_, x, y1), (left, _, y3)) = (mid(&w, 1), mid(&w, 3));
    w.drag_to((x, y1), (left, y3));
    let [fx, fy, fw, fh] = w.rect("files-band").expect("the frame");
    assert!((fx - left).abs() < 2.0 && (fy - y1).abs() < 2.0 && (fw - (x - left)).abs() < 3.0 && (fh - (y3 - y1)).abs() < 3.0, "{:?}", [fx, fy, fw, fh]);
    w.rt.pointer_up(left, y3);
    w.settle();
    assert!(w.rt.find("files-band").is_none());
    assert_eq!(picked(&w), ["b.txt", "c.txt", "d.txt"]);
    // From the empty space under the rows, upwards: letting go there clears nothing.
    let (_, x, y4) = mid(&w, 4);
    w.drag((x, y4 + 80.0), (x - 60.0, y4));
    assert_eq!(picked(&w), ["e.txt"]);
    // Within one row: still a frame, and the click with it changes nothing.
    let (_, x, y0) = mid(&w, 0);
    w.drag((x, y0), (x - 40.0, y0));
    assert_eq!(picked(&w), ["a.txt"]);
    // A plain click and one on the empty space work as before.
    w.click("row-2");
    assert_eq!(picked(&w), ["c.txt"]);
    // On a name the file itself is dragged: no frame, the selection stays.
    let ((left, _, y0), (_, _, y4)) = (mid(&w, 0), mid(&w, 4));
    w.drag_to((left, y0), (left, y4));
    assert!(w.rt.find("files-band").is_none() && w.rt.find("files-drag-card").is_some());
    w.rt.pointer_up(left, y4);
    w.settle();
    assert_eq!(picked(&w), ["c.txt"]);
    // Shift+Down, Del, Esc: nothing goes. Del, Return: both do.
    w.key(Key::Down, "s");
    assert_eq!(picked(&w), ["c.txt", "d.txt"]);
    w.wants();
    w.key(Key::Delete, "");
    w.key(Key::Escape, "");
    assert!(w.wants().is_empty());
    w.key(Key::Delete, "");
    assert!(w.rt.find("question-yes").is_some());
    w.key(Key::Enter, "");
    let wants = w.wants();
    assert!(matches!(&wants[..], [Want::Delete { names, .. }] if names == &["c.txt", "d.txt"]), "{wants:?}");
}

#[test]
fn open_new_terminal_here_from_files_opens_it_beside() {
    let mut w = linux();
    w.click("server-1");
    let mut files = TabId(0);
    w.rt.update(|s, tx| files = s.open_files_on(WEB, Some("/home/deploy"), tx));
    w.settle();
    w.list(files, "/home/deploy", &["notes.md"]);
    w.rt.update(|s, tx| crate::screens::files::terminal_here(s, files, "/home/deploy/shop", tx));
    w.settle();
    let term = w.shown_tab().id;
    assert_eq!(w.shown_tab().kind, TabKind::Terminal);
    assert!(w.rt.state.bench.together(files, term), "not beside Files");
    assert!(w.rect(&format!("side-head-{}", files.0)).is_some() && w.rect(&format!("side-head-{}", term.0)).is_some());
}

/// Twelve numbered lines.
const TWELVE: &str = "one\ntwo\nthree\nfour\nfive\nsix\nseven\neight\nnine\nten\neleven\ntwelve\n";

#[test]
fn a_path_with_lines_opens_the_file_scrolled_to_them_and_marked() {
    let mut w = linux();
    w.click("server-1");
    let term = w.shown_tab().id;
    // "orders.rs:4-6" clicked in the terminal, found on the server.
    w.rt.update(|s, tx| crate::screens::prompts::show_path(s, term, "/home/deploy", Some("orders.rs"), Some((4, 6)), tx));
    w.settle();
    let files = w.rt.state.bench.tabs().iter().find(|t| t.kind == TabKind::Files).unwrap().id;
    w.list(files, "/home/deploy", &["orders.rs", "notes.md"]);
    w.read(files, TWELVE);
    let tree = w.tree();
    assert!(tree.contains("lines 4–6"), "the title doesn't say which: {tree}");
    let [_, band_y, _, band_h] = w.rect(&format!("lines-band-{}", files.0)).expect("the band");
    assert_eq!(band_h, 3.0 * 18.0);
    // Scrolled so three lines come before them (clamped: the file is short, the band stays
    // where the text puts it).
    let [_, top, ..] = w.rect("preview-scroll").expect("the text");
    assert!(band_y >= top, "the band is above the text");
    // Edited, they may not be those lines anymore: the band and the note go.
    w.click("preview-text");
    w.key(Key::Text("x".into()), "");
    assert!(w.rect(&format!("lines-band-{}", files.0)).is_none() && !w.tree().contains("lines 4–6"));
    // Another file opened by hand isn't marked.
    w.rt.update(|s, _| crate::screens::files::open(s, files, "notes.md"));
    w.settle();
    assert!(!w.tree().contains("lines 4–6"));
}

#[test]
fn a_line_in_a_terminal_link_marks_one_line() {
    let mut w = linux();
    w.click("server-1");
    let term = w.shown_tab().id;
    w.rt.update(|s, tx| s.open_path(term, "/home/deploy/orders.rs", Some(9), tx));
    w.settle();
    let files = w.shown_tab().id;
    w.list(files, "/home/deploy", &["orders.rs"]);
    w.read(files, TWELVE);
    assert!(w.tree().contains("line 9"), "{}", w.tree());
    let [_, _, _, h] = w.rect(&format!("lines-band-{}", files.0)).expect("the band");
    assert_eq!(h, 18.0);
}

#[test]
fn markdown_opened_at_lines_marks_the_blocks_they_make_up() {
    let mut w = linux();
    w.click("server-1");
    let term = w.shown_tab().id;
    w.rt.update(|s, tx| crate::screens::prompts::show_path(s, term, "/home/deploy", Some("notes.md"), Some((3, 4)), tx));
    w.settle();
    let files = w.rt.state.bench.tabs().iter().find(|t| t.kind == TabKind::Files).unwrap().id;
    w.list(files, "/home/deploy", &["notes.md"]);
    w.read(files, "# Notes\n\nFirst paragraph,\non two lines.\n\nSecond one.\n");
    assert!(w.tree().contains("lines 3–4"));
    let [_, y, _, h] = w.rect(&format!("md-band-{}", files.0)).expect("the band");
    // It holds the first paragraph, not the heading nor the second paragraph.
    let [_, py, _, ph] = w.rect("md-1").expect("the first paragraph");
    assert!(y <= py && y + h >= py + ph, "the band misses the paragraph");
    let [_, sy, ..] = w.rect("md-2").expect("the second paragraph");
    assert!(y + h <= sy, "the band reaches the second paragraph");
}

#[test]
fn files_dropped_on_a_servers_terminal_ask_where_to_go_starting_at_its_folder() {
    let mut w = in_tmux();
    w.click("server-1");
    let [x, y, ..] = w.rect("term").unwrap();
    w.rt.drop_files(vec![PathBuf::from("/tmp/made-up/report.pdf"), PathBuf::from("/tmp/made-up/notes.md")], Some((x + 100.0, y + 100.0)));
    w.settle();
    let tree = w.tree();
    assert!(tree.contains("Upload 2 items to web-7731?") && tree.contains("report.pdf, notes.md"), "{tree}");
    assert_eq!(w.rt.state.upload.as_ref().map(|a| a.folder.text.clone()).as_deref(), Some("/srv/www"));
    // Nothing goes before the yes.
    assert!(w.wants().iter().all(|w| !matches!(w, Want::Upload { .. })));
    // Cancel: nothing at all.
    w.click("upload-cancel");
    assert!(w.rt.find("upload").is_none() && w.rt.state.upload.is_none());
    assert_eq!(w.shown_tab().kind, TabKind::Terminal);
    // Again, to another folder: Files opens there and the files go.
    w.rt.drop_files(vec![PathBuf::from("/tmp/made-up/report.pdf")], Some((x + 100.0, y + 100.0)));
    w.settle();
    assert!(w.tree().contains("Upload “report.pdf” to web-7731?"));
    w.rt.update(|s, _| {
        if let Some(ask) = s.upload.as_mut() {
            ask.folder = rune::TextEdit::new("/srv/uploads");
        }
    });
    w.settle();
    w.click("upload-go");
    assert!(w.rt.state.upload.is_none());
    let files = w.shown_tab().id;
    assert_eq!(w.shown_tab().kind, TabKind::Files);
    assert_eq!(w.files_at(files), "/srv/uploads");
    let sent: Vec<(Vec<PathBuf>, String)> = w
        .wants()
        .into_iter()
        .filter_map(|w| match w {
            Want::Upload { paths, dir, .. } => Some((paths, dir)),
            _ => None,
        })
        .collect();
    assert_eq!(sent, [(vec![PathBuf::from("/tmp/made-up/report.pdf")], "/srv/uploads".to_owned())]);
}

#[test]
fn without_tmux_the_upload_question_starts_at_home() {
    let mut w = linux();
    w.click("server-1");
    let [x, y, ..] = w.rect("term").unwrap();
    w.rt.drop_files(vec![PathBuf::from("/tmp/made-up/report.pdf")], Some((x + 100.0, y + 100.0)));
    w.settle();
    assert_eq!(w.rt.state.upload.as_ref().map(|a| a.folder.text.clone()).as_deref(), Some("~"));
    // Return uploads, as the default button.
    w.key(Key::Enter, "");
    assert!(w.rt.state.upload.is_none());
    assert_eq!(w.shown_tab().kind, TabKind::Files);
}

#[test]
fn a_long_file_scrolls_so_the_marked_lines_sit_near_the_top() {
    let mut w = linux();
    w.click("server-1");
    let term = w.shown_tab().id;
    w.rt.update(|s, tx| s.open_path(term, "/home/deploy/orders.rs", Some(150), tx));
    w.settle();
    let files = w.shown_tab().id;
    w.list(files, "/home/deploy", &["orders.rs"]);
    let long: String = (1..=300).map(|n| format!("line {n}\n")).collect();
    w.read(files, &long);
    let [_, band_y, ..] = w.rect(&format!("lines-band-{}", files.0)).expect("the band");
    let [_, top, _, h] = w.rect("preview-scroll").expect("the text");
    // Three lines of what comes before stay in sight above it.
    assert!((band_y - (top + 3.0 * 18.0)).abs() < 1.0, "the band is at {band_y}, the text starts at {top}");
    assert!(band_y + 18.0 <= top + h);
}

#[test]
fn a_long_line_runs_on_to_the_right_and_scrolls_there() {
    let mut w = linux();
    w.click("server-1");
    let term = w.shown_tab().id;
    w.rt.update(|s, tx| s.open_path(term, "/home/deploy/wide.csv", None, tx));
    w.settle();
    let files = w.shown_tab().id;
    w.list(files, "/home/deploy", &["wide.csv"]);
    let wide: String = (0..40).map(|n| format!("{n:04},a1b2c3d4-e5f6-7a8b-9c0d-ef1234567890,")).collect();
    w.read(files, &format!("short line\n{wide}\nlast\n"));
    let [_, _, view, _] = w.rect("preview-scroll").expect("the text");
    let text = w.rect("preview-text").or_else(|| w.rect("preview-lines")).expect("the lines");
    // The whole line is laid out, wider than the pane, so it scrolls sideways instead of
    // being cut at the pane's edge.
    assert!(text[2] > view * 2.0, "the text is {} wide in a pane {view} wide", text[2]);
}

/// A picture on the clipboard, as PNG of `bytes` in all.
fn picture(bytes: usize) -> rune::ClipboardContent {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x02\0\0\0\x02".to_vec();
    png.resize(bytes.max(24), 0);
    rune::ClipboardContent::new("").with_image(rune::clipboard::ClipboardImage::from_png(png).expect("a PNG"))
}

const PASTED: &str = "/home/deploy/.cache/ssheesh/pictures/pasted-1.png ";

#[test]
fn a_picture_pasted_on_a_server_goes_there_and_its_path_is_pasted() {
    let mut w = in_tmux();
    w.click("server-1");
    w.feed(0, b"\x1b[?2004h");
    w.rt.update(|s, tx| s.paste(&picture(64), tx));
    w.settle();
    // As a paste, with no Return: you say what to do with it.
    assert_eq!(w.written(0), format!("\x1b[200~{PASTED}\x1b[201~"));
    // One that can't be sent says why and types nothing.
    let before = w.written(0);
    w.rt.update(|s, tx| s.paste(&picture(2_000), tx));
    w.settle();
    assert_eq!(w.written(0), before);
    assert!(w.rt.state.panes.values().any(|p| p.over.links.note.as_ref().is_some_and(|(n, _)| n.contains("No space left on device"))));
    // Text beside the picture (a spreadsheet's cells) is what's pasted.
    let cells = rune::ClipboardContent::new("42").with_image(picture(64).image().cloned().unwrap());
    w.rt.update(|s, tx| s.paste(&cells, tx));
    w.settle();
    assert!(w.written(0).ends_with("\x1b[200~42\x1b[201~"));
}

/// Text files and pictures copied in a file manager, or dropped on a server's terminal, go
/// there as a pasted picture does and their paths are pasted; anything else isn't sent (a
/// paste says so, a drop asks where to upload it).
#[test]
fn copied_or_dropped_text_files_and_pictures_go_to_the_server_and_their_paths_are_pasted() {
    let dir = std::env::temp_dir().join(format!("sshee-pasted-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("folder.md")).unwrap();
    std::fs::write(dir.join("notes.md"), "# hi\n").unwrap();
    std::fs::write(dir.join("План работ.txt"), "раз\n").unwrap();
    std::fs::write(dir.join("shot.png"), b"\x89PNG\r\n\x1a\n").unwrap();
    std::fs::File::create(dir.join("big.md")).unwrap().set_len(6 * 1024 * 1024).unwrap();
    let mut w = in_tmux();
    w.click("server-1");
    w.feed(0, b"\x1b[?2004h");
    let copied = |names: &[&str]| rune::ClipboardContent::new("").with_files(names.iter().map(|n| dir.join(n)));

    // Two copied text files: both paths in one paste, the one with spaces quoted.
    w.rt.update(|s, tx| s.paste(&copied(&["notes.md", "План работ.txt"]), tx));
    w.settle();
    assert_eq!(
        w.written(0),
        "\x1b[200~/home/deploy/.cache/ssheesh/files/pasted-1-notes.md '/home/deploy/.cache/ssheesh/files/pasted-2-План_работ.txt' \x1b[201~"
    );

    // Dropped: a picture goes the same way, with no question about where.
    let [x, y, ..] = w.rect("term").unwrap();
    w.rt.drop_files(vec![dir.join("shot.png")], Some((x + 100.0, y + 100.0)));
    w.settle();
    assert!(w.rt.state.upload.is_none(), "no upload question for a picture");
    assert!(w.written(0).ends_with("\x1b[200~/home/deploy/.cache/ssheesh/pictures/pasted-1.png \x1b[201~"), "{:?}", w.written(0));

    // Too big: said, and nothing sent.
    let before = w.written(0);
    w.rt.update(|s, tx| s.paste(&copied(&["big.md"]), tx));
    w.settle();
    assert_eq!(w.written(0), before);
    assert!(w.rt.state.panes.values().any(|p| p.over.links.note.as_ref().is_some_and(|(n, _)| n.contains("big.md is over 5 MB"))));

    // Dropped instead, it's uploaded as any big file is: the question asks where.
    w.rt.drop_files(vec![dir.join("big.md")], Some((x + 100.0, y + 100.0)));
    w.settle();
    assert!(w.rt.state.upload.is_some(), "too big to paste, so it's uploaded");
    w.click("upload-cancel");
    // A JPEG called ".png" isn't a PNG: uploaded too, not sent as a picture.
    std::fs::write(dir.join("photo.png"), b"\xff\xd8\xff\xe0 a JPEG").unwrap();
    w.rt.drop_files(vec![dir.join("photo.png")], Some((x + 100.0, y + 100.0)));
    w.settle();
    assert!(w.rt.state.upload.is_some(), "a JPEG named .png is uploaded");
    w.click("upload-cancel");

    // A folder that happens to end in ".md" is no text file: a drop asks where to upload it.
    w.rt.drop_files(vec![dir.join("folder.md")], Some((x + 100.0, y + 100.0)));
    w.settle();
    assert!(w.rt.state.upload.is_some(), "a folder is uploaded into a folder you pick");
    assert_eq!(w.written(0), before);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_picture_isnt_sent_without_a_connection_and_a_copied_file_never_is() {
    let mut w = in_tmux();
    w.click("server-1");
    // A file manager may put a picture (the file's icon) beside the file it copied.
    let file = picture(64).with_files([PathBuf::from("/home/me/.ssh/id_ed25519")]);
    w.rt.update(|s, tx| s.paste(&file, tx));
    w.settle();
    assert_eq!(w.written(0), "");
    let sink = w.session(0).lock().unwrap().status.clone().expect("the session opened");
    sink(LinkStatus::Waiting { note: "disconnected".into() });
    w.settle();
    w.rt.update(|s, tx| s.paste(&picture(64), tx));
    w.settle();
    assert_eq!(w.written(0), "");
    // On this computer's terminal nothing is sent anywhere.
    w.click("server-0");
    w.rt.update(|s, tx| s.paste(&picture(64), tx));
    w.settle();
    assert_eq!(w.written(1), "");
}

#[test]
fn a_held_paste_key_sends_one_picture_and_a_failure_names_no_server_while_streaming() {
    let mut w = in_tmux();
    w.click("server-1");
    for _ in 0..4 {
        w.rt.update(|s, tx| s.paste(&picture(500), tx));
        w.settle();
    }
    assert_eq!(w.written(0), "<picture>");
    let mut w = in_tmux();
    w.click("server-1");
    w.key(Key::Command('h'), "cs");
    assert!(w.rt.state.streaming());
    w.rt.update(|s, tx| s.paste(&picture(900), tx));
    w.settle();
    let notes: Vec<String> = w.rt.state.panes.values().filter_map(|p| p.over.links.note.as_ref().map(|(n, _)| n.clone())).collect();
    assert!(notes.iter().any(|n| n.contains("Couldn't send the picture")) && !notes.iter().any(|n| n.contains("203.0.113")), "{notes:?}");
}

#[test]
fn pasting_in_a_dropped_terminal_reconnects_as_typing_does() {
    let mut w = linux();
    w.click("server-1");
    let sink = w.session(0).lock().unwrap().status.clone().expect("the session opened");
    sink(LinkStatus::Waiting { note: "disconnected".into() });
    w.settle();
    w.rt.update(|s, tx| s.paste(&rune::ClipboardContent::new("ls"), tx));
    assert!(w.written(0).starts_with("<reconnect>"), "{}", w.written(0));
}

#[test]
fn a_frame_whose_tab_went_away_mid_drag_leaves_nothing_behind() {
    let mut w = linux();
    w.click("server-1");
    let term = w.shown_tab().id;
    let mut files = TabId(0);
    w.rt.update(|s, tx| files = s.open_files_on(WEB, Some("/home/deploy"), tx));
    w.settle();
    w.list(files, "/home/deploy", &["a.txt", "b.txt", "c.txt", "d.txt"]);
    let at = |w: &Window, i: usize, from_right: f32| {
        let [x, y, rw, h] = w.rect(&format!("row-{i}")).unwrap();
        (x + rw - from_right, y + h / 2.0)
    };
    // A frame, then a file dragged by its name: the tab changes under each.
    for from_right in [30.0, f32::NAN] {
        let (from, to) = if from_right.is_nan() {
            let [x, y, _, h] = w.rect("row-1").unwrap();
            ((x + 24.0, y + h / 2.0), (x + 60.0, y + h * 2.5))
        } else {
            (at(&w, 1, from_right), at(&w, 3, 200.0))
        };
        w.drag_to(from, to);
        assert!(w.rt.find("files-band").is_some() || w.rt.find("files-drag-card").is_some());
        w.rt.update(|s, tx| s.focus_tab(term, tx));
        w.settle();
        w.rt.pointer_up(to.0, to.1);
        w.settle();
        w.rt.update(|s, tx| s.focus_tab(files, tx));
        w.settle();
        assert!(w.rt.find("files-band").is_none() && w.rt.find("files-drag-card").is_none());
    }
    w.click("row-0");
    w.wants();
    w.key(Key::Delete, "");
    assert!(w.rt.find("question-yes").is_some(), "the question shows");
    w.key(Key::Escape, "");
    assert!(w.wants().is_empty());
}

#[test]
fn del_leaves_what_the_filter_hides() {
    let mut w = linux();
    w.click("server-1");
    let mut files = TabId(0);
    w.rt.update(|s, tx| files = s.open_files_on(WEB, Some("/home/deploy"), tx));
    w.settle();
    w.list(files, "/home/deploy", &["a.log", "b.txt", "c.log", "d.txt"]);
    // Everything picked (Ctrl+A or ⌘A, as the system names it), then filtered.
    w.rt.update(|s, _| {
        let b = &mut s.screens.files.get_mut(&files).unwrap().browser;
        b.select_all();
        b.set_filter("log");
    });
    w.settle();
    w.wants();
    w.key(Key::Delete, "");
    w.key(Key::Enter, "");
    let wants = w.wants();
    assert!(matches!(&wants[..], [Want::Delete { names, .. }] if names == &["a.log", "c.log"]), "{wants:?}");
}

/// What opens over Settings gives Settings back when it closes.
#[test]
fn closing_what_opened_over_settings_leaves_settings_open() {
    type Act = fn(&mut Shell, &mut rune::Tx);
    let popups: [(&str, Act, Act); 12] = [
        ("what's new", |s, tx| s.open_whats_new(tx), |s, tx| s.close_whats_new(tx)),
        ("tour", |s, tx| s.open_tour(0, tx), |s, tx| s.close_tour(tx)),
        ("welcome", |s, tx| s.open_welcome(tx), |s, tx| s.skip_welcome(tx)),
        ("add a server", |s, tx| s.open_add_server(tx), |s, tx| s.close_add_server(tx)),
        ("palette", |s, tx| s.open_palette("", tx), |s, tx| s.close_palette(tx)),
        ("security check", |s, tx| s.open_checkup(WEB, tx), |s, tx| s.close_checkup(tx)),
        ("disk space", |s, tx| s.open_disk(WEB, tx), |s, tx| s.close_disk(tx)),
        ("recipes", |s, tx| s.open_recipes(WEB, None, tx), |s, tx| s.close_recipes(tx)),
        ("tunnels", |s, tx| s.open_tunnels(WEB, tx), |s, tx| s.close_tunnels(tx)),
        ("server menu", |s, tx| s.open_server_menu(WEB, (40.0, 40.0), tx), |s, tx| s.close_server_menu(tx)),
        ("tor", |s, tx| s.tor_button(tx), |s, tx| s.close_tor(tx)),
        ("new tab menu", |s, tx| s.toggle_new_tab_menu(tx), |s, tx| s.close_tab_overlays(tx)),
    ];
    let mut w = linux();
    w.click("server-1");
    for (what, open, close) in popups {
        w.rt.update(|s, tx| s.open_settings(tx));
        w.settle();
        w.rt.update(open);
        w.settle();
        assert!(w.rt.state.screens.settings.open, "opening {what} left Settings");
        w.rt.update(close);
        w.settle();
        assert!(w.rt.state.screens.settings.open, "closing {what} left Settings");
        assert!(w.rt.find("settings").is_some() || w.tree().contains("Settings"), "{what}");
    }
    // Going somewhere still leaves it.
    w.click("server-2");
    assert!(!w.rt.state.screens.settings.open);
}

/// An agent that starts, works and stops changes its tab's mark, not its width.
#[test]
fn a_tab_keeps_its_width_while_its_marks_come_and_go() {
    let mut w = linux();
    w.click("server-1");
    w.click("server-2");
    let id = w.shown_tab().id;
    let key = format!("tab-{}", id.0);
    let width = w.rect(&key).expect("the tab")[2];
    w.rt.update(|s, _| s.bench.set_link(id, Link::Connecting));
    w.settle();
    assert!(w.tree().contains("Connecting") || w.rt.find("connecting").is_some(), "no mark");
    assert_eq!(w.rect(&key).unwrap()[2], width);
}

/// A picture that comes back after it was given up on isn't typed into whatever is in front.
#[test]
fn a_picture_given_up_on_is_never_pasted_later() {
    let mut w = in_tmux();
    w.click("server-1");
    w.rt.update(|s, tx| s.paste(&picture(500), tx));
    w.settle();
    let ticket = w.rt.state.panes.values().map(|p| p.over.session.ticket()).max().unwrap();
    // Ten minutes, and a moment more.
    for _ in 0..10 {
        w.rt.frame(60.0);
    }
    for _ in 0..3 {
        w.rt.frame(0.5);
    }
    let notes = |w: &Window| w.rt.state.panes.values().filter_map(|p| p.over.links.note.as_ref().map(|(n, _)| n.clone())).collect::<Vec<_>>();
    assert!(notes(&w).iter().any(|n| n.contains("didn't answer in time")), "{:?}", notes(&w));
    let before = w.written(0);
    w.rt.update(|s, tx| {
        for pane in s.panes.values_mut() {
            pane.picture_answered(ticket, Ok("/home/deploy/.cache/ssheesh/pictures/pasted-9.png".into()), tx);
        }
    });
    w.settle();
    assert_eq!(w.written(0), before, "a late path was typed");
    assert!(notes(&w).iter().any(|n| n.contains("The picture is on the server")));
}

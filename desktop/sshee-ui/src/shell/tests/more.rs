//! What the terminal and the row of tabs gained after the first window: find, links, the
//! scroll bar, "While you were away", the pane's menu, streamer mode, tabs named after folders,
//! the tab menu, dragging tabs, the list of tabs, and two tabs side by side. Same harness as
//! the tests above: fake sessions, real frames, clicks by element key.

use rune::PhysicalInput;
use sshee_app::workbench::TabId;
use sshee_term::scroll::TmuxScroll;

use super::*;
use crate::terminal::overlays::{Answer, Ask, Reply};
use crate::terminal::replay::made_up_secret;

/// A terminal with a prompt and `lines` numbered lines above it, some of them saying "needle".
fn with_history(w: &mut Window, session: usize, lines: usize) {
    let mut out = String::new();
    for n in 1..=lines {
        out.push_str(&match n % 40 {
            7 => format!("line {n} has a needle in it\r\n"),
            _ => format!("line {n}\r\n"),
        });
    }
    out.push_str("web-7731:~$ ");
    w.feed(session, out.as_bytes());
}

impl Window {
    fn pane(&mut self) -> &mut crate::terminal::TermPane {
        self.rt.state.active_pane().expect("a terminal is on screen")
    }

    fn secondary(&mut self, x: f32, y: f32) {
        self.rt.secondary_down(x, y);
        self.rt.frame(1.0 / 60.0);
        self.rt.secondary_up(x, y);
        self.settle();
    }

    fn hold(&mut self, mods: Mods) {
        self.rt.physical_input(PhysicalInput::Modifiers(mods));
        self.rt.frame(1.0 / 60.0);
    }

    fn wait(&mut self, seconds: f64) {
        for _ in 0..(seconds * 60.0).ceil() as usize {
            self.rt.frame(1.0 / 60.0);
        }
        self.settle();
    }

    fn typed(&mut self, text: &str) {
        for c in text.chars() {
            self.key(Key::Text(c.to_string()), "");
        }
    }

    /// The top-left of a cell of the terminal on screen, in window points.
    fn cell(&mut self, line: usize, col: u16) -> (f32, f32) {
        let [x, y, ..] = self.rect("term").expect("a terminal is on screen");
        let m = self.pane().metrics.get().expect("the terminal was drawn");
        (x + 12.0 + f32::from(col) * m.cell_w + m.cell_w / 2.0, y + 12.0 + line as f32 * m.cell_h + m.cell_h / 2.0)
    }

    /// The view line whose text starts with `start`, on the terminal on screen.
    fn line_of(&mut self, start: &str) -> usize {
        let rows = self.pane().size().rows as usize;
        let mut view = self.pane().view.borrow_mut();
        (0..rows).find(|l| view.shown(*l).is_some_and(|r| r.text.starts_with(start))).unwrap_or_else(|| panic!("no line starts with {start:?}"))
    }
}

const CTRL: Mods = Mods { ctrl: true, cmd: !cfg!(target_os = "macos"), shift: false, alt: false, logo: false };

#[test]
fn find_marks_counts_steps_scrolls_and_closes() {
    let mut w = linux();
    w.click("server-1");
    with_history(&mut w, 0, 200);
    assert!(w.rt.find("find").is_none());
    w.key(Key::Command('f'), "cs");
    assert!(w.rt.find("find").is_some() && w.pane().find_is_open());
    w.typed("needle");
    // Five lines say it (7, 47, 87, 127, 167): the bar starts on the newest.
    assert!(w.tree().contains("5 of 5"), "{}", w.tree());
    // Nothing typed into the bar reached the shell.
    assert_eq!(w.written(0), "");
    // Return: the older one, which is above the screen, so the view goes there.
    let before = w.pane().scroll_view();
    w.key(Key::Enter, "");
    assert!(w.tree().contains("4 of 5"));
    let after = w.pane().scroll_view();
    assert!(after.top < before.top, "the view didn't go to the older match: {before:?} {after:?}");
    let line = w.line_of("line 127 has a needle");
    // It's marked as the one the bar is on, and the others on screen as matches.
    let shown = w.pane().view.borrow_mut().shown(line).unwrap();
    assert!(shown.spans.iter().any(|s| s.role == sshee_term::present::Role::Found { current: true }), "{:?}", shown.spans);
    // Shift+Return: back to the newer; around the end it wraps.
    w.key(Key::Enter, "s");
    assert!(w.tree().contains("5 of 5"));
    w.key(Key::Enter, "s");
    assert!(w.tree().contains("1 of 5"));
    // Nothing to find says so.
    w.typed("zz");
    assert!(w.tree().contains("No results"), "{}", w.tree());
    // Escape closes it, forgets what was typed, and the keyboard is the shell's again.
    w.key(Key::Escape, "");
    assert!(w.rt.find("find").is_none());
    w.typed("ls");
    assert_eq!(w.written(0), "ls");
    w.key(Key::Command('f'), "cs");
    assert!(!w.tree().contains("needle"), "the old query came back");
}

#[test]
fn a_hidden_secret_is_never_found() {
    let mut w = linux();
    w.click("server-1");
    let secret = made_up_secret(7, 0);
    w.feed(0, format!("export GH_TOKEN={secret}\r\nweb-7731:~$ ").as_bytes());
    w.key(Key::Command('f'), "cs");
    w.typed("GH_TOKEN");
    assert!(w.tree().contains("1 of 1"), "{}", w.tree());
    // A piece of the secret itself: not there to find, and nothing of it in the tree.
    for _ in 0.."GH_TOKEN".len() {
        w.key(Key::Backspace, "");
    }
    w.typed(&secret[6..14]);
    assert!(w.tree().contains("No results"), "{}", w.tree());
    w.key(Key::Escape, "");
    assert!(!w.tree().contains(&secret[6..14]));
}

#[test]
fn ctrl_f_is_the_find_bar_at_a_prompt_and_the_programs_on_its_own_screen() {
    let mut w = linux();
    w.click("server-1");
    w.feed(0, b"web-7731:~$ ");
    w.key(Key::Command('f'), "c");
    assert!(w.rt.find("find").is_some());
    w.key(Key::Escape, "");
    // vim, less: the second screen. Ctrl+F is theirs (page down); Ctrl+Shift+F still finds.
    w.feed(0, b"\x1b[?1049h");
    w.key(Key::Command('f'), "c");
    assert!(w.rt.find("find").is_none());
    assert_eq!(w.written(0), "\u{6}");
    w.key(Key::Command('f'), "cs");
    assert!(w.rt.find("find").is_some());
}

#[test]
fn a_link_is_underlined_under_the_pointer_and_opens_with_ctrl_click() {
    let mut w = linux();
    w.click("server-1");
    w.feed(0, b"see https://example.com/docs for more\r\nedit /etc/hosts or src/main.rs:12\r\nweb-7731:~$ ");
    // Over the web link: it's the one hovered, underlined with a line.
    let (x, y) = w.cell(0, 8);
    w.rt.pointer_move(x, y);
    w.settle();
    let hover = w.pane().over.links.hover.clone().expect("the link under the pointer");
    assert_eq!(hover.link.target, "https://example.com/docs");
    assert_eq!(hover.parts, [(0, 4..28)]);
    assert!(!hover.dotted());
    // The hint waits for the pointer to rest.
    assert!(w.rt.find("link-hint").is_none());
    w.wait(0.6);
    assert!(w.rt.find("link-hint").is_some());
    assert!(w.tree().contains("Click to open"), "{}", w.tree());
    // Off the link nothing is underlined.
    let (x, y) = w.cell(0, 1);
    w.rt.pointer_move(x, y);
    w.settle();
    assert!(w.pane().over.links.hover.is_none());
    // A path: dotted, and Ctrl+click asks the window for it: the machine's Files shows the
    // folder it is in. Nothing reaches the shell, nothing is selected.
    let (x, y) = w.cell(1, 7);
    w.rt.pointer_move(x, y);
    w.settle();
    assert!(w.pane().over.links.hover.as_ref().is_some_and(|h| h.dotted() && h.link.target == "/etc/hosts"));
    w.hold(CTRL);
    w.rt.pointer_down(x, y);
    w.rt.frame(1.0 / 60.0);
    w.rt.pointer_up(x, y);
    w.settle();
    let files = w.rt.state.bench.active().filter(|t| t.kind == TabKind::Files && t.server == WEB).map(|t| t.id).expect("Files on web-7731 is on screen");
    assert_eq!(w.rt.state.screens.files[&files].browser.asked(), "/etc");
    assert_eq!(w.written(0), "");
    assert!(w.rt.state.panes.values().all(|p| p.view.borrow().selection.is_none()));
    w.hold(Mods::default());
}

#[test]
fn the_scroll_bar_follows_the_history_and_new_output_offers_the_bottom() {
    let mut w = linux();
    w.click("server-1");
    w.feed(0, b"web-7731:~$ ");
    assert!(w.rt.find("scroll").is_none(), "a scroll bar with nothing to scroll");
    with_history(&mut w, 0, 200);
    assert!(w.rt.find("scroll").is_some());
    let bottom = w.pane().scroll_view();
    assert_eq!(bottom.top + bottom.rows, bottom.total);
    // Shift+Page Up: a screen up.
    w.key(Key::PageUp, "s");
    let up = w.pane().scroll_view();
    assert_eq!(up.top + up.rows, bottom.top);
    assert!(w.rt.find("to-bottom").is_none(), "nothing new was printed yet");
    // The thumb moved up with it.
    let [_, track_y, _, _] = w.rect("scroll").unwrap();
    let [_, thumb_y, _, thumb_h] = w.rect("thumb").unwrap();
    assert!(thumb_y > track_y && thumb_y + thumb_h < track_y + 716.0 - 1.0, "{thumb_y} {thumb_h}");
    // New output while scrolled up: the view stays, and the way back down is offered.
    w.feed(0, b"\r\nnews\r\nweb-7731:~$ ");
    assert!(w.rt.find("to-bottom").is_some());
    assert!(w.tree().contains("Jump to the bottom"));
    w.click("to-bottom");
    let v = w.pane().scroll_view();
    assert_eq!(v.top + v.rows, v.total);
    assert!(w.rt.find("to-bottom").is_none());
    // A press on the track above the thumb goes a screen up.
    let [x, y, tw, _] = w.rect("scroll").unwrap();
    w.rt.pointer_down(x + tw / 2.0, y + 4.0);
    w.rt.frame(1.0 / 60.0);
    w.rt.pointer_up(x + tw / 2.0, y + 4.0);
    w.settle();
    let v2 = w.pane().scroll_view();
    assert_eq!(v2.top + v2.rows - 1, v.top);
    // Typing goes to the prompt at the bottom.
    w.typed("x");
    let v3 = w.pane().scroll_view();
    assert_eq!(v3.top + v3.rows, v3.total);
}

/// What a fake tmux session was asked, and what it answers with.
#[derive(Default)]
struct Tmux {
    asks: Vec<Ask>,
    rows: String,
    history: Option<String>,
    /// What the pane copied to the clipboard, in order.
    copies: Vec<String>,
}

/// A session in tmux on a server: it answers the pane's asks at once.
struct TmuxLink {
    seen: Arc<Mutex<Seen>>,
    tmux: Arc<Mutex<Tmux>>,
}

impl TermLink for TmuxLink {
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
    fn note_copy(&self, text: &str) {
        self.tmux.lock().unwrap().copies.push(text.to_owned());
    }
    fn ask(&self, ask: Ask, done: Answer) -> bool {
        let mut tmux = self.tmux.lock().unwrap();
        tmux.asks.push(ask.clone());
        done(match ask {
            Ask::Rows => Some(Reply::Rows(tmux.rows.clone())),
            Ask::History { .. } => tmux.history.clone().map(|text| Reply::History { text, away_ms: Some(41 * 60_000) }),
            Ask::Scroll { position } => Some(Reply::Scroll(TmuxScroll { in_mode: position.is_some_and(|p| p > 0), position: position.unwrap_or(0), history: 480, height: 33, limit: 2000, program: false })),
            _ => None,
        });
        true
    }
}

struct TmuxBackend(Arc<Mutex<World>>, Arc<Mutex<Tmux>>);

impl Backend for TmuxBackend {
    fn terminal(&mut self, _: Option<&Server>, tab: &Tab) -> Box<dyn TermLink> {
        let seen = Arc::new(Mutex::new(Seen::default()));
        self.0.lock().unwrap().sessions.push((tab.server.clone(), seen.clone()));
        Box::new(TmuxLink { seen, tmux: self.1.clone() })
    }
    fn replays(&self) -> bool {
        true
    }
}

/// A window whose servers have tmux.
fn with_tmux() -> (Window, Arc<Mutex<Tmux>>) {
    crate::fonts::declare();
    let world = Arc::new(Mutex::new(World::default()));
    let tmux = Arc::new(Mutex::new(Tmux::default()));
    let posted: Queue = Arc::new(Mutex::new(Vec::new()));
    let queue = posted.clone();
    let post: Post = Arc::new(move |f| queue.lock().unwrap().push(f));
    let options = Options { pane: PaneOptions { blink: false, ..Options::default().pane }, frame: Frame::Linux, mac_keys: false, ..Options::default() };
    let shell = Shell::new(Workbench::new(servers()), Box::new(TmuxBackend(world.clone(), tmux.clone())), options, Some(Remote::new(post)));
    let text = rune::text::TextSystem::new(crate::fonts::FONTS, crate::fonts::FAMILIES);
    let mut rt = Runtime::with_text(shell, view, (1280.0, 800.0), Env::new(true, 1.0), text);
    rt.poll = Some(|s, clock, tx| s.poll(clock, tx));
    rt.on_key = Some(|s, ev, tx| s.key(ev, tx));
    let mut w = Window { rt, world, posted };
    w.settle();
    (w, tmux)
}

#[test]
fn in_tmux_the_history_found_and_scrolled_is_tmuxs() {
    let (mut w, tmux) = with_tmux();
    w.click("server-1");
    // tmux reports its history in the title: 480 lines above a 33-row screen.
    w.feed(0, b"\x1b]2;sshee-scroll 0 480 33 2000\x07web-7731:~$ ");
    let v = w.pane().scroll_view();
    assert_eq!((v.total, v.top, v.rows), (513, 480, 33));
    assert!(w.rt.find("scroll").is_some());
    // A find reads tmux's rows from the server, once, and counts what is far above the screen.
    let mut rows = String::new();
    for n in 0..513 {
        rows.push_str(if n == 10 || n == 500 { "the needle\n" } else { "hay\n" });
    }
    tmux.lock().unwrap().rows = rows;
    w.key(Key::Command('f'), "cs");
    w.typed("needle");
    assert!(w.tree().contains("2 of 2"), "{}", w.tree());
    // (Which agents the server has is asked once it connects.)
    assert_eq!(tmux.lock().unwrap().asks.iter().filter(|a| **a != Ask::Agents).collect::<Vec<_>>(), [&Ask::Rows]);
    // The older match is 502 rows up from the bottom: tmux is asked to scroll there.
    w.key(Key::Enter, "");
    assert!(w.tree().contains("1 of 2"));
    let asks = tmux.lock().unwrap().asks.clone();
    assert!(matches!(asks.last(), Some(Ask::Scroll { position: Some(p) }) if (470..=502).contains(p)), "{asks:?}");
    let v = w.pane().scroll_view();
    assert!(v.top < 40, "{v:?}");
    // Ctrl+F alone stays the program's until something says which program is in front.
    w.key(Key::Escape, "");
    w.key(Key::Command('f'), "c");
    assert!(w.rt.find("find").is_none());
    w.pane().set_foreground(Some("bash".into()));
    w.key(Key::Command('f'), "c");
    assert!(w.rt.find("find").is_some());
    w.key(Key::Escape, "");
    w.pane().set_foreground(Some("vim".into()));
    w.key(Key::Command('f'), "c");
    assert!(w.rt.find("find").is_none());
}

#[test]
fn back_from_a_dropped_connection_a_line_says_what_was_printed_meanwhile() {
    let (mut w, tmux) = with_tmux();
    w.click("server-1");
    w.feed(0, b"web-7731:~$ make deploy\r\nbuilding\r\npushing\r\n");
    let status = w.session(0).lock().unwrap().status.clone().unwrap();
    status(LinkStatus::Reconnecting { note: "reconnecting (try 1)".into() });
    w.settle();
    assert!(w.rt.find("away").is_none());
    // Back: tmux redraws, and its history has two more lines than the screen had.
    tmux.lock().unwrap().history = Some("web-7731:~$ make deploy\nbuilding\npushing\nERROR: the registry refused the image\ndone in 41 min\n".into());
    status(LinkStatus::Connected { durable: true });
    w.settle();
    w.feed(0, b"ERROR: the registry refused the image\r\ndone in 41 min\r\nweb-7731:~$ ");
    assert!(w.rt.find("away").is_none(), "the history is read once tmux has had a moment to redraw");
    w.wait(0.8);
    assert!(w.tree().contains("While you were away (41 min): 2 new lines, 1 error"), "{}", w.tree());
    // The line sits above the first new line, and the rows under it moved down to make room.
    let line = w.line_of("ERROR: the registry");
    assert_eq!(w.pane().over.away.shown.as_ref().and_then(|s| s.above), Some(line));
    let [_, away_y, _, away_h] = w.rect("away").unwrap();
    let [_, below_y, ..] = w.rect("grid-below").unwrap();
    let [_, above_y, _, above_h] = w.rect("grid-above").unwrap();
    assert_eq!(away_y + away_h, below_y);
    assert_eq!(above_y + above_h, away_y);
    // A click on a cell under the line still lands on that cell.
    let (x, y) = w.cell(line, 0);
    let m = w.pane().metrics.get().unwrap();
    let inset = w.pane().inset(&m).unwrap();
    let drawn = y + inset.down;
    let [tx, ty, ..] = w.rect("term").unwrap();
    assert_eq!(w.pane().cell_at(x - tx, drawn - ty).map(|c| c.0), Some(line));
    // Its × takes it away, and the rows go back.
    w.click("away-close");
    assert!(w.rt.find("away").is_none() && w.rt.find("grid-below").is_none());
}

#[test]
fn the_panes_menu_copies_finds_clears_and_opens_a_terminal_here() {
    let mut w = linux();
    w.click("server-1");
    with_history(&mut w, 0, 60);
    let (x, y) = w.cell(5, 20);
    w.secondary(x, y);
    assert!(w.rt.find("menu").is_some());
    let tree = w.tree();
    for row in ["Copy", "Paste", "Select all", "Find", "Clear", "New terminal here"] {
        assert!(tree.contains(row), "{row} isn't in the menu: {tree}");
    }
    // Find.
    w.click("menu-find");
    assert!(w.rt.find("menu").is_none() && w.rt.find("find").is_some());
    w.key(Key::Escape, "");
    // Clear: the history goes.
    assert!(w.rt.find("scroll").is_some());
    w.secondary(x, y);
    w.click("menu-clear");
    assert!(w.rt.find("scroll").is_none(), "the history is still there");
    // New terminal here: on this machine, next to this tab.
    w.secondary(x, y);
    w.click("menu-new");
    assert_eq!(w.row(), "Terminal@web-7731 *Terminal 2@web-7731");
    // Escape closes the menu without doing anything.
    let (x, y) = w.cell(2, 2);
    w.secondary(x, y);
    assert!(w.rt.find("menu").is_some());
    w.key(Key::Escape, "");
    assert!(w.rt.find("menu").is_none());
    assert_eq!(w.row(), "Terminal@web-7731 *Terminal 2@web-7731");
    // A program that asked for the mouse gets the secondary button; Shift opens the menu.
    w.feed(1, b"\x1b[?1000h\x1b[?1006h");
    w.secondary(x, y);
    assert!(w.rt.find("menu").is_none());
    assert!(w.written(1).contains("\u{1b}[<2;"), "{:?}", w.written(1));
}

#[test]
fn streamer_mode_hides_names_everywhere_at_once_and_shows_them_again() {
    let mut w = linux();
    w.click("server-1");
    let secret = made_up_secret(3, 0);
    w.feed(0, format!("deploy@web-7731:~$ ssh postgres@db-main\r\nTOKEN={secret}\r\n").as_bytes());
    w.click("server-2");
    w.click("server-1");
    let before = w.tree();
    assert!(before.contains("web-7731") && before.contains("db-main") && before.contains("deploy@web-7731:~$ ssh postgres@db-main"));
    // The eye's shortcut.
    w.key(Key::Command('h'), "cs");
    assert!(w.rt.state.streaming());
    let tree = w.tree();
    for name in ["web-7731", "db-main", "postgres", "deploy", "203.0.113"] {
        assert!(!tree.contains(name), "{name} still shows: {tree}");
    }
    // Servers are numbered instead, in the title, the tabs and the sidebar's tooltips.
    assert!(tree.contains("Server 1") && tree.contains("Server 2") && tree.contains("Terminal, Server 2"), "{tree}");
    assert!(tree.contains("This computer"));
    // The terminal's text is still there, with the names dotted, and nothing was cleared.
    assert!(tree.contains("••••••@••••••••:~$ ssh ••••••••@•••••••"), "{tree}");
    // A secret can't be clicked open while streaming.
    let line = w.line_of("TOKEN=");
    let (x, y) = w.cell(line, 10);
    w.rt.pointer_down(x, y);
    w.rt.frame(1.0 / 60.0);
    w.rt.pointer_up(x, y);
    w.settle();
    assert!(!w.tree().contains(&secret[4..12]));
    // A find doesn't find a hidden name.
    w.key(Key::Command('f'), "cs");
    w.typed("db-main");
    assert!(w.tree().contains("No results"), "{}", w.tree());
    w.key(Key::Escape, "");
    // A terminal opened while streaming is hidden from its first frame.
    w.plus_terminal();
    w.feed(2, b"deploy@web-7731:~$ ");
    assert!(!w.tree().contains("deploy@web-7731"));
    // "Streamer mode" in the status bar turns it off: everything is back.
    w.click("streamer");
    assert!(!w.rt.state.streaming());
    let tree = w.tree();
    assert!(tree.contains("web-7731") && tree.contains("deploy@web-7731:~$"), "{tree}");
}

#[test]
fn a_terminal_tab_is_named_after_the_shells_folder() {
    let mut w = linux();
    w.click("server-1");
    assert_eq!(w.row(), "*Terminal@web-7731");
    // OSC 7: the folder. The server's user is deploy, so its home is a tilde.
    w.feed(0, b"\x1b]7;file://web-7731/home/deploy/shop\x07deploy@web-7731:~/shop$ ");
    assert_eq!(w.row(), "*~/shop@web-7731");
    // The title a shell sets says it too.
    w.feed(0, b"\x1b]0;deploy@web-7731: /etc/nginx\x07");
    assert_eq!(w.row(), "*/etc/nginx@web-7731");
    // Another program's title names nothing.
    w.feed(0, b"\x1b]0;vim notes.md\x07");
    assert_eq!(w.row(), "*/etc/nginx@web-7731");
    // A tab something else named keeps its name.
    let id = w.rt.state.bench.active_id().unwrap();
    w.rt.update(|s, _| s.bench.set_title(id, Some("Migration 0042".into())));
    w.feed(0, b"\x1b]7;file://web-7731/tmp\x07");
    assert_eq!(w.row(), "*Migration 0042@web-7731");
}

#[test]
fn a_tabs_menu_closes_duplicates_and_shows_side_by_side() {
    let mut w = linux();
    w.click("server-1");
    w.plus_terminal();
    w.plus_terminal();
    w.click("server-2");
    assert_eq!(w.row(), "Terminal@web-7731 Terminal 2@web-7731 Terminal 3@web-7731 *Terminal@db-main");
    let ids: Vec<u64> = w.rt.state.bench.tabs().iter().map(|t| t.id.0).collect();
    let menu = |w: &mut Window, n: usize| {
        let (x, y) = w.rt.find(&format!("tab-{}", ids[n])).unwrap();
        w.secondary(x, y);
        assert!(w.rt.find("tab-menu").is_some(), "no menu for tab {n}");
    };
    menu(&mut w, 1);
    let tree = w.tree();
    for row in ["Show beside this one", "Show below this one", "Duplicate tab", "Close tab", "Close other tabs", "Close tabs to the right"] {
        assert!(tree.contains(row), "{row}: {tree}");
    }
    // Duplicate: another terminal of that machine, right after it.
    w.click("tab-duplicate");
    assert!(w.rt.find("tab-menu").is_none());
    assert_eq!(w.row(), "Terminal@web-7731 Terminal 2@web-7731 *Terminal 4@web-7731 Terminal 3@web-7731 Terminal@db-main");
    // Close tabs to the right of the second.
    menu(&mut w, 1);
    w.click("tab-close-right");
    assert_eq!(w.row(), "Terminal@web-7731 *Terminal 2@web-7731");
    // Close the others.
    menu(&mut w, 1);
    w.click("tab-close-others");
    assert_eq!(w.row(), "*Terminal 2@web-7731");
    // Every closed tab's session ended.
    let ended = (0..w.sessions()).filter(|n| w.session(*n).lock().unwrap().ended).count();
    assert_eq!(ended, w.sessions() - 1);
    // Escape closes the menu.
    menu(&mut w, 1);
    w.key(Key::Escape, "");
    assert!(w.rt.find("tab-menu").is_none());
    assert_eq!(w.row(), "*Terminal 2@web-7731");
}

#[test]
fn a_tab_is_dragged_to_another_place_in_the_row() {
    let mut w = linux();
    w.click("server-1");
    w.plus_terminal();
    w.click("server-2");
    assert_eq!(w.row(), "Terminal@web-7731 Terminal 2@web-7731 *Terminal@db-main");
    let ids: Vec<u64> = w.rt.state.bench.tabs().iter().map(|t| t.id.0).collect();
    let centre = |w: &Window, n: usize| {
        let [x, y, tw, th] = w.rect(&format!("tab-{}", ids[n])).unwrap();
        (x + tw / 2.0, y + th / 2.0)
    };
    // The first tab, dragged past the middle of the second: they swap.
    let (x0, y0) = centre(&w, 0);
    let (x1, _) = centre(&w, 1);
    w.rt.pointer_down(x0, y0);
    w.rt.frame(1.0 / 60.0);
    for step in 1..=8 {
        w.rt.pointer_move(x0 + (x1 + 12.0 - x0) * step as f32 / 8.0, y0);
        w.rt.frame(1.0 / 60.0);
    }
    w.rt.pointer_up(x1 + 12.0, y0);
    w.settle();
    assert_eq!(w.row(), "Terminal 2@web-7731 *Terminal@web-7731 Terminal@db-main");
    // Across machines: db-main's tab dragged to the front of the row.
    let (x2, y2) = centre(&w, 2);
    w.rt.pointer_down(x2, y2);
    w.rt.frame(1.0 / 60.0);
    let first = w.rect(&format!("tab-{}", ids[1])).unwrap()[0];
    for step in 1..=8 {
        w.rt.pointer_move(x2 + (first + 2.0 - x2) * step as f32 / 8.0, y2);
        w.rt.frame(1.0 / 60.0);
    }
    w.rt.pointer_up(first + 2.0, y2);
    w.settle();
    assert_eq!(w.row(), "*Terminal@db-main Terminal 2@web-7731 Terminal@web-7731");
    // A click without a drag only goes to the tab.
    w.click(&format!("tab-{}", ids[1]));
    assert_eq!(w.row(), "Terminal@db-main *Terminal 2@web-7731 Terminal@web-7731");
}

#[test]
fn the_row_keeps_still_under_the_pointer() {
    let mut w = linux();
    w.click("server-1");
    w.plus_terminal();
    w.plus_terminal();
    let ids: Vec<TabId> = w.rt.state.bench.tabs().iter().map(|t| t.id).collect();
    let x_of = |w: &Window, n: usize| w.rect(&format!("tab-{}", ids[n].0)).unwrap();
    let before = (x_of(&w, 1), x_of(&w, 2));
    // The pointer comes over the row; then the first tab's shell renames it to something long.
    let (x, y) = w.rt.find(&format!("tab-{}", ids[1].0)).unwrap();
    w.rt.pointer_move(x, y);
    w.settle();
    let first = ids[0];
    w.rt.update(|s, _| s.bench.set_title(first, Some("~/a/much/longer/folder/name".into())));
    w.settle();
    assert_eq!((x_of(&w, 1), x_of(&w, 2)), before, "the row moved under the pointer");
    // The pointer leaves: now the row makes room for the name.
    w.rt.pointer_move(700.0, 400.0);
    w.settle();
    assert!(x_of(&w, 1)[0] > before.0[0] + 20.0);
}

#[test]
fn tabs_that_do_not_fit_are_in_the_list_and_one_that_waits_shows_there() {
    let mut w = linux();
    w.click("server-1");
    assert!(w.rt.find("tab-list").is_none());
    for _ in 0..24 {
        w.rt.update(|s, tx| s.new_terminal(tx));
    }
    w.settle();
    // The row can't hold 25 tabs: a run of them with the tab on screen in it, and the list.
    assert!(w.rt.find("tab-list").is_some());
    let tabs = w.rt.state.bench.tabs().to_vec();
    let drawn: Vec<bool> = tabs.iter().map(|t| w.rt.find(&format!("tab-{}", t.id.0)).is_some()).collect();
    assert!(drawn[24] && !drawn[0], "{drawn:?}");
    for t in tabs.iter().filter(|t| w.rt.find(&format!("tab-{}", t.id.0)).is_some()) {
        let [x, _, tw, _] = w.rect(&format!("tab-{}", t.id.0)).unwrap();
        assert!(x + tw <= 1280.0 && tw >= 60.0, "tab {} at {x} is {tw} wide", t.id.0);
    }
    assert!(w.rt.find("new-tab").is_some_and(|(x, _)| x < 1280.0));
    // The first tab's program rings: it's out of sight, so the list's button says so.
    assert!(w.rt.find("tab-list-waits").is_none());
    w.feed(0, b"\x07");
    assert!(w.rt.find("tab-list-waits").is_some());
    // The list names every tab; a pick goes to it, and the row moves to show it.
    w.click("tab-list");
    assert!(w.rt.find("tab-list-menu").is_some());
    assert!(w.tree().contains("Terminal, web-7731, Needs you"), "{}", w.tree());
    w.click(&format!("list-{}", tabs[0].id.0));
    assert!(w.rt.find("tab-list-menu").is_none());
    assert_eq!(w.rt.state.bench.active_id(), Some(tabs[0].id));
    assert!(w.rt.find(&format!("tab-{}", tabs[0].id.0)).is_some());
    assert!(w.rt.find("tab-list-waits").is_none());
}

#[test]
fn two_tabs_side_by_side_share_the_page_and_come_apart_without_closing() {
    let mut w = linux();
    w.click("server-1");
    w.plus_terminal();
    let ids: Vec<TabId> = w.rt.state.bench.tabs().iter().map(|t| t.id).collect();
    let pane = |n: usize| format!("pane-{}", ids[n].0);
    assert!(w.rt.find("side").is_none());
    // The shortcut: the tab on screen (the second) beside its neighbour.
    w.key(Key::Command('s'), "cs");
    assert!(w.rt.find("side").is_some());
    let (left, right) = (w.rect(&pane(1)).unwrap(), w.rect(&pane(0)).unwrap());
    assert!(left[0] < right[0] && (left[2] - right[2]).abs() < 12.0, "{left:?} {right:?}");
    assert_eq!(w.sessions(), 2);
    // Both are drawn; keys go to the tab you're on.
    w.typed("a");
    assert_eq!((w.written(0), w.written(1)), (String::new(), "a".into()));
    // A press on the other side makes it the tab you're on.
    let (x, y) = (right[0] + right[2] / 2.0, right[1] + right[3] / 2.0);
    w.rt.pointer_down(x, y);
    w.rt.frame(1.0 / 60.0);
    w.rt.pointer_up(x, y);
    w.settle();
    assert_eq!(w.rt.state.bench.active_id(), Some(ids[0]));
    assert!(w.rt.find("side").is_some(), "the pair came apart on a click");
    w.typed("b");
    assert_eq!((w.written(0), w.written(1)), ("b".into(), "a".into()));
    // The divider, dragged left: the left side narrows, as far as it may.
    let [dx, dy, dw, dh] = w.rect("divider-0").unwrap();
    w.rt.pointer_down(dx + dw / 2.0, dy + dh / 2.0);
    w.rt.frame(1.0 / 60.0);
    w.rt.pointer_move(dx - 200.0, dy + dh / 2.0);
    w.rt.frame(1.0 / 60.0);
    w.rt.pointer_up(dx - 200.0, dy + dh / 2.0);
    w.settle();
    let narrowed = w.rect(&pane(1)).unwrap();
    assert!((narrowed[2] - (left[2] - 200.0)).abs() < 8.0, "{narrowed:?} from {left:?}");
    w.rt.pointer_down(dx - 200.0, dy + dh / 2.0);
    w.rt.frame(1.0 / 60.0);
    w.rt.pointer_move(60.0, dy + dh / 2.0);
    w.rt.frame(1.0 / 60.0);
    w.rt.pointer_up(60.0, dy + dh / 2.0);
    w.settle();
    // Not narrower than 0.10's 140 points.
    assert!(w.rect(&pane(1)).unwrap()[2] >= 139.0, "a side was squeezed away");
    // A side's ×: one at a time again, and both tabs are still open and running. (On the pane
    // you're not in, the header's buttons come out under the pointer.)
    let close = format!("side-close-{}", ids[1].0);
    let (cx, cy) = w.rt.find(&close).unwrap();
    w.rt.pointer_move(cx, cy);
    for _ in 0..20 {
        w.rt.frame(1.0 / 60.0);
    }
    w.click(&close);
    assert!(w.rt.find("side").is_none());
    assert_eq!(w.row(), "*Terminal@web-7731 Terminal 2@web-7731");
    assert!((0..2).all(|n| !w.session(n).lock().unwrap().ended));
    // With one tab on the machine the shortcut opens a terminal beside it; closing a side's
    // tab ends the pair.
    w.click("server-2");
    w.key(Key::Command('s'), "cs");
    assert_eq!(w.row(), "Terminal@web-7731 Terminal 2@web-7731 *Terminal@db-main Terminal 2@db-main");
    assert!(w.rt.find("side").is_some());
    w.key(Key::Command('w'), "cs");
    assert!(w.rt.find("side").is_none());
    assert_eq!(w.row(), "Terminal@web-7731 Terminal 2@web-7731 *Terminal 2@db-main");
}

const SHIFT: Mods = Mods { shift: true, ctrl: false, cmd: false, alt: false, logo: false };

impl Window {
    /// A press at `from`, a drag to `to` and a release, with whatever modifiers are held.
    pub(super) fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
        self.rt.pointer_down(from.0, from.1);
        self.rt.frame(1.0 / 60.0);
        for step in 1..=4 {
            let k = step as f32 / 4.0;
            self.rt.pointer_move(from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k);
            self.rt.frame(1.0 / 60.0);
        }
        self.rt.pointer_up(to.0, to.1);
        self.settle();
    }

    /// Drags over the first `chars` characters of view line `line`: from the left half of the
    /// first cell to the right half of the last.
    fn select(&mut self, line: usize, chars: u16) {
        let (x0, y) = self.cell(line, 0);
        let (x1, _) = self.cell(line, chars - 1);
        self.drag((x0 - 3.0, y), (x1 + 3.0, y));
    }
}

/// What reached the clipboard from the first terminal of a [`with_tmux`] window.
fn copies(tmux: &Arc<Mutex<Tmux>>) -> Vec<String> {
    tmux.lock().unwrap().copies.clone()
}

#[test]
fn with_copy_on_select_off_only_the_copy_key_and_the_menu_copy() {
    let (mut w, tmux) = with_tmux();
    w.click("server-1");
    w.feed(0, b"hello world\r\nweb-7731:~$ ");
    // On, as it comes: a selection that rests is copied, once.
    w.select(0, 5);
    assert!(copies(&tmux).is_empty(), "copied before the selection rested");
    w.wait(0.4);
    assert_eq!(copies(&tmux), ["hello"]);
    // Off: selecting never touches the clipboard.
    w.rt.update(|s, _| s.set_copy_modes(false, true));
    w.select(0, 11);
    w.wait(0.6);
    assert_eq!(copies(&tmux), ["hello"]);
    assert!(w.pane().view.borrow().selection.is_some());
    // Ctrl+Shift+C copies what is selected, and so does the menu.
    w.key(Key::Command('c'), "cs");
    assert_eq!(copies(&tmux), ["hello", "hello world"]);
    let (x, y) = w.cell(1, 30);
    w.secondary(x, y);
    w.click("menu-copy");
    assert_eq!(copies(&tmux), ["hello", "hello world", "hello world"]);
    // Nothing of this was typed into the shell.
    assert_eq!(w.written(0), "");
    // A terminal opened later has the setting too.
    w.plus_terminal();
    assert!(!w.pane().options.copy_on_select && w.pane().options.program_clipboard);
}

#[test]
fn a_program_with_the_mouse_gets_the_drag_and_shift_selects() {
    let (mut w, tmux) = with_tmux();
    w.click("server-1");
    w.feed(0, b"hello world\r\n\x1b[?1002h\x1b[?1006h");
    // The program asked for the mouse: a drag is its own (press, moves, release), and
    // nothing is selected here, so nothing is copied here.
    w.select(0, 5);
    w.wait(0.4);
    let reports = w.written(0);
    assert!(reports.starts_with("\u{1b}[<0;1;1M") && reports.ends_with("\u{1b}[<0;5;1m"), "{reports:?}");
    assert!(w.pane().view.borrow().selection.is_none());
    assert!(copies(&tmux).is_empty());
    // Shift makes the drag a selection of the terminal's own: nothing is reported, and (copy
    // on select being on) it is copied once.
    w.hold(SHIFT);
    w.select(0, 5);
    w.hold(Mods::default());
    w.wait(0.4);
    assert_eq!(w.written(0), reports, "a Shift+drag reached the program");
    assert!(w.pane().view.borrow().selection.is_some());
    assert_eq!(copies(&tmux), ["hello"]);
}

/// OpenCode takes a click with a drag in it for a selection, and its button does nothing: a
/// hand's tremble within a click isn't reported, not even over a cell's edge.
#[test]
fn a_click_that_trembles_reaches_the_program_as_a_click() {
    let (mut w, _) = with_tmux();
    w.click("server-1");
    w.feed(0, b"[ Yes ]  [ No ]\r\n\x1b[?1003h\x1b[?1006h");
    let (x, y) = w.cell(0, 2);
    let clicks = |w: &Window| w.written(0).split('\u{1b}').filter(|r| !r.is_empty() && !r.starts_with("[<35;")).collect::<Vec<_>>().join(" ");
    w.drag((x, y), (x + 1.0, y + 1.0));
    assert_eq!(clicks(&w), "[<0;3;1M [<0;3;1m");
    // From the cell's last point over its right edge and no further.
    let edge = (x + w.cell(0, 3).0) / 2.0;
    w.drag((edge - 0.5, y), (edge + 1.5, y));
    assert_eq!(clicks(&w), "[<0;3;1M [<0;3;1m [<0;3;1M [<0;3;1m");
    // A real drag is one.
    w.drag((x, y), (x + 40.0, y));
    assert!(clicks(&w).contains("[<32;"), "{}", clicks(&w));
}

#[test]
fn a_program_that_copies_its_own_selection_writes_the_clipboard_once_or_not_at_all() {
    // As OpenCode does: it takes the mouse, selects in its own way, and sends what was
    // selected to the clipboard itself (OSC 52) when the button comes up.
    let osc52 = b"\x1b]52;c;cGlja2Vk\x07";
    let (mut w, tmux) = with_tmux();
    w.click("server-1");
    w.feed(0, b"hello world\r\n\x1b[?1000h\x1b[?1002h\x1b[?1006h");
    w.select(0, 5);
    w.feed(0, osc52);
    w.wait(0.6);
    // One write: the program's. The terminal's own copy on select never ran.
    assert_eq!(copies(&tmux), ["picked"]);
    // Programs may not write the clipboard: the same again writes nothing at all.
    w.rt.update(|s, _| s.set_copy_modes(true, false));
    w.select(0, 5);
    w.feed(0, osc52);
    w.wait(0.6);
    assert_eq!(copies(&tmux), ["picked"]);
    // And with both off, still nothing, while the copy key works on a Shift selection.
    w.rt.update(|s, _| s.set_copy_modes(false, false));
    w.hold(SHIFT);
    w.select(0, 5);
    w.hold(Mods::default());
    w.feed(0, osc52);
    w.wait(0.6);
    assert_eq!(copies(&tmux), ["picked"]);
    w.key(Key::Command('c'), "cs");
    assert_eq!(copies(&tmux), ["picked", "hello"]);
}

/// Every place a server's name or address is drawn outside a terminal, with streamer mode on:
/// the main menu's tiles and what runs there, the title and its menu, "+", a server's card and
/// menu, the palette (and its `srv:` list), Add a server. None shows a name, a user or an
/// address. Its shortcut works over the palette and a menu too.
#[test]
fn streamer_mode_leaves_no_name_or_address_anywhere_in_the_window() {
    const HIDDEN: [&str; 5] = ["web-7731", "db-main", "deploy", "postgres", "203.0.113"];
    let mut w = linux();
    w.click("server-1");
    w.click("server-2");
    w.rt.update(|s, tx| s.show_home(tx));
    w.settle();
    assert!(w.tree().contains("db-main"));
    // The palette's rows that name a server are there to hide.
    w.rt.update(|s, tx| s.open_palette("workspace", tx));
    w.settle();
    assert!(w.tree().contains("Workspace for db-main"), "{}", w.tree());
    w.key(Key::Escape, "");
    // No eye in the top row: off, streamer mode shows nowhere in the window's chrome.
    assert!(w.rt.find("streamer").is_none());
    w.rt.update(|s, tx| s.toggle_streamer(tx));
    w.settle();
    let check = |w: &Window, place: &str| {
        let tree = w.tree();
        for name in HIDDEN {
            assert!(!tree.contains(name), "{name} shows in {place}: {tree}");
        }
    };
    check(&w, "the main menu");
    // A server's card, under the pointer.
    w.rt.update(|s, tx| s.hover_server(1, true, tx));
    for _ in 0..90 {
        w.rt.frame(1.0 / 60.0);
    }
    assert!(w.rt.find("server-card").is_some(), "the card came up");
    check(&w, "a server's card");
    w.rt.update(|s, tx| s.hover_server(1, false, tx));
    // A server's menu, and its Rename page.
    w.rt.update(|s, tx| s.open_server_menu("host:db", (300.0, 200.0), tx));
    w.settle();
    check(&w, "a server's menu");
    w.key(Key::Escape, "");
    // On a server: the title, its menu, "+" and one machine's page in it.
    w.click("server-1");
    check(&w, "the title");
    w.click("title");
    assert!(w.rt.find("title-menu").is_some());
    assert!(w.rt.find("tm-copy").is_none(), "no address to copy while streaming");
    check(&w, "the title's menu");
    w.key(Key::Escape, "");
    w.click("new-tab");
    w.click("nt-server-2");
    check(&w, "the + menu");
    w.key(Key::Escape, "");
    w.key(Key::Escape, "");
    // The palette, everything and the servers alone.
    for query in ["", "srv:", "file:", "stats", "workspace"] {
        w.rt.update(|s, tx| s.open_palette(query, tx));
        w.settle();
        check(&w, &format!("the palette ({query:?})"));
        w.key(Key::Escape, "");
    }
    // The shortcut over the palette: names come back at once, and hide again.
    w.rt.update(|s, tx| s.open_palette("", tx));
    w.settle();
    w.key(Key::Command('h'), "cs");
    assert!(!w.rt.state.streaming() && w.rt.find("palette").is_some(), "toggled, the palette still open");
    w.key(Key::Command('h'), "cs");
    assert!(w.rt.state.streaming());
    w.key(Key::Escape, "");
    // And over the "+" menu.
    w.click("new-tab");
    w.key(Key::Command('h'), "cs");
    assert!(!w.rt.state.streaming());
}

/// The title names the machine and its address; a click opens its tools.
#[test]
fn the_title_shows_the_address_and_opens_the_machines_tools() {
    let mut w = linux();
    w.click("server-1");
    assert!(w.tree().contains("deploy@203.0.113.17"), "{}", w.tree());
    w.click("title");
    w.click("tm-files");
    assert_eq!(w.row(), "Terminal@web-7731 *Files@web-7731");
    w.click("title");
    w.key(Key::Down, "");
    w.key(Key::Enter, "");
    assert_eq!(w.row(), "Terminal@web-7731 Files@web-7731 *Terminal 2@web-7731");
    // On the main menu it is the app's name, and the palette.
    w.rt.update(|s, tx| s.show_home(tx));
    w.settle();
    w.click("title");
    assert!(w.rt.find("palette").is_some());
}

/// A tab's menu: New terminal and Files on its machine, and key caps as Settings has them.
#[test]
fn a_tabs_menu_opens_a_terminal_or_files_on_its_machine() {
    let mut w = linux();
    w.click("server-1");
    w.click("server-2");
    let first = w.rt.state.bench.tabs()[0].id;
    let (x, y) = w.rt.find(&format!("tab-{}", first.0)).unwrap();
    w.rt.update(|s, tx| s.open_tab_menu(first, [x, y], tx));
    w.settle();
    assert!(w.tree().contains("New terminal") && w.tree().contains("Files"), "{}", w.tree());
    w.click("tab-files");
    assert_eq!(w.row(), "Terminal@web-7731 *Files@web-7731 Terminal@db-main");
    w.rt.update(|s, tx| s.open_tab_menu(first, [x, y], tx));
    w.settle();
    w.click("tab-new-terminal");
    assert!(w.row().contains("*Terminal 2@web-7731"), "{}", w.row());
}

/// While the sidebar is hidden, its foot is in the top row.
#[test]
fn with_the_sidebar_hidden_its_foot_is_in_the_top_row() {
    let mut w = linux();
    assert!(w.rt.find("bar-tools").is_none());
    w.click("sidebar");
    for key in ["bar-check", "bar-tor", "bar-settings"] {
        assert!(w.rt.find(key).is_some(), "{key}");
    }
    w.click("bar-settings");
    assert!(w.rt.state.screens.settings.open);
}

impl Window {
    /// A press at the middle of `rect`, as a person clicks into a pane.
    fn press_in(&mut self, [x, y, w, h]: [f32; 4]) {
        let (x, y) = (x + w / 2.0, y + h / 2.0);
        self.rt.pointer_down(x, y);
        self.rt.frame(1.0 / 60.0);
        self.rt.pointer_up(x, y);
        self.settle();
    }

    fn on_screen(&self) -> Vec<TabId> {
        self.rt.state.bench.on_screen()
    }
}

#[test]
fn split_right_and_down_open_terminals_beside_you_and_keys_follow_the_pane_you_are_in() {
    let mut w = linux();
    w.click("server-1");
    // 0.10's keys: Ctrl+Shift+D splits right, Ctrl+Shift+E splits down (not Files any more).
    w.key(Key::Command('d'), "cs");
    w.key(Key::Command('e'), "cs");
    let ids: Vec<TabId> = w.rt.state.bench.tabs().iter().map(|t| t.id).collect();
    assert_eq!(w.row(), "Terminal@web-7731 Terminal 2@web-7731 *Terminal 3@web-7731");
    assert_eq!(w.on_screen(), ids);
    assert!(w.rt.find("files-list").is_none());
    let rects: Vec<[f32; 4]> = ids.iter().map(|id| w.rect(&format!("pane-{}", id.0)).unwrap()).collect();
    // a at the left; b over c at the right, each half as tall.
    assert!(rects[0][0] < rects[1][0] && (rects[1][0] - rects[2][0]).abs() < 1.0, "{rects:?}");
    assert!(rects[1][1] < rects[2][1] && (rects[1][3] - rects[2][3]).abs() < 8.0, "{rects:?}");
    assert!(w.rect("divider-0").is_some() && w.rect("divider-1-0").is_some());
    assert_eq!(w.sessions(), 3);
    // The keyboard is in the pane made last; a click moves it.
    w.typed("c");
    w.press_in(rects[0]);
    assert_eq!(w.rt.state.bench.active_id(), Some(ids[0]));
    w.typed("a");
    w.press_in(rects[1]);
    w.typed("b");
    assert_eq!((w.written(0), w.written(1), w.written(2)), ("a".into(), "b".into(), "c".into()));
    // Ctrl+Tab walks the row, the panes among it.
    w.key(Key::Tab, "c");
    assert_eq!(w.rt.state.bench.active_id(), Some(ids[2]));
    assert_eq!(w.on_screen(), ids, "the page stays as it is");
    // The pane you're in says so to a screen reader too.
    assert!(w.tree().contains("Pane you're in"));
}

#[test]
fn fill_the_window_is_caught_before_the_terminal_and_shows_all_again() {
    let mut w = linux();
    w.click("server-1");
    w.key(Key::Command('d'), "cs");
    let ids: Vec<TabId> = w.rt.state.bench.tabs().iter().map(|t| t.id).collect();
    let before = w.written(1);
    // Ctrl+Shift+Enter: never an Enter in the terminal (it would run the typed line).
    w.key(Key::Enter, "cs");
    assert_eq!(w.written(1), before);
    assert_eq!(w.on_screen(), [ids[1]]);
    assert!(w.rt.find("divider-0").is_none());
    assert!(w.tree().contains("Show all 2 panes"));
    let alone = w.rect(&format!("pane-{}", ids[1].0)).unwrap();
    assert!(alone[2] > 1100.0, "{alone:?}");
    // "Show all 2 panes" and back; then the header's own button and a double click on it.
    w.click(&format!("side-all-{}", ids[1].0));
    assert_eq!(w.on_screen(), ids);
    w.click(&format!("side-zoom-{}", ids[0].0));
    assert_eq!((w.rt.state.bench.active_id(), w.on_screen()), (Some(ids[0]), vec![ids[0]]));
    w.key(Key::Enter, "cs");
    assert_eq!(w.on_screen(), ids);
    // Alone on the page, a tab fills the window already: the key does nothing, and still
    // never reaches the terminal.
    w.click(&format!("side-close-{}", ids[1].0));
    let before = w.written(0);
    w.key(Key::Enter, "cs");
    assert_eq!(w.written(0), before);
    assert_eq!(w.on_screen(), [ids[0]]);
}

#[test]
fn closing_a_pane_gives_its_room_to_the_pane_beside_it() {
    let mut w = linux();
    w.click("server-1");
    w.key(Key::Command('d'), "cs");
    w.key(Key::Command('d'), "cs");
    let ids: Vec<TabId> = w.rt.state.bench.tabs().iter().map(|t| t.id).collect();
    let width = |w: &Window, n: usize| w.rect(&format!("pane-{}", ids[n].0)).unwrap()[2];
    let (first, middle) = (width(&w, 0), width(&w, 1));
    assert!(first > middle * 1.8, "the second split halves the second pane: {first} {middle}");
    // The pane you're in (the last) closes: the one before it has its room and the keyboard.
    w.key(Key::Command('w'), "cs");
    assert_eq!(w.on_screen(), [ids[0], ids[1]]);
    assert_eq!(w.rt.state.bench.active_id(), Some(ids[1]));
    // Its room is shared out as the panes left had theirs: both grew.
    assert!(width(&w, 0) > first + 100.0 && width(&w, 1) > middle + 50.0, "{} {}", width(&w, 0), width(&w, 1));
    w.typed("x");
    assert_eq!(w.written(1), "x");
    assert!(w.session(2).lock().unwrap().ended);
}

#[test]
fn a_tab_dragged_onto_the_page_lands_beside_the_pane_under_it() {
    let mut w = linux();
    w.click("server-1");
    w.plus_terminal();
    let ids: Vec<TabId> = w.rt.state.bench.tabs().iter().map(|t| t.id).collect();
    w.click(&format!("tab-{}", ids[0].0));
    // The second tab, dragged down onto the bottom of the page: under the first.
    let (tx, ty) = w.rt.find(&format!("tab-{}", ids[1].0)).unwrap();
    let [px, py, pw, ph] = w.rect("page").unwrap();
    w.drag((tx, ty), (px + pw / 2.0, py + ph * 0.9));
    assert_eq!(w.on_screen(), ids);
    let (top, under) = (w.rect(&format!("pane-{}", ids[0].0)).unwrap(), w.rect(&format!("pane-{}", ids[1].0)).unwrap());
    assert!(top[1] < under[1] && (top[0] - under[0]).abs() < 1.0, "{top:?} {under:?}");
    assert_eq!(w.rt.state.bench.active_id(), Some(ids[1]), "you're on the tab you dropped");
    assert!(w.rt.find("drop-mark").is_none());
    // A pane's header dragged onto the row of tabs: a tab of its own again.
    let [hx, hy, hw, hh] = w.rect(&format!("side-head-{}", ids[1].0)).unwrap();
    w.drag((hx + 40.0, hy + hh / 2.0), (hx + hw / 2.0, 20.0));
    assert_eq!(w.on_screen(), [ids[0]], "the pane left keeps the page");
    assert_eq!(w.rt.state.bench.tabs().len(), 2);
    assert!(w.rt.state.bench.layout().groups().is_empty());
}

impl Window {
    /// A press on `from` and moves towards `to`, without the release: what the drag shows.
    pub(super) fn drag_to(&mut self, from: (f32, f32), to: (f32, f32)) {
        self.rt.pointer_down(from.0, from.1);
        self.rt.frame(1.0 / 60.0);
        for step in 1..=6 {
            let k = step as f32 / 6.0;
            self.rt.pointer_move(from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k);
            self.rt.frame(1.0 / 60.0);
        }
        self.settle();
    }
}

#[test]
fn the_tab_you_are_on_dragged_onto_its_page_splits_it_with_its_neighbour() {
    let mut w = linux();
    w.click("server-1");
    w.plus_terminal();
    w.plus_terminal();
    let ids: Vec<TabId> = w.rt.state.bench.tabs().iter().map(|t| t.id).collect();
    // On the middle tab: dragged down to the page's left side, it goes left of the tab before
    // it in the row, which takes the right.
    w.click(&format!("tab-{}", ids[1].0));
    let (tx, ty) = w.rt.find(&format!("tab-{}", ids[1].0)).unwrap();
    let [px, py, pw, ph] = w.rect("page").unwrap();
    let to = (px + pw * 0.1, py + ph / 2.0);
    w.drag_to((tx, ty), to);
    w.wait(0.6);
    // The page shows where it lands: its left half, named for the neighbour.
    let [mx, my, mw, mh] = w.rect("drop-mark").expect("the page shows where the tab lands");
    assert!(mx < px + 12.0 && mw < pw / 2.0 + 1.0 && mw > pw / 2.0 - 20.0 && my < py + 12.0 && mh > ph - 20.0, "{:?}", [mx, my, mw, mh]);
    assert!(w.tree().contains("Split with Terminal"), "{}", w.tree());
    // The tab is lifted under the pointer, over the page.
    let [cx, cy, cw, ch] = w.rect(&format!("tab-{}", ids[1].0)).unwrap();
    assert!((cx + cw / 2.0 - to.0).abs() < cw && (cy + ch / 2.0 - to.1).abs() < ch, "the tab follows the pointer: {:?}", [cx, cy]);
    w.rt.pointer_up(to.0, to.1);
    w.settle();
    assert_eq!(w.on_screen(), [ids[1], ids[0]]);
    let (left, right) = (w.rect(&format!("pane-{}", ids[1].0)).unwrap(), w.rect(&format!("pane-{}", ids[0].0)).unwrap());
    assert!(left[0] < right[0] && (left[1] - right[1]).abs() < 1.0, "{left:?} {right:?}");
    assert_eq!(w.rt.state.bench.active_id(), Some(ids[1]));
    assert!(w.rt.find("drop-mark").is_none());

    // The first tab has no tab before it: dropped at the page's bottom, it goes under the next.
    let mut w = linux();
    w.click("server-1");
    w.plus_terminal();
    let ids: Vec<TabId> = w.rt.state.bench.tabs().iter().map(|t| t.id).collect();
    w.click(&format!("tab-{}", ids[0].0));
    let (tx, ty) = w.rt.find(&format!("tab-{}", ids[0].0)).unwrap();
    let [px, py, pw, ph] = w.rect("page").unwrap();
    // The middle of the page goes to its nearest side: here, just below the middle, the bottom.
    w.drag((tx, ty), (px + pw / 2.0, py + ph * 0.62));
    assert_eq!(w.on_screen(), [ids[1], ids[0]]);
    let (top, under) = (w.rect(&format!("pane-{}", ids[1].0)).unwrap(), w.rect(&format!("pane-{}", ids[0].0)).unwrap());
    assert!(top[1] < under[1] && (top[0] - under[0]).abs() < 1.0, "{top:?} {under:?}");
    assert_eq!(w.rt.state.bench.active_id(), Some(ids[0]));
}

#[test]
fn a_tab_dragged_along_the_row_is_lifted_and_the_others_step_aside() {
    let mut w = linux();
    w.click("server-1");
    w.plus_terminal();
    w.plus_terminal();
    let ids: Vec<TabId> = w.rt.state.bench.tabs().iter().map(|t| t.id).collect();
    let rects: Vec<[f32; 4]> = ids.iter().map(|id| w.rect(&format!("tab-{}", id.0)).unwrap()).collect();
    let (x0, y0) = (rects[0][0] + rects[0][2] / 2.0, rects[0][1] + rects[0][3] / 2.0);
    // The first tab, past the middle of the second.
    let to = rects[1][0] + rects[1][2] * 0.75;
    w.drag_to((x0, y0), (to, y0));
    w.wait(0.6);
    // Under the pointer; the second stepped into its place; the third where it was.
    let now: Vec<[f32; 4]> = ids.iter().map(|id| w.rect(&format!("tab-{}", id.0)).unwrap()).collect();
    assert!((now[0][0] - (rects[0][0] + to - x0)).abs() < 2.0, "{:?} {:?}", now[0], rects[0]);
    assert!((now[1][0] - rects[0][0]).abs() < 2.0, "the second steps aside: {:?} {:?}", now[1], rects[0]);
    assert!((now[2][0] - rects[2][0]).abs() < 1.0);
    // The room it would land in is outlined: where the second was, as wide as the first.
    let slot = w.rect("tab-drop-slot").expect("where it lands is marked");
    assert!((slot[0] + slot[2] - (rects[1][0] + rects[1][2])).abs() < 2.0 && (slot[2] - rects[0][2]).abs() < 1.0, "{slot:?}");
    // The order changes on the drop, not before.
    assert_eq!(w.rt.state.bench.tabs()[0].id, ids[0]);
    w.rt.pointer_up(to, y0);
    w.settle();
    assert_eq!(w.rt.state.bench.tabs().iter().map(|t| t.id).collect::<Vec<_>>(), [ids[1], ids[0], ids[2]]);
    assert!(w.rt.find("tab-drop-slot").is_none());
    let back = w.rect(&format!("tab-{}", ids[0].0)).unwrap();
    assert!((back[1] - rects[0][1]).abs() < 1.0, "it's back in the row: {back:?}");
}

#[test]
fn panes_of_two_servers_say_whose_they_are() {
    let mut w = linux();
    w.click("server-1");
    w.click("server-2");
    let ids: Vec<TabId> = w.rt.state.bench.tabs().iter().map(|t| t.id).collect();
    let (x, y) = w.rt.find(&format!("tab-{}", ids[0].0)).unwrap();
    w.secondary(x, y);
    assert!(w.tree().contains("Show below this one"));
    w.click("tab-beside");
    assert_eq!(w.on_screen(), [ids[1], ids[0]]);
    let tree = w.tree();
    assert!(tree.contains("web-7731") && tree.contains("db-main"));
    assert!(w.rt.find("side-server").is_some());
}

#[test]
fn the_sidebar_shows_names_when_dragged_wide_and_folds_back_into_icons() {
    let mut w = linux();
    w.click("server-1");
    let rail = w.rect("rail").unwrap();
    assert_eq!(rail[2], 52.0);
    let [ex, ey, ew, eh] = w.rect("rail-edge").unwrap();
    let edge = (ex + ew / 2.0, ey + eh / 2.0);
    w.drag(edge, (edge.0 + 200.0, edge.1));
    assert!(w.rt.state.sidebar_wide());
    let wide = w.rect("rail").unwrap()[2];
    assert!((wide - 252.0).abs() < 4.0, "{wide}");
    assert_eq!(w.rt.state.settings.get().sidebar_mode, sshee_app::model::SidebarMode::Wide);
    assert!(w.tree().contains("Servers"));
    // The terminal took what the sidebar didn't.
    assert!(w.rect("term").unwrap()[0] >= wide - 1.0);
    // Narrower than 120 points: icons again, the width kept for next time.
    let [ex, ey, ew, eh] = w.rect("rail-edge").unwrap();
    let edge = (ex + ew / 2.0, ey + eh / 2.0);
    w.drag(edge, (60.0, edge.1));
    assert_eq!(w.rect("rail").unwrap()[2], 52.0);
    assert_eq!(w.rt.state.settings.get().sidebar_mode, sshee_app::model::SidebarMode::Narrow);
    assert!((w.rt.state.settings.get().sidebar_width - 252.0).abs() < 4.0);
    // Hidden and back with the button and the shortcut, its kind kept.
    w.click("sidebar");
    assert!(w.rt.find("rail").is_none() && !w.rt.state.settings.get().sidebar_visible);
    w.key(Key::Command('b'), "cs");
    assert_eq!(w.rect("rail").unwrap()[2], 52.0);
}

#[test]
fn compact_mode_slides_the_bars_in_at_the_edges() {
    let mut w = linux();
    w.click("server-1");
    // Ctrl+Shift+M: compact, both bars away (0.10's first kind), the status bar too.
    w.key(Key::Command('m'), "cs");
    assert!(w.rt.find("rail").is_none() && w.rt.find("bar").is_none() && w.rt.find("status").is_none());
    assert!(w.rect("term").unwrap()[2] > 1250.0);
    // The pointer at the left edge brings the sidebar; leaving it, it goes.
    w.rt.pointer_move(2.0, 400.0);
    w.settle();
    assert!(w.rt.find("out-side").is_some() && w.rt.find("rail").is_some());
    w.rt.pointer_move(700.0, 400.0);
    w.settle();
    assert!(w.rt.find("out-side").is_none());
    // At the top: the row of tabs.
    w.rt.pointer_move(600.0, 2.0);
    w.settle();
    assert!(w.rt.find("out-top").is_some() && w.rt.find("tabs").is_some());
    // The shortcut again: everything back in place.
    w.key(Key::Command('m'), "cs");
    assert!(w.rt.find("rail").is_some() && w.rt.find("bar").is_some() && w.rt.find("status").is_some());
}

#[test]
fn compact_tab_bar_mode_hides_only_the_row_and_brings_it_back_at_the_top() {
    use sshee_app::model::CompactMode;
    for frame in [Frame::Linux, Frame::Windows] {
        let mut w = Window::open(frame, false);
        w.click("server-1");
        w.rt.update(|s, tx| s.change_settings(tx, |st| st.set(|s| s.compact_mode = CompactMode::Tabbar)));
        w.settle();
        // The row stands aside; the sidebar and the status bar stay.
        assert!(w.rt.find("bar").is_none() && w.rt.find("tabs").is_none(), "{frame:?}");
        assert!(w.rt.find("rail").is_some() && w.rt.find("status").is_some(), "{frame:?}");
        // The pointer at the top of the window brings the row, over the page. On Windows the
        // first 8 points are the resize edge, which the window never hears the pointer in
        // (`compact::BAND_WINDOWS`): just under it.
        let top = if frame == Frame::Windows { 10.0 } else { 1.0 };
        w.rt.pointer_move(600.0, top);
        w.settle();
        assert!(w.rt.find("out-top").is_some() && w.rt.find("tabs").is_some(), "{frame:?}");
        // Into the page, away from it: it goes.
        w.rt.pointer_move(600.0, 400.0);
        w.settle();
        assert!(w.rt.find("out-top").is_none(), "{frame:?}");
        // "Both" does the same at the top, and the sidebar at its edge.
        w.rt.update(|s, tx| s.change_settings(tx, |st| st.set(|s| s.compact_mode = CompactMode::Both)));
        w.settle();
        w.rt.pointer_move(600.0, top);
        w.settle();
        assert!(w.rt.find("out-top").is_some() && w.rt.find("tabs").is_some(), "{frame:?}");
        w.rt.pointer_move(600.0, 400.0);
        w.settle();
        assert!(w.rt.find("out-top").is_none(), "{frame:?}");
    }
}

#[test]
fn the_agents_a_server_has_are_in_sight_in_the_terminals_header_and_start_with_a_click() {
    use sshee_app::agents::AgentKind;
    let mut w = linux();
    w.click("server-1");
    let id = w.rt.state.bench.active_id().unwrap();
    let claude = format!("agent-claude-{}", id.0);
    // None found (the fake server answers nothing): no buttons.
    assert!(w.rt.find(&claude).is_none());
    // Claude Code and Codex found: in the top row, which is the terminal's header while it
    // fills the page, with nothing to point at first (0.10 had them in the pane's header).
    w.rt.state.panes.get_mut(&id).unwrap().over.session.agents = Some(vec![AgentKind::Claude, AgentKind::Codex]);
    w.rt.update(|_, tx| tx.instant());
    w.settle();
    let [x, y, _, h] = w.rect(&claude).expect("Claude Code's button is shown");
    let bar = w.rect("bar").unwrap();
    assert!(y >= bar[1] && y + h <= bar[1] + bar[3], "in the top row: {y}");
    assert!(x > w.rect("bar-middle").unwrap()[0], "after the title and the tabs");
    assert!(w.rt.find(&format!("agent-codex-{}", id.0)).is_some());
    let tree = w.tree();
    assert!(tree.contains("Start Claude Code here") && tree.contains("Start Codex here"), "{tree}");
    // Not on the main menu, nor in Settings.
    w.click("home");
    assert!(w.rt.find(&claude).is_none());
    w.click("server-1");
    assert!(w.rt.find(&claude).is_some());
    // A click: nothing tells the shell waits at its prompt here, so the agent gets a terminal
    // of its own beside this one, as 0.10's `startAgent`.
    w.click(&claude);
    assert_eq!(w.sessions(), 2);
    assert!(w.rt.state.bench.layout().shown_with(id).is_some());
    // Beside another tab, each pane's own header has them instead of the top row.
    let head = w.rect(&format!("side-head-{}", id.0)).unwrap();
    let [_, y, _, h] = w.rect(&claude).expect("in the pane's header");
    assert!(y >= head[1] && y + h <= head[1] + head[3] + 0.5, "in the pane's header: {y}");
    assert_eq!(w.rt.state.bench.tabs().len(), 2);
}

#[test]
fn splits_are_kept_with_the_tabs() {
    let mut w = linux();
    w.click("server-1");
    w.key(Key::Command('d'), "cs");
    let saved = w.rt.state.bench.saved();
    assert_eq!(saved.splits.len(), 1);
    let mut again = Workbench::new(servers());
    again.restore(&saved);
    assert_eq!(again.on_screen().len(), 2);
}

#[test]
fn a_click_shows_a_hidden_secret_but_never_while_streaming_nor_outside_the_window() {
    let mut w = linux();
    w.click("server-1");
    let secret = made_up_secret(5, 0);
    w.feed(0, format!("export TOKEN={secret}\r\nweb-7731:~$ ").as_bytes());
    assert!(!w.tree().contains(&secret[4..12]));
    let line = w.line_of("export TOKEN=");
    let (x, y) = w.cell(line, 20);
    let click = |w: &mut Window| {
        w.rt.pointer_down(x, y);
        w.rt.frame(1.0 / 60.0);
        w.rt.pointer_up(x, y);
        w.settle();
    };
    // 0.10's: a click on the dots shows it, and it stays shown in this terminal.
    click(&mut w);
    assert!(w.tree().contains(&secret), "{}", w.tree());
    // A notification never carries it: what leaves the window is made safe again.
    let note = sshee_term::attention::for_outside(&format!("push with TOKEN={secret}?"), &w.rt.state.look(), 500);
    assert!(!note.contains(&secret[4..12]) && note.contains('•'), "{note}");
    // Streaming hides it again, and a click can't show it then.
    w.key(Key::Command('h'), "cs");
    assert!(!w.tree().contains(&secret[4..12]));
    click(&mut w);
    assert!(!w.tree().contains(&secret[4..12]));
}

#[test]
fn a_tabs_menu_takes_the_keyboard_and_return_on_it_just_opened_does_nothing() {
    let mut w = linux();
    w.click("server-1");
    w.plus_terminal();
    let row = w.row();
    let id = w.rt.state.bench.tabs()[0].id.0;
    let (x, y) = w.rt.find(&format!("tab-{id}")).unwrap();
    w.secondary(x, y);
    assert!(w.rt.find("tab-menu").is_some());
    // Return on a menu just opened picks nothing, and typing reaches no terminal behind it.
    w.key(Key::Enter, "");
    w.typed("x");
    assert!(w.rt.find("tab-menu").is_some(), "Return on a fresh menu closed it");
    assert_eq!(w.row(), row);
    assert!(!w.written(0).contains('x') && !w.written(1).contains('x'), "{:?} {:?}", w.written(0), w.written(1));
    // Down lights the first row ("Show beside this one"); Return picks it.
    w.key(Key::Down, "");
    w.key(Key::Enter, "");
    assert!(w.rt.find("tab-menu").is_none());
    let tabs: Vec<_> = w.rt.state.bench.tabs().iter().map(|t| t.id).collect();
    assert!(w.rt.state.bench.together(tabs[0], tabs[1]));
}

/// A picture SSHeesh pasted, shown by an agent as "[Image #1]" in place of its path: a click on
/// that opens the picture on its own beside the terminal (no folder, no address bar), and its ×
/// closes it. A number SSHeesh didn't paste says so. A conversation started over, whose numbers
/// start again, gives the number to the new picture.
#[test]
fn a_pasted_picture_numbered_by_an_agent_opens_on_its_own_beside_and_its_cross_closes_it() {
    let mut w = linux();
    w.click("server-1");
    let term = w.rt.state.bench.active_id().unwrap();
    let first = "/home/deploy/.cache/ssheesh/pictures/pasted-1.png";
    w.rt.update(|s, tx| s.active_pane().unwrap().pictures_pasted(&[first.to_owned()], tx));
    // Claude Code puts the number where the path went.
    w.feed(0, b"> [Image #1] what is this?");
    w.wait(0.5);
    assert_eq!(w.pane().numbered_picture(1), Some(first));

    let ctrl_click = |w: &mut Window, line: usize, col: u16| {
        let (x, y) = w.cell(line, col);
        w.rt.pointer_move(x, y);
        w.settle();
        w.hold(CTRL);
        w.rt.pointer_down(x, y);
        w.rt.frame(1.0 / 60.0);
        w.rt.pointer_up(x, y);
        w.settle();
        w.hold(Mods::default());
    };
    ctrl_click(&mut w, 0, 5);
    let preview = w.rt.state.bench.tabs().iter().find(|t| t.kind == TabKind::Files).map(|t| t.id).expect("the picture opened beside");
    // Clicked again: the same preview, not another tab.
    w.rt.update(|s, _| {
        s.bench.focus(term);
    });
    w.settle();
    ctrl_click(&mut w, 0, 5);
    assert_eq!(w.rt.state.bench.tabs().iter().filter(|t| t.kind == TabKind::Files).count(), 1, "one preview per terminal");
    // The machine's Files is another tab: a preview is never it.
    let mut browse = preview;
    w.rt.update(|s, tx| browse = s.open_files_on(WEB, None, tx));
    assert_ne!(browse, preview, "Files opened in the preview");
    w.rt.update(|s, tx| s.close_tab(browse, tx));
    w.settle();
    w.rt.update(|s, _| {
        s.bench.focus(preview);
    });
    w.settle();
    assert!(w.rt.state.bench.tab(preview).is_some_and(|t| t.preview));
    assert_eq!(w.rt.state.bench.tab(preview).and_then(|t| t.title.clone()).as_deref(), Some("pasted-1.png"));
    assert!(w.rt.state.bench.together(term, preview), "beside the terminal");
    assert_eq!(w.rt.state.screens.files[&preview].browser.asked(), "/home/deploy/.cache/ssheesh/pictures");
    assert!(w.rt.find("preview-close").is_some(), "its ×");
    assert!(w.rt.find("files-body").is_none(), "no folder list beside it");
    // The × closes it, and the terminal has the window again.
    w.click("preview-close");
    assert!(w.rt.state.bench.tabs().iter().all(|t| t.kind != TabKind::Files));
    assert_eq!(w.rt.state.bench.active_id(), Some(term));

    // A number this terminal didn't paste: said, nothing opens.
    w.feed(0, b"\r\n[Image #7]");
    w.settle();
    ctrl_click(&mut w, 1, 3);
    assert!(w.rt.state.bench.tabs().iter().all(|t| t.kind != TabKind::Files));
    assert!(w.pane().over.links.note.as_ref().is_some_and(|(n, _)| n.contains("didn't paste this picture")));

    // A picture pasted at a shell keeps its path as text and gets no number; the next one,
    // pasted into Claude Code, gets the number that turns up.
    w.feed(0, b"\x1b[2J\x1b[H");
    w.rt.update(|s, tx| s.active_pane().unwrap().pictures_pasted(&["/home/deploy/.cache/ssheesh/pictures/pasted-shell.png".to_owned()], tx));
    w.wait(0.5);

    // /clear: the screen is cleared and the next picture is "[Image #1]" again.
    w.feed(0, b"\x1b[2J\x1b[H");
    let second = "/home/deploy/.cache/ssheesh/pictures/pasted-2.png";
    w.rt.update(|s, tx| s.active_pane().unwrap().pictures_pasted(&[second.to_owned()], tx));
    w.feed(0, b"> [Image #1]");
    w.wait(0.5);
    assert_eq!(w.pane().numbered_picture(1), Some(second));

    // In Claude Code, which takes the mouse, a plain click on it opens it too (the press still
    // reaches the program); a path there says Ctrl+click.
    if let Some(open) = w.rt.state.bench.tabs().iter().find(|t| t.kind == TabKind::Files).map(|t| t.id) {
        w.rt.update(|s, tx| s.close_tab(open, tx));
        w.settle();
    }
    w.feed(0, b"\x1b[?1000h\x1b[?1002h\x1b[?1003h\x1b[?1006h");
    // Found by its text: the terminal was narrower while the preview was open beside it.
    let line = w.line_of("> [Image #1]");
    let (x, y) = w.cell(line, 5);
    w.rt.pointer_move(x, y);
    w.rt.frame(1.0 / 60.0);
    w.rt.pointer_down(x, y);
    w.rt.frame(1.0 / 60.0);
    w.rt.pointer_up(x, y);
    w.wait(0.6);
    let (press, release) = (format!("\u{1b}[<0;6;{}M", line + 1), format!("\u{1b}[<0;6;{}m", line + 1));
    assert!(w.written(0).contains(&press) && w.written(0).contains(&release), "the program got the click: {:?}", w.written(0));
    let picture = w.rt.state.bench.tabs().iter().find(|t| t.kind == TabKind::Files).map(|t| t.id).expect("a plain click opened it");
    assert_eq!(w.rt.state.bench.tab(picture).and_then(|t| t.title.clone()).as_deref(), Some("pasted-2.png"));
    w.rt.update(|s, tx| s.close_tab(picture, tx));
    w.settle();
    // A drag across it is the program's selection, and opens nothing.
    w.drag((x, y), (x + 40.0, y));
    w.wait(0.6);
    assert!(w.rt.state.bench.tabs().iter().all(|t| t.kind != TabKind::Files), "a drag opened the picture");
    w.feed(0, b"\x1b[?1003l\x1b[?1002l\x1b[?1000l\x1b[?1006l");

    // A text file pasted the same way keeps its path on screen: that opens on its own too.
    w.feed(0, b"\r\n/home/deploy/.cache/ssheesh/files/pasted-9-notes.md ");
    w.settle();
    let line = w.line_of("/home/deploy/.cache/ssheesh/files/");
    ctrl_click(&mut w, line, 10);
    let text = w.rt.state.bench.tabs().iter().find(|t| t.kind == TabKind::Files).map(|t| t.id).expect("the file opened beside");
    assert!(w.rt.state.bench.tab(text).is_some_and(|t| t.preview));
    assert_eq!(w.rt.state.bench.tab(text).and_then(|t| t.title.clone()).as_deref(), Some("pasted-9-notes.md"));
}

/// Rows selected in a server's Files tab: a card in the bottom right corner downloads them into
/// Downloads with one click; with nothing selected, or another tab on screen, there is none.
#[test]
fn selected_files_offer_a_download_in_the_corner() {
    use sshee_app::files::{protocol::Item, Want};
    let mut w = linux();
    w.click("server-1");
    let (term, files) = w.files_beside(sshee_app::workbench::layout::Dir::Row);
    w.rt.update(|s, _| {
        s.bench.focus(files);
    });
    w.settle();
    assert!(w.rt.find("selection-download").is_none(), "nothing selected yet");
    w.rt.update(|s, _| s.screens.files.get_mut(&files).unwrap().browser.select_only("notes.md"));
    w.settle();
    assert!(w.rt.find("selection-download").is_some() && w.tree().contains("notes.md"), "{}", w.tree());
    w.click("selection-download");
    let wants: Vec<Want> = std::mem::take(&mut w.world.lock().unwrap().files).into_iter().map(|a| a.want).collect();
    assert!(
        wants.iter().any(|want| matches!(want, Want::Download { items, .. } if items == &[Item { path: "/home/deploy/notes.md".into(), is_dir: false }])),
        "{wants:?}"
    );
    // The terminal on screen: its Files tab's selection isn't offered.
    w.rt.update(|s, _| {
        s.bench.focus(term);
    });
    w.settle();
    assert!(w.rt.find("selection-card").is_none());
}

impl Window {
    /// Files on web-7731 beside (`Dir::Row`) or under (`Dir::Col`) the terminal on screen,
    /// listing a folder, with the keyboard still in the terminal.
    fn files_beside(&mut self, dir: sshee_app::workbench::layout::Dir) -> (TabId, TabId) {
        use sshee_app::files::{Answer, Clock, Entry, EntryKind, Listing, Reply, Want};
        let term = self.rt.state.bench.active_id().expect("a terminal on screen");
        let files = self.rt.state.bench.open(TabKind::Files, WEB);
        self.rt.update(|s, tx| {
            s.bench.focus(term);
            s.show_beside(files, dir, tx);
        });
        self.settle();
        assert_eq!(self.rt.state.bench.active_id(), Some(term));
        let asks = std::mem::take(&mut self.world.lock().unwrap().files);
        let Some(Want::List { ticket, path }) = asks.into_iter().map(|a| a.want).find(|w| matches!(w, Want::List { .. })) else { panic!("Files asked for no folder") };
        let entry = |name: &str, kind| Entry { name: name.into(), kind, is_link: false, size: 100, modified: 1_700_000_000, mode: "-rw-r--r--".into() };
        let listing = Listing { path: "/home/deploy".into(), entries: vec![entry("shop", EntryKind::Dir), entry("notes.md", EntryKind::File), entry("site.zip", EntryKind::File)] };
        self.rt.update(|s, _| crate::screens::files::deliver(s, Reply { tab: files, server: WEB.into(), answer: Answer::Listed { ticket, asked: path, result: Ok((listing, Clock::default())) } }));
        self.settle();
        (term, files)
    }

    /// The Files menu is open near `(x, y)` and inside the window.
    fn menu_near(&self, x: f32, y: f32, what: &str) {
        let [mx, my, mw, mh] = self.rect("files-menu").unwrap_or_else(|| panic!("no menu for {what}"));
        assert!(mx >= 0.0 && my >= 0.0 && mx + mw <= 1280.0 && my + mh <= 800.0, "{what}: menu out of the window at {:?}", [mx, my, mw, mh]);
        // At the pointer, or moved in from the window's edge just enough to fit.
        assert!((mx - x).abs() < 4.0 || mx + mw > 1280.0 - 12.0, "{what}: menu at x {mx}, pointer at {x}");
        assert!((my - y).abs() < 4.0 || my + mh > 800.0 - 12.0, "{what}: menu at y {my}, pointer at {y}");
    }

    fn escape(&mut self) {
        self.key(Key::Escape, "");
    }
}

#[test]
fn a_files_pane_in_a_split_opens_its_menus_under_the_pointer() {
    use sshee_app::workbench::layout::Dir;
    for dir in [Dir::Row, Dir::Col] {
        let mut w = linux();
        w.click("server-1");
        let (term, files) = w.files_beside(dir);
        assert_eq!(w.on_screen(), [term, files]);
        let pane = w.rect(&format!("side-{}", files.0)).unwrap();
        // A file's menu, from a right-click on it while the keyboard is in the terminal.
        let [rx, ry, _, rh] = w.rect("row-1").expect("the folder is listed");
        assert!(rx >= pane[0] && ry >= pane[1], "{dir:?}: the list is in the Files pane");
        let (x, y) = (rx + 60.0, ry + rh / 2.0);
        w.secondary(x, y);
        w.menu_near(x, y, "a file");
        assert_eq!(w.rt.state.bench.active_id(), Some(files), "{dir:?}: the right-click went to the Files pane");
        w.escape();
        assert!(w.rt.find("files-menu").is_none());
        // Several files: the one clicked and another (as Ctrl+click picks it), then a
        // right-click on the second.
        let [_, ry2, _, rh2] = w.rect("row-2").unwrap();
        let (x2, y2) = (rx + 60.0, ry2 + rh2 / 2.0);
        w.rt.update(|s, _| s.screens.files.get_mut(&files).unwrap().browser.click("site.zip", sshee_app::files::browser::Click::Toggle));
        w.settle();
        assert_eq!(w.rt.state.screens.files[&files].browser.selected().len(), 2, "{dir:?}");
        w.secondary(x2, y2);
        w.menu_near(x2, y2, "several files");
        w.escape();
        // The empty space under the rows, at the pane's right edge: the menu moves in from the
        // window's edge when the pane is at it.
        let (x3, y3) = (pane[0] + pane[2] - 20.0, ry2 + rh2 + 40.0);
        w.secondary(x3, y3);
        w.menu_near(x3, y3, "the folder");
        w.escape();
        // Back in the terminal, the Places list opens under its button in the Files pane.
        w.press_in(w.rect(&format!("pane-{}", term.0)).unwrap());
        assert_eq!(w.rt.state.bench.active_id(), Some(term));
        w.click("files-places");
        let ([bx, by, _, bh], [cx, cy, cw, ch]) = (w.rect("files-places").unwrap(), w.rect("files-places-card").expect("the Places list opened"));
        assert!((cx - bx).abs() < 4.0 && cy >= by + bh && cy < by + bh + 12.0, "{dir:?}: {:?} under {:?}", [cx, cy], [bx, by]);
        assert!(cx + cw <= 1280.0 && cy + ch <= 800.0);
        // Its "?" says what the server's well-known folders are.
        assert!(w.rect("places-about").is_some());
        assert_eq!(crate::screens::help::heard(&w.rt, "places").as_deref(), Some(crate::screens::help::PLACES));
    }
}

/// tmux scrolls its history five lines a report: a wheel's notch is one, whatever its pixels.
/// A program that takes the wheel (tmux says `a1`) gets as many as the wheel moved, as it
/// always did, and its screen doesn't glide.
#[test]
fn a_notch_is_one_report_in_tmuxs_history_and_a_programs_own_count_otherwise() {
    let (mut w, _) = with_tmux();
    w.click("server-1");
    w.feed(0, b"\x1b[?1002h\x1b[?1006h\x1b]2;sshee-scroll 0  480 24 2000 a0\x07");
    let (x, y) = w.cell(3, 5);
    let notch = |w: &mut Window| {
        w.rt.wheel_event(rune::WheelEvent::new(0.0, 100.0).precise(true).at(x, y));
        w.settle();
        w.written(0).matches("[<64;").count()
    };
    assert_eq!(notch(&mut w), 1);
    let speed = |w: &mut Window, v: f64| w.rt.update(|s, tx| s.change_settings(tx, |st| st.set_more(|m| m.scroll_speed = v)));
    speed(&mut w, 3.0);
    assert_eq!(notch(&mut w), 4);
    speed(&mut w, 0.5);
    assert_eq!((notch(&mut w), notch(&mut w)), (4, 5));
    // Claude Code in the pane: 100 points of 21-point rows is four reports, and nothing glides.
    speed(&mut w, 1.0);
    w.feed(0, b"\x1b]2;sshee-scroll 0  480 24 2000 a1\x07");
    let before = notch(&mut w);
    w.rt.wheel_event(rune::WheelEvent::new(0.0, 100.0).precise(true).at(x, y));
    w.rt.frame(1.0 / 60.0);
    assert!(w.rt.find("gliding").is_none());
    w.settle();
    // (What the last notches left over may make it five.)
    let reports = w.written(0).matches("[<64;").count() - before;
    assert!((4..=5).contains(&reports), "{reports}");
}

/// Notches that come quickly one way go further; one on its own, or after a pause, doesn't.
#[test]
fn a_quickly_turned_wheel_speeds_up_and_a_slow_one_doesnt() {
    let run = |quick: bool, accel: bool| {
        let (mut w, _) = with_tmux();
        w.click("server-1");
        w.rt.update(|s, tx| s.change_settings(tx, |st| st.set_more(|m| m.scroll_accel = accel)));
        w.feed(0, b"\x1b[?1002h\x1b[?1006h\x1b]2;sshee-scroll 0  480 24 2000 a0\x07");
        let (x, y) = w.cell(3, 5);
        for _ in 0..6 {
            // A notched wheel's notch as each system gives it: Windows' in pixels (100), Linux's
            // 120 points and a Mac's 40 a line.
            let notch = if cfg!(windows) { 100.0 } else if cfg!(target_os = "linux") { 120.0 } else { 40.0 };
            w.rt.wheel_event(rune::WheelEvent::new(0.0, notch).at(x, y));
            w.rt.frame(if quick { 0.05 } else { 0.4 });
        }
        w.settle();
        w.written(0).matches("[<64;").count()
    };
    assert_eq!(run(false, true), 6, "slow notches: one each");
    assert_eq!(run(true, false), 6, "quick, with the setting off");
    let quick = run(true, true);
    assert!(quick >= 10, "quick notches go further: {quick}");
}

#[test]
fn a_scrolled_history_glides_to_its_place_and_not_under_reduced_motion() {
    for animations in [true, false] {
        let mut w = linux();
        w.click("server-1");
        w.rt.update(|s, tx| s.change_settings(tx, |st| st.set(|v| v.animations = animations)));
        let lines: String = (0..300).map(|i| format!("line {i}\r\n")).collect();
        w.feed(0, lines.as_bytes());
        w.settle();
        let (x, y) = w.cell(3, 5);
        w.rt.wheel_event(rune::WheelEvent::new(0.0, 100.0).precise(true).at(x, y));
        w.rt.frame(1.0 / 60.0);
        w.rt.frame(1.0 / 60.0);
        assert_eq!(w.rt.find("gliding").is_some(), animations);
        w.wait(1.0);
        assert!(w.rt.find("gliding").is_none());
        assert_ne!(w.pane().view.borrow().display_offset, 0);
    }
}

/// Selecting by dragging in a program that has the mouse (Claude Code, OpenCode): between the
/// press and the release only moves with the button go, never a hover report, which told the
/// program the button had come up mid-drag and ended its selection.
#[test]
fn a_drag_in_a_program_reports_only_moves_with_the_button() {
    let (mut w, _) = with_tmux();
    w.click("server-1");
    w.feed(0, b"\x1b[?1049h\x1b[?1000h\x1b[?1002h\x1b[?1003h\x1b[?1006hhello world, select me\r\n");
    w.settle();
    let (x0, y) = w.cell(0, 1);
    let (x1, _) = w.cell(0, 12);
    w.rt.pointer_move(x0, y);
    w.rt.frame(1.0 / 60.0);
    w.drag((x0, y), (x1, y));
    let reports = w.written(0);
    let press = reports.find("\u{1b}[<0;2;1M").expect("the press");
    let between = &reports[press..];
    assert!(between.ends_with("\u{1b}[<0;13;1m"), "{reports:?}");
    assert!(between.contains("[<32;"), "the drag's moves: {reports:?}");
    assert!(!between.contains("[<35;"), "no hover report inside the drag: {reports:?}");
}

/// A hover report ("moved, no button") between a press and its release: tmux before 3.5 takes
/// the release's button from the event before it, so the release was of no button and never
/// reached OpenCode, whose tabs and folded tool lists then dropped every click. While a button
/// is down, only the drag reports moves.
#[test]
fn no_hover_report_comes_between_a_press_and_its_release() {
    let (mut w, _) = with_tmux();
    w.click("server-1");
    w.feed(0, b"\x1b[?1049h\x1b[?1000h\x1b[?1002h\x1b[?1003h\x1b[?1006h[ Yes ]  [ No ]\r\n");
    w.settle();
    let (x, y) = w.cell(0, 2);
    w.rt.pointer_move(x - 20.0, y + 10.0);
    w.rt.frame(1.0 / 60.0);
    w.rt.pointer_move(x, y);
    w.rt.frame(1.0 / 60.0);
    w.rt.pointer_down(x, y);
    w.rt.frame(1.0 / 60.0);
    // A tremble inside the click.
    w.rt.pointer_move(x + 3.0, y + 1.0);
    w.rt.frame(1.0 / 60.0);
    w.rt.pointer_up(x, y);
    w.settle();
    let reports = w.written(0);
    let press = reports.find("[<0;3;1M").expect("the press");
    assert_eq!(&reports[press - 1..], "\u{1b}[<0;3;1M\u{1b}[<0;3;1m", "{reports:?}");
    // Hovering after the release is reported again.
    w.rt.pointer_move(x + 60.0, y);
    w.rt.frame(1.0 / 60.0);
    assert!(w.written(0).ends_with('M') && w.written(0).len() > reports.len(), "{:?}", w.written(0));
}

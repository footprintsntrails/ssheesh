//! The window's backend on sshee-core: a session for every terminal tab (a shell on this
//! computer, or on a server over ssh, in tmux there when the server has it), the vital signs
//! of the machine on screen, and Tor's state.
//!
//! Every terminal has its own session with one shared `SessionManager`, under its tab's
//! number. Output is parsed into the pane's model on the session's reader thread
//! (`Delivery::Direct`), which wakes the window; status goes to the tab through the pane's
//! status sink. What a Files tab asks for is done in `crate::files`.
//!
//! A server a terminal signed in to stays signed in for everything else this run, Windows
//! included: the password that got it in is kept in memory (`crate::signin`).

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use sshee_app::dropped::Pasted;
use sshee_app::model::{ReconnectMode, Settings, WelcomeMode};
use sshee_app::settings_store::SettingsStore;
use sshee_app::workbench::{Server, Tab};
use sshee_core::session::{Delivery, EventSink, SessionEvent, SessionManager, SessionSpec, SessionState};
use sshee_core::hostkeys::{HostKeyCheck, PendingKeys};
use sshee_core::ssh::{SshEnv, Target};
use sshee_core::tor::TorStatus;
use sshee_core::welcome::Welcome;
use sshee_core::Host;
use sshee_term::engine::Size;
use sshee_term::model::Model;
use sshee_ui::screens::settings::TorCommand;
use sshee_ui::shell::{Backend, Remote};
use sshee_app::prompts::{Fingerprint, HostKey};
use sshee_ui::terminal::overlays::{Answer, Ask, Looked, Reply};
use sshee_ui::terminal::connecting::Phase;
use sshee_ui::terminal::{LinkStatus, StatusSink, TermLink};

use crate::servers::{ServerStore, Shown};
use crate::signin::{Known, Watch};
use crate::vitals::Watcher;

/// History the terminal keeps itself: a little with tmux (tmux keeps the rest on the server),
/// more without.
const HISTORY_TMUX: usize = 1_000;
const HISTORY_OWN: usize = 10_000;

pub struct LiveBackend {
    manager: Arc<SessionManager>,
    env: SshEnv,
    /// The servers by their key in the sidebar. Shared with the thread that changes the list
    /// (`servers`), so a server added a moment ago connects.
    hosts: Arc<Mutex<HashMap<String, Host>>>,
    /// This copy's own list, when the program keeps one: adding, importing, renaming.
    store: Option<Arc<Mutex<ServerStore>>>,
    remote: Option<Remote>,
    /// `-F FILE` for every ssh, when the program was given a config of its own.
    ssh_config: Option<PathBuf>,
    watcher: Option<Watcher>,
    /// The thread that asks servers what their terminals run (`crate::agents`).
    agents: Option<crate::agents::Watcher>,
    files: crate::files::Files,
    /// "Open in your own editor": the app's one edit bridge.
    edit: crate::edit::Edit,
    /// The tunnels' ssh processes, and the list kept for next time.
    tunnels: crate::tunnels::Tunnels,
    /// Containers tabs' looks and buttons, and the Stats page's programs.
    containers: crate::containers::Containers,
    /// What a new terminal on a server shows first, as Settings has it now.
    welcome: Welcome,
    /// Settings' "SSHeesh's the first time, then the server's", and the servers that have had
    /// theirs.
    welcome_first: bool,
    welcomed: Vec<String>,
    /// System notifications and the tray (`crate::desktop`); none in a headless run.
    desktop: Option<crate::desktop::Glue>,
    /// Writes `bookmarks.json`, in order.
    bookmarks: crate::bookmarks::Writer,
    /// Writes `snippets.json`, in order.
    snippets: crate::recipes::SnippetWriter,
    /// The passwords that got a terminal in this run, by server (`crate::signin`).
    known: Known,
    /// Keys fetched for a question about a server's key, so "Trust" saves what was shown.
    keys: Arc<PendingKeys>,
    /// Servers whose key was found known, or trusted, this run.
    verified: Arc<Mutex<HashSet<String>>>,
}

/// SSHeesh's welcome with everything in it: what a terminal shows before Settings has spoken.
fn full_welcome() -> Welcome {
    Welcome { mode: "ssheesh".into(), parts: vec!["logo".into(), "system".into(), "usage".into()], note: String::new() }
}

/// Settings' welcome as sshee-core takes it. "The first time" is SSHeesh's here; the backend
/// turns it into the server's own for a server that has had it.
pub fn welcome_of(settings: &Settings) -> Welcome {
    let mode = match settings.welcome_mode {
        WelcomeMode::First => "ssheesh",
        ref other => other.as_str(),
    };
    Welcome { mode: mode.to_owned(), parts: settings.welcome_parts.iter().map(|p| p.as_str().to_owned()).collect(), note: settings.welcome_note.trim().to_owned() }
}

impl LiveBackend {
    /// `hosts`: the list the sidebar was made from. Shared connections live in this copy's own
    /// folder (`~/.sshee-preview/cm`).
    pub fn new(hosts: &[Host], ssh_config: Option<PathBuf>) -> Self {
        let mut env = SshEnv::with_control_dir(sshee_core::app_identity::current().control_dir());
        // ssh asks this program for a saved password (`secrets::askpass_main`).
        env.askpass = std::env::current_exe().ok();
        LiveBackend::with_env(hosts, ssh_config, env)
    }

    fn with_env(hosts: &[Host], ssh_config: Option<PathBuf>, env: SshEnv) -> Self {
        let files = crate::files::Files::new(env.clone());
        let edit = crate::edit::Edit::new(env.clone());
        let tunnels = crate::tunnels::Tunnels::new(env.clone(), sshee_core::app_identity::current().dir().map(std::path::Path::to_path_buf));
        let containers = crate::containers::Containers::new(env.clone());
        LiveBackend {
            containers,
            manager: Arc::new(SessionManager::new()),
            env,
            hosts: Arc::new(Mutex::new(by_key(hosts))),
            ssh_config,
            watcher: None,
            agents: None,
            store: None,
            remote: None,
            files,
            edit,
            tunnels,
            welcome: full_welcome(),
            welcome_first: false,
            welcomed: vec![],
            desktop: None,
            bookmarks: crate::bookmarks::Writer::new(sshee_core::app_identity::current().dir().map(std::path::Path::to_path_buf)),
            snippets: crate::recipes::SnippetWriter::new(sshee_core::app_identity::current().dir().map(std::path::Path::to_path_buf)),
            known: Known::default(),
            keys: Arc::new(PendingKeys::default()),
            verified: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    /// With this copy's own list of servers behind it (`Backend::servers`).
    pub fn with_store(mut self, store: Arc<Mutex<ServerStore>>) -> Self {
        self.store = Some(store);
        self
    }

    /// Where a machine's shells run: this computer, or ssh's target for a server. `None`: a
    /// server that isn't in the list anymore.
    fn target(&self, server: Option<&Server>) -> Option<Target> {
        self.target_of(&server?.key())
    }

    /// Where a machine is for Files and the edit bridge: its target, and on the work's thread
    /// its saved password read into it (the keychain may wait or ask to be unlocked). Without
    /// a saved one, the password a terminal got in with this run (`target_of`).
    fn reach(&self, key: &str) -> crate::edit::Reach {
        let saved = self.store.clone().zip(sshee_app::servers::host_id(key).map(str::to_owned));
        let prepare: crate::files::Prepare = Box::new(move |target| {
            if let (Target::Ssh(target), Some((store, host_id))) = (target, saved) {
                if let Some(password) = store.lock().unwrap_or_else(|e| e.into_inner()).password(&host_id) {
                    target.password = Some(password);
                }
            }
        });
        (self.target_of(key), prepare)
    }

    /// [`Self::target`] by a machine's key in the sidebar. With the password a terminal got
    /// in with this run, if one did: in memory, so it's no wait (a saved one is read from the
    /// keychain on the work's own thread, and wins).
    fn target_of(&self, key: &str) -> Option<Target> {
        if key == "local" {
            return Some(Target::Local);
        }
        let mut target = self.hosts.lock().ok()?.get(key)?.target();
        if let Some(config) = &self.ssh_config {
            target.extra_args.extend(["-F".to_owned(), config.display().to_string()]);
        }
        target.password = self.known.get(key);
        Some(Target::Ssh(target))
    }
}

/// The hosts by their key in the sidebar.
fn by_key(hosts: &[Host]) -> HashMap<String, Host> {
    hosts.iter().map(|h| (format!("host:{}", h.id), h.clone())).collect()
}

/// Tells every window what the list holds now, and the one in front the answer to what it
/// asked.
fn show(remote: &Remote, shown: Shown, answer: Option<sshee_app::servers::Answer>) {
    remote.every(move |s| {
        s.bench.set_servers(shown.servers.clone());
        s.set_server_looks(shown.colors.clone(), shown.config_new, shown.old_new);
        s.set_server_faces(shown.faces.clone());
    });
    if let Some(answer) = answer {
        remote.servers_answer(answer);
    }
}

/// Tor's state as the window takes it (`sshee_app::tor::Status`, sshee-core's mirrored).
pub fn tor_status(status: &TorStatus) -> sshee_app::tor::Status {
    use sshee_app::tor::Status;
    match status {
        TorStatus::Off => Status::Off,
        TorStatus::Starting { percent, note } => Status::Starting { percent: *percent, note: note.clone() },
        TorStatus::On => Status::On,
        TorStatus::Failed { message } => Status::Failed { message: message.clone() },
    }
}

/// After Settings' Tor command: whether what's connected moves to the new way, and whether a
/// toast says so. Connections follow the way ssh now goes (`was_on` → `now_on`), even when
/// the switch half failed (Tor on but not noted for next time, or Tor broken: nothing then
/// goes around it); the toast only follows a switch that went through, as the warning tells
/// the rest.
fn tor_moved(command: TorCommand, was_on: bool, now_on: bool, ok: bool) -> (bool, bool) {
    let moved = match command {
        TorCommand::On | TorCommand::Off => ok || was_on != now_on,
        TorCommand::NewRoutes => ok,
        TorCommand::StartAfresh => false,
    };
    (moved, moved && ok)
}

/// How often the round trip through Tor is looked at. Nothing is sent to measure it:
/// sshee-core times each route as a server picks it.
const LATENCY_LOOK: std::time::Duration = std::time::Duration::from_secs(2);

/// Tells the window the round trip through Tor when it changes, for as long as the program runs.
fn watch_latency(remote: Remote) {
    let _ = std::thread::Builder::new().name("tor-latency".into()).spawn(move || {
        let mut said = None;
        loop {
            std::thread::sleep(LATENCY_LOOK);
            let now = sshee_core::tor::latency_ms();
            if now != said {
                said = now;
                remote.tor_latency(now);
            }
        }
    });
}

/// The last lines of Tor's log, read on a thread: the file's end only.
fn read_tor_log(remote: Remote) {
    let _ = std::thread::Builder::new().name("tor-log".into()).spawn(move || {
        let text = sshee_core::tor::log_path().map(|p| tail_of(&p, 64 * 1024)).unwrap_or_default();
        remote.tor_log(sshee_app::tor::log_tail(&text, sshee_app::tor::LOG_LINES));
    });
}

/// The last `limit` bytes of a file, as text; empty when it can't be read.
fn tail_of(path: &std::path::Path, limit: u64) -> String {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut file) = std::fs::File::open(path) else { return String::new() };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    if file.seek(SeekFrom::Start(len.saturating_sub(limit))).is_err() {
        return String::new();
    }
    let mut bytes = Vec::new();
    let _ = file.take(limit).read_to_end(&mut bytes);
    let text = String::from_utf8_lossy(&bytes).into_owned();
    // A line cut in two at the start isn't shown.
    if len > limit {
        text.split_once('\n').map_or_else(String::new, |(_, rest)| rest.to_owned())
    } else {
        text
    }
}

/// The folder with Tor's log, in the system's file manager: its full program name, the folder
/// as one argument, never through a shell.
fn show_tor_folder() {
    let Some(dir) = sshee_core::tor::log_path().and_then(|p| p.parent().map(std::path::Path::to_path_buf)).filter(|d| d.is_dir()) else { return };
    let program = if cfg!(target_os = "macos") {
        "/usr/bin/open"
    } else if cfg!(windows) {
        "explorer.exe"
    } else {
        "xdg-open"
    };
    if let Err(e) = std::process::Command::new(program).arg(&dir).spawn() {
        eprintln!("ssheesh-preview: Tor's folder wasn't shown: {e}");
    }
}

impl Backend for LiveBackend {
    fn start(&mut self, remote: Remote) {
        self.remote = Some(remote.clone());
        self.watcher = Some(Watcher::start(self.env.clone(), remote.clone()));
        self.agents = Some(crate::agents::Watcher::start(self.env.clone(), remote.clone()));
        self.files.start(remote.clone());
        self.edit.start(remote.clone());
        self.containers.start(remote.clone());
        self.remote = Some(remote.clone());
        self.desktop = crate::desktop::Glue::start(remote.clone());
        // This computer's hostname, for streamer mode to hide (`hostname` may take a moment).
        let learn = remote.clone();
        let _ = std::thread::Builder::new().name("local-host".into()).spawn(move || {
            let host = sshee_core::identity::local().hostname;
            learn.every(move |s| s.learn_local_host(host.clone()));
        });
        // The servers' colours, and what 0.10 and the ssh config still offer: files to read,
        // so on a thread, and the main menu says so when it's known.
        if let Some(store) = self.store.clone() {
            let remote = remote.clone();
            let _ = std::thread::Builder::new().name("servers".into()).spawn(move || {
                let shown = store.lock().unwrap_or_else(|e| e.into_inner()).shown();
                show(&remote, shown, None);
            });
        }
        // Tor, if it was left on in this copy (`~/.sshee-preview/tor/on`): every connection
        // from here on goes through it. The ports are the servers' own.
        let ports = self.hosts.lock().map(|h| h.values().filter_map(|h| h.port).collect()).unwrap_or_default();
        let watcher = remote.clone();
        sshee_core::tor::watch(move |status| watcher.tor_status(tor_status(&status)));
        sshee_core::tor::init(std::env::current_exe().unwrap_or_default(), ports);
        // Said once now too: Tor left off says nothing to the watcher.
        remote.tor_status(tor_status(&sshee_core::tor::status()));
        watch_latency(remote.clone());
        // The tunnels left on last time, after Tor: they go through it when it's on.
        for ask in self.tunnels.start(remote) {
            self.tunnels(ask);
        }
    }

    fn terminal(&mut self, server: Option<&Server>, tab: &Tab) -> Box<dyn TermLink> {
        let mut welcome = self.welcome.clone();
        // "The first time": a server that has had SSHeesh's welcome shows its own from then on.
        if let (true, Some(host)) = (self.welcome_first, server.filter(|s| !s.is_local()).and_then(|s| s.target.host_id.clone())) {
            if self.welcomed.contains(&host) {
                welcome.mode = "auto".into();
            } else {
                self.welcomed.push(host.clone());
                if let Some(remote) = &self.remote {
                    remote.update(move |s| {
                        s.settings.update(|v| {
                            if !v.welcomed_hosts.contains(&host) {
                                v.welcomed_hosts.push(host);
                            }
                        });
                    });
                }
            }
        }
        // A terminal into a container runs `docker exec` or `docker logs` there; one whose
        // saved container doesn't read as one (an edited file) opens nothing.
        let run = tab.container.as_ref().map(crate::containers::argv);
        Box::new(LiveLink(Arc::new(Inner {
            refused: matches!(run, Some(None)),
            run: run.flatten(),
            server: server.map(Server::key).unwrap_or_default(),
            keys: self.keys.clone(),
            verified: self.verified.clone(),
            started: Mutex::new(None),
            size: Mutex::new(Size::new(80, 24)),
            manager: self.manager.clone(),
            id: format!("tab-{}", tab.id.0),
            target: self.target(server),
            key: tab.session_key.clone().unwrap_or_default(),
            env: self.env.clone(),
            bytes: Arc::new(AtomicU64::new(0)),
            welcome,
            durable: Arc::new(AtomicBool::new(false)),
            saved: self.store.clone().zip(server.and_then(|s| sshee_app::servers::host_id(&s.key()).map(str::to_owned))),
            signin: server.filter(|s| !s.is_local()).map(Server::key),
            through_tor: self.remote.clone().filter(|_| server.is_some_and(|s| !s.is_local())).map(|r| (r, tab.id)),
            known: self.known.clone(),
            watch: Arc::default(),
            closed: Mutex::new(false),
            phase: Arc::default(),
        })))
    }

    /// Adding, importing and changing servers: files and the keychain, so on a thread of its
    /// own. The answer and the new list are posted while the list is still held, so they
    /// reach the window in the order the list changed.
    fn servers(&mut self, ask: sshee_app::servers::Ask) {
        use sshee_app::servers::Ask as S;
        let (Some(store), Some(remote)) = (self.store.clone(), self.remote.clone()) else { return };
        // What needs ssh or this computer's keys, done here; the list keeps what it found.
        let (env, keys) = (self.env.clone(), self.keys.clone());
        let (target, prepare) = match &ask {
            S::Detect { server, .. } => self.reach(server),
            _ => (None, Box::new(|_: &mut Target| {}) as crate::files::Prepare),
        };
        let hosts = self.hosts.clone();
        let failed = remote.clone();
        let spawned = std::thread::Builder::new().name("servers".into()).spawn(move || {
            let answer = match &ask {
                S::LocalAuth => return remote.servers_answer(sshee_app::servers::Answer::LocalAuth(crate::servers::local_auth())),
                S::Test(new) | S::TrustTest(new) => {
                    let answer = crate::servers::test(&keys, &env, new, matches!(ask, S::TrustTest(_)));
                    return remote.servers_answer(answer);
                }
                S::Detect { server, first } => {
                    // The shell just opened goes first.
                    if *first {
                        std::thread::sleep(std::time::Duration::from_millis(sshee_app::roles::AFTER_CONNECT_MS));
                    }
                    let icon = target.map(|mut t| {
                        prepare(&mut t);
                        t
                    });
                    let icon = icon.and_then(|t| crate::servers::detect(&t, &env));
                    Some(store.lock().unwrap_or_else(|e| e.into_inner()).guessed(server, icon))
                }
                _ => None,
            };
            let mut store = store.lock().unwrap_or_else(|e| e.into_inner());
            let answer = answer.unwrap_or_else(|| store.handle(ask));
            let shown = store.shown();
            if let Ok(mut hosts) = hosts.lock() {
                *hosts = by_key(&shown.hosts);
            }
            show(&remote, shown, Some(answer));
        });
        if let Err(e) = spawned {
            failed.servers_answer(sshee_app::servers::Answer::Failed(format!("Couldn't start: {e}")));
        }
    }

    fn settings(&mut self) -> SettingsStore {
        crate::settings::open()
    }

    /// What only sshee-core can act on: whether a dropped connection comes back by itself,
    /// what a new terminal shows first, ssh's steady beat through Tor, and whether uploads
    /// are cleaned.
    fn settings_changed(&mut self, settings: &Settings) {
        self.manager.set_auto_reconnect(settings.reconnect_mode == ReconnectMode::Auto);
        sshee_core::tor::set_hide_typing(settings.tor_hide_typing);
        crate::files::set_clean_uploads(settings.clean_uploads);
        self.welcome = welcome_of(settings);
        self.welcome_first = settings.welcome_mode == WelcomeMode::First;
        self.welcomed.clone_from(&settings.welcomed_hosts);
    }

    /// Settings' Tor switch and buttons. Starting Tor and writing its state take a moment:
    /// on a thread of their own; the sidebar hears through `tor::watch`.
    fn tor(&mut self, command: TorCommand) {
        let ports: Vec<u16> = self.hosts.lock().map(|h| h.values().filter_map(|h| h.port).collect()).unwrap_or_default();
        let (manager, env, remote) = (self.manager.clone(), self.env.clone(), self.remote.clone());
        let reroute_tunnels = self.tunnels.rerouter();
        let spawned = std::thread::Builder::new().name("tor-command".into()).spawn(move || {
            let was_on = sshee_core::tor::is_on();
            let done = match command {
                TorCommand::On => sshee_core::tor::set_on(true, ports),
                TorCommand::Off => sshee_core::tor::set_on(false, ports),
                TorCommand::NewRoutes => {
                    sshee_core::tor::new_routes();
                    Ok(())
                }
                TorCommand::StartAfresh => sshee_core::tor::start_afresh(),
            };
            if let Err(e) = &done {
                eprintln!("ssheesh-preview: Tor: {e}");
            }
            let (switched, toast) = tor_moved(command, was_on, sshee_core::tor::is_on(), done.is_ok());
            if let Some(remote) = &remote {
                remote.tor_warning(done.err());
            }
            // As 0.10 does: what's connected moves to the new way at once. Terminals in tmux
            // reconnect through (or around) Tor and find their shell again; one without tmux
            // stays on the old way until it reconnects. Tunnels and Files' shells start again.
            if switched {
                sshee_core::shell_pool::forget_all();
                let stayed = manager.reroute();
                reroute_tunnels();
                if stayed == 0 {
                    sshee_core::ssh::close_shared(&env, !sshee_core::tor::is_on());
                }
                // Said in a toast: off, moving to Tor, new routes, and what stayed as it was.
                // Not after a failure, which the warning tells.
                if let Some(remote) = remote.as_ref().filter(|_| toast) {
                    remote.tor_switched(command, stayed);
                }
            }
        });
        if let Err(e) = spawned {
            eprintln!("ssheesh-preview: Tor: {e}");
        }
    }

    /// A terminal needs you while the window is in the background: the system's notification,
    /// whose click brings the tab forward (`crate::desktop`).
    fn notify(&mut self, tab: &Tab, note: &sshee_term::attention::Notification) {
        if let Some(desktop) = &mut self.desktop {
            desktop.notify(tab, note);
        }
    }

    fn waiting_changed(&mut self, waiting: &[sshee_ui::shell::desktop::Waiting]) {
        if let Some(desktop) = &mut self.desktop {
            desktop.waiting_changed(waiting);
        }
    }

    fn window_shown(&mut self, shown: bool) {
        if let Some(desktop) = &mut self.desktop {
            desktop.window_shown(shown);
        }
    }

    fn tab_of_link(&self, link: &str) -> Option<sshee_app::workbench::TabId> {
        crate::desktop::tab_of_link(link)
    }

    fn watch(&mut self, server: Option<&Server>) {
        if let Some(watcher) = &self.watcher {
            watcher.watch(server.and_then(|s| Some((s.key(), self.target(Some(s))?))));
        }
    }

    fn agents_on(&mut self, servers: &[Server]) {
        if let Some(agents) = &self.agents {
            agents.watch(servers.iter().filter_map(|s| Some((s.key(), self.target(Some(s))?))).collect());
        }
        // The same servers' load, for their cards and graphs.
        if let Some(watcher) = &self.watcher {
            watcher.also(servers.iter().filter_map(|s| Some((s.key(), self.target(Some(s))?))).collect());
        }
    }

    fn containers(&mut self, ask: sshee_app::containers::Ask) {
        let (target, prepare) = self.reach(&ask.server);
        self.containers.ask(ask, target, prepare);
    }

    fn stats(&mut self, ask: sshee_app::stats::Ask) {
        let (target, prepare) = self.reach(&ask.server);
        self.containers.programs(ask, target, prepare);
    }

    fn files(&mut self, ask: sshee_app::files::Ask) {
        let (target, prepare) = self.reach(&ask.server);
        // A copy to another server reaches that one too.
        let to = match &ask.want {
            sshee_app::files::Want::CopyTo { to, .. } => Some(self.reach(to)),
            _ => None,
        };
        self.files.ask_to(ask, target, prepare, to);
    }

    fn folder_under_pointer(&mut self) -> Option<std::path::PathBuf> {
        sshee_core::drop_folder::folder_under_pointer().filter(|d| d.is_dir())
    }

    fn edit(&mut self, ask: sshee_app::files::edit::EditAsk) {
        self.edit.ask(ask, |host| self.reach(host));
    }

    /// The security check, a fix you confirmed, what a recipe needs: on a thread of its own
    /// (`crate::recipes`), with the server's saved password read there.
    fn recipes(&mut self, ask: sshee_app::recipes::Ask) {
        let Some(remote) = self.remote.clone() else { return };
        let server = match &ask {
            sshee_app::recipes::Ask::Check { server } | sshee_app::recipes::Ask::Fix { server, .. } | sshee_app::recipes::Ask::Facts { server } | sshee_app::recipes::Ask::ReadKey { server, .. } => server.clone(),
        };
        let host = self.hosts.lock().ok().and_then(|h| h.get(&server).cloned());
        let (target, prepare) = self.reach(&server);
        crate::recipes::answer(ask, target, prepare, host, self.env.clone(), remote);
    }

    /// "Free up disk space": a look, a folder's biggest entries, a cleanup you said yes to,
    /// on a thread of its own (`crate::disk`), with the server's saved password read there.
    fn disk(&mut self, ask: sshee_app::disk::Ask) {
        let Some(remote) = self.remote.clone() else { return };
        let (target, prepare) = self.reach(ask.server());
        crate::disk::answer(ask, target, prepare, self.env.clone(), remote);
    }

    fn snippets(&mut self) -> Option<sshee_app::model::Snippets> {
        sshee_core::app_identity::current().dir().and_then(crate::recipes::load_snippets)
    }

    fn snippets_changed(&mut self, list: &sshee_app::model::Snippets) {
        self.snippets.save(list);
    }

    fn bookmarks(&mut self) -> Option<sshee_app::model::Bookmarks> {
        sshee_core::app_identity::current().dir().and_then(crate::bookmarks::load)
    }

    fn bookmarks_changed(&mut self, b: &sshee_app::model::Bookmarks) {
        self.bookmarks.save(b);
    }

    /// The program shows the welcome when it's due.
    fn welcome(&mut self) -> bool {
        true
    }

    fn version(&mut self) -> Option<String> {
        Some(env!("CARGO_PKG_VERSION").to_owned())
    }

    fn tor_ask(&mut self, ask: sshee_app::tor::Ask) {
        match ask {
            sshee_app::tor::Ask::ReadLog => {
                if let Some(remote) = self.remote.clone() {
                    read_tor_log(remote);
                }
            }
            sshee_app::tor::Ask::ShowLog => show_tor_folder(),
        }
    }

    fn tunnels(&mut self, ask: sshee_app::tunnels::Ask) {
        let reach: crate::edit::Reach = match &ask {
            sshee_app::tunnels::Ask::Start { host, .. } | sshee_app::tunnels::Ask::Scan { host } => self.reach(&format!("host:{host}")),
            _ => (None, Box::new(|_: &mut Target| {})),
        };
        self.tunnels.ask(ask, reach);
    }

    fn port_problem(&mut self, port: u16) -> Option<String> {
        sshee_core::tunnels::port_problem(port).map(|e| e.message)
    }

    fn free_port(&mut self, preferred: u16, avoid: &[u16]) -> Result<u16, String> {
        sshee_core::tunnels::pick_local_port(preferred, avoid).map_err(|e| e.message)
    }
}

/// One terminal's session.
struct LiveLink(Arc<Inner>);

/// What a link shares with the threads that check a server's key and start its session.
struct Inner {
    manager: Arc<SessionManager>,
    /// The session's id with the manager.
    id: String,
    target: Option<Target>,
    /// Names the tmux session on the server, so a reconnect finds the same shell.
    key: String,
    env: SshEnv,
    /// Output so far, in bytes (counted on the reader thread).
    bytes: Arc<AtomicU64>,
    /// What it shows first.
    welcome: Welcome,
    /// The shell runs in tmux on the server, as its last status said.
    durable: Arc<AtomicBool>,
    /// A server of this copy's own list, by its host id: its saved password is asked of the
    /// keychain when the session starts, on the session's thread.
    saved: Option<(Arc<Mutex<ServerStore>>, String)>,
    /// The server's key in the sidebar (none for this computer): what [`Known`] keeps the
    /// password that got this terminal in under.
    signin: Option<String>,
    /// A server's terminal: the window is told whether each connection went through Tor
    /// (`Remote::through_tor`, the pane's Tor mark).
    through_tor: Option<(Remote, sshee_app::workbench::TabId)>,
    known: Known,
    /// What is typed at ssh's password prompt while connecting (`crate::signin`).
    watch: Arc<Mutex<Watch>>,
    /// The server's key in the sidebar: the name its key question goes by.
    server: String,
    keys: Arc<PendingKeys>,
    /// Servers whose key was found known, or trusted, this run: not checked again.
    verified: Arc<Mutex<HashSet<String>>>,
    /// What `open` was given, for starting again.
    started: Mutex<Option<(Arc<Model>, StatusSink)>>,
    size: Mutex<Size>,
    /// Inside a container: what runs there instead of a login shell.
    run: Option<Vec<String>>,
    /// A container that doesn't read as one: nothing is started.
    refused: bool,
    /// What the session is doing while it connects, for "Connecting to …" (its key looked
    /// up, or through Tor).
    phase: Arc<Mutex<Option<Phase>>>,
    /// The tab was closed: nothing starts its session again (a key check that answers after
    /// the close, "Trust" pressed then). A lock, not a flag: held while a session starts, so a
    /// close can't slip in between the look and the start.
    closed: Mutex<bool>,
}

/// The target a try signs in with: the one the pane was made with, carrying the password
/// that got a terminal into `signin` this run as it is now (never one forgotten since). A
/// saved one from the keychain is put over it on the session's thread.
fn fresh_target(target: Option<&Target>, signin: Option<&str>, known: &Known) -> Option<Target> {
    let mut target = target?.clone();
    if let Target::Ssh(t) = &mut target {
        t.password = signin.and_then(|key| known.get(key));
    }
    Some(target)
}

/// Where the app's own ssh checks on a terminal's server go (what it runs, its tmux, a path,
/// its agents, ending its session there), signing in as the terminal does: the server's
/// saved password, else the one that got a terminal in this run, as it is now (never one
/// forgotten since), through askpass and never on the command line. With the pane's target
/// as it was made, they went without one: Windows' ssh, which shares no connection, was
/// refused by a server that takes passwords only, and found no agents there.
///
/// None once the server refused one a check sent, until a terminal signs in again
/// ([`side_refused`]): each check would be another failed login.
fn side_target(target: Option<&Target>, signin: Option<&str>, known: &Known, saved: Option<&(Arc<Mutex<ServerStore>>, String)>) -> Option<Target> {
    let mut target = fresh_target(target, signin, known)?;
    if let Target::Ssh(t) = &mut target {
        if signin.is_some_and(|key| known.refused_for_checks(key)) {
            t.password = None;
        } else if let Some((store, host_id)) = saved {
            if let Some(password) = store.lock().unwrap_or_else(|e| e.into_inner()).password(host_id) {
                t.password = Some(password);
            }
        }
    }
    Some(target)
}

/// Whether a check that failed with `error` had its password refused: it sent one, and the
/// server said "Permission denied". Its server's checks then stop sending it.
fn side_refused(target: &Target, error: &sshee_core::OpError) -> bool {
    matches!(target, Target::Ssh(t) if t.password.is_some()) && error.code == sshee_core::ErrorCode::Auth
}

/// What a terminal's sign-in leaves for the rest of the run: once it's in, the password that
/// got it there (typed at ssh's prompt, else the one it started with) is kept for `server`;
/// one that failed to sign in is forgotten. `account` is whose password the server's own
/// prompt asks for: only what is typed there is kept (never a jump host's).
fn signed_in(
    state: &SessionState,
    server: &str,
    watch: &Mutex<Watch>,
    known: &Known,
    used: &Mutex<Option<sshee_core::secrets::Secret>>,
    account: &dyn Fn() -> Option<sshee_core::secrets::PasswordFor>,
) {
    // Worked out before the lock: it runs `ssh -G` (and maybe `ssh -V`), and every key typed
    // in the window waits on this lock (`LiveLink::write`).
    let asks = if matches!(state, SessionState::Connecting { .. }) { account() } else { None };
    let mut watch = watch.lock().unwrap_or_else(|e| e.into_inner());
    match state {
        SessionState::Connecting { .. } => watch.connecting(asks),
        SessionState::Connected { .. } => {
            known.signed_in_again(server);
            let typed = watch.connected();
            if let Some(password) = typed.or_else(|| used.lock().unwrap_or_else(|e| e.into_inner()).clone()) {
                known.keep(server, password);
            }
        }
        // Only what can't be retried ends as Failed: a login refused, a host key that changed.
        SessionState::Failed { .. } => known.forget(server),
        _ => {}
    }
}

/// What a tab says of a session's state. sshee-core's failure texts name no host.
pub fn link_status(state: &SessionState) -> LinkStatus {
    match state {
        SessionState::Connecting { attempt } if *attempt > 1 => LinkStatus::Rejoining { attempt: *attempt },
        SessionState::Connecting { .. } => LinkStatus::Connecting,
        SessionState::Connected { durable, .. } => LinkStatus::Connected { durable: *durable },
        SessionState::Reconnecting { attempt, retry_in_ms, reason } => LinkStatus::Retrying { attempt: *attempt, retry_in_ms: *retry_in_ms, reason: reason.clone() },
        SessionState::Disconnected { reason } => LinkStatus::Waiting { note: reason.clone() },
        SessionState::Asleep => LinkStatus::Asleep,
        SessionState::Ended { code } => LinkStatus::Ended { code: *code },
        SessionState::Failed { message } => LinkStatus::Gone { note: message.clone() },
    }
}

/// sshee-core's key question as the window asks it.
fn host_key_question(check: HostKeyCheck) -> Option<HostKey> {
    let prints = |list: Vec<sshee_core::hostkeys::Fingerprint>| list.into_iter().map(|f| Fingerprint { kind: f.kind, sha256: f.sha256 }).collect();
    match check {
        HostKeyCheck::Unknown { fingerprints } => Some(HostKey::New { fingerprints: prints(fingerprints) }),
        HostKeyCheck::Changed { old, new } => Some(HostKey::Changed { old: prints(old), new: prints(new) }),
        HostKeyCheck::Known | HostKeyCheck::Unreachable { .. } => None,
    }
}

impl Inner {
    fn status(&self) -> Option<StatusSink> {
        self.started.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(_, s)| s.clone())
    }

    /// Before signing in to a server whose key isn't known yet this run, its key is checked
    /// (0.10's `checkIdentity`): known, it connects; new or changed, the pane asks you, and
    /// nothing connects until you answer. So ssh never asks the question itself, in the
    /// terminal or of askpass (which would answer no, and the sign-in would fail). A server
    /// that can't be asked connects anyway: ssh says why it can't.
    fn begin(self: &Arc<Self>, review: bool) {
        let Some(Target::Ssh(t)) = self.target.clone() else { return self.connect() };
        // Who the server's password prompt names (`ssh -G`, once a run for each server): the
        // session asks as it starts, before ssh does. Looked up meanwhile, beside the key's
        // check, so it isn't one more wait on the way in.
        let ahead = t.clone();
        let _ = std::thread::Builder::new().name("password-for".into()).spawn(move || {
            sshee_core::ssh::password_for(&ahead);
        });
        if !review && self.verified.lock().unwrap_or_else(|e| e.into_inner()).contains(&self.server) {
            return self.connect();
        }
        self.set_phase(Some(Phase::Key));
        if let Some(status) = self.status() {
            status(LinkStatus::Connecting);
        }
        let me = self.clone();
        let spawned = std::thread::Builder::new().name("host-key".into()).spawn(move || match me.keys.check(&me.server, &t, review) {
            Ok(HostKeyCheck::Known) => {
                me.verified.lock().unwrap_or_else(|e| e.into_inner()).insert(me.server.clone());
                me.connect();
            }
            Ok(check) => match host_key_question(check) {
                Some(question) => {
                    if let Some(status) = me.status() {
                        status(LinkStatus::HostKey(question));
                    }
                }
                None => me.connect(),
            },
            Err(_) => me.connect(),
        });
        if spawned.is_err() {
            self.connect();
        }
    }

    /// Your answer to the key question: trusted, the keys you were shown are saved to
    /// known_hosts and it signs in.
    fn answer(self: &Arc<Self>, trust: bool) {
        let Some(status) = self.status() else { return };
        let Some(Target::Ssh(t)) = self.target.clone() else { return };
        if !trust {
            status(LinkStatus::Gone { note: sshee_app::prompts::NOT_CONFIRMED.into() });
            return;
        }
        status(LinkStatus::Connecting);
        let me = self.clone();
        let _ = std::thread::Builder::new().name("host-key".into()).spawn(move || {
            if me.is_closed() {
                return;
            }
            match me.keys.trust(&me.server, &t) {
                Ok(()) => {
                    me.verified.lock().unwrap_or_else(|e| e.into_inner()).insert(me.server.clone());
                    me.connect();
                }
                Err(e) => status(LinkStatus::Gone { note: e.message }),
            }
        });
    }

    fn set_phase(&self, phase: Option<Phase>) {
        *self.phase.lock().unwrap_or_else(|e| e.into_inner()) = phase;
    }

    /// Where the app's own ssh checks on this terminal's server go ([`side_target`]). Run on
    /// the check's own thread: the keychain may wait.
    fn side_target(&self) -> Option<Target> {
        side_target(self.target.as_ref(), self.signin.as_deref(), &self.known, self.saved.as_ref())
    }

    /// A check on `target` failed: when its password was refused, the next ones go without.
    fn side_failed(&self, target: &Target, error: &sshee_core::OpError) {
        if let Some(key) = self.signin.as_deref().filter(|_| side_refused(target, error)) {
            self.known.refuse_for_checks(key);
        }
    }

    fn is_closed(&self) -> bool {
        *self.closed.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The tab is closed: its session stops, and nothing starts it again.
    fn shut(&self) {
        let mut closed = self.closed.lock().unwrap_or_else(|e| e.into_inner());
        *closed = true;
        self.manager.close(&self.id);
    }

    /// Starts the session (again).
    fn connect(&self) {
        // Held until the session is started: a close waits for it, then stops it.
        let closed = self.closed.lock().unwrap_or_else(|e| e.into_inner());
        if *closed {
            return;
        }
        let Some((model, status)) = self.started.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return };
        let size = *self.size.lock().unwrap_or_else(|e| e.into_inner());
        // Each try reads the password a terminal got in with afresh: one typed since is used,
        // one forgotten since (it was refused) isn't.
        let Some(target) = fresh_target(self.target.as_ref(), self.signin.as_deref(), &self.known) else {
            status(LinkStatus::Gone { note: "That server isn't in your list anymore.".into() });
            return;
        };
        if self.refused {
            status(LinkStatus::Gone { note: "This container can't be opened: its saved id isn't one.".into() });
            return;
        }
        let saved = self.saved.clone();
        // The key is looked up: what's left to say is whether it goes through Tor (asked on
        // the session's thread, as `tor::carries` may read your config).
        self.set_phase(None);
        let phase = self.phase.clone();
        let mut spec = SessionSpec { target, key: self.key.clone(), env: self.env.clone(), run: self.run.clone(), welcome: self.welcome.clone() };
        // On the reader thread (output, a server's Connected) or the session's (the rest): the
        // model locks what it shares.
        let bytes = self.bytes.clone();
        let durable = self.durable.clone();
        let (watch, known, server) = (self.watch.clone(), self.known.clone(), self.signin.clone());
        // Whose password the server's own prompt asks for, as askpass checks it.
        let ssh_target = match &spec.target {
            Target::Ssh(t) => Some(t.clone()),
            _ => None,
        };
        let account = move || ssh_target.as_ref().map(|t| (*sshee_core::ssh::password_for(t)).clone());
        // The password the session starts with (a saved one, or one that got in before).
        let used: Arc<Mutex<Option<sshee_core::secrets::Secret>>> = Arc::default();
        let started_with = used.clone();
        let was_down = Arc::new(AtomicBool::new(false));
        let through_tor = self.through_tor.clone();
        let sink: EventSink = Arc::new(move |event| match event {
            SessionEvent::Output { data } => {
                bytes.fetch_add(data.len() as u64, Ordering::Relaxed);
                watch.lock().unwrap_or_else(|e| e.into_inner()).output(&data);
                model.feed(data.as_bytes());
            }
            SessionEvent::Status { state } => {
                // Kept before the window hears it's connected: what the window then asks
                // (the status bar, a Files tab trying again) signs in with it.
                if let Some(server) = &server {
                    signed_in(&state, server, &watch, &known, &used, &account);
                }
                durable.store(matches!(state, SessionState::Connected { durable: true, .. }), Ordering::Relaxed);
                match &state {
                    SessionState::Connected { durable, tor } => {
                        if let Some((remote, tab)) = &through_tor {
                            remote.through_tor(*tab, *tor);
                        }
                        model.connected(*durable, if *durable { HISTORY_TMUX } else { HISTORY_OWN });
                        // A shell without tmux that came back is a new one: said on screen.
                        if was_down.swap(false, Ordering::Relaxed) && !*durable {
                            model.reconnected_new_shell();
                        }
                    }
                    // Answers the last connection's questions still wait for would land in
                    // this one's shell.
                    SessionState::Connecting { .. } => model.new_connection(),
                    _ => {
                        was_down.store(true, Ordering::Relaxed);
                        model.disconnected();
                    }
                }
                status(link_status(&state));
            }
        });
        // The keychain may take a while, or ask to be unlocked: asked here, off the UI thread.
        // A saved password wins over one that got in earlier this run (already in the target).
        let prepare = move || {
            if let (Target::Ssh(target), Some((store, host_id))) = (&mut spec.target, saved) {
                if let Some(password) = store.lock().unwrap_or_else(|e| e.into_inner()).password(&host_id) {
                    target.password = Some(password);
                }
            }
            if let Target::Ssh(target) = &spec.target {
                started_with.lock().unwrap_or_else(|e| e.into_inner()).clone_from(&target.password);
                if sshee_core::tor::carries(target) {
                    *phase.lock().unwrap_or_else(|e| e.into_inner()) = Some(Phase::Tor);
                }
            }
            Ok(spec)
        };
        self.manager.open_with(&self.id, size.cols, size.rows, prepare, sink, Delivery::Direct);
        drop(closed);
    }
}

/// What is at `path` on `target`: its folder is listed (0.10's `look`). `failed` hears why
/// the listing failed.
fn look(target: &Target, env: &SshEnv, path: &str, failed: &dyn Fn(&sshee_core::OpError)) -> Looked {
    let name = sshee_app::paths::name(path).to_owned();
    let parent = sshee_app::paths::parent(path);
    match sshee_core::files::list(target, env, &parent) {
        Ok(listing) => match listing.entries.iter().find(|e| e.name == name) {
            Some(e) => Looked::Found { dir: listing.path.clone(), name, is_dir: e.kind == sshee_core::files::FileKind::Dir },
            None => Looked::Missing,
        },
        // A folder that's gone means the file is too.
        Err(e) if e.code == sshee_core::ErrorCode::NotFound => Looked::Missing,
        Err(e) => {
            failed(&e);
            Looked::Failed(e.message)
        }
    }
}

impl TermLink for LiveLink {
    fn open(&mut self, model: Arc<Model>, size: Size, status: StatusSink) {
        *self.0.size.lock().unwrap_or_else(|e| e.into_inner()) = size;
        *self.0.started.lock().unwrap_or_else(|e| e.into_inner()) = Some((model, status));
        self.0.begin(false);
    }

    fn write(&self, bytes: &[u8]) {
        self.0.watch.lock().unwrap_or_else(|e| e.into_inner()).typed(bytes);
        self.0.manager.write(&self.0.id, bytes);
    }

    fn resize(&self, size: Size) {
        *self.0.size.lock().unwrap_or_else(|e| e.into_inner()) = size;
        self.0.manager.resize(&self.0.id, size.cols, size.rows);
    }

    fn reconnect(&self) {
        self.0.manager.reconnect_now(&self.0.id);
    }

    fn close(&self) {
        self.0.shut();
    }

    /// The tab was closed on purpose: its tmux session on the server ends too, on a thread of
    /// its own (it's an ssh round trip), as 0.10's `close_session` does.
    fn end(&self) {
        self.0.shut();
        if matches!(self.0.target, Some(Target::Ssh(_))) {
            let inner = self.0.clone();
            let _ = std::thread::Builder::new().name("session-end".into()).spawn(move || {
                if let Some(target) = inner.side_target() {
                    if let Err(e) = sshee_core::session::end_remote(&target, &inner.env, &inner.key) {
                        inner.side_failed(&target, &e);
                    }
                }
            });
        }
    }

    fn trust(&self, yes: bool) {
        self.0.answer(yes);
    }

    fn restart(&self, review: bool) {
        self.0.begin(review);
    }

    fn sleep(&self) {
        self.0.manager.sleep(&self.0.id);
    }

    fn bytes_received(&self) -> u64 {
        self.0.bytes.load(Ordering::Relaxed)
    }

    fn phase(&self) -> Option<Phase> {
        *self.0.phase.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn password_prompt(&self) -> Option<u32> {
        self.0.watch.lock().unwrap_or_else(|e| e.into_inner()).password_prompt()
    }

    /// tmux's rows, history, scroll position or folder (only for a shell in tmux), what is at
    /// a path, where a relative path is, which agents the server has: each an ssh round trip
    /// (or a folder listing here), on a thread of its own.
    fn ask(&self, ask: Ask, done: Answer) -> bool {
        let ssh = match &self.0.target {
            Some(target) => matches!(target, Target::Ssh(_)),
            None => return false,
        };
        let durable = ssh && self.0.durable.load(Ordering::Relaxed);
        let needs_tmux = matches!(ask, Ask::Rows | Ask::History { .. } | Ask::Scroll { .. } | Ask::Cwd | Ask::PaneInfo);
        let needs_server = matches!(ask, Ask::FindPath { .. } | Ask::Agents | Ask::Picture(_) | Ask::Files(_));
        if (needs_tmux && !durable) || (needs_server && !ssh) {
            return false;
        }
        // The program in a container's terminal doesn't see the server's files.
        if matches!(ask, Ask::Picture(_) | Ask::Files(_)) && self.0.run.is_some() {
            return false;
        }
        let (env, key, inner) = (self.0.env.clone(), self.0.key.clone(), self.0.clone());
        let work = move || {
            use sshee_core::session;
            let Some(target) = inner.side_target() else { return done(None) };
            // A refused password isn't sent by the next check.
            let failed = |e: &sshee_core::OpError| inner.side_failed(&target, e);
            let ok = |e: sshee_core::OpError| failed(&e);
            let reply = match ask {
                Ask::Rows => session::rows(&target, &env, &key).map_err(ok).ok().map(Reply::Rows),
                Ask::History { lines } => session::history(&target, &env, &key, lines).map_err(ok).ok().map(|text| Reply::History { text, away_ms: None }),
                Ask::Scroll { position } => session::tmux_scroll(&target, &env, &key, position).map_err(ok).ok().map(|s| {
                    Reply::Scroll(sshee_term::scroll::TmuxScroll { in_mode: s.in_mode, position: s.position, history: s.history, height: s.height, limit: s.limit, program: s.program })
                }),
                Ask::Cwd => sshee_core::files::session_cwd(&target, &env, &key).map_err(ok).ok().map(Reply::Cwd),
                Ask::Look { path } => Some(Reply::Looked(look(&target, &env, &path, &failed))),
                Ask::FindPath { path, cwd } => sshee_core::files::find_path(&target, &env, &path, &cwd).map_err(ok).ok().map(Reply::Found),
                Ask::PaneInfo => sshee_core::agents::pane_info(&target, &env, &key).map_err(ok).ok().map(|i| Reply::PaneInfo { idle: i.idle, cwd: i.cwd }),
                Ask::Picture(picture) => match &target {
                    Target::Ssh(t) => Some(Reply::Picture(sshee_core::pictures::paste(t, &env, picture.0).map_err(|e| {
                        failed(&e);
                        e.message
                    }))),
                    _ => None,
                },
                // Read here, off the window's thread, and sent one after another, in order. The
                // first that fails is why, named (those sent before it go with the folder's
                // weekly tidy).
                Ask::Files(files) => match &target {
                    Target::Ssh(t) => {
                        let n = files.len();
                        let mut sent = Vec::with_capacity(n);
                        let mut why = None;
                        for f in files {
                            let went = read_pasted(&f.path, f.kind.max_bytes()).and_then(|bytes| match f.kind {
                                Pasted::Picture => sshee_core::pictures::paste(t, &env, bytes),
                                Pasted::Text => sshee_core::pictures::paste_text_file(t, &env, &f.name, bytes),
                            });
                            match went {
                                Ok(path) => sent.push(path),
                                Err(e) => {
                                    failed(&e);
                                    let gone = if sent.is_empty() { String::new() } else { format!("{} of {n} went; ", sent.len()) };
                                    why = Some(format!("{gone}{}: {}", f.name, e.message));
                                    break;
                                }
                            }
                        }
                        Some(Reply::Files(why.map_or(Ok(sent), Err)))
                    }
                    _ => None,
                },
                Ask::Agents => sshee_core::agents::detect(&target, &env).map_err(ok).ok().map(Reply::Agents),
            };
            done(reply);
        };
        // No thread to be had: the pane is told it couldn't be read.
        std::thread::Builder::new().name("session-ask".into()).spawn(work).is_ok()
    }
}

/// A pasted or dropped file of this computer's, read whole if it's no bigger than `max`.
fn read_pasted(path: &std::path::Path, max: u64) -> Result<Vec<u8>, sshee_core::OpError> {
    use std::io::Read;
    let file = std::fs::File::open(path).map_err(|e| sshee_core::OpError::failed(e.to_string()))?;
    let mut bytes = Vec::new();
    // One byte past the most: more than that is refused rather than cut short.
    file.take(max + 1).read_to_end(&mut bytes).map_err(|e| sshee_core::OpError::failed(e.to_string()))?;
    if bytes.len() as u64 > max {
        return Err(sshee_core::OpError::failed(format!("it's over {} MB.", max / 1024 / 1024)));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sshee_core::HostSource;

    /// What the window lets through for a paste is what the server side takes: the limits are
    /// kept in two crates that don't depend on each other.
    #[test]
    fn the_windows_limits_for_pasted_files_are_the_servers() {
        assert_eq!(Pasted::Picture.max_bytes(), sshee_core::pictures::MAX_BYTES as u64);
        assert_eq!(Pasted::Text.max_bytes(), sshee_core::pictures::MAX_TEXT_BYTES);
        let dir = std::env::temp_dir().join(format!("sshee-read-pasted-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.md"), "12345").unwrap();
        assert_eq!(read_pasted(&dir.join("a.md"), 5).unwrap(), b"12345");
        assert!(read_pasted(&dir.join("a.md"), 4).unwrap_err().message.starts_with("it's over"));
        assert!(read_pasted(&dir.join("gone.md"), 5).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A Tor switch that failed says nothing in a toast (the warning does); connections
    /// still follow the way ssh goes now, so none stays around Tor once it's on.
    #[test]
    fn a_tor_switch_that_failed_has_no_toast() {
        assert_eq!(tor_moved(TorCommand::On, false, true, true), (true, true));
        assert_eq!(tor_moved(TorCommand::Off, true, false, true), (true, true));
        assert_eq!(tor_moved(TorCommand::NewRoutes, true, true, true), (true, true));
        assert_eq!(tor_moved(TorCommand::StartAfresh, true, true, true), (false, false));
        // On, but couldn't be noted for next time (or Tor broke): through Tor all the same, quietly.
        assert_eq!(tor_moved(TorCommand::On, false, true, false), (true, false));
        // Failed and nothing changed: nothing moves, nothing said.
        assert_eq!(tor_moved(TorCommand::Off, false, false, false), (false, false));
        assert_eq!(tor_moved(TorCommand::On, true, true, false), (false, false));
    }

    #[test]
    fn statuses_for_a_tab() {
        assert_eq!(link_status(&SessionState::Connected { durable: true, tor: false }), LinkStatus::Connected { durable: true });
        assert_eq!(link_status(&SessionState::Asleep), LinkStatus::Asleep);
        assert_eq!(link_status(&SessionState::Connecting { attempt: 3 }), LinkStatus::Rejoining { attempt: 3 });
        assert_eq!(
            link_status(&SessionState::Reconnecting { attempt: 2, retry_in_ms: 4000, reason: "The server stopped responding".into() }),
            LinkStatus::Retrying { attempt: 2, retry_in_ms: 4000, reason: "The server stopped responding".into() }
        );
        assert_eq!(link_status(&SessionState::Disconnected { reason: "The server closed the connection".into() }), LinkStatus::Waiting { note: "The server closed the connection".into() });
        assert_eq!(link_status(&SessionState::Ended { code: Some(0) }), LinkStatus::Ended { code: Some(0) });
        assert!(link_status(&SessionState::Asleep).wants_reconnect());
        assert!(!link_status(&SessionState::Ended { code: Some(0) }).wants_reconnect());
        assert_eq!(link_status(&SessionState::Failed { message: "refused".into() }), LinkStatus::Gone { note: "refused".into() });
    }

    #[test]
    fn the_welcome_is_settings_and_the_first_time_is_once_a_server() {
        let mut settings = Settings::default();
        let w = welcome_of(&settings);
        assert_eq!((w.mode.as_str(), w.parts.len(), w.note.as_str()), ("auto", 4, ""));
        settings.welcome_mode = WelcomeMode::Off;
        settings.welcome_note = "  production, careful ".into();
        let w = welcome_of(&settings);
        assert_eq!((w.mode.as_str(), w.note.as_str()), ("off", "production, careful"));
        // "The first time": SSHeesh's for a server that hasn't had it, its own after.
        settings.welcome_mode = WelcomeMode::First;
        settings.welcomed_hosts = vec!["saved:1".into()];
        let mut backend = LiveBackend::with_env(&[], None, SshEnv::default());
        backend.settings_changed(&settings);
        assert_eq!(backend.welcome.mode, "ssheesh");
        assert!(backend.welcome_first && backend.welcomed == ["saved:1"]);
        let tab = |bench: &mut sshee_app::workbench::Workbench, key: &str| {
            let id = bench.go_to(key);
            bench.tab(id).unwrap().clone()
        };
        let servers = vec![Server::host("saved:1", "web-7731", "deploy@203.0.113.17"), Server::host("saved:2", "db-main", "postgres@203.0.113.31")];
        let mut bench = sshee_app::workbench::Workbench::new(servers.clone());
        let (had, new) = (tab(&mut bench, "host:saved:1"), tab(&mut bench, "host:saved:2"));
        let _ = backend.terminal(Some(&servers[0]), &had);
        assert_eq!(backend.welcomed, ["saved:1"]);
        let _ = backend.terminal(Some(&servers[1]), &new);
        assert_eq!(backend.welcomed, ["saved:1", "saved:2"]);
    }

    /// The password a terminal got in with is kept for its server, and every target to that
    /// server carries it from then on (Files, the edit bridge, the status bar, new terminals);
    /// a session that can't sign in forgets it.
    #[test]
    fn a_server_signed_in_once_keeps_its_password_for_the_run() {
        use sshee_core::secrets::Secret;
        let host = Host {
            id: "saved:1".into(),
            name: "web-7731".into(),
            hostname: "203.0.113.17".into(),
            user: Some("deploy".into()),
            port: None,
            identity_file: None,
            source: HostSource::Saved,
            remembered_password: false,
            identity_agent: None,
        };
        let backend = LiveBackend::with_env(std::slice::from_ref(&host), None, SshEnv::default());
        let password = |b: &LiveBackend| match b.target_of("host:saved:1") {
            Some(Target::Ssh(t)) => t.password.map(|p| p.expose().to_owned()),
            other => panic!("{other:?}"),
        };
        assert_eq!(password(&backend), None);
        let (watch, used) = (Mutex::new(Watch::default()), Mutex::new(None));
        let account = || Some(sshee_core::secrets::PasswordFor { who: "deploy@203.0.113.17".into(), hops: false, labels_questions: true });
        let at = |state| signed_in(&state, "host:saved:1", &watch, &backend.known, &used, &account);
        // Typed at ssh's prompt while connecting, then in.
        at(SessionState::Connecting { attempt: 1 });
        watch.lock().unwrap().output("deploy@203.0.113.17's password: ");
        watch.lock().unwrap().typed(b"made-up\r");
        at(SessionState::Connected { durable: true, tor: false });
        assert_eq!(password(&backend).as_deref(), Some("made-up"));
        // A session that started with one (saved, or kept) keeps that one when nothing is typed.
        *used.lock().unwrap() = Some(Secret::new("saved-one"));
        at(SessionState::Connecting { attempt: 1 });
        at(SessionState::Connected { durable: true, tor: false });
        assert_eq!(password(&backend).as_deref(), Some("saved-one"));
        // Refused: forgotten, so the next terminal asks again rather than failing.
        at(SessionState::Failed { message: "The server didn't accept your login.".into() });
        assert_eq!(password(&backend), None);
        // A check's password refused meanwhile: a terminal getting in lets them send one again.
        backend.known.refuse_for_checks("host:saved:1");
        at(SessionState::Connecting { attempt: 1 });
        assert!(backend.known.refused_for_checks("host:saved:1"));
        at(SessionState::Connected { durable: true, tor: false });
        assert!(!backend.known.refused_for_checks("host:saved:1"));
        // This computer has none to keep.
        assert!(matches!(backend.target_of("local"), Some(Target::Local)));
    }

    /// "Try again" signs in with the password a terminal got in with as it is now: one typed
    /// since the pane was made, and never one forgotten since (refused, or the server's
    /// password changed).
    #[test]
    fn each_try_reads_the_password_kept_for_the_run_afresh() {
        use sshee_core::secrets::Secret;
        let host = Host {
            id: "saved:1".into(),
            name: "web-7731".into(),
            hostname: "203.0.113.17".into(),
            user: Some("deploy".into()),
            port: None,
            identity_file: None,
            source: HostSource::Saved,
            remembered_password: false,
            identity_agent: None,
        };
        let backend = LiveBackend::with_env(std::slice::from_ref(&host), None, SshEnv::default());
        backend.known.keep("host:saved:1", Secret::new("old-one"));
        // The pane was made while the old password was kept.
        let made = backend.target_of("host:saved:1");
        let password = |t: Option<Target>| match t {
            Some(Target::Ssh(t)) => t.password.map(|p| p.expose().to_owned()),
            other => panic!("{other:?}"),
        };
        let try_now = || fresh_target(made.as_ref(), Some("host:saved:1"), &backend.known);
        assert_eq!(password(try_now()).as_deref(), Some("old-one"));
        // Refused since: the next try doesn't send it again.
        backend.known.forget("host:saved:1");
        assert_eq!(password(try_now()), None);
        // Typed in another terminal since: the next try has it.
        backend.known.keep("host:saved:1", Secret::new("new-one"));
        assert_eq!(password(try_now()).as_deref(), Some("new-one"));
        // This computer has none.
        assert!(matches!(fresh_target(Some(&Target::Local), None, &backend.known), Some(Target::Local)));
    }

    /// A keychain in memory.
    #[derive(Default)]
    struct MemoryKeychain(Mutex<HashMap<String, sshee_core::secrets::Secret>>);

    impl crate::servers::Keychain for MemoryKeychain {
        fn set(&self, host_id: &str, password: sshee_core::secrets::Secret, _: bool) -> Result<(), String> {
            self.0.lock().unwrap().insert(host_id.to_owned(), password);
            Ok(())
        }
        fn get(&self, host_id: &str, _: bool) -> Option<sshee_core::secrets::Secret> {
            self.0.lock().unwrap().get(host_id).cloned()
        }
        fn forget(&self, host_id: &str) {
            self.0.lock().unwrap().remove(host_id);
        }
        fn old(&self, _: &str) -> Option<sshee_core::secrets::Secret> {
            None
        }
    }

    /// The app's own ssh checks on a terminal's server (its agents, its tmux, a path, closing
    /// its session there) sign in as the terminal does: with the server's saved password, else
    /// the one that got a terminal in this run, though the pane was made before it was known.
    /// It goes to ssh through askpass: never on the command line, and without BatchMode, so
    /// ssh asks askpass for it.
    #[test]
    fn a_terminals_side_checks_sign_in_with_its_password() {
        use sshee_core::secrets::Secret;
        let root = std::env::temp_dir().join(format!("sshee-preview-side-checks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("ssh_config"), "").unwrap();
        let places = crate::servers::Places {
            dir: root.join("copy"),
            ssh_config: Some(root.join("ssh_config")),
            old_dir: None,
            xpipe: vec![],
            apps: sshee_core::other_apps::Places::under(&root.join("home")),
            old_labels: Box::new(|| None),
            shares_old_keychain: false,
        };
        let store = Arc::new(Mutex::new(ServerStore::open(places, Arc::new(MemoryKeychain::default()))));
        let add = |address: &str, password: Option<&str>| {
            let new = sshee_app::servers::NewServer { address: address.into(), password: password.map(sshee_app::servers::Password::new), ..sshee_app::servers::NewServer::default() };
            match store.lock().unwrap().handle(sshee_app::servers::Ask::Add(new)) {
                sshee_app::servers::Answer::Added { server, .. } => server,
                other => panic!("{other:?}"),
            }
        };
        // One server signed in to by typing at ssh's prompt, one with a saved password.
        let (typed, saved) = (add("deploy@203.0.113.17", None), add("postgres@203.0.113.31", Some("saved-pw")));
        let hosts = store.lock().unwrap().shown().hosts;
        let env = SshEnv { askpass: Some(PathBuf::from("/opt/ssheesh/ssheesh")), ..SshEnv::default() };
        let backend = LiveBackend::with_env(&hosts, None, env.clone()).with_store(store.clone());
        let side = |key: &str, made: Option<&Target>| {
            let saved = (store.clone(), sshee_app::servers::host_id(key).unwrap().to_owned());
            side_target(made, Some(key), &backend.known, Some(&saved))
        };
        let password = |t: Option<Target>| match t {
            Some(Target::Ssh(t)) => t.password.map(|p| p.expose().to_owned()),
            other => panic!("{other:?}"),
        };
        // The panes' targets, as they were made: before anything signed in.
        let (made_typed, made_saved) = (backend.target_of(&typed), backend.target_of(&saved));
        assert_eq!(password(side(&typed, made_typed.as_ref())), None);
        // The terminals got in.
        backend.known.keep(&typed, Secret::new("typed-pw"));
        backend.known.keep(&saved, Secret::new("older-pw"));
        assert_eq!(password(side(&typed, made_typed.as_ref())).as_deref(), Some("typed-pw"));
        // A saved one wins, as it does for the terminal.
        let Some(Target::Ssh(t)) = side(&saved, made_saved.as_ref()) else { panic!("a server") };
        assert_eq!(t.password.as_ref().map(|p| p.expose()), Some("saved-pw"));
        // What `agents::detect` and the others run: askpass answers, nothing is on the line.
        let cmd = sshee_core::ssh::remote_command(&t, &env, "true");
        let args: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert!(!args.iter().any(|a| a.contains("saved-pw")), "{args:?}");
        assert!(!args.iter().any(|a| a == "BatchMode=yes"), "{args:?}");
        let envs: Vec<String> = cmd.get_envs().map(|(k, _)| k.to_string_lossy().into_owned()).collect();
        assert!(envs.iter().any(|k| k == "SSH_ASKPASS"), "{envs:?}");
        // Refused since: forgotten, and the checks don't send it again.
        backend.known.forget(&typed);
        assert_eq!(password(side(&typed, made_typed.as_ref())), None);
        // The saved one went stale: the first check it fails stops the next ones sending it
        // (a failed login each, without a shared connection), until a terminal gets in again.
        let refused = sshee_core::OpError::from_ssh(Some(255), "postgres@203.0.113.31: Permission denied (publickey,password).");
        let checked = side(&saved, made_saved.as_ref()).unwrap();
        assert!(side_refused(&checked, &refused));
        assert!(!side_refused(&checked, &sshee_core::OpError::from_ssh(Some(255), "ssh: connect to host 203.0.113.31 port 22: Connection timed out")));
        backend.known.refuse_for_checks(&saved);
        let unsent = side(&saved, made_saved.as_ref()).unwrap();
        assert!(!side_refused(&unsent, &refused), "nothing sent, nothing refused");
        assert_eq!(password(Some(unsent)), None);
        backend.known.signed_in_again(&saved);
        assert_eq!(password(side(&saved, made_saved.as_ref())).as_deref(), Some("saved-pw"));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A tab closed before its session started (while its server's key was being checked)
    /// never starts one: the check's answer, or "Trust", comes to nothing.
    #[test]
    fn a_closed_tab_never_starts_its_session() {
        let mut backend = LiveBackend::with_env(&[], None, SshEnv::default());
        let here = Server::this_computer();
        let mut bench = sshee_app::workbench::Workbench::new(vec![here.clone()]);
        let id = bench.go_to(&here.key());
        let tab = bench.tab(id).unwrap().clone();
        let mut link = backend.terminal(Some(&here), &tab);
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = Mutex::new(tx);
        let status: StatusSink = Arc::new(move |s| {
            let _ = tx.lock().unwrap().send(s);
        });
        let model = Arc::new(Model::new(Size::new(80, 24), &sshee_term::engine::EngineConfig::default()));
        link.close();
        // What the key check does once it has answered.
        link.open(model, Size::new(80, 24), status);
        link.restart(false);
        assert!(rx.recv_timeout(std::time::Duration::from_millis(500)).is_err(), "nothing started");
    }

    #[test]
    fn tor_as_the_window_takes_it() {
        use sshee_app::tor::Status;
        assert_eq!(tor_status(&TorStatus::Off), Status::Off);
        let held = Some("A VPN can do this.".to_owned());
        assert_eq!(tor_status(&TorStatus::Starting { percent: 15, note: held.clone() }), Status::Starting { percent: 15, note: held });
        assert_eq!(tor_status(&TorStatus::On), Status::On);
        assert_eq!(tor_status(&TorStatus::Failed { message: "no internet".into() }), Status::Failed { message: "no internet".into() });
    }

    #[test]
    fn a_server_connects_as_its_host_says_with_the_config_given() {
        let host = Host {
            id: "cfg:web-7731".into(),
            name: "web-7731".into(),
            hostname: "203.0.113.17".into(),
            user: None,
            port: None,
            identity_file: None,
            source: HostSource::SshConfig,
            remembered_password: false,
            identity_agent: None,
        };
        let backend = LiveBackend::with_env(std::slice::from_ref(&host), Some("/tmp/p/ssh_config".into()), SshEnv::default());
        let server = Server::host("cfg:web-7731", "web-7731", "203.0.113.17");
        match backend.target(Some(&server)) {
            Some(Target::Ssh(t)) => {
                // A host from the ssh config is named to ssh as written there.
                assert_eq!(t.destination, "web-7731");
                assert_eq!(t.extra_args, ["-F", "/tmp/p/ssh_config"]);
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(backend.target(Some(&Server::this_computer())), Some(Target::Local)));
        // A server that left the list, and no server at all.
        assert!(backend.target(Some(&Server::host("saved:gone", "gone", ""))).is_none());
        assert!(backend.target(None).is_none());
    }
}

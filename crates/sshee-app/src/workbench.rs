//! The workbench: the machines in the sidebar, every open tab in one row, and the tab you're
//! on. What the 1.0 window shows and does, without a screen.
//!
//! A port of the rules in 0.10's `src/lib/store.ts` and `src/lib/tabs.ts` for tabs along the
//! top (one row for every machine's tabs):
//!
//! - a new tab opens right after the tab you were last on at that machine; a machine's first
//!   tab goes to the end of the row (`openIn`);
//! - "Terminal", "Terminal 2", ...: a tab takes the lowest number free among its machine's
//!   tabs of its kind and keeps it (`freeNumber`, `tabLabel`);
//! - closing the tab you're on brings up the next tab of that machine, else the one before
//!   it, else the neighbour in the row, else the main menu (`closePane`);
//! - going to a machine brings up the tab you were last on there, or opens a terminal
//!   (`goTo`); the last 20 closed tabs can be brought back, newest first (`reopenClosed`);
//! - landing on a tab marks what it asked you for as seen (`focusing`).
//!
//! Tabs are saved and brought back ([`Workbench::saved`], [`Workbench::restore`]) with their
//! session keys, so a terminal on a server finds its shell in tmux again after a restart, as
//! in 0.10. Tabs split side by side and one above another are [`layout`]'s groups, kept and
//! brought back with the tabs; closing a tab shown with others brings up the pane nearest it
//! and gives its room to the panes around it. The window owns one
//! `Workbench`; every change goes through its methods, so the rules are tested here, without a
//! window.

pub mod layout;
pub mod shortcuts;
pub mod titles;
pub mod vitals;

use crate::model::{ContainerRef, EnvLabel, PaneKind, TargetRef};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub use vitals::{History, Reading, Vital, Vitals};

/// How many closed tabs are kept to bring back (0.10's `CLOSED_KEPT`).
pub const CLOSED_KEPT: usize = 20;

/// A machine's key, as 0.10 files its things: `local` or `host:<host id>` ([`TargetRef::key`]).
pub type ServerKey = String;

/// A machine in the sidebar: this computer, or a server from the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Server {
    pub target: TargetRef,
    /// As the list names it.
    pub name: String,
    /// `user@host` (and `:port` when it isn't 22), for the card under its icon. Empty for this
    /// computer.
    pub address: String,
    /// Production, Staging or Development, if labelled.
    pub env: Option<EnvLabel>,
    /// Its icon's id (`globe`, `database`, ...; `laptop` for this computer).
    pub icon: String,
}

impl Server {
    /// This computer, always first in the sidebar.
    pub fn this_computer() -> Server {
        Server { target: TargetRef::local(), name: "This computer".into(), address: String::new(), env: None, icon: "laptop".into() }
    }

    /// A server from the list, by its host id.
    pub fn host(host_id: &str, name: &str, address: &str) -> Server {
        Server { target: TargetRef::host(host_id), name: name.into(), address: address.into(), env: None, icon: "server".into() }
    }

    pub fn env(mut self, env: EnvLabel) -> Server {
        self.env = Some(env);
        self
    }

    pub fn icon(mut self, icon: &str) -> Server {
        self.icon = icon.into();
        self
    }

    pub fn key(&self) -> ServerKey {
        self.target.key()
    }

    pub fn is_local(&self) -> bool {
        self.key() == "local"
    }

    /// Labelled Production: the red "Prod" beside its name.
    pub fn is_prod(&self) -> bool {
        self.env == Some(EnvLabel::Prod)
    }
}

/// What a tab holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TabKind {
    Terminal,
    Files,
    Stats,
    /// A machine's Docker and Podman containers.
    Containers,
}

/// 0.10 had no Containers tab: 1.0 saves it under this word of its own.
const CONTAINERS: &str = "containers";

impl TabKind {
    /// "Terminal", "Files", "Stats": what a tab is called until something names it.
    pub fn label(self) -> &'static str {
        match self {
            TabKind::Terminal => "Terminal",
            TabKind::Files => "Files",
            TabKind::Stats => "Stats",
            TabKind::Containers => "Containers",
        }
    }

    /// 0.10's kind for it.
    pub fn pane_kind(self) -> PaneKind {
        match self {
            TabKind::Terminal => PaneKind::Terminal,
            TabKind::Files => PaneKind::Files,
            TabKind::Stats => PaneKind::Stats,
            TabKind::Containers => PaneKind::Other(CONTAINERS.into()),
        }
    }

    /// From 0.10's kind; its empty start page isn't a tab, nor is a kind this version doesn't
    /// know.
    pub fn from_pane_kind(kind: &PaneKind) -> Option<TabKind> {
        match kind {
            PaneKind::Terminal => Some(TabKind::Terminal),
            PaneKind::Files => Some(TabKind::Files),
            PaneKind::Stats => Some(TabKind::Stats),
            PaneKind::Other(other) if other == CONTAINERS => Some(TabKind::Containers),
            PaneKind::Empty | PaneKind::Other(_) => None,
        }
    }
}

/// A tab's id: a number that is never used twice in one run, in any window. Each window
/// numbers its tabs in a range of its own ([`TabId::in_window`]): the main window's are `1`,
/// `2`, … as they always were, a second window's start at `1 << 48`. So an answer addressed to
/// a tab finds its window by the number alone ([`TabId::window`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TabId(pub u64);

/// The bits of a [`TabId`] a window numbers its own tabs with; the bits above say which window.
pub const WINDOW_SHIFT: u32 = 48;

impl TabId {
    /// The id numbered `n` in window `window`'s range (window 0 is the main window).
    pub const fn in_window(window: u16, n: u64) -> TabId {
        TabId(((window as u64) << WINDOW_SHIFT) | (n & ((1 << WINDOW_SHIFT) - 1)))
    }

    /// The window whose range the id is in.
    pub const fn window(self) -> u16 {
        (self.0 >> WINDOW_SHIFT) as u16
    }
}

/// Where a tab's connection is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Link {
    /// Nothing started yet (the tab hasn't been shown).
    #[default]
    Idle,
    Connecting,
    /// `durable`: the shell lives in tmux on the server.
    Connected { durable: bool },
    /// The connection dropped and is being brought back.
    Reconnecting,
    /// It didn't come back: a click or a key tries again.
    Disconnected,
    /// It let go of its connection while unused (Settings' "Disconnect when unused"): a key
    /// in it, or a click on its tab, brings it back. Not trouble, so the tab says it quietly.
    Asleep,
    /// The shell ended.
    Ended,
    /// It never connected: signing in failed ("Couldn't connect"); a click tries again.
    Failed,
}

/// How a machine's terminals are doing, as one mark on its icon in the sidebar and one line
/// on its card (0.10's `Health`): the most urgent of its terminals' links. Connected is the
/// usual case, and only trouble is marked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Health {
    /// No terminal is connected or trying (none open, none shown yet, or asleep).
    #[default]
    Idle,
    Connecting,
    Live,
    /// A connection dropped and is being brought back.
    Lost,
    /// Signing in failed.
    Failed,
}

impl Health {
    /// What one tab's link says of its machine. A terminal disconnected (it may only be
    /// asleep) or ended isn't marked: its tab says so.
    pub fn of(link: Link) -> Health {
        match link {
            Link::Connecting => Health::Connecting,
            Link::Connected { .. } => Health::Live,
            Link::Reconnecting => Health::Lost,
            Link::Failed => Health::Failed,
            _ => Health::Idle,
        }
    }

    /// The card's words for it, when it says more than the tabs do.
    pub fn words(self) -> Option<&'static str> {
        match self {
            Health::Idle | Health::Live => None,
            Health::Connecting => Some("Connecting…"),
            Health::Lost => Some("Connection lost, reconnecting…"),
            Health::Failed => Some("Couldn't connect"),
        }
    }

    /// Trouble or on its way: what the sidebar marks.
    pub fn marked(self) -> bool {
        matches!(self, Health::Connecting | Health::Lost | Health::Failed)
    }
}

/// What a tab says after its name, if anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Badge {
    /// An AI agent or another program waits for an answer.
    NeedsYou,
    Reconnecting,
    Disconnected,
    Ended,
    /// Signing in failed, as the card over the terminal says.
    Failed,
    /// It let go of its connection while unused: a quiet moon, no words (0.10's).
    Asleep,
}

impl Badge {
    pub fn label(self) -> &'static str {
        match self {
            Badge::NeedsYou => "Needs you",
            Badge::Reconnecting => "Reconnecting…",
            Badge::Disconnected => "Disconnected",
            Badge::Ended => "Ended",
            Badge::Failed => "Couldn't connect",
            Badge::Asleep => "Asleep",
        }
    }

    /// What a tab's mark says under the pointer, when its label alone says too little.
    pub fn hint(self) -> Option<&'static str> {
        match self {
            Badge::Asleep => Some("Asleep: disconnected while unused. Press any key in it to come back"),
            _ => None,
        }
    }
}

/// A terminal on a server whose shell isn't in tmux: it ends if the connection drops. Its
/// header says so, quietly, with what would keep it (0.10's "not kept").
pub const NOT_KEPT: (&str, &str) = ("Not kept", "Install tmux on the server to keep sessions alive through disconnects");

/// One tab.
#[derive(Debug, Clone, PartialEq)]
pub struct Tab {
    pub id: TabId,
    /// The machine it's on.
    pub server: ServerKey,
    pub kind: TabKind,
    /// "Terminal 2": its number among its machine's tabs of its kind when it opened. It never
    /// changes.
    pub n: u32,
    /// A name of its own (a folder, what an agent is doing); else its kind and number.
    pub title: Option<String>,
    /// A terminal's: names the tmux session on the server, so reconnecting finds it again.
    pub session_key: Option<String>,
    /// Files: the folder it shows.
    pub path: Option<String>,
    pub link: Link,
    /// Something in it waits for you.
    pub needs_you: bool,
    /// The AI agent running in it ("Claude Code"), when one is.
    pub agent: Option<String>,
    /// A terminal opened into a container: a shell there, or its logs.
    pub container: Option<ContainerRef>,
    /// Files showing one file pasted into a terminal, on its own beside it: never the
    /// machine's Files tab ([`Workbench::open_files`]), not kept between runs, and not among
    /// the tabs closed lately.
    pub preview: bool,
}

impl Tab {
    /// Its name in the row: its own title, else "Terminal", "Terminal 2", "Files".
    pub fn label(&self) -> String {
        match &self.title {
            Some(title) => title.clone(),
            None if self.n > 1 => format!("{} {}", self.kind.label(), self.n),
            None => self.kind.label().to_owned(),
        }
    }

    /// What it says after its name. Waiting for you comes first: it's what you act on.
    pub fn badge(&self) -> Option<Badge> {
        if self.needs_you {
            return Some(Badge::NeedsYou);
        }
        match self.link {
            Link::Reconnecting => Some(Badge::Reconnecting),
            Link::Disconnected => Some(Badge::Disconnected),
            Link::Ended => Some(Badge::Ended),
            Link::Failed => Some(Badge::Failed),
            Link::Asleep => Some(Badge::Asleep),
            Link::Idle | Link::Connecting | Link::Connected { .. } => None,
        }
    }

    /// A terminal on a server, connected, whose shell isn't in tmux: a dropped connection
    /// ends it ([`NOT_KEPT`]). Never this computer's, nor a container's (it has no tmux to
    /// offer).
    pub fn not_kept(&self) -> bool {
        self.kind == TabKind::Terminal && self.server != "local" && self.container.is_none() && self.link == (Link::Connected { durable: false })
    }
}

/// A tab that was closed, to bring back.
#[derive(Debug, Clone, PartialEq)]
pub struct ClosedTab {
    pub server: ServerKey,
    pub kind: TabKind,
    pub title: Option<String>,
    pub path: Option<String>,
    pub container: Option<ContainerRef>,
}

/// What a new tab starts with, beyond its kind and machine.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Open {
    pub title: Option<String>,
    pub path: Option<String>,
    /// The agent running in it, when it's known from the start.
    pub agent: Option<String>,
    /// A terminal into a container.
    pub container: Option<ContainerRef>,
    /// A Files tab showing one pasted file on its own ([`Tab::preview`]).
    pub preview: bool,
}

/// The tabs as they're kept between runs: the row in order, the tab you were on, and whether
/// the sidebar showed. A file of 1.0's own; 0.10's workspace store isn't written.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedTabs {
    pub tabs: Vec<SavedTab>,
    /// The place in `tabs` of the tab on screen; `None` on the main menu.
    pub active: Option<usize>,
    /// The sidebar was hidden.
    pub sidebar_hidden: bool,
    /// Tabs split side by side and one above another, each tab by its place in `tabs`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub splits: Vec<layout::SavedSplit>,
    /// The tab you were last on at each machine, by its place in `tabs`: a click on a server
    /// brings you back where you were, after a restart too.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub last_on: std::collections::BTreeMap<ServerKey, usize>,
    /// Tabs closed lately, newest first, to bring back (0.10 kept them too).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub closed: Vec<SavedClosed>,
}

/// A closed tab, kept to bring back.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedClosed {
    pub server: ServerKey,
    pub kind: PaneKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container: Option<ContainerRef>,
}

/// One saved tab.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedTab {
    pub server: ServerKey,
    /// 0.10's word for the kind: "terminal", "files", "stats".
    pub kind: PaneKind,
    pub n: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// A terminal into a container: what it opens again into (0.10's pane `container`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container: Option<ContainerRef>,
}

/// Tor, as the sidebar and the status bar show it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tor {
    #[default]
    Off,
    Starting,
    /// `latency_ms`: how long a round trip through it takes, once measured.
    On { latency_ms: Option<u32> },
    /// It didn't start: nothing connects until it does.
    Failed,
}

/// A tab as the row draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct StripTab<'a> {
    pub tab: &'a Tab,
    /// Its machine's name ("Unknown server" for one no longer in the list).
    pub server_name: &'a str,
    /// The tab you're on.
    pub active: bool,
    /// The tab before it is another machine's: a divider goes between them.
    pub starts_group: bool,
    /// The label that goes on this tab ("Prod" red, "Staging" amber, "Dev" green): one per
    /// machine, on its first tab in the row, unless it's the machine on screen, whose label is
    /// in the window's title.
    pub env: Option<&'a EnvLabel>,
}

/// The servers, the tabs and where you are.
#[derive(Debug, Clone, PartialEq)]
pub struct Workbench {
    servers: Vec<Server>,
    /// Every tab, in the row's order.
    tabs: Vec<Tab>,
    /// The tab you're on; on the main menu, the one you'd come back to.
    focused: Option<TabId>,
    /// The main menu is showing.
    home: bool,
    /// The tab you were last on at each machine.
    last_on: HashMap<ServerKey, TabId>,
    /// Newest first.
    closed: Vec<ClosedTab>,
    next_id: u64,
    sidebar: bool,
    tor: Tor,
    vitals: HashMap<ServerKey, Vitals>,
    /// Tabs shown together on the page.
    layout: layout::Layout,
    /// Settings' "Tabs on screen: Side by side": a new tab joins the page of the tab you were
    /// on instead of filling it alone.
    together: bool,
    /// Each machine's looks so far, for the graphs.
    history: HashMap<ServerKey, History>,
    /// Settings' "Where tabs go: Under each server": each machine's tabs under its name in the
    /// sidebar instead of in one row along the top ([`Self::tabs_under_servers`]).
    under_servers: bool,
}

const UNKNOWN_SERVER: &str = "Unknown server";

impl Workbench {
    /// A workbench with these machines and no tabs, on the main menu. This computer is always
    /// in the list, first unless `servers` places it.
    pub fn new(servers: Vec<Server>) -> Workbench {
        let mut w = Workbench {
            servers: vec![],
            tabs: vec![],
            focused: None,
            home: true,
            last_on: HashMap::new(),
            closed: vec![],
            next_id: 1,
            sidebar: true,
            tor: Tor::Off,
            vitals: HashMap::new(),
            layout: layout::Layout::new(),
            together: false,
            history: HashMap::new(),
            under_servers: false,
        };
        w.set_servers(servers);
        w
    }

    /// What another window starts from (Shift+click on a server): the same servers, what is
    /// known of them (vital signs, their graphs) and of Tor, and no tabs; its tabs are
    /// numbered in window `window`'s range ([`TabId::in_window`]), so no id is used twice.
    pub fn for_window(&self, window: u16) -> Workbench {
        Workbench {
            servers: self.servers.clone(),
            tor: self.tor,
            vitals: self.vitals.clone(),
            history: self.history.clone(),
            sidebar: self.sidebar,
            together: self.together,
            under_servers: self.under_servers,
            next_id: TabId::in_window(window, 1).0,
            ..Workbench::new(vec![])
        }
    }

    /// The list changed (a server added, renamed, labelled). Tabs of a machine that left the
    /// list stay open under "Unknown server": their shells still run.
    pub fn set_servers(&mut self, mut servers: Vec<Server>) {
        if !servers.iter().any(Server::is_local) {
            servers.insert(0, Server::this_computer());
        }
        // One entry per machine: a second with the same key could never be told apart.
        let mut seen = std::collections::HashSet::new();
        servers.retain(|s| seen.insert(s.key()));
        self.servers = servers;
    }

    pub fn servers(&self) -> &[Server] {
        &self.servers
    }

    pub fn server(&self, key: &str) -> Option<&Server> {
        self.servers.iter().find(|s| s.key() == key)
    }

    /// Every tab, in the row's order.
    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn tab(&self, id: TabId) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == id)
    }

    fn tab_mut(&mut self, id: TabId) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    fn index_of(&self, id: TabId) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    /// The main menu is showing: asked for, or no tab is open.
    pub fn showing_home(&self) -> bool {
        self.home || self.focused.is_none()
    }

    /// The tab on screen, or None on the main menu. Shortcuts act on this.
    pub fn active(&self) -> Option<&Tab> {
        if self.showing_home() {
            return None;
        }
        self.focused.and_then(|id| self.tab(id))
    }

    pub fn active_id(&self) -> Option<TabId> {
        self.active().map(|t| t.id)
    }

    /// The machine on screen, or None on the main menu.
    pub fn current_server(&self) -> Option<&Server> {
        self.active().and_then(|t| self.server(&t.server))
    }

    /// The key of the machine on screen (also one no longer in the list).
    pub fn current_key(&self) -> Option<&str> {
        self.active().map(|t| t.server.as_str())
    }

    /// The window's title: the machine on screen and whether it's Production; "SSHeesh" on the
    /// main menu.
    pub fn window_title(&self) -> (&str, bool) {
        match self.active() {
            Some(tab) => self.server(&tab.server).map_or((UNKNOWN_SERVER, false), |s| (s.name.as_str(), s.is_prod())),
            None => ("SSHeesh", false),
        }
    }

    /// The row of tabs as it's drawn.
    pub fn strip(&self) -> Vec<StripTab<'_>> {
        let active = self.active_id();
        let current = self.current_key();
        let mut labelled: Vec<&str> = Vec::new();
        self.tabs
            .iter()
            .enumerate()
            .map(|(i, tab)| {
                let server = self.server(&tab.server);
                let first_of_its_machine = !labelled.contains(&tab.server.as_str());
                if first_of_its_machine {
                    labelled.push(&tab.server);
                }
                StripTab {
                    tab,
                    server_name: server.map_or(UNKNOWN_SERVER, |s| s.name.as_str()),
                    active: active == Some(tab.id),
                    starts_group: i > 0 && self.tabs[i - 1].server != tab.server,
                    env: server.and_then(|s| s.env.as_ref()).filter(|_| first_of_its_machine && current != Some(tab.server.as_str())),
                }
            })
            .collect()
    }

    /// A machine's tabs, in the row's order.
    pub fn tabs_on<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a Tab> + 'a {
        self.tabs.iter().filter(move |t| t.server == key)
    }

    /// Something on this machine waits for you: the orange dot on its icon.
    pub fn server_needs_you(&self, key: &str) -> bool {
        self.tabs_on(key).any(|t| t.needs_you)
    }

    /// How this machine's terminals are doing: the most urgent of their links.
    pub fn health(&self, key: &str) -> Health {
        self.tabs_on(key).map(|t| Health::of(t.link)).max().unwrap_or_default()
    }

    /// The lowest number no other tab of this kind on this machine has.
    fn free_number(&self, kind: TabKind, server: &str) -> u32 {
        let mut n = 1;
        while self.tabs.iter().any(|t| t.kind == kind && t.server == server && t.n == n) {
            n += 1;
        }
        n
    }

    /// The tab a new one opens next to, and the one going to a machine lands on: the tab you
    /// were last on there, else the machine's first.
    fn anchor_on(&self, key: &str) -> Option<TabId> {
        let last = self.last_on.get(key).copied().filter(|id| self.tab(*id).is_some_and(|t| t.server == key));
        last.or_else(|| self.tabs_on(key).next().map(|t| t.id))
    }

    /// Opens a tab on a machine and lands on it.
    pub fn open(&mut self, kind: TabKind, server: &str) -> TabId {
        self.open_with(kind, server, Open::default())
    }

    /// [`Self::open`] with a title, a folder or an agent from the start.
    pub fn open_with(&mut self, kind: TabKind, server: &str, open: Open) -> TabId {
        let id = TabId(self.next_id);
        self.next_id += 1;
        let tab = Tab {
            id,
            server: server.to_owned(),
            kind,
            n: self.free_number(kind, server),
            title: open.title,
            session_key: (kind == TabKind::Terminal).then(new_session_key),
            path: open.path,
            link: Link::Idle,
            needs_you: false,
            agent: open.agent,
            container: open.container,
            preview: open.preview && kind == TabKind::Files,
        };
        // Next to the tab you were on there; a machine's first tab ends the row.
        let at = self.anchor_on(server).and_then(|a| self.index_of(a)).map_or(self.tabs.len(), |i| i + 1);
        self.tabs.insert(at, tab);
        // Side by side for all tabs: beside the tab you were on, when it's this machine's.
        let beside = self.active().filter(|t| self.together && t.server == server).map(|t| t.id);
        if let Some(beside) = beside {
            self.layout.split(beside, id, layout::Dir::Row, false);
        }
        self.land_on(id);
        id
    }

    /// A new terminal on the machine on screen; on the main menu, on the machine you were on
    /// last, else on this computer.
    pub fn new_terminal(&mut self) -> TabId {
        let server = self.focused.and_then(|id| self.tab(id)).map_or_else(|| "local".to_owned(), |t| t.server.clone());
        self.open(TabKind::Terminal, &server)
    }

    /// Goes to a machine: the tab you were last on there, or a new terminal.
    pub fn go_to(&mut self, server: &str) -> TabId {
        match self.anchor_on(server) {
            Some(id) => {
                self.land_on(id);
                id
            }
            None => self.open(TabKind::Terminal, server),
        }
    }

    /// Goes to a tab. False when there's no such tab.
    pub fn focus(&mut self, id: TabId) -> bool {
        if self.tab(id).is_none() {
            return false;
        }
        self.land_on(id);
        true
    }

    /// What every way of landing on a tab shares: it's on screen, it's the one you'd come back
    /// to on its machine, and what it asked you for is seen.
    fn land_on(&mut self, id: TabId) {
        let Some(tab) = self.tab_mut(id) else { return };
        tab.needs_you = false;
        let server = tab.server.clone();
        self.last_on.insert(server, id);
        self.focused = Some(id);
        self.home = false;
        self.layout.landed(id);
    }

    /// Shows the main menu; the tab you were on is the one you'd come back to.
    pub fn show_home(&mut self) {
        self.home = true;
    }

    /// Closes a tab and gives it back (the window ends its session). Closing the one you're on
    /// brings up the next, as in a browser: the tab after it on its machine, else the one
    /// before; a machine's last tab goes to its neighbour in the row (with tabs under each
    /// server, to the main menu); the last tab of all, to the main menu.
    pub fn close(&mut self, id: TabId) -> Option<Tab> {
        let tab = self.remove(id)?;
        if !tab.preview {
            self.closed.insert(0, ClosedTab { server: tab.server.clone(), kind: tab.kind, title: tab.title.clone(), path: tab.path.clone(), container: tab.container.clone() });
        }
        self.closed.truncate(CLOSED_KEPT);
        Some(tab)
    }

    /// Takes a tab out of the row to move it to another window, as it is (its id, session and
    /// folder go with it). The row goes on as after [`Self::close`], but nothing joins the
    /// tabs closed lately: it wasn't closed.
    pub fn take(&mut self, id: TabId) -> Option<Tab> {
        self.remove(id)
    }

    /// A tab taken out of another window ([`Self::take`]) joins this row and is landed on:
    /// next to the tab you were last on at its machine, else at the row's end. It keeps its
    /// id, so the session behind it is the same one; its number changes only when this row
    /// already has that kind numbered so on its machine ("Terminal 2" twice). False when the
    /// row already has a tab with its id.
    pub fn adopt(&mut self, mut tab: Tab) -> bool {
        if self.tab(tab.id).is_some() {
            return false;
        }
        if self.tabs.iter().any(|t| t.kind == tab.kind && t.server == tab.server && t.n == tab.n) {
            tab.n = self.free_number(tab.kind, &tab.server);
        }
        let id = tab.id;
        let at = self.anchor_on(&tab.server).and_then(|a| self.index_of(a)).map_or(self.tabs.len(), |i| i + 1);
        self.tabs.insert(at, tab);
        self.land_on(id);
        true
    }

    /// What closing and taking out share: the tab leaves the row, and the one to come up next
    /// is landed on.
    fn remove(&mut self, id: TabId) -> Option<Tab> {
        let at = self.index_of(id)?;
        // Shown with others: the pane nearest it comes up, and has its room.
        let shown = self.layout.shown_with(id).is_some();
        let near = self.layout.remove(id).filter(|_| shown);
        let next = if let (true, Some(near)) = (self.focused == Some(id), near) {
            Some(near)
        } else if self.focused == Some(id) {
            let same = |t: &&Tab| t.server == self.tabs[at].server;
            let after = self.tabs[at + 1..].iter().find(same);
            let before = self.tabs[..at].iter().rev().find(same);
            // Under each server, a machine's last tab goes to the main menu (0.10's): the next
            // machine's tabs are elsewhere in the sidebar, not beside it.
            let neighbour = |i: Option<usize>| i.and_then(|i| self.tabs.get(i)).filter(|_| !self.tabs_under_servers());
            after.or(before).or(neighbour(Some(at + 1))).or(neighbour(at.checked_sub(1))).map(|t| t.id)
        } else {
            self.focused
        };
        let tab = self.tabs.remove(at);
        self.last_on.retain(|_, last| *last != id);
        if self.focused == Some(id) {
            // On the main menu the menu stays; only the tab to come back to changes.
            let was_home = self.home;
            match next {
                Some(next) => self.land_on(next),
                None => self.focused = None,
            }
            self.home = was_home || next.is_none();
        }
        Some(tab)
    }

    /// Closes the tab on screen, if one is.
    pub fn close_active(&mut self) -> Option<Tab> {
        self.close(self.active_id()?)
    }

    /// The tabs closed lately, newest first.
    pub fn closed(&self) -> &[ClosedTab] {
        &self.closed
    }

    /// Brings back the tab closed last, as a new tab of the same kind on the same machine. One
    /// whose machine left the list is skipped.
    pub fn reopen_closed(&mut self) -> Option<TabId> {
        while !self.closed.is_empty() {
            let c = self.closed.remove(0);
            if self.server(&c.server).is_some() {
                return Some(self.open_with(c.kind, &c.server, Open { title: c.title, path: c.path, agent: None, container: c.container, preview: false }));
            }
        }
        None
    }

    /// Brings back one of the tabs closed lately, by its place in [`Self::closed`] (the main
    /// menu's list). `None` when there's no such place, or its machine left the list.
    pub fn reopen_closed_at(&mut self, index: usize) -> Option<TabId> {
        let c = self.closed.get(index).filter(|c| self.server(&c.server).is_some())?.clone();
        self.closed.remove(index);
        Some(self.open_with(c.kind, &c.server, Open { title: c.title, path: c.path, agent: None, container: c.container, preview: false }))
    }

    /// The tabs Ctrl+Tab and the numbers go through: every machine's, in the row's order; with
    /// tabs under each server, those of the machine on screen (0.10's `nextTab`), as its list
    /// in the sidebar has them.
    fn walked(&self) -> Vec<TabId> {
        let here = self.focused.and_then(|id| self.tab(id)).map(|t| t.server.as_str()).filter(|_| self.tabs_under_servers());
        self.tabs.iter().filter(|t| here.is_none_or(|h| t.server == h)).map(|t| t.id).collect()
    }

    /// Ctrl+Tab and Ctrl+Shift+Tab: the next (`1`) or previous (`-1`) tab in the row, around
    /// its ends, every machine's (with tabs under each server, the machine on screen's). On
    /// the main menu it comes back to the tab you were on.
    pub fn step(&mut self, step: i32) -> Option<TabId> {
        let walked = self.walked();
        let Some(at) = self.focused.and_then(|id| walked.iter().position(|t| *t == id)) else {
            let first = self.tabs.first()?.id;
            self.land_on(first);
            return Some(first);
        };
        let n = walked.len() as i32;
        let to = if self.showing_home() { at } else { (at as i32 + step).rem_euclid(n) as usize };
        let id = walked[to];
        self.land_on(id);
        Some(id)
    }

    /// Jumps to the `n`th tab in the row (1 to 8); 9 is the last one, as in a browser. With
    /// tabs under each server, the `n`th of the machine on screen.
    pub fn jump(&mut self, n: usize) -> Option<TabId> {
        let walked = self.walked();
        let id = match n {
            1..=8 => walked.get(n - 1),
            9 => walked.last(),
            _ => None,
        }
        .copied()?;
        self.land_on(id);
        Some(id)
    }

    /// Moves a tab to place `to` in the row (0 is first; past the end is last). False when
    /// there's no such tab.
    pub fn move_tab(&mut self, id: TabId, to: usize) -> bool {
        let Some(from) = self.index_of(id) else { return false };
        let tab = self.tabs.remove(from);
        self.tabs.insert(to.min(self.tabs.len()), tab);
        true
    }

    /// A tab's connection changed.
    pub fn set_link(&mut self, id: TabId, link: Link) {
        if let Some(tab) = self.tab_mut(id) {
            tab.link = link;
        }
    }

    /// Something in a tab waits for you, or no longer does. A tab you're looking at never
    /// says so: you can see it.
    pub fn set_needs_you(&mut self, id: TabId, needs_you: bool) {
        let on_screen = self.active_id() == Some(id);
        if let Some(tab) = self.tab_mut(id) {
            tab.needs_you = needs_you && !on_screen;
        }
    }

    /// Names a tab, or gives it its kind's name back.
    pub fn set_title(&mut self, id: TabId, title: Option<String>) {
        if let Some(tab) = self.tab_mut(id) {
            tab.title = title.filter(|t| !t.trim().is_empty());
        }
    }

    /// An AI agent started or left a terminal.
    pub fn set_agent(&mut self, id: TabId, agent: Option<String>) {
        if let Some(tab) = self.tab_mut(id) {
            tab.agent = agent;
        }
    }

    /// The folder a Files tab is in now: kept with the tab, so the next run opens it there.
    pub fn set_path(&mut self, id: TabId, path: Option<String>) {
        if let Some(tab) = self.tab_mut(id) {
            tab.path = path;
        }
    }

    /// Files on a machine: a machine has one Files tab, so the one it has comes to the screen,
    /// and only a machine without one gets a new tab.
    pub fn open_files(&mut self, server: &str) -> TabId {
        let has = self.tabs_on(server).find(|t| t.kind == TabKind::Files && !t.preview).map(|t| t.id);
        match has {
            Some(id) => {
                self.land_on(id);
                id
            }
            None => self.open(TabKind::Files, server),
        }
    }

    /// What to keep for the next run.
    pub fn saved(&self) -> SavedTabs {
        // A pasted file's preview isn't kept: its terminal comes back on its own.
        let kept: Vec<&Tab> = self.tabs.iter().filter(|t| !t.preview).collect();
        let order: Vec<TabId> = kept.iter().map(|t| t.id).collect();
        let place = |id: TabId| order.iter().position(|t| *t == id);
        let active = self.active_id().and_then(|id| match place(id) {
            Some(i) => Some(i),
            // On a preview: the tab beside it.
            None => order.iter().position(|t| self.together(id, *t)),
        });
        SavedTabs {
            tabs: kept
                .iter()
                .map(|t| SavedTab {
                    server: t.server.clone(),
                    kind: t.kind.pane_kind(),
                    n: t.n,
                    title: t.title.clone(),
                    session_key: t.session_key.clone(),
                    path: t.path.clone(),
                    container: t.container.clone(),
                })
                .collect(),
            active,
            sidebar_hidden: !self.sidebar,
            splits: self.layout.saved(&order),
            last_on: self.last_on.iter().filter_map(|(server, id)| Some((server.clone(), place(*id)?))).collect(),
            closed: self
                .closed
                .iter()
                .map(|c| SavedClosed { server: c.server.clone(), kind: c.kind.pane_kind(), title: c.title.clone(), path: c.path.clone(), container: c.container.clone() })
                .collect(),
        }
    }

    /// Brings back the tabs of the last run, into a workbench that has none. Each terminal
    /// keeps its session key: its shell in tmux on the server is found again. A tab of a kind
    /// this version doesn't know is left out; one whose server left the list stays (its shell
    /// may still run). A terminal saved without a key gets a new one.
    pub fn restore(&mut self, saved: &SavedTabs) {
        if !self.tabs.is_empty() {
            return;
        }
        let mut active = None;
        // Each saved place's tab now, for the splits: a kind this version doesn't know has none.
        let mut placed = Vec::with_capacity(saved.tabs.len());
        for (i, t) in saved.tabs.iter().enumerate() {
            let Some(kind) = TabKind::from_pane_kind(&t.kind) else {
                placed.push(None);
                continue;
            };
            let id = TabId(self.next_id);
            self.next_id += 1;
            let session_key = match kind {
                TabKind::Terminal => Some(t.session_key.clone().filter(|k| !k.is_empty()).unwrap_or_else(new_session_key)),
                TabKind::Files | TabKind::Stats | TabKind::Containers => None,
            };
            self.tabs.push(Tab {
                id,
                server: t.server.clone(),
                kind,
                n: t.n.max(1),
                title: t.title.clone().filter(|t| !t.trim().is_empty()),
                session_key,
                path: t.path.clone(),
                link: Link::Idle,
                needs_you: false,
                agent: None,
                container: t.container.clone().filter(|_| kind == TabKind::Terminal),
                preview: false,
            });
            if saved.active == Some(i) {
                active = Some(id);
            }
            placed.push(Some(id));
        }
        self.layout = layout::Layout::restore(&saved.splits, |i| placed.get(i).copied().flatten());
        self.sidebar = !saved.sidebar_hidden;
        // Where you were on each machine: only a tab of that machine counts.
        for (server, at) in &saved.last_on {
            let id = placed.get(*at).copied().flatten().filter(|id| self.tab(*id).is_some_and(|t| t.server == *server));
            if let Some(id) = id {
                self.last_on.insert(server.clone(), id);
            }
        }
        self.closed = saved
            .closed
            .iter()
            .filter_map(|c| Some(ClosedTab { server: c.server.clone(), kind: TabKind::from_pane_kind(&c.kind)?, title: c.title.clone(), path: c.path.clone(), container: c.container.clone() }))
            .take(CLOSED_KEPT)
            .collect();
        match active.or(self.tabs.first().map(|t| t.id)) {
            // The main menu was showing: it shows again, with a tab to come back to.
            Some(id) if saved.active.is_none() => {
                self.land_on(id);
                self.home = true;
            }
            Some(id) => self.land_on(id),
            None => {}
        }
    }

    pub fn sidebar_shown(&self) -> bool {
        self.sidebar
    }

    /// Settings' "Where tabs go": under each server in the sidebar (`true`), or along the top.
    pub fn set_tabs_under_servers(&mut self, on: bool) {
        self.under_servers = on;
    }

    /// Each machine's tabs are under its name in the sidebar, not in a row along the top: as
    /// Settings has it, while the sidebar is shown (hidden, the row comes back, or the tabs
    /// would be nowhere).
    pub fn tabs_under_servers(&self) -> bool {
        self.under_servers && self.sidebar
    }

    /// Tabs shown together on the page.
    pub fn layout(&self) -> &layout::Layout {
        &self.layout
    }

    /// The tabs whose pages are on screen: the tab you're on, and the tabs it shares the page
    /// with (only the one filling the window, while one does). None on the main menu.
    pub fn on_screen(&self) -> Vec<TabId> {
        self.active_id().map_or_else(Vec::new, |id| self.layout.on_screen(id))
    }

    /// The group whose panes share the page now, when more than one shows.
    pub fn split_on_screen(&self) -> Option<&layout::Group> {
        let id = self.active_id()?;
        self.layout.shown_with(id).filter(|g| g.zoomed.is_none())
    }

    /// Split right (`Dir::Row`) or down (`Dir::Col`): a new terminal on the machine of the tab
    /// on screen, beside it, and you're in it (0.10's `splitPane`). From the main menu,
    /// nothing.
    pub fn split(&mut self, dir: layout::Dir) -> Option<TabId> {
        let at = self.active_id()?;
        let server = self.tab(at)?.server.clone();
        let new = self.open(TabKind::Terminal, &server);
        self.layout.split(at, new, dir, false);
        self.land_on(new);
        Some(new)
    }

    /// `id` beside the tab on screen (`Dir::Row`, a tab's menu "Show beside this one") or
    /// under it (`Dir::Col`, "Show below this one"); for the tab on screen itself, the
    /// shortcut for side by side. You stay on the tab you were on.
    pub fn show_beside(&mut self, id: TabId, dir: layout::Dir) -> bool {
        let Some(active) = self.active_id() else { return false };
        if active == id {
            return self.side_by_side() != layout::Toggled::Nothing;
        }
        layout::Layout::can_pair(self, active, id) && self.layout.split(active, id, dir, false)
    }

    /// `beside` to the right of `at`, whichever tab is on screen ("New terminal here" beside
    /// the terminal it was asked in, Files beside a clicked path). False for a tab and itself.
    pub fn pair(&mut self, at: TabId, beside: TabId) -> bool {
        layout::Layout::can_pair(self, at, beside) && self.layout.split(at, beside, layout::Dir::Row, false)
    }

    /// Whether `a` and `b` share a page.
    pub fn together(&self, a: TabId, b: TabId) -> bool {
        self.layout.group_of(a).is_some_and(|g| g.panes().contains(&b))
    }

    /// The shortcut for side by side (see [`layout::Layout::toggle`]). With no other tab on
    /// the machine, a new terminal opens beside the tab you're on, and you stay where you were.
    pub fn side_by_side(&mut self) -> layout::Toggled {
        let active = self.active_id();
        let candidate = active.and_then(|id| layout::Layout::candidate(self, id));
        let done = self.layout.toggle(active, candidate);
        if let (layout::Toggled::NeedsTab, Some(id)) = (done, active) {
            let other = self.new_terminal();
            self.layout.split(id, other, layout::Dir::Row, false);
            self.land_on(id);
        }
        done
    }

    /// A pane's ×, "Stop showing side by side": `id` leaves the page it shared; it stays open.
    /// When it was the tab on screen, the pane nearest it comes up.
    pub fn leave_split(&mut self, id: TabId) {
        let near = self.layout.remove(id);
        if let (true, Some(near)) = (self.active_id() == Some(id), near) {
            self.land_on(near);
        }
    }

    /// "Fill the window": the tab on screen alone on the page, or its group's panes together
    /// again. False when it shares the page with nobody.
    pub fn zoom(&mut self) -> bool {
        self.active_id().is_some_and(|id| self.layout.zoom(id))
    }

    /// A tab (or a pane's header) dropped on pane `target` (see [`layout::Layout::place`]):
    /// you're on the tab you dropped.
    pub fn place(&mut self, target: TabId, dragged: TabId, zone: layout::Zone) -> bool {
        if !layout::Layout::can_pair(self, target, dragged) || !self.layout.place(target, dragged, zone) {
            return false;
        }
        self.land_on(dragged);
        true
    }

    /// Settings' "Arrange open panes": the panes sharing the page with the tab on screen in
    /// that shape, the tab on screen first; a tab alone, with every tab of its machine.
    pub fn arrange(&mut self, how: layout::Arrangement) -> bool {
        let Some(active) = self.active() else { return false };
        let (id, server) = (active.id, active.server.clone());
        let mut tabs: Vec<TabId> = match self.layout.group_of(id) {
            Some(g) => g.panes(),
            None => self.tabs_on(&server).map(|t| t.id).collect(),
        };
        tabs.retain(|t| *t != id);
        tabs.insert(0, id);
        self.layout.arrange(&tabs, how);
        tabs.len() > 1
    }

    /// Settings' "Tabs on screen": side by side, every machine's tabs share its page (the
    /// ones in no group become columns of their own group) and new tabs join the page they
    /// open from; one at a time, every group shows its panes one by one, arrangements kept.
    pub fn set_side_by_side(&mut self, on: bool) {
        if on == self.together {
            return;
        }
        self.together = on;
        self.layout.set_apart(!on);
        if !on {
            return;
        }
        let mut machines: Vec<ServerKey> = self.tabs.iter().map(|t| t.server.clone()).collect();
        machines.sort_unstable();
        machines.dedup();
        for key in machines {
            let loose: Vec<TabId> = self.tabs_on(&key).map(|t| t.id).filter(|id| self.layout.group_of(*id).is_none()).collect();
            let grouped = self.tabs_on(&key).map(|t| t.id).find(|id| self.layout.group_of(*id).is_some());
            match (loose.as_slice(), grouped) {
                ([], _) | ([_], None) => {}
                ([one], Some(at)) => {
                    let last = self.layout.group_of(at).and_then(|g| g.panes().last().copied()).unwrap_or(at);
                    self.layout.split(last, *one, layout::Dir::Row, false);
                }
                (many, _) => self.layout.arrange(many, layout::Arrangement::Columns),
            }
        }
    }

    /// A divider of the group on screen was dragged (see [`layout::Layout::drag`]).
    pub fn drag_divider(&mut self, path: &[usize], i: usize, at: f32, room: f32) {
        if let Some(id) = self.active_id() {
            self.layout.drag(id, path, i, at, room);
        }
    }

    /// A divider of the group on screen, double-clicked: even shares.
    pub fn even_out(&mut self, path: &[usize]) {
        if let Some(id) = self.active_id() {
            self.layout.even_out(id, path);
        }
    }

    pub fn toggle_sidebar(&mut self) {
        self.sidebar = !self.sidebar;
    }

    pub fn tor(&self) -> Tor {
        self.tor
    }

    pub fn set_tor(&mut self, tor: Tor) {
        self.tor = tor;
    }

    /// A machine's vital signs changed, or are gone (`None`: it can't be asked).
    pub fn set_vitals(&mut self, server: &str, vitals: Option<Vitals>) {
        match vitals {
            Some(v) => {
                self.history.entry(server.to_owned()).or_default().push(&v);
                self.vitals.insert(server.to_owned(), v);
            }
            None => {
                self.vitals.remove(server);
                self.history.remove(server);
            }
        }
    }

    /// A machine's vital signs, when they're known: the Stats page and the sidebar's card.
    pub fn vitals(&self, server: &str) -> Option<&Vitals> {
        self.vitals.get(server)
    }

    /// A machine's looks so far, oldest first.
    pub fn history(&self, server: &str) -> Option<&History> {
        self.history.get(server)
    }

    /// The vital signs of the machine on screen, when they're known.
    pub fn current_vitals(&self) -> Option<&Vitals> {
        self.vitals.get(self.current_key()?)
    }
}

/// A new terminal's session key: ten letters and digits, as 0.10 makes them
/// (`Math.random().toString(36).slice(2, 12)`). The tmux session on the server is named after
/// it, so two terminals must never share one.
pub fn new_session_key() -> String {
    use std::hash::{BuildHasher, Hasher};
    // The standard library's own randomness: every `RandomState` is keyed from the system's
    // random numbers (and a counter), so its hash of nothing is a fresh random number.
    let mut x = std::collections::hash_map::RandomState::new().build_hasher().finish();
    (0..10)
        .map(|_| {
            let d = (x % 36) as u8;
            x /= 36;
            char::from(if d < 10 { b'0' + d } else { b'a' + d - 10 })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WEB: &str = "host:web";
    const DB: &str = "host:db";
    const STAGING: &str = "host:staging";

    fn bench() -> Workbench {
        Workbench::new(vec![
            Server::host("web", "web-7731", "deploy@203.0.113.17").env(EnvLabel::Prod).icon("globe"),
            Server::host("staging", "web-staging", "deploy@203.0.113.18").env(EnvLabel::Staging),
            Server::host("db", "db-main", "postgres@203.0.113.31").env(EnvLabel::Prod).icon("database"),
        ])
    }

    /// The row as "label@server" with a `*` on the tab on screen and `|` between machines.
    fn row(w: &Workbench) -> String {
        w.strip()
            .iter()
            .map(|s| format!("{}{}{}@{}", if s.starts_group { "| " } else { "" }, if s.active { "*" } else { "" }, s.tab.label(), s.server_name))
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn another_windows_tabs_never_share_an_id_with_the_main_windows() {
        let mut main = bench();
        main.set_tor(Tor::On { latency_ms: Some(120) });
        let a = main.open(TabKind::Terminal, WEB);
        // Opened from the main window: its servers and Tor, none of its tabs.
        let mut second = main.for_window(1);
        assert!(second.tabs().is_empty() && second.showing_home());
        assert_eq!(second.servers(), main.servers());
        assert_eq!(second.tor(), main.tor());
        let b = second.go_to(WEB);
        let c = second.open(TabKind::Files, DB);
        let d = main.open(TabKind::Terminal, DB);
        let ids = [a, b, c, d];
        for (i, x) in ids.iter().enumerate() {
            assert!(ids[i + 1..].iter().all(|y| y != x), "{ids:?}");
        }
        // The main window numbers as it always did; each id names its window.
        assert_eq!((a, d), (TabId(1), TabId(2)));
        assert_eq!((a.window(), d.window(), b.window(), c.window()), (0, 0, 1, 1));
        assert_eq!(main.for_window(7).open(TabKind::Terminal, WEB).window(), 7);
        assert_eq!(TabId::in_window(3, 9).window(), 3);
    }

    #[test]
    fn a_tab_taken_to_another_window_keeps_its_id_and_isnt_closed() {
        let mut main = bench();
        let a = main.open(TabKind::Terminal, WEB);
        let b = main.open(TabKind::Terminal, WEB);
        main.set_title(b, Some("deploy".into()));
        let tab = main.take(b).unwrap();
        // The row goes on as after closing it, but it isn't among the tabs closed lately.
        assert_eq!(main.active_id(), Some(a));
        assert!(main.closed().is_empty() && main.tab(b).is_none());
        // Its new window has it as it was, on screen.
        let mut second = main.for_window(1);
        assert!(second.adopt(tab.clone()));
        assert_eq!(second.active(), Some(&tab));
        assert!(!second.adopt(tab), "one id twice");
        // Its number gives way to one this row already has: "Terminal" is taken there.
        let c = second.open(TabKind::Terminal, WEB);
        assert_eq!(second.tab(c).unwrap().n, 1);
        let first = main.take(a).unwrap();
        assert_eq!(first.n, 1);
        assert!(second.adopt(first));
        assert_eq!(second.tab(a).unwrap().n, 3);
        assert_eq!(second.active_id(), Some(a));
        // The last tab taken out of a window leaves it on the main menu, as closing it would.
        assert!(main.tabs().is_empty() && main.showing_home());
    }

    #[test]
    fn it_starts_on_the_main_menu_with_this_computer_first() {
        let w = bench();
        assert!(w.showing_home());
        assert_eq!(w.active(), None);
        assert_eq!(w.window_title(), ("SSHeesh", false));
        let names: Vec<&str> = w.servers().iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["This computer", "web-7731", "web-staging", "db-main"]);
        assert!(w.servers()[0].is_local());
        // A list that places this computer itself keeps its place, and a repeated machine is one.
        let w = Workbench::new(vec![Server::host("a", "a", ""), Server::this_computer(), Server::host("a", "again", "")]);
        let names: Vec<&str> = w.servers().iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["a", "This computer"]);
    }

    #[test]
    fn a_machine_is_as_healthy_as_its_most_troubled_terminal() {
        let mut w = bench();
        assert_eq!(w.health(WEB), Health::Idle);
        let a = w.open(TabKind::Terminal, WEB);
        let b = w.open(TabKind::Terminal, WEB);
        w.open(TabKind::Files, WEB);
        w.set_link(a, Link::Connecting);
        assert_eq!(w.health(WEB), Health::Connecting);
        w.set_link(a, Link::Connected { durable: true });
        assert_eq!(w.health(WEB), Health::Live);
        w.set_link(b, Link::Reconnecting);
        assert_eq!(w.health(WEB), Health::Lost);
        w.set_link(b, Link::Failed);
        assert_eq!(w.health(WEB), Health::Failed);
        // Asleep or ended isn't trouble: the tab says so, the sidebar doesn't.
        w.set_link(b, Link::Disconnected);
        assert_eq!(w.health(WEB), Health::Live);
        w.set_link(a, Link::Ended);
        assert_eq!(w.health(WEB), Health::Idle);
        assert!(!Health::Live.marked() && Health::Lost.marked() && Health::Connecting.marked());
        assert_eq!(Health::Failed.words(), Some("Couldn't connect"));
        // Another machine's tabs don't count.
        assert_eq!(w.health(DB), Health::Idle);
    }

    #[test]
    fn going_to_a_machine_opens_a_terminal_once_and_then_comes_back_to_it() {
        let mut w = bench();
        let first = w.go_to(WEB);
        assert_eq!(row(&w), "*Terminal@web-7731");
        assert_eq!(w.window_title(), ("web-7731", true));
        let local = w.go_to("local");
        assert_eq!(row(&w), "Terminal@web-7731 | *Terminal@This computer");
        assert_eq!(w.window_title(), ("This computer", false));
        // Back to the server: the tab that's there, not a new one.
        assert_eq!(w.go_to(WEB), first);
        assert_eq!(row(&w), "*Terminal@web-7731 | Terminal@This computer");
        assert_ne!(first, local);
        assert_eq!(w.current_server().map(|s| s.name.as_str()), Some("web-7731"));
    }

    #[test]
    fn going_to_a_machine_lands_on_the_tab_you_were_last_on_there() {
        let mut w = bench();
        let a = w.go_to(WEB);
        let b = w.new_terminal();
        let c = w.new_terminal();
        assert!(w.focus(b));
        w.go_to(DB);
        assert_eq!(w.go_to(WEB), b);
        // That tab closed while you were away: the machine's first one.
        w.go_to(DB);
        w.close(b);
        assert_eq!(w.go_to(WEB), a);
        assert_ne!(a, c);
    }

    #[test]
    fn a_new_tab_opens_next_to_the_tab_you_were_on_at_that_machine() {
        let mut w = bench();
        let t1 = w.go_to(WEB);
        w.go_to(DB);
        assert_eq!(row(&w), "Terminal@web-7731 | *Terminal@db-main");
        // "+" on db-main: after its tab. A machine's tabs stay together.
        w.new_terminal();
        assert_eq!(row(&w), "Terminal@web-7731 | Terminal@db-main *Terminal 2@db-main");
        // Back on web's first tab, a new one opens right after it, before db's.
        w.focus(t1);
        w.new_terminal();
        w.focus(t1);
        w.new_terminal();
        assert_eq!(row(&w), "Terminal@web-7731 *Terminal 3@web-7731 Terminal 2@web-7731 | Terminal@db-main Terminal 2@db-main");
        // Files for web, opened while on db: next to the tab you were last on at web.
        w.go_to(DB);
        w.open(TabKind::Files, WEB);
        assert_eq!(row(&w), "Terminal@web-7731 Terminal 3@web-7731 *Files@web-7731 Terminal 2@web-7731 | Terminal@db-main Terminal 2@db-main");
    }

    #[test]
    fn a_tab_keeps_its_number_and_a_new_one_takes_the_lowest_free() {
        let mut w = bench();
        let t1 = w.go_to(WEB);
        let t2 = w.new_terminal();
        let t3 = w.new_terminal();
        let label = |w: &Workbench, id| w.tab(id).unwrap().label();
        assert_eq!((label(&w, t1), label(&w, t2), label(&w, t3)), ("Terminal".into(), "Terminal 2".into(), "Terminal 3".into()));
        // Closing 2 renames nobody; the next terminal is 2 again.
        w.close(t2);
        assert_eq!(label(&w, t3), "Terminal 3");
        let again = w.new_terminal();
        assert_eq!(label(&w, again), "Terminal 2");
        // Numbers are per machine and per kind.
        let files = w.open(TabKind::Files, WEB);
        assert_eq!(label(&w, files), "Files");
        let other = w.go_to(DB);
        assert_eq!(label(&w, other), "Terminal");
        // A title of its own wins, and an empty one gives the kind's name back.
        w.set_title(other, Some("Migration 0042".into()));
        assert_eq!(label(&w, other), "Migration 0042");
        w.set_title(other, Some("  ".into()));
        assert_eq!(label(&w, other), "Terminal");
    }

    #[test]
    fn every_terminal_gets_a_session_key_of_its_own() {
        let mut w = bench();
        let a = w.go_to(WEB);
        let b = w.new_terminal();
        let files = w.open(TabKind::Files, WEB);
        let key = |id| w.tab(id).unwrap().session_key.clone();
        let (ka, kb) = (key(a).unwrap(), key(b).unwrap());
        assert_ne!(ka, kb);
        for k in [&ka, &kb] {
            assert_eq!(k.len(), 10);
            assert!(k.bytes().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase()), "{k}");
        }
        assert_eq!(key(files), None);
        let many: std::collections::HashSet<String> = (0..500).map(|_| new_session_key()).collect();
        assert_eq!(many.len(), 500);
    }

    #[test]
    fn closing_the_tab_you_are_on_brings_up_the_next_one_as_a_browser_does() {
        let mut w = bench();
        let a = w.go_to(WEB);
        let b = w.new_terminal();
        let c = w.new_terminal();
        let d = w.go_to(DB);
        assert_eq!(row(&w), "Terminal@web-7731 Terminal 2@web-7731 Terminal 3@web-7731 | *Terminal@db-main");
        // A tab in the middle of its machine's: the one after it.
        w.focus(b);
        assert_eq!(w.close(b).map(|t| t.id), Some(b));
        assert_eq!(w.active_id(), Some(c));
        // The machine's last in the row: the one before it.
        w.close(c);
        assert_eq!(w.active_id(), Some(a));
        // The machine's only tab: its neighbour in the row, another machine's.
        w.close(a);
        assert_eq!(w.active_id(), Some(d));
        assert_eq!(w.window_title(), ("db-main", true));
        // The last tab of all: the main menu.
        w.close(d);
        assert!(w.showing_home());
        assert_eq!(w.active_id(), None);
        assert!(w.tabs().is_empty());
        assert_eq!(w.close(d), None);
        assert_eq!(w.close_active(), None);
    }

    #[test]
    fn closing_a_machines_only_tab_prefers_the_neighbour_after_it() {
        let mut w = bench();
        w.go_to(WEB);
        let mid = w.go_to(STAGING);
        let last = w.go_to(DB);
        w.focus(mid);
        w.close(mid);
        assert_eq!(w.active_id(), Some(last));
    }

    #[test]
    fn closing_another_tab_leaves_you_where_you_are() {
        let mut w = bench();
        let a = w.go_to(WEB);
        let b = w.new_terminal();
        w.close(a);
        assert_eq!(w.active_id(), Some(b));
        assert_eq!(row(&w), "*Terminal 2@web-7731");
    }

    #[test]
    fn closing_from_the_main_menu_keeps_the_menu() {
        let mut w = bench();
        let a = w.go_to(WEB);
        let b = w.new_terminal();
        w.show_home();
        assert!(w.showing_home());
        assert_eq!(w.active(), None);
        // The tab to come back to closes: the menu stays, and the next tab is the one to come back to.
        w.close(b);
        assert!(w.showing_home());
        assert_eq!(w.step(1), Some(a));
        assert!(!w.showing_home());
    }

    #[test]
    fn closed_tabs_and_where_you_were_are_kept_between_runs() {
        let mut w = bench();
        let first = w.go_to(WEB);
        let second = w.new_terminal();
        let files = w.open_with(TabKind::Files, DB, Open { path: Some("/var/log".into()), ..Open::default() });
        w.close(files);
        // Back on web's first terminal, then on the database's.
        w.focus(first);
        w.go_to(DB);
        let saved = w.saved();
        assert_eq!(saved.closed.len(), 1);
        let json = serde_json::to_string(&saved).unwrap();
        let mut again = bench();
        again.restore(&serde_json::from_str(&json).unwrap());
        assert_eq!(again.closed().len(), 1);
        assert_eq!(again.closed()[0].path.as_deref(), Some("/var/log"));
        // A click on web lands where you were there, not on its newest tab.
        let web = again.go_to(WEB);
        assert_eq!(again.tab(web).unwrap().n, w.tab(first).unwrap().n);
        assert_ne!(again.tab(web).unwrap().n, w.tab(second).unwrap().n);
        // A place that isn't that machine's tab is ignored.
        let mut odd = saved.clone();
        odd.last_on.insert(STAGING.into(), 0);
        let mut third = bench();
        third.restore(&odd);
        assert_eq!(third.saved().last_on.get(STAGING), None);
    }

    #[test]
    fn a_closed_tab_comes_back_newest_first_and_twenty_are_kept() {
        let mut w = bench();
        w.go_to(WEB);
        let files = w.open_with(TabKind::Files, WEB, Open { path: Some("/srv/shop".into()), ..Open::default() });
        let named = w.open_with(TabKind::Terminal, DB, Open { title: Some("psql shop".into()), ..Open::default() });
        w.close(files);
        w.close(named);
        assert_eq!(w.closed().len(), 2);
        let back = w.reopen_closed().unwrap();
        assert_eq!((w.tab(back).unwrap().label(), w.tab(back).unwrap().server.as_str()), ("psql shop".into(), DB));
        assert_eq!(w.active_id(), Some(back));
        let back = w.reopen_closed().unwrap();
        assert_eq!((w.tab(back).unwrap().kind, w.tab(back).unwrap().path.as_deref()), (TabKind::Files, Some("/srv/shop")));
        assert_eq!(w.reopen_closed(), None);
        // A machine that left the list: its closed tabs are skipped.
        let gone = w.go_to(STAGING);
        w.close(gone);
        let web = w.go_to(WEB);
        w.close(web);
        w.set_servers(bench().servers().iter().filter(|s| s.key() != WEB).cloned().collect());
        let back = w.reopen_closed().unwrap();
        assert_eq!(w.tab(back).unwrap().server, STAGING);
        // Twenty at most.
        for _ in 0..30 {
            let t = w.new_terminal();
            w.close(t);
        }
        assert_eq!(w.closed().len(), CLOSED_KEPT);
    }

    #[test]
    fn stepping_goes_through_every_machines_tabs_and_around_the_ends() {
        let mut w = bench();
        assert_eq!(w.step(1), None);
        let a = w.go_to(WEB);
        let b = w.go_to(DB);
        let c = w.go_to("local");
        assert_eq!(w.step(1), Some(a));
        assert_eq!(w.step(1), Some(b));
        assert_eq!(w.step(-1), Some(a));
        assert_eq!(w.step(-1), Some(c));
        // From the main menu a step comes back to where you were.
        w.show_home();
        assert_eq!(w.step(1), Some(c));
        assert!(!w.showing_home());
    }

    #[test]
    fn under_each_server_steps_numbers_and_closing_stay_with_the_machine_on_screen() {
        let mut w = bench();
        w.set_tabs_under_servers(true);
        assert!(w.tabs_under_servers());
        let a = w.go_to(WEB);
        let b = w.open(TabKind::Terminal, WEB);
        let d = w.go_to(DB);
        let c = w.open(TabKind::Files, WEB);
        // On web-7731: its three tabs, around the ends, never db-main's.
        w.focus(a);
        assert_eq!(w.step(-1), Some(c));
        assert_eq!(w.step(1), Some(a));
        assert_eq!(w.step(1), Some(b));
        assert_eq!(w.jump(9), Some(c));
        assert_eq!(w.jump(2), Some(b));
        // Its menu's "Close other tabs" and "Close tabs below" are the machine's.
        assert_eq!(layout::others(&w, a), vec![b, c]);
        assert_eq!(layout::to_the_right(&w, b), vec![c]);
        // A machine's last tab goes to the main menu, not to the next machine's.
        w.focus(d);
        w.close(d);
        assert!(w.showing_home());
        // With the sidebar hidden the row is back, and with it every machine's tabs.
        w.toggle_sidebar();
        assert!(!w.tabs_under_servers());
        w.focus(c);
        let e = w.go_to(DB);
        w.focus(c);
        assert_eq!(w.step(1), Some(e));
        w.close(e);
        // Along the top, its neighbour in the row comes up.
        assert_eq!(w.active_id(), Some(c), "{}", row(&w));
    }

    #[test]
    fn jumping_by_number_counts_along_the_row_and_nine_is_the_last() {
        let mut w = bench();
        assert_eq!(w.jump(1), None);
        for _ in 0..11 {
            w.new_terminal();
        }
        let in_row: Vec<TabId> = w.tabs().iter().map(|t| t.id).collect();
        assert_eq!(in_row.len(), 11);
        assert_eq!(w.jump(1), Some(in_row[0]));
        assert_eq!(w.jump(8), Some(in_row[7]));
        assert_eq!(w.jump(9), Some(in_row[10]));
        assert_eq!(w.jump(0), None);
        assert_eq!(w.jump(10), None);
        // Past the end of a short row: nothing, and you stay.
        let mut w = bench();
        let only = w.go_to(WEB);
        assert_eq!(w.jump(3), None);
        assert_eq!(w.active_id(), Some(only));
    }

    #[test]
    fn a_tab_can_be_moved_along_the_row() {
        let mut w = bench();
        let a = w.go_to(WEB);
        let b = w.go_to(DB);
        let c = w.go_to("local");
        assert!(w.move_tab(c, 0));
        assert_eq!(row(&w), "*Terminal@This computer | Terminal@web-7731 | Terminal@db-main");
        assert!(w.move_tab(a, 99));
        assert_eq!(w.tabs().iter().map(|t| t.id).collect::<Vec<_>>(), [c, b, a]);
        assert!(!w.move_tab(TabId(999), 0));
        // You stay on the tab you were on.
        assert_eq!(w.active_id(), Some(c));
    }

    #[test]
    fn one_label_per_machine_and_the_current_machines_is_in_the_title() {
        let mut w = bench();
        w.go_to(WEB);
        w.open(TabKind::Files, WEB);
        let db = w.go_to(DB);
        w.new_terminal();
        w.go_to(STAGING);
        // On staging: web and db each carry their label on their first tab; staging's is in
        // the title.
        let env: Vec<Option<&EnvLabel>> = w.strip().iter().map(|s| s.env).collect();
        assert_eq!(env, [Some(&EnvLabel::Prod), None, Some(&EnvLabel::Prod), None, None]);
        assert_eq!(w.window_title(), ("web-staging", false));
        // On db: its label moves to the title, and staging's "Staging" goes on its tab.
        w.focus(db);
        let env: Vec<Option<&EnvLabel>> = w.strip().iter().map(|s| s.env).collect();
        assert_eq!(env, [Some(&EnvLabel::Prod), None, None, None, Some(&EnvLabel::Staging)]);
        assert_eq!(w.window_title(), ("db-main", true));
        let groups: Vec<bool> = w.strip().iter().map(|s| s.starts_group).collect();
        assert_eq!(groups, [false, false, true, false, true]);
    }

    #[test]
    fn needs_you_shows_until_you_land_on_the_tab() {
        let mut w = bench();
        let web = w.go_to(WEB);
        let db = w.go_to(DB);
        // The tab on screen never says it: you're looking at it.
        w.set_needs_you(db, true);
        assert_eq!(w.tab(db).unwrap().badge(), None);
        w.set_needs_you(web, true);
        assert_eq!(w.tab(web).unwrap().badge(), Some(Badge::NeedsYou));
        assert!(w.server_needs_you(WEB));
        assert!(!w.server_needs_you(DB));
        // It wins over a dropped connection, and landing on the tab clears it.
        w.set_link(web, Link::Reconnecting);
        assert_eq!(w.tab(web).unwrap().badge(), Some(Badge::NeedsYou));
        w.go_to(WEB);
        assert_eq!(w.tab(web).unwrap().badge(), Some(Badge::Reconnecting));
        assert!(!w.server_needs_you(WEB));
        // On the main menu no tab is on screen, so it shows.
        w.show_home();
        w.set_needs_you(web, true);
        assert!(w.server_needs_you(WEB));
    }

    #[test]
    fn a_tab_says_how_its_connection_is() {
        let mut w = bench();
        let t = w.go_to(WEB);
        let badge = |w: &mut Workbench, link| {
            w.set_link(t, link);
            w.tab(t).unwrap().badge().map(Badge::label)
        };
        assert_eq!(badge(&mut w, Link::Connecting), None);
        assert_eq!(badge(&mut w, Link::Connected { durable: true }), None);
        assert_eq!(badge(&mut w, Link::Reconnecting), Some("Reconnecting…"));
        assert_eq!(badge(&mut w, Link::Disconnected), Some("Disconnected"));
        assert_eq!(badge(&mut w, Link::Ended), Some("Ended"));
        assert_eq!(badge(&mut w, Link::Failed), Some("Couldn't connect"));
        // Asleep isn't trouble: a quiet mark, explained under the pointer.
        assert_eq!(badge(&mut w, Link::Asleep), Some("Asleep"));
        assert!(Badge::Asleep.hint().is_some_and(|h| h.contains("Press any key")));
        assert_eq!(Badge::Disconnected.hint(), None);
        // A tab that's gone is ignored.
        w.set_link(TabId(999), Link::Ended);
    }

    #[test]
    fn a_server_terminal_without_tmux_is_not_kept() {
        let mut w = bench();
        let t = w.go_to(WEB);
        w.set_link(t, Link::Connected { durable: false });
        assert!(w.tab(t).unwrap().not_kept());
        // In tmux it's kept; before it connects, nobody knows yet.
        w.set_link(t, Link::Connected { durable: true });
        assert!(!w.tab(t).unwrap().not_kept());
        w.set_link(t, Link::Connecting);
        assert!(!w.tab(t).unwrap().not_kept());
        // This computer's terminal has nothing to lose to a dropped connection.
        let here = w.go_to("local");
        w.set_link(here, Link::Connected { durable: false });
        assert!(!w.tab(here).unwrap().not_kept());
        // Files isn't a session.
        let files = w.open_files(WEB);
        w.set_link(files, Link::Connected { durable: false });
        assert!(!w.tab(files).unwrap().not_kept());
        assert_eq!(NOT_KEPT.0, "Not kept");
    }

    #[test]
    fn a_new_terminal_from_the_main_menu_goes_to_the_machine_you_were_on() {
        let mut w = bench();
        // Nothing open: this computer.
        let first = w.new_terminal();
        assert_eq!(w.tab(first).unwrap().server, "local");
        w.go_to(DB);
        w.show_home();
        let t = w.new_terminal();
        assert_eq!(w.tab(t).unwrap().server, DB);
        assert!(!w.showing_home());
    }

    #[test]
    fn tabs_of_a_machine_that_left_the_list_stay_open() {
        let mut w = bench();
        let t = w.go_to(WEB);
        w.set_servers(vec![Server::host("db", "db-main", "")]);
        assert_eq!(w.active_id(), Some(t));
        assert_eq!(row(&w), "*Terminal@Unknown server");
        assert_eq!(w.window_title(), ("Unknown server", false));
        assert_eq!(w.current_server(), None);
        assert_eq!(w.current_key(), Some(WEB));
    }

    #[test]
    fn the_sidebar_tor_and_vitals_follow_what_they_are_told() {
        let mut w = bench();
        assert!(w.sidebar_shown());
        w.toggle_sidebar();
        assert!(!w.sidebar_shown());
        assert_eq!(w.tor(), Tor::Off);
        w.set_tor(Tor::On { latency_ms: Some(84) });
        assert_eq!(w.tor(), Tor::On { latency_ms: Some(84) });
        // Vitals are the machine on screen's.
        let v = Vitals { memory: 0.6, uptime_secs: 60, ..Vitals::default() };
        w.set_vitals(WEB, Some(v.clone()));
        assert_eq!(w.current_vitals(), None);
        w.go_to(WEB);
        assert_eq!(w.current_vitals(), Some(&v));
        w.go_to(DB);
        assert_eq!(w.current_vitals(), None);
        w.set_vitals(WEB, None);
        w.go_to(WEB);
        assert_eq!(w.current_vitals(), None);
    }

    #[test]
    fn tabs_come_back_after_a_restart_with_their_shells_keys() {
        let mut w = bench();
        let a = w.go_to(WEB);
        w.open_with(TabKind::Files, WEB, Open { path: Some("/srv/shop".into()), ..Open::default() });
        let c = w.open_with(TabKind::Terminal, DB, Open { title: Some("psql shop".into()), ..Open::default() });
        w.new_terminal();
        w.focus(c);
        w.toggle_sidebar();
        let saved = w.saved();
        // As a file: 0.10's words for kinds, nothing empty written.
        let json = serde_json::to_string(&saved).unwrap();
        assert!(json.contains(r#""kind":"terminal""#) && json.contains(r#""kind":"files""#) && json.contains(r#""sidebarHidden":true"#), "{json}");
        assert!(!json.contains("null"), "{json}");
        let saved: SavedTabs = serde_json::from_str(&json).unwrap();

        let mut again = bench();
        again.restore(&saved);
        assert_eq!(row(&again), "Terminal@web-7731 Files@web-7731 | *psql shop@db-main Terminal 2@db-main");
        assert!(!again.sidebar_shown());
        let key = |w: &Workbench, i: usize| w.tabs()[i].session_key.clone();
        assert_eq!(key(&again, 0), w.tab(a).unwrap().session_key);
        assert_eq!(key(&again, 2), w.tab(c).unwrap().session_key);
        assert_eq!((key(&again, 1), again.tabs()[1].path.as_deref()), (None, Some("/srv/shop")));
        // New tabs carry on from there: the next terminal on db is 3, next to the one on screen.
        again.new_terminal();
        assert_eq!(row(&again), "Terminal@web-7731 Files@web-7731 | psql shop@db-main *Terminal 3@db-main Terminal 2@db-main");
        // Restoring into a workbench that already has tabs changes nothing.
        let before = again.clone();
        again.restore(&saved);
        assert_eq!(again, before);
    }

    #[test]
    fn splits_open_a_terminal_beside_you_and_come_back_after_a_restart() {
        use layout::{Dir, Node};
        let mut w = bench();
        assert_eq!(w.split(Dir::Row), None, "the main menu has nothing to split");
        let a = w.go_to(WEB);
        let d = w.go_to(DB);
        w.focus(a);
        // Split right: a new terminal on web, next to a in the row, and you're in it.
        let b = w.split(Dir::Row).unwrap();
        assert_eq!(row(&w), "Terminal@web-7731 *Terminal 2@web-7731 | Terminal@db-main");
        assert_eq!(w.on_screen(), [a, b]);
        // Split down from b, then db's tab shown beside them from its menu.
        let c = w.split(Dir::Col).unwrap();
        assert!(w.show_beside(d, Dir::Row));
        assert_eq!((w.active_id(), w.on_screen()), (Some(c), vec![a, b, c, d]));
        assert!(w.split_on_screen().is_some());
        // Fill the window, and the group comes back as it was after a restart.
        w.drag_divider(&[], 0, 0.4, 1000.0);
        assert!(w.zoom());
        assert_eq!((w.on_screen(), w.split_on_screen()), (vec![c], None));
        let json = serde_json::to_string(&w.saved()).unwrap();
        let mut again = bench();
        again.restore(&serde_json::from_str(&json).unwrap());
        let ids: Vec<TabId> = again.tabs().iter().map(|t| t.id).collect();
        assert_eq!(again.on_screen(), [ids[2]], "the pane filling the window, as you left it");
        assert!(again.zoom());
        assert_eq!(again.on_screen(), [ids[0], ids[1], ids[2], ids[3]]);
        let Node::Split { parts, .. } = &again.layout().group_of(ids[0]).unwrap().root else { panic!() };
        assert!((parts[0].1 - 0.4).abs() < 1e-4);
        // A file from before splits were kept has none.
        let old: SavedTabs = serde_json::from_str(r#"{"tabs":[{"server":"host:web","kind":"terminal","n":1}],"active":0}"#).unwrap();
        assert!(old.splits.is_empty());
    }

    #[test]
    fn side_by_side_for_all_tabs_puts_each_machines_tabs_on_its_page() {
        let mut w = bench();
        let a = w.go_to(WEB);
        let b = w.new_terminal();
        let c = w.go_to(DB);
        w.set_side_by_side(true);
        assert_eq!(w.on_screen(), [c], "db has one tab");
        // A new tab joins the page it opens from.
        let d = w.new_terminal();
        assert_eq!(w.on_screen(), [c, d]);
        w.focus(a);
        assert_eq!(w.on_screen(), [a, b]);
        // One at a time again: each alone, the arrangement kept for next time.
        w.set_side_by_side(false);
        assert_eq!(w.on_screen(), [a]);
        let e = w.new_terminal();
        assert_eq!(w.on_screen(), [e]);
        w.set_side_by_side(true);
        w.focus(a);
        assert_eq!(w.on_screen(), [a, b, e]);
        // Arranged: the tab on screen first.
        w.focus(b);
        assert!(w.arrange(layout::Arrangement::Main));
        assert_eq!(w.on_screen(), [b, a, e]);
        // A tab dropped on a pane: beside it, and you're on it.
        assert!(w.place(c, a, layout::Zone::Bottom));
        assert_eq!((w.active_id(), w.on_screen()), (Some(a), vec![c, a, d]));
    }

    #[test]
    fn closing_a_pane_brings_up_the_one_nearest_it_on_the_page() {
        use layout::Dir;
        let mut w = bench();
        let a = w.go_to(WEB);
        let x = w.new_terminal();
        w.focus(a);
        let b = w.split(Dir::Row).unwrap();
        let c = w.split(Dir::Col).unwrap();
        assert_eq!(row(&w), "Terminal@web-7731 Terminal 3@web-7731 *Terminal 4@web-7731 Terminal 2@web-7731");
        // c goes: b, above it, comes up (not x, the next tab of web in the row).
        w.close(c);
        assert_eq!((w.active_id(), w.on_screen()), (Some(b), vec![a, b]));
        // The last two: a alone, as a tab.
        w.close(b);
        assert_eq!((w.active_id(), w.on_screen()), (Some(a), vec![a]));
        assert!(w.layout().groups().is_empty());
        // A pane's ×: it leaves the page and stays open; the pane nearest it comes up.
        let e = w.split(Dir::Row).unwrap();
        w.leave_split(e);
        assert_eq!((w.active_id(), w.on_screen()), (Some(a), vec![a]));
        assert!(w.tab(e).is_some() && w.tab(x).is_some());
    }

    #[test]
    fn a_saved_file_that_is_odd_still_restores_what_it_can() {
        // Saved on the main menu; a kind from a later version; a terminal without a key; a
        // server that left the list.
        let json = r#"{"tabs":[
            {"server":"host:web","kind":"terminal","n":0},
            {"server":"host:web","kind":"notes","n":1},
            {"server":"host:gone","kind":"terminal","n":1,"sessionKey":"abcdefghij","title":" "}
        ],"active":null,"later":"field"}"#;
        let saved: SavedTabs = serde_json::from_str(json).unwrap();
        let mut w = bench();
        w.restore(&saved);
        assert!(w.showing_home());
        assert_eq!(w.tabs().len(), 2);
        assert_eq!(w.tabs()[0].n, 1);
        assert_eq!(w.tabs()[0].session_key.as_ref().map(String::len), Some(10));
        assert_eq!((w.tabs()[1].session_key.as_deref(), w.tabs()[1].label()), (Some("abcdefghij"), "Terminal".to_owned()));
        // A step comes back to the first tab.
        assert_eq!(w.step(1), Some(w.tabs()[0].id));
        // Nothing saved at all: the main menu, as a first start.
        let mut w = bench();
        w.restore(&SavedTabs::default());
        assert!(w.showing_home() && w.tabs().is_empty() && w.sidebar_shown());
        // On the main menu the saved place is `None`.
        w.go_to(WEB);
        w.show_home();
        assert_eq!(w.saved().active, None);
    }

    #[test]
    fn a_terminal_into_a_container_is_kept_and_comes_back_into_it() {
        use crate::model::{ContainerRun, Engine};
        let mut w = bench();
        let logs = ContainerRef { engine: Engine::Docker, id: "a1b2c3d4e5f6".into(), name: "app-api-1".into(), run: ContainerRun::Logs, extra: Default::default() };
        let id = w.open_with(TabKind::Terminal, WEB, Open { title: Some("app-api-1 logs".into()), container: Some(logs.clone()), ..Open::default() });
        w.open(TabKind::Containers, WEB);
        // Saved and read back, as the next run does: the same container, the same tab kinds.
        let json = serde_json::to_string(&w.saved()).unwrap();
        assert!(json.contains(r#""kind":"containers""#) && json.contains(r#""run":"logs""#), "{json}");
        let mut again = bench();
        again.restore(&serde_json::from_str(&json).unwrap());
        assert_eq!(again.tabs()[0].container.as_ref(), Some(&logs));
        assert_eq!((again.tabs()[0].label(), again.tabs()[1].kind), ("app-api-1 logs".to_owned(), TabKind::Containers));
        // Closed and brought back: into the container still.
        w.close(id);
        let back = w.reopen_closed().unwrap();
        assert_eq!(w.tab(back).unwrap().container.as_ref(), Some(&logs));
    }

    #[test]
    fn a_machines_looks_make_its_history() {
        let mut w = bench();
        assert!(w.history(WEB).is_none() && w.vitals(WEB).is_none());
        for cpu in [0.1, 0.2, 0.3] {
            w.set_vitals(WEB, Some(Vitals { cpu: Some(cpu), ..Vitals::default() }));
        }
        assert_eq!(w.history(WEB).unwrap().series(|s| s.cpu), [0.1, 0.2, 0.3]);
        assert_eq!(w.vitals(WEB).unwrap().cpu, Some(0.3));
        // A machine that can't be asked anymore forgets its history.
        w.set_vitals(WEB, None);
        assert!(w.history(WEB).is_none());
    }

    #[test]
    fn kinds_map_to_0_10s() {
        for kind in [TabKind::Terminal, TabKind::Files, TabKind::Stats, TabKind::Containers] {
            assert_eq!(TabKind::from_pane_kind(&kind.pane_kind()), Some(kind));
        }
        assert_eq!(TabKind::from_pane_kind(&PaneKind::Empty), None);
        assert_eq!(TabKind::from_pane_kind(&PaneKind::Other("notes".into())), None);
    }

    #[test]
    fn a_machine_has_one_files_tab_and_it_keeps_its_folder() {
        let mut w = bench();
        let shell = w.open(TabKind::Terminal, WEB);
        let files = w.open_files(WEB);
        assert_eq!(row(&w), "Terminal@web-7731 *Files@web-7731");
        // Asked for again from the terminal: the same tab comes back, no second one.
        w.focus(shell);
        assert_eq!(w.open_files(WEB), files);
        assert_eq!(row(&w), "Terminal@web-7731 *Files@web-7731");
        // Another machine has its own.
        assert_ne!(w.open_files(DB), files);
        w.set_path(files, Some("/home/deploy/shop".into()));
        assert_eq!(w.saved().tabs[1].path.as_deref(), Some("/home/deploy/shop"));
        w.set_path(TabId(999), Some("/nowhere".into()));
    }
}

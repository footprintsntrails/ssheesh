//! A newer build: one quiet line across the top of the page, as the privacy notice is drawn
//! ("SSHeesh 1.0.1 is ready", "A new test build is ready" — Restart to update, Later). The
//! program finds, checks and stages the build (`desktop/app/src/update.rs`) and hands the
//! window a [`Notice`](sshee_app::canary::Notice) through `Remote` ([`show`]); the words and
//! buttons are `sshee_app::canary`'s. Settings → Updates → "Never check" hides offers, and
//! "Check for test builds" off hides offers of test builds.

use rune::{row, text, El};
use sshee_app::canary::{Button, ByHand, Notice};

use crate::icons::{icon, Icon};
use crate::kit::push::{push_button, Push};
use crate::shell::Shell;
use crate::theme::{self, Theme};

#[derive(Debug, Default)]
pub struct State {
    pub notice: Option<Notice>,
    /// The version "Later" put off: its line stays away until a newer one.
    later: Option<String>,
    /// Settings → Updates → "Check now", and what it found.
    pub check: Check,
    /// "Update now" was pressed for this version: it's being downloaded, and the app
    /// restarts into it once it's ready.
    installing: Option<String>,
    /// It's ready: the next frame restarts into it (the window closes from there).
    restart_due: bool,
}

/// "Check now" in Settings → Updates.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum Check {
    #[default]
    Idle,
    /// Asked; the program is looking.
    Looking,
    /// Nothing newer than this copy.
    Newest,
    /// Something newer: its line is at the top of the page.
    Found,
    /// The look didn't work: why.
    Failed(String),
}

/// What a look asked for from Settings found (the program's answer): a newer version's own
/// notice comes as [`show`] does, at the top of the page.
pub fn checked(s: &mut Shell, found: Result<Option<Notice>, String>) {
    // "Update now": ready means restart; anything else is said on the line as usual.
    if s.screens.canary.installing.take().is_some() {
        match &found {
            Ok(Some(Notice::Ready { .. } | Notice::Replaces { .. })) => s.screens.canary.restart_due = true,
            Err(why) => {
                let version = s.screens.canary.notice.as_ref().map(|n| n.version().to_owned()).unwrap_or_default();
                s.screens.canary.notice = Some(Notice::ByHand { version, why: ByHand::Failed(format!("the download didn't work ({why})")) });
                return;
            }
            _ => {}
        }
    }
    s.screens.canary.check = match found {
        Ok(Some(notice)) => {
            // Asked for: shown even after "Later".
            s.screens.canary.later = None;
            s.screens.canary.notice = Some(notice);
            Check::Found
        }
        Ok(None) => Check::Newest,
        Err(why) => Check::Failed(why),
    };
}

/// "Check now": the program looks at once.
pub fn check_now(s: &mut Shell, tx: &mut rune::Tx) {
    if s.screens.canary.check == Check::Looking {
        return;
    }
    s.screens.canary.check = Check::Looking;
    s.backend_mut().check_for_updates();
    tx.instant();
}

/// A notice from the program.
pub fn show(s: &mut Shell, notice: Notice) {
    s.screens.canary.notice = Some(notice);
}

fn press(s: &mut Shell, button: Button, tx: &mut rune::Tx) {
    let Some(notice) = s.screens.canary.notice.clone() else { return };
    match button {
        Button::Restart => match s.backend_mut().restart_to_update() {
            // The window closes as its close button would (tabs and settings are kept); the
            // program's helper starts the new build once it has.
            Ok(()) => tx.close_window(),
            Err(why) => s.screens.canary.notice = Some(Notice::ByHand { version: notice.version().to_owned(), why: ByHand::Failed(why) }),
        },
        Button::Update => {
            s.screens.canary.installing = Some(notice.version().to_owned());
            s.backend_mut().install_update();
        }
        Button::Download => {
            let _ = tx.open_url(&notice.page());
            s.screens.canary.later = Some(notice.version().to_owned());
        }
        Button::Later => s.screens.canary.later = Some(notice.version().to_owned()),
        Button::Ok => s.screens.canary.notice = None,
    }
    tx.instant();
}

/// The line, while there's something to say.
pub fn bar(s: &Shell, t: &'static Theme) -> Option<El> {
    let notice = s.screens.canary.notice.as_ref()?;
    let offer = !matches!(notice, Notice::RolledBack { .. });
    let off = s.settings.update_mode() == sshee_app::model::UpdateMode::Manual || (notice.is_test() && !s.settings.canary_updates());
    if offer && (off || s.screens.canary.later.as_deref() == Some(notice.version())) {
        return None;
    }
    let mut line = row()
        .key("canary-notice")
        .w_full()
        .min_h(36.0)
        .px(14.0)
        .py(7.0)
        .gap(10.0)
        .items_center()
        .fill(t.group)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.hair2)
        .role("status")
        .child(icon(Icon::Info, 12.0, t.l2on))
        .child(text(match &s.screens.canary.installing {
            Some(version) => format!("Downloading SSHeesh {version}… It restarts when it's ready."),
            None => notice.text(),
        }).key("canary-notice-text").font(theme::NOTE).color(t.l1).wrap().grow(1.0).shrink());
    let buttons: &[Button] = if s.screens.canary.installing.is_some() { &[] } else { notice.buttons() };
    for (i, &button) in buttons.iter().enumerate() {
        let kind = if i == 0 && matches!(button, Button::Restart | Button::Update) { Push::Primary } else { Push::Quiet };
        line = line.child(push_button(t, button.label(), kind, true).key(button.key()).on_press_tx(move |s: &mut Shell, tx| press(s, button, tx)));
    }
    Some(line)
}

/// Each frame: an update that "Update now" asked for is ready, so the app restarts into it.
pub fn tick(s: &mut Shell, tx: &mut rune::Tx) -> bool {
    if !std::mem::take(&mut s.screens.canary.restart_due) {
        return false;
    }
    press(s, Button::Restart, tx);
    true
}

/// `content` under the line, when there is one.
pub fn with_bar(s: &Shell, t: &'static Theme, content: El) -> El {
    match bar(s, t) {
        Some(line) => rune::col().key("page-with-canary").w_full().h_full().child(line).child(rune::el().w_full().grow(1.0).min_h(0.0).child(content)),
        None => content,
    }
}

//! Uploads and downloads in progress, and the toasts under them: cards in the window's bottom
//! right corner, over whatever tab is on screen (0.10's Transfers.tsx and its toasts). A card
//! says how far the transfer got and how fast it goes, and has a button to stop it; a toast
//! ("Downloaded site.zip") leaves by itself (`shell::notes`). The words are sshee-app's
//! (`sshee_app::transfers::Transfer::card`, `sshee_app::files::Notice`). Names and paths in
//! them go through `Shell::text_shown`, for streamer mode.

use rune::{col, el, row, text, El, Tx};
use sshee_app::transfers::{files_label, Kind};
use sshee_app::workbench::TabKind;

use crate::icons::{icon, Icon};
use crate::kit::popover::popover;
use crate::kit::push::{push_button, Push};
use crate::shell::Shell;
use crate::theme::{self, Theme};

const WIDTH: f32 = 300.0;

/// A small cross: stop a transfer, dismiss a note.
fn cross(t: &Theme, name: String) -> El {
    el().size(20.0, 20.0).mr(-4.0).radius(5.0).items_center().justify_center().hover(t.hov2).press(t.down).role("button").label(name.clone()).help(name).child(icon(Icon::Close, 14.0, t.l2on))
}

/// The cards, or nothing when nothing runs and nothing is to be said.
pub fn view(s: &Shell, t: &'static Theme) -> Option<El> {
    let (toasts, transfers) = (crate::shell::notes::toast_cards(s, t), s.screens.transfers.items());
    let selection = selection_card(s, t);
    if toasts.is_empty() && transfers.is_empty() && selection.is_none() {
        return None;
    }
    let mut stack = col().key("transfers").pin(None, None, Some(14.0), Some(theme::STATUS_HEIGHT + 12.0)).w(WIDTH).gap(8.0);
    // Farthest from the corner: it stays while the rows are selected.
    stack = stack.children(selection);
    for tr in transfers {
        let card = tr.card();
        let id = tr.id;
        let glyph = if tr.kind == Kind::Download { Icon::Download } else { Icon::Upload };
        let mut stop = cross(t, card.stop_label.clone()).key(format!("transfer-stop-{}", id.0));
        stop = if card.can_stop {
            stop.on_press_tx(move |s: &mut Shell, tx| {
                super::files::stop_transfer(s, id);
                tx.instant();
            })
        } else {
            stop.opacity(0.4)
        };
        // How far it got: a quiet track, filled from the left in the accent, as a terminal's
        // progress is (`kit::tab::progress_color`). A size not known yet shows a third.
        let filled = card.fraction.map_or(1.0 / 3.0, |f| f.clamp(0.0, 1.0) as f32);
        let mut foot = row().w_full().gap(8.0).child(text(&card.line).font(theme::STATUS_VALUE).color(t.l2).single_line().truncate().grow(1.0).min_w(0.0));
        if let Some(rate) = &card.rate {
            foot = foot.child(text(rate).font(theme::STATUS_VALUE).color(t.l2).single_line());
        }
        let mut body = popover(t, WIDTH)
            .key(format!("transfer-{}", id.0))
            .role("status")
            .px(12.0)
            .py(10.0)
            .gap(7.0)
            .child(
                row().w_full().gap(8.0).items_center().child(icon(if card.waiting { Icon::Warning } else { glyph }, 14.0, if card.waiting { t.orange } else { t.l2on })).child(
                    text(s.text_shown(&card.label).into_owned()).font(theme::TAB_NAME).color(t.l1).single_line().truncate().grow(1.0).min_w(0.0),
                ).child(stop),
            )
            .child(el().w_full().h(4.0).radius(2.0).fill(t.hov2).child(el().w_frac(filled).h(4.0).radius(2.0).fill(if card.waiting { t.l2 } else { t.blue })))
            .child(foot);
        if let Some(cleaned) = &card.cleaned {
            body = body.child(text(s.text_shown(cleaned).into_owned()).font(theme::SMALL).color(t.l2).single_line().truncate());
        }
        stack = stack.child(body);
    }
    // The toasts nearest the corner, newest last.
    Some(stack.children(toasts))
}

/// A server's Files tab on screen with rows selected: what they are, and a button that downloads
/// them into this computer's Downloads folder (the menu's Download, one click away).
fn selection_card(s: &Shell, t: &'static Theme) -> Option<El> {
    // Not over a pasted file's preview: that file came from this computer.
    let tab = s.bench.active().filter(|tab| tab.kind == TabKind::Files && !tab.preview)?.id;
    let state = s.screens.files.get(&tab).filter(|st| st.browser.server() != "local")?;
    let names = state.browser.selected().to_vec();
    if names.is_empty() {
        return None;
    }
    let label = files_label(&names);
    let button = push_button(t, "Download to Downloads", Push::Primary, true).key("selection-download").on_press_tx(move |s: &mut Shell, tx: &mut Tx| {
        super::files::download(s, tab, &names);
        tx.instant();
    });
    Some(
        popover(t, WIDTH)
            .key("selection-card")
            .px(12.0)
            .py(10.0)
            .gap(8.0)
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .items_center()
                    .child(icon(Icon::Download, 14.0, t.l2on))
                    .child(text(s.text_shown(&label).into_owned()).font(theme::TAB_NAME).color(t.l1).single_line().truncate().grow(1.0).min_w(0.0)),
            )
            .child(button),
    )
}

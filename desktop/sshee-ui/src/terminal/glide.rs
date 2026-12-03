//! Scrolling by the wheel glides: the rows on screen move to their new places over a moment
//! instead of jumping by whole lines.
//!
//! The new rows come as any output does (tmux's history lives on the server), so what moved is
//! read off the frame: rows that are the same, some lines further up or down. Only soon after
//! the wheel turned, so a program's own output never glides.

use std::collections::{HashSet, VecDeque};
use std::rc::Rc;

use rune::GridRow;

/// How fast what is left of the way is covered (seconds to about a third of it).
const TAU: f32 = 0.05;
/// Frames this soon after the wheel may have scrolled by it (seconds): a slow server's too.
pub const AFTER_WHEEL: f64 = 0.6;
/// Less than this of a row is nothing to see.
const REST: f32 = 0.03;

#[derive(Default)]
pub struct Glide {
    /// How far the rows are drawn from their places, in rows (negative: above them).
    pub off: f32,
    /// Rows that went past the view's edges, still in sight until it has moved.
    pub above: VecDeque<Rc<GridRow>>,
    pub below: VecDeque<Rc<GridRow>>,
    stepped: Option<f64>,
    /// The pane's clock, and until when a frame may be the wheel's doing.
    now: f64,
    until: f64,
}

impl Glide {
    /// The wheel turned now.
    pub fn wheel(&mut self, clock: f64) {
        self.now = clock;
        self.until = clock + AFTER_WHEEL;
    }

    /// A frame is about to be taken in, at `clock`.
    pub fn at(&mut self, clock: f64) {
        self.now = clock;
    }

    /// The wheel turned a moment ago: what moves now was scrolled.
    pub fn awaits(&self) -> bool {
        self.now < self.until
    }

    pub fn moving(&self) -> bool {
        self.off != 0.0
    }

    pub fn stop(&mut self) {
        self.off = 0.0;
        self.stepped = None;
        self.above.clear();
        self.below.clear();
    }

    /// The rows moved `by` lines down the screen (up when negative); `old` is what it showed.
    pub fn moved(&mut self, by: i32, old: &[Rc<GridRow>]) {
        let (n, k) = (old.len(), by.unsigned_abs() as usize);
        if k == 0 || k > n {
            return self.stop();
        }
        self.off -= by as f32;
        if by > 0 {
            for row in old[n - k..].iter().rev() {
                self.below.push_front(row.clone());
            }
            for _ in 0..k {
                self.above.pop_back();
            }
        } else {
            self.above.extend(old[..k].iter().cloned());
            for _ in 0..k {
                self.below.pop_front();
            }
        }
        // A screenful is as much as can be in sight.
        while self.below.len() > n {
            self.below.pop_back();
        }
        while self.above.len() > n {
            self.above.pop_front();
        }
        // Never further than there are rows to show.
        self.off = self.off.clamp(-(self.below.len() as f32), self.above.len() as f32);
    }

    /// The next step of the way, at `clock`. True while there is one.
    pub fn step(&mut self, clock: f64) -> bool {
        if !self.moving() {
            return false;
        }
        let dt = self.stepped.replace(clock).map_or(0.0, |last| (clock - last).max(0.0) as f32);
        self.off *= (-dt / TAU).exp();
        if self.off.abs() < REST {
            self.stop();
        }
        true
    }
}

/// How many lines down (up when negative) the rows of `old` are in `new`, by their hashes:
/// nearly all that can still be seen, and enough of them to tell apart.
pub fn shift(old: &[u64], new: &[u64]) -> Option<i32> {
    let n = old.len();
    if n != new.len() || n < 4 {
        return None;
    }
    let same = |k: i32| {
        let (from, to) = ((-k).max(0) as usize, k.max(0) as usize);
        let len = n - k.unsigned_abs() as usize;
        let hits: Vec<u64> = (0..len).filter(|i| old[from + i] == new[to + i]).map(|i| old[from + i]).collect();
        let kinds = hits.iter().collect::<HashSet<_>>().len();
        (hits.len() * 5 >= len * 4 && kinds >= 3).then_some(hits.len())
    };
    if same(0).is_some() {
        return None;
    }
    let most = (n - n / 4) as i32;
    (1..=most).flat_map(|k| [k, -k]).filter_map(|k| same(k).map(|hits| (hits, k))).max_by_key(|(hits, k)| (*hits, -k.abs())).map(|(_, k)| k)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(from: u64) -> Vec<u64> {
        (from..from + 20).collect()
    }

    #[test]
    fn what_scrolled_is_read_off_the_rows() {
        assert_eq!(shift(&rows(100), &rows(95)), Some(5), "into the history: the rows move down");
        assert_eq!(shift(&rows(100), &rows(103)), Some(-3));
        assert_eq!(shift(&rows(100), &rows(100)), None);
        assert_eq!(shift(&rows(100), &rows(500)), None, "another screen");
        // tmux writes its place over the first row.
        let mut marked = rows(95);
        marked[0] = 7;
        assert_eq!(shift(&rows(100), &marked), Some(5));
        // A screen of empty rows has nothing to tell apart.
        assert_eq!(shift(&[1; 20], &[vec![1; 10], vec![2; 10]].concat()), None);
    }

    #[test]
    fn it_glides_to_rest_and_keeps_the_rows_that_left_until_then() {
        let row = || Rc::new(GridRow::new("", Vec::new(), rune::tok::TextStyle::new(13.0, 400.0)));
        let old: Vec<_> = (0..20).map(|_| row()).collect();
        let mut g = Glide::default();
        g.moved(5, &old);
        assert_eq!((g.off, g.below.len()), (-5.0, 5));
        assert!(Rc::ptr_eq(&g.below[0], &old[15]), "the row under the last is the one that left it");
        g.step(1.0);
        g.step(1.02);
        assert!(g.off > -5.0 && g.off < -2.0);
        // Another notch on the way adds to what's left.
        let left = g.off;
        g.moved(5, &old);
        assert_eq!((g.off, g.below.len()), (left - 5.0, 10));
        // And back the other way.
        g.moved(-5, &old);
        assert!((g.off - left).abs() < 1e-4);
        for i in 0..200 {
            g.step(1.02 + f64::from(i) * 0.008);
        }
        assert!(!g.moving() && g.below.is_empty() && g.above.is_empty());
    }
}

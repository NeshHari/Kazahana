//! The cursor, and lines and parts of them that are moved up, down and aside, or wiped.

use super::*;

impl Screen {
    pub(super) fn control(&mut self, c: u8) {
        match c {
            8 => {
                let g = self.g();
                g.pending = false;
                g.x = g.x.saturating_sub(1);
            }
            9 => self.tab(1),
            10..=12 => {
                self.line_down();
                if self.returns {
                    self.back();
                }
            }
            13 => self.back(),
            14 | 15 => self.set = (c == 14) as usize,
            _ => {}
        }
    }
    pub(super) fn back(&mut self) {
        let (left, origin) = (self.left, self.dec(6, false));
        let g = self.g();
        g.pending = false;
        g.x = if origin || g.x >= left { left } else { 0 };
    }
    pub(super) fn line_down(&mut self) {
        self.index();
        if self.shell != Shell::Output {
            let g = self.g();
            g.rows[g.y].mark = Mark::More;
        }
    }
    pub(super) fn index(&mut self) {
        let (bottom, last, inside) = (self.bottom, self.rows - 1, (self.left..=self.right).contains(&self.grid().x));
        let g = self.g();
        g.pending = false;
        if g.y == bottom {
            if inside {
                self.up(self.top, 1, true);
            }
        } else if g.y < last {
            g.y += 1;
        }
    }
    pub(super) fn index_back(&mut self) {
        let inside = (self.left..=self.right).contains(&self.grid().x);
        let top = self.top;
        let g = self.g();
        g.pending = false;
        if g.y == top {
            if inside {
                self.down(top, 1);
            }
        } else {
            g.y = g.y.saturating_sub(1);
        }
    }
    pub(super) fn tab(&mut self, n: usize) {
        for _ in 0..n.min(self.cols) {
            let edge = self.edge();
            let from = self.grid().x + 1;
            let to = (from..=edge).find(|x| self.tabs[*x]).unwrap_or(edge);
            let g = self.g();
            // At the edge nothing moves, and what waits there goes on waiting.
            if to > g.x {
                (g.x, g.pending) = (to, false);
            }
        }
    }
    pub(super) fn tab_back(&mut self, n: usize) {
        let first = if self.dec(6, false) { self.left } else { 0 };
        for _ in 0..n.min(self.cols) {
            let x = self.grid().x;
            let to = (first..x).rev().find(|x| self.tabs[*x]).unwrap_or(first.min(x));
            let g = self.g();
            (g.x, g.pending) = (to, false);
        }
    }
    /// To a row and a column, both from 1.
    pub(super) fn go(&mut self, y: usize, x: usize) {
        let (top, left, bottom, right) = if self.dec(6, false) {
            (self.top, self.left, self.bottom, self.right)
        } else {
            (0, 0, self.rows - 1, self.cols - 1)
        };
        let g = self.g();
        g.y = (y.max(1) - 1 + top).min(bottom);
        g.x = (x.max(1) - 1 + left).min(right);
        g.pending = false;
    }
    pub(super) fn step(&mut self, down: isize, right: isize) {
        let (top, bottom, l, r, last, end) =
            (self.top, self.bottom, self.left, self.right, self.rows - 1, self.cols - 1);
        let g = self.g();
        g.pending = false;
        if down < 0 {
            g.y = g.y.saturating_sub(down.unsigned_abs()).max(if g.y >= top { top } else { 0 });
        } else if down > 0 {
            g.y = (g.y + down as usize).min(if g.y <= bottom { bottom } else { last });
        }
        if right < 0 {
            g.x = g.x.saturating_sub(right.unsigned_abs()).max(if g.x >= l { l } else { 0 });
        } else if right > 0 {
            g.x = (g.x + right as usize).min(if g.x <= r { r } else { end });
        }
    }

    fn whole(&self) -> bool {
        self.left == 0 && self.right == self.cols - 1
    }
    /// The rows from `top` to the end of the region go up. `keep`: what leaves at the top
    /// of the screen is remembered.
    pub(super) fn up(&mut self, top: usize, n: usize, keep: bool) {
        let (bottom, l, r) = (self.bottom, self.left, self.right);
        let n = n.min(bottom + 1 - top);
        // Lines laid out again leave no ground behind that was not there.
        let bare = if self.own { Cell::default() } else { self.bare() };
        if !self.whole() {
            let g = self.g();
            for y in top..=bottom {
                let from = if y + n <= bottom { Some(cut_out(&mut g.rows[y + n].cells, l, r, bare)) } else { None };
                lay_in(&mut g.rows[y].cells, l, r, from.as_deref(), bare);
            }
            return;
        }
        let keep = keep && top == 0 && !self.on_alt;
        for _ in 0..n {
            if keep {
                self.remember(0);
            }
            let g = self.g();
            let Some(mut row) = g.rows.remove(top) else { return };
            row.clear(bare);
            g.rows.insert(bottom, row);
        }
    }
    pub(super) fn down(&mut self, top: usize, n: usize) {
        let (bottom, l, r) = (self.bottom, self.left, self.right);
        let n = n.min(bottom + 1 - top);
        let bare = self.bare();
        let whole = self.whole();
        let g = self.g();
        if !whole {
            for y in (top..=bottom).rev() {
                let from = if y >= top + n { Some(cut_out(&mut g.rows[y - n].cells, l, r, bare)) } else { None };
                lay_in(&mut g.rows[y].cells, l, r, from.as_deref(), bare);
            }
            return;
        }
        for _ in 0..n {
            let Some(mut row) = g.rows.remove(bottom) else { return };
            row.clear(bare);
            g.rows.insert(top, row);
        }
    }
    /// A row of the main screen goes to the lines before it.
    pub(super) fn remember(&mut self, y: usize) {
        let Screen { main, book, past, .. } = self;
        let row = &main.rows[y];
        past.push(about(book, row), |out| super::super::again::line(book, row, out));
    }
    pub(super) fn push_right(&mut self, n: usize) {
        let (l, r, bare) = (self.left, self.right, self.bare());
        let g = self.g();
        g.pending = false;
        if !(l..=r).contains(&g.x) {
            return;
        }
        let x = g.x;
        let n = n.min(r + 1 - x);
        let row = &mut g.rows[g.y].cells;
        part(row, x, bare);
        part(row, r + 1, bare);
        part(row, r + 1 - n, bare);
        row.copy_within(x..r + 1 - n, x + n);
        row[x..x + n].fill(bare);
    }
    pub(super) fn pull_left(&mut self, n: usize) {
        let (l, r, bare) = (self.left, self.right, self.bare());
        let g = self.g();
        g.pending = false;
        if !(l..=r).contains(&g.x) {
            return;
        }
        let x = g.x;
        let n = n.min(r + 1 - x);
        g.rows[g.y].on = false;
        let row = &mut g.rows[g.y].cells;
        part(row, x, bare);
        part(row, x + n, bare);
        part(row, r + 1, bare);
        row.copy_within(x + n..r + 1, x);
        row[r + 1 - n..=r].fill(bare);
    }
    pub(super) fn wipe(&mut self, y: usize, from: usize, to: usize) {
        let bare = self.bare();
        let last = self.cols;
        let row = &mut self.g().rows[y];
        part(&mut row.cells, from, bare);
        part(&mut row.cells, to, bare);
        row.cells[from..to].fill(bare);
        if to == last {
            row.on = false;
        }
    }
    pub(super) fn wipe_rows(&mut self, from: usize, to: usize) {
        let bare = self.bare();
        self.g().rows.range_mut(from..to).for_each(|r| r.clear(bare));
    }
    pub(super) fn erase(&mut self, what: usize) {
        let (rows, cols) = (self.rows, self.cols);
        let (x, y) = (self.grid().x, self.grid().y);
        match what {
            0 => {
                self.g().pending = false;
                self.wipe(y, x, cols);
                self.wipe_rows(y + 1, rows);
            }
            1 => {
                self.g().pending = false;
                self.wipe(y, 0, x + 1);
                self.wipe_rows(0, y);
            }
            2 | 22 => {
                self.g().pending = false;
                // Cleared at a prompt, the lines are not lost but go up.
                if !self.on_alt && (what == 22 || self.shell != Shell::Output) {
                    let used =
                        self.main.rows.iter().rposition(|r| r.cells.iter().any(|c| c.what != 0)).map_or(0, |i| i + 1);
                    (0..used).for_each(|y| self.remember(y));
                }
                self.wipe_rows(0, rows);
            }
            3 => {
                self.past.clear();
            }
            _ => {}
        }
    }
}

fn cut_out(row: &mut [Cell], l: usize, r: usize, bare: Cell) -> Vec<Cell> {
    part(row, l, bare);
    part(row, r + 1, bare);
    row[l..=r].to_vec()
}
fn lay_in(row: &mut [Cell], l: usize, r: usize, from: Option<&[Cell]>, bare: Cell) {
    part(row, l, bare);
    part(row, r + 1, bare);
    match from {
        Some(cells) => row[l..=r].copy_from_slice(cells),
        None => row[l..=r].fill(bare),
    }
}

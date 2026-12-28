//! Another size of the window: the lines are laid out again, as Ghostty does it.

use super::*;

impl Screen {
    pub fn resize(&mut self, cols: usize, rows: usize) {
        let (cols, rows) = (cols.clamp(1, 4096), rows.clamp(1, 4096));
        if (cols, rows) == (self.cols, self.rows) {
            return;
        }
        // As Ghostty: rows that are too many go before the lines are broken anew, and new ones come after.
        let few = rows.max(self.rows);
        if cols > self.cols {
            self.to_cols(cols, few);
        }
        self.to_rows(rows);
        if cols < self.cols {
            self.to_cols(cols, few);
        }
        (self.top, self.bottom, self.left, self.right) = (0, rows - 1, 0, cols - 1);
        for s in [&mut self.main.saved, &mut self.alt.saved].into_iter().flatten() {
            (s.x, s.y, s.pending) = (s.x.min(cols - 1), s.y.min(rows - 1), false);
        }
    }
    fn to_rows(&mut self, rows: usize) {
        let old = self.rows;
        // Lines that come into sight again are broken as this window has them. In a wider one
        // than theirs they are fewer than before, so that it may take more of them.
        for more in 1..6 {
            if rows <= old || self.main.y + 1 < old || !self.past.others(rows - old, self.cols) {
                break;
            }
            self.to_cols(self.cols, rows << more);
        }
        for alt in [false, true] {
            if rows < old {
                let g = if alt { &mut self.alt } else { &mut self.main };
                while g.rows.len() > rows
                    && g.y + 1 < g.rows.len()
                    && g.rows.back().is_some_and(|r| r.cells.iter().all(|c| c.what == 0))
                {
                    g.rows.pop_back();
                }
                let over = g.rows.len() - rows;
                g.y = g.y.saturating_sub(over);
                for _ in 0..over {
                    if !alt {
                        self.remember(0);
                    }
                    (if alt { &mut self.alt } else { &mut self.main }).rows.pop_front();
                }
            } else {
                if !alt && self.main.y == old - 1 {
                    let mut back = vec![];
                    while back.len() < rows - old {
                        let Some(line) = self.past.pop() else { break };
                        back.push(line);
                    }
                    for line in back {
                        let row = self.laid(line);
                        self.main.rows.push_front(row);
                        self.main.y += 1;
                    }
                }
                let cols = self.cols;
                let g = if alt { &mut self.alt } else { &mut self.main };
                while g.rows.len() < rows {
                    g.rows.push_back(Row::new(cols));
                }
            }
        }
        self.rows = rows;
    }
    /// A line from before the screen, as a row again.
    fn laid(&mut self, line: Line) -> Row {
        let mut t = self.lend(1);
        t.feed(&line.bytes);
        let mut row = t.main.rows.pop_front().unwrap_or_default();
        (row.on, row.mark) = (line.about.on, line.about.mark);
        self.book = t.book;
        row
    }
    /// A small screen that writes into this one's book.
    fn lend(&mut self, rows: usize) -> Screen {
        let mut t = Screen::new(self.cols, rows, Past::new(0));
        t.own = true;
        std::mem::swap(&mut t.book, &mut self.book);
        t
    }
    fn to_cols(&mut self, cols: usize, few: usize) {
        let rows = self.rows;
        for row in &mut self.alt.rows {
            part(&mut row.cells, cols, Cell::default());
            row.cells.resize(cols, Cell::default());
        }
        self.alt.x = self.alt.x.min(cols - 1);
        self.alt.pending = false;
        // What may come into sight again, and the beginning of a line that is half before it.
        let mut before = vec![];
        while let Some(line) = self.past.pop() {
            before.push(line);
            if before.len() >= few && !self.past.lines_go_on() {
                break;
            }
            // A line of many screens is cut here.
            if before.len() > 4 * few {
                self.past.break_off();
                break;
            }
        }
        let mut old = std::mem::replace(&mut self.main, Grid::new(cols, rows));
        self.cols = cols;
        let mut t = self.lend(rows);
        std::mem::swap(&mut t.past, &mut self.past);
        let used = old
            .rows
            .iter()
            .rposition(|r| r.cells.iter().any(|c| *c != Cell::default()))
            .map_or(0, |i| i + 1)
            .max(old.y + 1);
        let spare = rows - used;
        // The cursor's row is one of its own if nothing is in it.
        let rest = old.rows.iter().take(used).map(|row| {
            let mut bytes = vec![];
            super::super::again::line(&t.book, row, &mut bytes);
            Line { bytes, about: about(&t.book, row) }
        });
        let first = before.len();
        before.reverse();
        before.extend(rest);
        let mut lines = super::super::again::Lines::new(cols, vec![]);
        let (mut start, mut at, mut say) = (0, (0, 0), vec![]);
        for (i, one) in before.iter().enumerate() {
            say.clear();
            lines.before(one.about, &mut say);
            t.feed(&say);
            let g = &t.main;
            // One that goes on does so in the next row.
            let begins = (t.past.count as usize + g.y + g.pending as usize, if g.pending { 0 } else { g.x });
            if i == first {
                start = begins.0;
            }
            t.feed(&one.bytes);
            if i == first + old.y {
                let x = begins.1 + old.x + old.pending as usize;
                at = (begins.0 + x / cols, x % cols);
                if old.pending && at.1 == 0 {
                    at = (at.0 - 1, cols - 1);
                }
            }
            say.clear();
            lines.after(one.about, before.get(i + 1).map(|n| n.about), &mut say);
            t.feed(&say);
        }
        while t.past.count as usize + t.main.y < at.0 {
            t.feed(b"\r\n");
        }
        // The free rows below stay, but for those that longer lines have taken.
        let taken = (t.past.count as usize + t.main.y + 1 - start).saturating_sub(used);
        for _ in 0..spare.saturating_sub(taken) {
            t.feed(b"\r\n");
        }
        old.rows = std::mem::take(&mut t.main.rows);
        old.y = at.0.saturating_sub(t.past.count as usize).min(rows - 1);
        old.x = at.1;
        old.pending = old.pending && at.1 == cols - 1;
        self.main = old;
        self.past = t.past;
        self.book = t.book;
        self.tabs = tabs(cols);
        self.worn = None;
    }
}

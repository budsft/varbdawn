//! Mirror of the editor text plus undo/redo history.
//!
//! QTextDocument's own undo stack is disabled: setting block formats (heading
//! spacing, quote indents…) would otherwise push undo commands and wipe the
//! redo stack. The C++ side reports every content change with
//! [`TextModel::apply_change`]; undo/redo hand back the inverse edits for C++
//! to apply without recording them again.

use std::time::{Duration, Instant};

/// Typing within this interval of the previous edit joins its undo group
/// (CodeMirror uses the same 500 ms).
const GROUP_DELAY: Duration = Duration::from_millis(500);
const MAX_GROUPS: usize = 1000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub pos: usize,
    pub removed: Vec<u16>,
    pub added: Vec<u16>,
}

#[derive(Clone, Debug, Default)]
struct Group {
    changes: Vec<Change>,
    cursor_before: usize,
    cursor_after: usize,
}

/// One edit for the C++ side to apply: remove `remove` units at `pos`, then
/// insert `insert`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Op {
    pub pos: usize,
    pub remove: usize,
    pub insert: Vec<u16>,
}

/// What changed since the analysis last looked: `start..end` of the text as
/// it is now, which was `delta` units shorter before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dirty {
    pub start: usize,
    pub end: usize,
    pub delta: isize,
    /// Everything (a new text).
    pub all: bool,
}

#[derive(Default)]
pub struct TextModel {
    text: Vec<u16>,
    undo: Vec<Group>,
    redo: Vec<Group>,
    last_edit: Option<Instant>,
    /// Set when the next recorded change must start a new group.
    break_group: bool,
    /// Nesting depth of compound edits (smart Enter, wrapping…): everything
    /// recorded while > 0 goes into one group.
    compound: u32,
    /// Bumped on every change; compared against the saved revision.
    revision: u64,
    dirty: Option<Dirty>,
}

impl TextModel {
    pub fn text(&self) -> &[u16] {
        &self.text
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// What changed since the last call.
    pub fn take_dirty(&mut self) -> Option<Dirty> {
        self.dirty.take()
    }

    fn mark(&mut self, pos: usize, removed: usize, added: usize) {
        let d = match self.dirty {
            Some(d) if d.all => d,
            Some(d) => {
                // Where the earlier range ends now.
                let end = if d.end <= pos {
                    d.end
                } else if d.end >= pos + removed {
                    d.end - removed + added
                } else {
                    pos + added
                };
                Dirty { start: d.start.min(pos), end: end.max(pos + added), delta: d.delta + added as isize - removed as isize, all: false }
            }
            None => Dirty { start: pos, end: pos + added, delta: added as isize - removed as isize, all: false },
        };
        self.dirty = Some(d);
    }

    /// Replace everything and forget history (file load / reload).
    pub fn reset(&mut self, text: Vec<u16>) {
        self.text = text;
        self.dirty = Some(Dirty { start: 0, end: 0, delta: 0, all: true });
        self.undo.clear();
        self.redo.clear();
        self.last_edit = None;
        self.break_group = true;
        self.revision += 1;
    }

    /// Record a change reported by the document: at `pos`, `removed` units
    /// were replaced by `added`. Returns false if the change doesn't fit the
    /// mirror (caller then resyncs with [`TextModel::resync`]).
    pub fn apply_change(&mut self, pos: usize, removed: usize, added: &[u16], record: bool, cursor_before: usize) -> bool {
        if pos > self.text.len() || pos + removed > self.text.len() {
            return false;
        }
        let old: Vec<u16> = self.text[pos..pos + removed].to_vec();
        if old == added {
            return true; // formatting only
        }
        self.text.splice(pos..pos + removed, added.iter().copied());
        self.mark(pos, removed, added.len());
        self.revision += 1;
        if record {
            self.record(Change { pos, removed: old, added: added.to_vec() }, cursor_before);
        }
        true
    }

    /// Replace the mirror with the document's full text after an
    /// inconsistent change report, recording the difference as one change.
    pub fn resync(&mut self, full: Vec<u16>, record: bool, cursor_before: usize) {
        // Trim the common prefix/suffix so the undo entry stays small.
        let a = &self.text;
        let b = &full;
        let pre = a.iter().zip(b.iter()).take_while(|(x, y)| x == y).count();
        let max_suf = a.len().min(b.len()) - pre;
        let suf = a.iter().rev().zip(b.iter().rev()).take(max_suf).take_while(|(x, y)| x == y).count();
        let change = Change { pos: pre, removed: a[pre..a.len() - suf].to_vec(), added: b[pre..b.len() - suf].to_vec() };
        self.mark(change.pos, change.removed.len(), change.added.len());
        self.text = full;
        self.revision += 1;
        if record && (!change.removed.is_empty() || !change.added.is_empty()) {
            self.record(change, cursor_before);
        }
    }

    fn record(&mut self, c: Change, cursor_before: usize) {
        self.redo.clear();
        let now = Instant::now();
        let recent = self.last_edit.is_some_and(|t| now.duration_since(t) < GROUP_DELAY);
        self.last_edit = Some(now);
        let cursor_after = c.pos + c.added.len();
        let join = !self.break_group
            && match self.undo.last() {
                Some(g) => self.compound > 0 || (recent && continues(g, &c)),
                None => false,
            };
        self.break_group = false;
        if join {
            let g = self.undo.last_mut().unwrap();
            g.changes.push(c);
            g.cursor_after = cursor_after;
        } else {
            self.undo.push(Group { changes: vec![c], cursor_before, cursor_after });
            if self.undo.len() > MAX_GROUPS {
                self.undo.remove(0);
            }
        }
    }

    /// The next recorded change starts a new undo group.
    pub fn break_group(&mut self) {
        self.break_group = true;
    }

    pub fn begin_compound(&mut self) {
        if self.compound == 0 {
            self.break_group = true;
        }
        self.compound += 1;
    }

    pub fn end_compound(&mut self) {
        self.compound = self.compound.saturating_sub(1);
        if self.compound == 0 {
            self.break_group = true;
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Ops that undo the last group, in application order, plus the cursor
    /// position to restore. The ops are *not* applied to the mirror here; the
    /// C++ side applies them to the document, which reports them back through
    /// `apply_change(record = false)`.
    pub fn undo(&mut self) -> Option<(Vec<Op>, usize)> {
        let g = self.undo.pop()?;
        let ops = g.changes.iter().rev().map(|c| Op { pos: c.pos, remove: c.added.len(), insert: c.removed.clone() }).collect();
        let cur = g.cursor_before;
        self.redo.push(g);
        self.break_group = true;
        Some((ops, cur))
    }

    pub fn redo(&mut self) -> Option<(Vec<Op>, usize)> {
        let g = self.redo.pop()?;
        let ops = g.changes.iter().map(|c| Op { pos: c.pos, remove: c.removed.len(), insert: c.added.clone() }).collect();
        let cur = g.cursor_after;
        self.undo.push(g);
        self.break_group = true;
        Some((ops, cur))
    }
}

/// Whether `c` continues typing/deleting in group `g` (adjacent to its last
/// change and of the same kind).
fn continues(g: &Group, c: &Change) -> bool {
    let Some(last) = g.changes.last() else { return false };
    let typing = c.removed.is_empty() && !c.added.is_empty();
    let last_typing = last.removed.is_empty() && !last.added.is_empty();
    if typing && last_typing {
        // A newline always starts a new group, like most editors.
        let nl = b'\n' as u16;
        return c.pos == last.pos + last.added.len() && !c.added.contains(&nl) && !last.added.contains(&nl);
    }
    let deleting = c.added.is_empty() && !c.removed.is_empty();
    let last_deleting = last.added.is_empty() && !last.removed.is_empty();
    if deleting && last_deleting {
        // Backspace (moving left) or Delete (same position).
        return c.pos + c.removed.len() == last.pos || c.pos == last.pos;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn apply(m: &mut TextModel, ops: &[Op]) {
        for op in ops {
            assert!(m.apply_change(op.pos, op.remove, &op.insert, false, 0));
        }
    }

    #[test]
    fn typing_groups_and_undoes() {
        let mut m = TextModel::default();
        m.reset(u(""));
        for (i, ch) in "abc".encode_utf16().enumerate() {
            assert!(m.apply_change(i, 0, &[ch], true, i));
        }
        assert_eq!(m.text(), &u("abc")[..]);
        let (ops, cur) = m.undo().unwrap();
        apply(&mut m, &ops);
        assert_eq!(m.text(), &u("")[..]);
        assert_eq!(cur, 0);
        let (ops, cur) = m.redo().unwrap();
        apply(&mut m, &ops);
        assert_eq!(m.text(), &u("abc")[..]);
        assert_eq!(cur, 3);
    }

    #[test]
    fn newline_breaks_group() {
        let mut m = TextModel::default();
        m.reset(u("a"));
        m.apply_change(1, 0, &u("\n"), true, 1);
        m.apply_change(2, 0, &u("b"), true, 2);
        let (ops, _) = m.undo().unwrap();
        apply(&mut m, &ops);
        assert_eq!(m.text(), &u("a\n")[..]);
    }

    #[test]
    fn compound_is_one_group() {
        let mut m = TextModel::default();
        m.reset(u("x"));
        m.apply_change(1, 0, &u("y"), true, 1);
        m.begin_compound();
        m.apply_change(0, 0, &u("**"), true, 0);
        m.apply_change(4, 0, &u("**"), true, 0);
        m.end_compound();
        assert_eq!(m.text(), &u("**xy**")[..]);
        let (ops, _) = m.undo().unwrap();
        apply(&mut m, &ops);
        assert_eq!(m.text(), &u("xy")[..]);
    }

    #[test]
    fn new_edit_clears_redo() {
        let mut m = TextModel::default();
        m.reset(u(""));
        m.apply_change(0, 0, &u("a"), true, 0);
        let (ops, _) = m.undo().unwrap();
        apply(&mut m, &ops);
        assert!(m.can_redo());
        m.apply_change(0, 0, &u("b"), true, 0);
        assert!(!m.can_redo());
    }

    #[test]
    fn tracks_what_changed() {
        let mut m = TextModel::default();
        m.reset(u("hello world"));
        assert!(m.take_dirty().unwrap().all);
        assert_eq!(m.take_dirty(), None);
        m.apply_change(6, 5, &u("there"), true, 0); // hello there
        m.apply_change(0, 0, &u(">> "), true, 0); // >> hello there
        let d = m.take_dirty().unwrap();
        assert_eq!((d.start, d.end, d.delta, d.all), (0, 14, 3, false));
        m.apply_change(5, 3, &u(""), true, 0); // >> he there
        m.apply_change(2, 1, &u("~~"), true, 0); // >>~~he there
        assert_eq!(m.text(), &u(">>~~he there")[..]);
        let d = m.take_dirty().unwrap();
        assert_eq!((d.start, d.end, d.delta), (2, 6, -2));
        m.resync(u(">>~~he thereX"), true, 0);
        assert_eq!(m.take_dirty().map(|d| (d.start, d.end, d.delta)), Some((12, 13, 1)));
    }

    #[test]
    fn rejects_out_of_range_and_resyncs() {
        let mut m = TextModel::default();
        m.reset(u("hello"));
        assert!(!m.apply_change(4, 5, &u(""), true, 0));
        m.resync(u("help"), true, 0);
        let (ops, _) = m.undo().unwrap();
        apply(&mut m, &ops);
        assert_eq!(m.text(), &u("hello")[..]);
    }
}

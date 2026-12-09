//! Per-window editor state behind the C++ `MdEditor`: text mirror + undo,
//! markdown analysis, smart edits and the file on disk.

use crate::bridge::ffi::{CalloutHit, CalloutType, Cell, ChangedLines, EditOp, EditResult, Embed, EmbedTarget, HeadingItem, FootnoteHit, LineInfo, LinkHit, LinkInfo, LoadResult, Seg, Table, TableRow};
use crate::doc::{self, FileState};
use crate::edit::{self, Edit, Prefs};
use crate::link;
use crate::md::{self, flag, obsidian, Analysis, LinkRef};
use crate::table;
use crate::text::{Op, TextModel};
use crate::vault;
use std::path::{Path, PathBuf};

// Operation codes for `Engine::smart` (used by cpp/mdeditor.cpp):
// 0 Enter, 1 Tab, 2 Shift+Tab, 3 Backspace, 4 typed char, 5 bold, 6 italic,
// 7 strikethrough, 8 highlight, 9 inline code, 10 link, 11 paste,
// 12 cycle task, 13 toggle checkbox; with `clip` as the argument: 14 wrap in
// a marker, 15 line prefix, 16 inline template, 17 block template around the
// selection, 18 new block; 19 footnote, 20 front matter.

pub struct Engine {
    text: TextModel,
    analysis: Analysis,
    prefs: Prefs,
    file: Option<FileState>,
    /// Revision of the text that matches the file on disk.
    saved_rev: u64,
    pending_reload: Vec<u16>,
    /// Whether `analysis` belongs to an earlier version of the text.
    analyzed: bool,
    changed: ChangedLines,
    /// The text is an excerpt shown in another note; never saved.
    excerpt: bool,
}

pub fn engine_new() -> Box<Engine> {
    Box::new(Engine { text: TextModel::default(), analysis: Analysis::default(), prefs: Prefs::default(), file: None, saved_rev: 0, pending_reload: Vec::new(), analyzed: false, changed: ChangedLines::default(), excerpt: false })
}

pub fn callout_types() -> Vec<CalloutType> {
    obsidian::CALLOUT_TYPES.iter().map(|&(name, kind)| CalloutType { name: name.to_string(), kind }).collect()
}

// `&Vec`: what cxx passes for a `rust::Vec`.
#[allow(clippy::ptr_arg)]
pub fn find_embeds(note: &str, targets: &Vec<EmbedTarget>) -> Vec<String> {
    let note = (!note.is_empty()).then(|| Path::new(note));
    let targets: Vec<_> = targets.iter().map(|t| (t.target.as_str(), t.wiki)).collect();
    vault::resolve_embeds(note, &targets).into_iter().map(|p| p.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()).collect()
}

fn to_ffi_ops(ops: Vec<Op>) -> Vec<EditOp> {
    ops.into_iter().map(|o| EditOp { pos: o.pos, remove: o.remove, insert: o.insert }).collect()
}

fn result(e: Option<Edit>) -> EditResult {
    match e {
        Some(e) => EditResult { valid: true, ops: to_ffi_ops(e.ops), cursor: e.cursor, anchor: e.anchor },
        None => EditResult::default(),
    }
}

impl Engine {
    // ---- text mirror
    pub fn reset_text(&mut self, text: &[u16]) {
        self.text.reset(text.to_vec());
    }

    pub fn apply_change(&mut self, pos: usize, removed: usize, added: &[u16], record: bool, cursor_before: usize) -> bool {
        self.text.apply_change(pos, removed, added, record, cursor_before)
    }

    pub fn resync(&mut self, full: &[u16], record: bool, cursor_before: usize) {
        self.text.resync(full.to_vec(), record, cursor_before);
    }

    pub fn text(&self) -> &[u16] {
        self.text.text()
    }

    pub fn text_len(&self) -> usize {
        self.text.text().len()
    }

    pub fn revision(&self) -> u64 {
        self.text.revision()
    }

    // ---- analysis
    pub fn analyze(&mut self) {
        let dirty = self.text.take_dirty();
        self.changed = ChangedLines { all: true, ..Default::default() };
        if !self.analyzed {
            self.analyzed = true;
            self.analysis = md::analyze(&String::from_utf16_lossy(self.text.text()));
        } else if let Some(d) = dirty {
            let (a, changed) = md::reanalyze(std::mem::take(&mut self.analysis), self.text.text(), d);
            self.analysis = a;
            if let Some((from, to, delta)) = changed {
                self.changed = ChangedLines { all: false, from: from as u32, to: to as u32, delta: delta as i32 };
            }
        } else {
            self.changed = ChangedLines::default();
        }
    }

    pub fn changed_lines(&self) -> ChangedLines {
        self.changed
    }

    pub fn lines(&self) -> &[LineInfo] {
        &self.analysis.lines
    }

    pub fn segs(&self) -> &[Seg] {
        &self.analysis.segs
    }

    pub fn words(&self) -> u32 {
        self.analysis.words
    }

    pub fn chars(&self) -> u32 {
        self.analysis.chars
    }

    pub fn headings(&self) -> Vec<HeadingItem> {
        self.analysis.headings.iter().map(|h| HeadingItem { level: h.level, line: h.line, text: h.text.clone() }).collect()
    }

    fn link_ref(&self, pos: usize) -> Option<&LinkRef> {
        let pos = pos as u32;
        let links = &self.analysis.links;
        let i = links.partition_point(|l| l.start <= pos);
        links[..i].iter().rev().find(|l| pos >= l.start && pos < l.end.max(l.start + 1))
    }

    fn link_parts(&self, l: &LinkRef) -> Option<link::Parts> {
        link::parse(&String::from_utf16_lossy(self.text.text().get(l.start as usize..l.end as usize)?))
    }

    /// What the link at `pos` says. Unlike `link_at` this doesn't look for
    /// files, so it is cheap enough for hovering.
    pub fn link_info(&self, pos: usize) -> LinkInfo {
        let Some(l) = self.link_ref(pos) else { return LinkInfo::default() };
        let base = LinkInfo { found: true, start: l.start as usize, end: l.end as usize, wiki: l.wiki, ..Default::default() };
        match self.link_parts(l) {
            Some(p) => LinkInfo { editable: true, plain: matches!(p.form, link::Form::Auto | link::Form::Bare), text: p.text, target: p.target, ..base },
            None => base,
        }
    }

    /// Source of the link at `pos` with another text and address.
    pub fn link_source(&self, pos: usize, text: &str, target: &str) -> String {
        let Some(p) = self.link_ref(pos).and_then(|l| self.link_parts(l)) else { return String::new() };
        let target = if p.form == link::Form::Wiki || target.trim() == p.target { target.to_string() } else { self.complete_address(target) };
        link::rebuild(&p, text, &target)
    }

    pub fn new_link_source(&self, text: &str, target: &str) -> String {
        link::create(text, &self.complete_address(target))
    }

    /// `example.com` → `https://example.com`, unless there is such a file.
    fn complete_address(&self, target: &str) -> String {
        let t = target.trim();
        if !vault::resolve_dest(self.file.as_ref().map(|f| f.path.as_path()), t).is_empty() {
            return t.to_string();
        }
        link::web_address(t).unwrap_or_else(|| t.to_string())
    }

    pub fn footnote_at(&self, pos: usize) -> FootnoteHit {
        let notes = &self.analysis.footnotes;
        let i = notes.partition_point(|f| f.start as usize <= pos);
        let Some(f) = notes[..i].last().filter(|f| pos < f.end as usize) else { return FootnoteHit::default() };
        let hit = FootnoteHit { found: true, def: f.def.is_some(), start: f.start as usize, end: f.end as usize, target: -1, text: String::new() };
        // From a reference to its definition, and from there to the first reference.
        match notes.iter().find(|o| o.label == f.label && o.def.is_some() != f.def.is_some()) {
            Some(o) => match &o.def {
                Some((text, at)) => FootnoteHit { target: *at as i32, text: text.clone(), ..hit },
                None => FootnoteHit { target: o.end as i32, ..hit },
            },
            None => hit,
        }
    }

    pub fn callout_at(&self, pos: usize) -> CalloutHit {
        let lines = &self.analysis.lines;
        let at = lines.partition_point(|l| l.start as usize <= pos).saturating_sub(1);
        let inside = |l: &LineInfo| l.flags & flag::CALLOUT != 0;
        if !lines.get(at).is_some_and(inside) {
            return CalloutHit::default();
        }
        let Some(first) = (0..=at).rev().find(|&l| lines[l].flags & flag::CALLOUT_HEAD != 0) else { return CalloutHit::default() };
        let last = (first + 1..lines.len()).take_while(|&l| inside(&lines[l]) && lines[l].flags & flag::CALLOUT_HEAD == 0).last().unwrap_or(first);
        let (start, end) = (lines[first].start as usize, (lines[last].start + lines[last].len) as usize);
        let Some(line) = self.text.text().get(start..start + lines[first].len as usize).map(String::from_utf16_lossy) else { return CalloutHit::default() };
        let Some(head) = obsidian::callout_head(&line) else { return CalloutHit::default() };
        let titled = !line[head.title..].trim().is_empty();
        CalloutHit { found: true, line: first, start, end, kind: lines[first].level, titled, name: line[head.name].to_string() }
    }

    pub fn set_callout(&self, pos: usize, name: &str, cursor: usize, anchor: usize) -> EditResult {
        let c = self.callout_at(pos);
        result(if c.found { edit::set_callout(self.text.text(), c.start, c.end, name, cursor, anchor) } else { None })
    }

    pub fn link_at(&self, pos: usize) -> LinkHit {
        let Some(l) = self.link_ref(pos) else {
            return LinkHit::default();
        };
        let note = self.file.as_ref().map(|f| f.path.as_path());
        let resolved = if l.wiki {
            note.and_then(|n| vault::resolve(n, &l.target)).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
        } else {
            Some(vault::resolve_dest(note, &l.target)).filter(|r| !r.is_empty()).or_else(|| link::web_address(&l.target)).unwrap_or_default()
        };
        LinkHit { found: true, wiki: l.wiki, embed: l.embed, start: l.start as usize, end: l.end as usize, resolved, target: l.target.clone() }
    }

    pub fn embeds(&self) -> &[Embed] {
        &self.analysis.embeds
    }

    pub fn tables(&self) -> &[Table] {
        &self.analysis.tables
    }

    pub fn table_rows(&self) -> &[TableRow] {
        &self.analysis.table_rows
    }

    pub fn cells(&self) -> &[Cell] {
        &self.analysis.cells
    }

    pub fn table_edit(&self, op: u8, cursor: usize) -> EditResult {
        result(table::edit(self.text.text(), &self.analysis, op, cursor))
    }

    // ---- undo
    pub fn undo(&mut self) -> EditResult {
        match self.text.undo() {
            Some((ops, c)) => EditResult { valid: true, ops: to_ffi_ops(ops), cursor: c, anchor: c },
            None => EditResult::default(),
        }
    }

    pub fn redo(&mut self) -> EditResult {
        match self.text.redo() {
            Some((ops, c)) => EditResult { valid: true, ops: to_ffi_ops(ops), cursor: c, anchor: c },
            None => EditResult::default(),
        }
    }

    pub fn can_undo(&self) -> bool {
        self.text.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.text.can_redo()
    }

    pub fn break_group(&mut self) {
        self.text.break_group();
    }

    pub fn begin_compound(&mut self) {
        self.text.begin_compound();
    }

    pub fn end_compound(&mut self) {
        self.text.end_compound();
    }

    // ---- smart editing
    pub fn set_prefs(&mut self, smart_lists: bool, pair_brackets: bool, pair_markdown: bool, indent_tabs: bool, tab_size: u32) {
        self.prefs = Prefs { smart_lists, pair_brackets, pair_markdown, indent_tabs, tab_size: tab_size.clamp(1, 16) as usize };
    }

    pub fn smart(&self, op: u8, cursor: usize, anchor: usize, ch: u16, clip: &str) -> EditResult {
        let t = self.text.text();
        let (cursor, anchor) = (cursor.min(t.len()), anchor.min(t.len()));
        let p = &self.prefs;
        result(match op {
            0 => edit::enter(t, cursor, anchor, p),
            1 => edit::indent(t, cursor, anchor, false, p),
            2 => edit::indent(t, cursor, anchor, true, p),
            3 => edit::backspace(t, cursor, anchor, p),
            4 => edit::type_char(t, cursor, anchor, ch, p),
            5 => Some(edit::toggle_wrap(t, cursor, anchor, "**")),
            6 => Some(edit::toggle_wrap(t, cursor, anchor, "*")),
            7 => Some(edit::toggle_wrap(t, cursor, anchor, "~~")),
            8 => Some(edit::toggle_wrap(t, cursor, anchor, "==")),
            9 => Some(edit::toggle_wrap(t, cursor, anchor, "`")),
            10 => Some(edit::insert_link(t, cursor, anchor)),
            11 => Some(edit::paste(t, cursor, anchor, clip)),
            12 => Some(edit::cycle_task(t, cursor)),
            13 => edit::toggle_checkbox(t, cursor),
            14 => Some(edit::toggle_wrap(t, cursor, anchor, clip)),
            15 => Some(edit::toggle_line(t, cursor, anchor, clip)),
            16 => Some(edit::insert_inline(t, cursor, anchor, clip)),
            17 => Some(edit::insert_block(t, cursor, anchor, clip, true)),
            18 => Some(edit::insert_block(t, cursor, anchor, clip, false)),
            19 => Some(edit::insert_footnote(t, cursor, anchor)),
            20 => Some(edit::insert_front_matter(t)),
            _ => None,
        })
    }

    // ---- files
    pub fn load(&mut self, path: &str) -> LoadResult {
        self.excerpt = false;
        if path.is_empty() {
            self.file = None;
            self.text.reset(Vec::new());
            self.saved_rev = self.text.revision();
            return LoadResult { ok: true, ..Default::default() };
        }
        match doc::load(Path::new(path)) {
            Ok(l) => {
                let read_only = l.state.lossy;
                let p = l.state.path.to_string_lossy().into_owned();
                self.file = Some(l.state);
                self.text.reset(l.text.clone());
                self.saved_rev = self.text.revision();
                LoadResult { ok: true, read_only, error: String::new(), text: l.text, path: p }
            }
            Err(e) => LoadResult { ok: false, error: e.to_string(), path: path.to_string(), ..Default::default() },
        }
    }

    pub fn load_embed(&mut self, path: &str, section: &str) -> LoadResult {
        let full = self.load(path);
        self.excerpt = true;
        if !full.ok {
            self.text.reset(Vec::new());
            return full;
        }
        match md::embed::excerpt(&String::from_utf16_lossy(&full.text), section) {
            Some(t) => {
                let text: Vec<u16> = t.encode_utf16().collect();
                self.text.reset(text.clone());
                self.saved_rev = self.text.revision();
                LoadResult { read_only: true, text, ..full }
            }
            None => {
                self.text.reset(Vec::new());
                self.saved_rev = self.text.revision();
                LoadResult { ok: false, error: format!("Not found: {section}"), ..Default::default() }
            }
        }
    }

    pub fn path(&self) -> String {
        self.file.as_ref().map(|f| f.path.to_string_lossy().into_owned()).unwrap_or_default()
    }

    pub fn file_name(&self) -> String {
        self.file
            .as_ref()
            .and_then(|f| f.path.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".into())
    }

    pub fn has_path(&self) -> bool {
        self.file.is_some()
    }

    pub fn is_dirty(&self) -> bool {
        self.text.revision() != self.saved_rev
    }

    pub fn is_read_only(&self) -> bool {
        self.excerpt || self.file.as_ref().is_some_and(|f| f.lossy)
    }

    /// Save to the current file. Returns an error message, or "".
    pub fn save(&mut self) -> String {
        if self.excerpt {
            return "Shown in another note; not saved from here".into();
        }
        let Some(f) = self.file.as_mut() else { return "No file name".into() };
        if f.lossy {
            return "File is not valid UTF-8; opened read-only".into();
        }
        let bytes = doc::encode(f, self.text.text());
        match doc::write_atomic(&f.path, &bytes, &f.disk) {
            Ok(_) => {
                f.disk = bytes;
                self.saved_rev = self.text.revision();
                String::new()
            }
            Err(e) => e.to_string(),
        }
    }

    pub fn save_as(&mut self, path: &str) -> String {
        let p = PathBuf::from(path);
        let mut st = self.file.clone().unwrap_or_default();
        st.path = p;
        st.lossy = false;
        st.disk = Vec::new();
        self.file = Some(st);
        self.save()
    }

    pub fn check_disk(&mut self) -> u8 {
        let Some(f) = self.file.as_ref() else { return 0 };
        let bytes = match std::fs::read(&f.path) {
            Ok(b) => b,
            Err(_) => return 3,
        };
        if bytes == f.disk {
            return 0;
        }
        let path = f.path.clone();
        if self.is_dirty() {
            return 2;
        }
        let l = doc::decode(path, bytes);
        self.pending_reload = l.text;
        self.file = Some(l.state);
        1
    }

    /// Text of a reload detected by [`Engine::check_disk`]; resets history.
    pub fn reload_text(&mut self) -> Vec<u16> {
        let t = std::mem::take(&mut self.pending_reload);
        self.text.reset(t.clone());
        self.saved_rev = self.text.revision();
        t
    }

    /// Where a new note would be saved (the current folder, or ~/Documents).
    pub fn untitled_path(&self) -> String {
        let dir = self
            .file
            .as_ref()
            .and_then(|f| f.path.parent().map(Path::to_path_buf))
            .or_else(dirs::document_dir)
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        doc::untitled_path(&dir).to_string_lossy().into_owned()
    }
}

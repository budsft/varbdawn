//! Plain FFI between Rust and the hand-written C++: the per-window editor
//! [`Engine`] (text mirror, undo, markdown analysis, smart edits, file I/O)
//! that `cpp/mdeditor.cpp` drives, plus application setup helpers.

#[cxx_qt::bridge]
pub mod ffi {
    /// See [`crate::md::Seg`].
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    struct Seg {
        start: u32,
        len: u32,
        style: u32,
        reveal_start: i32,
        reveal_end: i32,
    }

    /// See [`crate::md::LineInfo`].
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    struct LineInfo {
        start: u32,
        len: u32,
        kind: u8,
        level: u8,
        quote: u8,
        list: u8,
        list_depth: u8,
        flags: u16,
        marker_start: u16,
        text_start: u16,
        seg_start: u32,
        seg_count: u32,
        hash: u32,
    }

    /// See [`crate::md::Embed`].
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    struct Embed {
        line: u32,
        start: u32,
        end: u32,
        width: u32,
        height: u32,
        wiki: bool,
        target: String,
    }

    /// See [`crate::md::Table`].
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    struct Table {
        first: u32,
        rows: u32,
        cols: u32,
        row_start: u32,
        aligns: Vec<u8>,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    struct TableRow {
        cell_start: u32,
        cells: u32,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    struct Cell {
        start: u32,
        end: u32,
    }

    /// Lines the last analysis looked at again: `from..to`, `delta` more than
    /// before; or `all`.
    #[derive(Clone, Copy, Debug, Default)]
    struct ChangedLines {
        all: bool,
        from: u32,
        to: u32,
        delta: i32,
    }

    #[derive(Clone, Debug, Default)]
    struct EmbedTarget {
        wiki: bool,
        target: String,
    }

    #[derive(Clone, Debug, Default)]
    struct EditOp {
        pos: usize,
        remove: usize,
        insert: Vec<u16>,
    }

    #[derive(Clone, Debug, Default)]
    struct EditResult {
        valid: bool,
        ops: Vec<EditOp>,
        cursor: usize,
        anchor: usize,
    }

    #[derive(Clone, Debug, Default)]
    struct LoadResult {
        ok: bool,
        read_only: bool,
        error: String,
        text: Vec<u16>,
        path: String,
    }

    #[derive(Clone, Debug, Default)]
    struct LinkHit {
        found: bool,
        wiki: bool,
        embed: bool,
        start: usize,
        end: usize,
        /// Resolved path or URL ("" when a wikilink target doesn't exist).
        resolved: String,
        target: String,
    }

    /// The link at a position, as written.
    #[derive(Clone, Debug, Default)]
    struct LinkInfo {
        found: bool,
        start: usize,
        end: usize,
        wiki: bool,
        /// Has its address in it (not `[text][ref]`).
        editable: bool,
        /// Just an address without a text of its own.
        plain: bool,
        text: String,
        target: String,
    }

    #[derive(Clone, Debug, Default)]
    struct FootnoteHit {
        found: bool,
        /// The label of a definition, not a reference.
        def: bool,
        start: usize,
        end: usize,
        /// The other end: the definition's text or the first reference (-1 =
        /// there is none).
        target: i32,
        /// The footnote's text (for a reference).
        text: String,
    }

    /// The callout around a position.
    #[derive(Clone, Debug, Default)]
    struct CalloutHit {
        found: bool,
        /// Its first line, and its lines' range in the text.
        line: usize,
        start: usize,
        end: usize,
        /// The type as written, and its place in the colour table.
        name: String,
        kind: u8,
        /// Has a title of its own.
        titled: bool,
    }

    #[derive(Clone, Debug, Default)]
    struct CalloutType {
        name: String,
        kind: u8,
    }

    #[derive(Clone, Debug, Default)]
    struct HeadingItem {
        level: u8,
        line: u32,
        text: String,
    }

    extern "Rust" {
        type Engine;
        fn engine_new() -> Box<Engine>;

        // ---- text mirror
        fn reset_text(self: &mut Engine, text: &[u16]);
        fn apply_change(self: &mut Engine, pos: usize, removed: usize, added: &[u16], record: bool, cursor_before: usize) -> bool;
        fn resync(self: &mut Engine, full: &[u16], record: bool, cursor_before: usize);
        fn text_len(self: &Engine) -> usize;
        fn text(self: &Engine) -> &[u16];
        fn revision(self: &Engine) -> u64;

        // ---- analysis
        fn analyze(self: &mut Engine);
        fn lines(self: &Engine) -> &[LineInfo];
        fn changed_lines(self: &Engine) -> ChangedLines;
        fn segs(self: &Engine) -> &[Seg];
        fn words(self: &Engine) -> u32;
        fn chars(self: &Engine) -> u32;
        fn headings(self: &Engine) -> Vec<HeadingItem>;
        fn link_at(self: &Engine, pos: usize) -> LinkHit;
        fn link_info(self: &Engine, pos: usize) -> LinkInfo;
        fn link_source(self: &Engine, pos: usize, text: &str, target: &str) -> String;
        fn new_link_source(self: &Engine, text: &str, target: &str) -> String;
        fn footnote_at(self: &Engine, pos: usize) -> FootnoteHit;
        fn callout_at(self: &Engine, pos: usize) -> CalloutHit;
        /// Give the callout at `pos` another type; "" makes it plain text.
        fn set_callout(self: &Engine, pos: usize, name: &str, cursor: usize, anchor: usize) -> EditResult;
        /// Every type Obsidian knows, the ones that look alike in a row.
        fn callout_types() -> Vec<CalloutType>;
        fn callout_title(name: &str) -> String;
        fn embeds(self: &Engine) -> &[Embed];
        fn tables(self: &Engine) -> &[Table];
        fn table_rows(self: &Engine) -> &[TableRow];
        fn cells(self: &Engine) -> &[Cell];
        /// Edit the table around the cursor; `op`: see src/table.rs. Not valid
        /// when the key has no special meaning there.
        fn table_edit(self: &Engine, op: u8, cursor: usize) -> EditResult;
        /// The files that embeds in `note` refer to ("" = not found). May walk
        /// the whole vault, so this runs in a thread of its own.
        fn find_embeds(note: &str, targets: &Vec<EmbedTarget>) -> Vec<String>;

        // ---- undo
        fn undo(self: &mut Engine) -> EditResult;
        fn redo(self: &mut Engine) -> EditResult;
        fn can_undo(self: &Engine) -> bool;
        fn can_redo(self: &Engine) -> bool;
        fn break_group(self: &mut Engine);
        fn begin_compound(self: &mut Engine);
        fn end_compound(self: &mut Engine);

        // ---- smart editing
        fn set_prefs(self: &mut Engine, smart_lists: bool, pair_brackets: bool, pair_markdown: bool, indent_tabs: bool, tab_size: u32);
        /// `op`: see `SmartOp` in src/engine.rs.
        fn smart(self: &Engine, op: u8, cursor: usize, anchor: usize, ch: u16, clip: &str) -> EditResult;

        // ---- files
        fn load(self: &mut Engine, path: &str) -> LoadResult;
        /// Load a note, or a section of it, to show it in another one.
        fn load_embed(self: &mut Engine, path: &str, section: &str) -> LoadResult;
        fn path(self: &Engine) -> String;
        fn file_name(self: &Engine) -> String;
        fn is_dirty(self: &Engine) -> bool;
        fn is_read_only(self: &Engine) -> bool;
        fn has_path(self: &Engine) -> bool;
        fn save(self: &mut Engine) -> String;
        fn save_as(self: &mut Engine, path: &str) -> String;
        /// The file on disk changed: 0 = no real change, 1 = reload (the
        /// text is in `reload_text`), 2 = conflict with unsaved edits,
        /// 3 = file deleted.
        fn check_disk(self: &mut Engine) -> u8;
        fn reload_text(self: &mut Engine) -> Vec<u16>;
        fn untitled_path(self: &Engine) -> String;
    }

    unsafe extern "C++" {
        include!("varbdawn/cpp/helpers.h");
        /// Must run before QGuiApplication is created.
        fn app_prepare();
        /// Install application metadata; after QGuiApplication exists.
        fn app_setup();
    }
}

pub use ffi::*;

use crate::engine::{callout_types, engine_new, find_embeds, Engine};
use crate::md::obsidian::callout_title;

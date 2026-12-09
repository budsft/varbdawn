#pragma once

#include <QtCore/QFileSystemWatcher>
#include <QtCore/QHash>
#include <QtCore/QObject>
#include <QtCore/QPointer>
#include <QtCore/QRectF>
#include <QtCore/QSize>
#include <QtCore/QTimer>
#include <QtCore/QVariant>
#include <QtGui/QColor>
#include <QtGui/QFont>
#include <QtGui/QTextCharFormat>
#include <QtQml/qqmlregistration.h>
#include <QtQuick/QQuickTextDocument>
#include <QtGui/QTextLayout>
#include <cmath>
#include <memory>
#include <utility>

namespace rust {
inline namespace cxxbridge1 {
template <typename T>
class Vec;
}
}

struct Engine; // Rust (src/engine.rs)
struct EditResult;
struct Embed;
struct LineInfo;
struct Seg;
class QTextDocument;
class QTextBlock;

/// Live Preview for a QML `TextEdit`: keeps the Rust engine's text mirror in
/// sync with the document, applies the engine's markdown analysis as
/// per-block `QTextLayout` formats (hiding markup outside the cursor's
/// element), sets block spacing/indents, exposes decorations (bullets,
/// checkboxes, quote bars, code backgrounds, rules) for the visible area, and
/// handles undo, smart editing keys and the file (load, autosave, reload).
class MdEditor : public QObject
{
    Q_OBJECT
    QML_ELEMENT

    Q_PROPERTY(QQuickTextDocument *textDocument READ textDocument WRITE setTextDocument NOTIFY textDocumentChanged)
    Q_PROPERTY(int cursorPosition READ cursorPosition WRITE setCursorPosition NOTIFY cursorPositionChanged)
    Q_PROPERTY(int selectionStart READ selectionStart WRITE setSelectionStart NOTIFY selectionChanged)
    Q_PROPERTY(int selectionEnd READ selectionEnd WRITE setSelectionEnd NOTIFY selectionChanged)
    /// Don't show or hide markup for now: the mouse button is down in the
    /// text, or a menu refers to it, and it must not shift meanwhile.
    Q_PROPERTY(bool holdReveal READ holdReveal WRITE setHoldReveal NOTIFY holdRevealChanged)
    /// 0 = Live Preview, 1 = Source, 2 = Reading.
    Q_PROPERTY(int mode READ mode WRITE setMode NOTIFY modeChanged)
    Q_PROPERTY(QVariantMap theme READ theme WRITE setTheme NOTIFY themeChanged)
    Q_PROPERTY(qreal viewportTop READ viewportTop WRITE setViewportTop NOTIFY viewportChanged)
    Q_PROPERTY(qreal viewportHeight READ viewportHeight WRITE setViewportHeight NOTIFY viewportChanged)
    Q_PROPERTY(qreal textWidth READ textWidth WRITE setTextWidth NOTIFY viewportChanged)
    Q_PROPERTY(bool autosave READ autosave WRITE setAutosave NOTIFY autosaveChanged)
    Q_PROPERTY(int autosaveDelay READ autosaveDelay WRITE setAutosaveDelay NOTIFY autosaveChanged)

    Q_PROPERTY(QString filePath READ filePath NOTIFY fileChanged)
    Q_PROPERTY(QString fileName READ fileName NOTIFY fileChanged)
    Q_PROPERTY(bool hasFile READ hasFile NOTIFY fileChanged)
    Q_PROPERTY(bool readOnly READ readOnly NOTIFY fileChanged)
    Q_PROPERTY(bool dirty READ dirty NOTIFY dirtyChanged)
    /// "saved", "unsaved", "error"
    Q_PROPERTY(QString saveState READ saveState NOTIFY dirtyChanged)
    Q_PROPERTY(QString errorString READ errorString NOTIFY dirtyChanged)
    Q_PROPERTY(int wordCount READ wordCount NOTIFY statsChanged)
    Q_PROPERTY(int charCount READ charCount NOTIFY statsChanged)
    Q_PROPERTY(bool canUndo READ canUndo NOTIFY undoStateChanged)
    Q_PROPERTY(bool canRedo READ canRedo NOTIFY undoStateChanged)
    /// Decorations for the visible area: lists of maps (see decorate()).
    Q_PROPERTY(QVariantList bullets READ bullets NOTIFY decorationsChanged)
    Q_PROPERTY(QVariantList tasks READ tasks NOTIFY decorationsChanged)
    Q_PROPERTY(QVariantList blocks READ blocks NOTIFY decorationsChanged)
    Q_PROPERTY(QVariantList bars READ bars NOTIFY decorationsChanged)
    Q_PROPERTY(QVariantList rules READ rules NOTIFY decorationsChanged)
    /// Callout heads: {x, y, base, slot, icon, color, title}; `title` stands in
    /// for a missing one.
    Q_PROPERTY(QVariantList heads READ heads NOTIFY decorationsChanged)
    /// Footnote numbers: {x, base, px, text, def}.
    Q_PROPERTY(QVariantList notes READ notes NOTIFY decorationsChanged)
    /// Pictures and notes shown in the text: {kind (1 picture, 2 note), x, y,
    /// w, h, id, source, turned, path, section, name, start, end}. One that
    /// stays in view keeps its place in the list; unused places are empty.
    Q_PROPERTY(QVariantList embeds READ embeds NOTIFY embedsChanged)
    /// Whether there are tables shown as a grid (see TableLayer).
    Q_PROPERTY(bool hasTables READ hasTables NOTIFY tablesChanged)
    /// Shown inside another note: notes embedded in this one stay links.
    Q_PROPERTY(bool nested MEMBER m_nested)
    /// Making room for embeds: the cursor may move, but nobody moved it.
    Q_PROPERTY(bool makingRoom READ makingRoom CONSTANT)

public:
    explicit MdEditor(QObject *parent = nullptr);
    ~MdEditor() override;

    QQuickTextDocument *textDocument() const { return m_quickDoc; }
    void setTextDocument(QQuickTextDocument *d);
    int cursorPosition() const { return m_cursor; }
    void setCursorPosition(int p);
    int selectionStart() const { return m_selStart; }
    void setSelectionStart(int p);
    int selectionEnd() const { return m_selEnd; }
    void setSelectionEnd(int p);
    bool holdReveal() const { return m_holdReveal; }
    void setHoldReveal(bool hold);
    int mode() const { return m_mode; }
    void setMode(int m);
    QVariantMap theme() const { return m_theme; }
    void setTheme(const QVariantMap &t);
    qreal viewportTop() const { return m_vpTop; }
    void setViewportTop(qreal v);
    qreal viewportHeight() const { return m_vpHeight; }
    void setViewportHeight(qreal v);
    qreal textWidth() const { return m_textWidth; }
    void setTextWidth(qreal w);
    bool autosave() const { return m_autosave; }
    void setAutosave(bool a);
    int autosaveDelay() const { return m_autosaveDelay; }
    void setAutosaveDelay(int ms);

    QString filePath() const;
    QString fileName() const;
    bool hasFile() const;
    bool readOnly() const;
    bool dirty() const;
    QString saveState() const;
    QString errorString() const { return m_error; }
    int wordCount() const;
    int charCount() const;
    bool canUndo() const;
    bool canRedo() const;
    QVariantList bullets() const { return m_bullets; }
    QVariantList tasks() const { return m_tasks; }
    QVariantList blocks() const { return m_blocks; }
    QVariantList bars() const { return m_bars; }
    QVariantList rules() const { return m_rules; }
    QVariantList heads() const { return m_heads; }
    QVariantList notes() const { return m_notes; }
    QVariantList embeds() const { return m_embeds; }
    bool makingRoom() const { return m_makingRoom; }
    bool hasTables() const { return !m_tables.isEmpty(); }

    /// A cell whose text is drawn, not shown by the TextEdit.
    struct DrawnCell {
        QTextLayout layout;
        QList<int> pos; // of each character, in the line
        qreal height = 0;
    };
    /// What TableLayer draws, in TextEdit coordinates.
    struct TableDrawing {
        QList<QRectF> lines;
        QList<std::pair<QPointF, std::shared_ptr<DrawnCell>>> cells;
        bool operator==(const TableDrawing &) const = default;
    };
    const TableDrawing &tableDrawing() const { return m_tableDrawing; }
    QColor textColor() const { return m_text; }

    /// Load `path` ("" = new empty note). Returns false on a read error.
    Q_INVOKABLE bool open(const QString &path);
    /// Load a note, or the `section` of it, to show it in another one.
    Q_INVOKABLE bool openEmbed(const QString &path, const QString &section);
    /// Look again for the embedded files; they may have changed.
    Q_INVOKABLE void refreshEmbeds();
    /// The `[[link` being typed at the cursor: {found, start, end, query,
    /// embed, closed}. [start, end) is what a choice replaces, `query` the part
    /// before the cursor; `closed`: `]]` follows.
    Q_INVOKABLE QVariantMap linkQuery() const;
    /// List `folder` (relative to the note's) in the background; answers with
    /// folderListed().
    Q_INVOKABLE void listFolder(const QString &folder);
    /// Address of an icon of assets/icons/files in `color`.
    Q_INVOKABLE QString fileIcon(const QString &name, const QColor &color);
    /// What of the folder listed last starts with or contains `typed`, at most
    /// 60: [{label, name, folder, note}], `../` first. Without `files`, only
    /// folders and notes.
    Q_INVOKABLE QVariantList folderMatches(const QString &typed, bool files) const;
    /// Whether the folder listed last has anything in it.
    Q_INVOKABLE bool folderEmpty() const { return m_folderEntries.isEmpty(); }
    /// Put `text` in place of [start, end) of a link being typed, as one undo
    /// step. A folder (ending in `/`) leaves the cursor behind it, anything
    /// else closes the link and puts the cursor after it.
    Q_INVOKABLE void completeLink(int start, int end, const QString &text, bool closed);
    /// The place in a table for a point that the TextEdit doesn't know about,
    /// beside the text of a cell or in a row that is drawn: {pos, on}; pos is
    /// -1 elsewhere, `on` whether there is text right there.
    Q_INVOKABLE QVariantMap cellAt(qreal x, qreal y) const;
    /// Whether `pos` is in a table shown as a grid: {found, row, align}; row 0
    /// is the header.
    Q_INVOKABLE QVariantMap tableAt(int pos) const;
    /// Change the table at the cursor: "rowAbove", "rowBelow", "columnLeft",
    /// "columnRight", "deleteRow", "deleteColumn", "left", "center", "right".
    Q_INVOKABLE void editTable(const QString &what);
    /// How high the embedded note `id` turned out to be.
    Q_INVOKABLE void setNoteHeight(const QString &id, qreal height);
    Q_INVOKABLE bool save();
    Q_INVOKABLE bool saveAs(const QString &path);
    /// Save now if there are unsaved changes and a file to save to.
    Q_INVOKABLE void flush();
    /// Path a new note would get (for the Save dialog).
    Q_INVOKABLE QString suggestedPath() const;
    Q_INVOKABLE void undo();
    Q_INVOKABLE void redo();
    /// Smart key handling; returns true if the key was consumed.
    Q_INVOKABLE bool key(int key, int modifiers, const QString &text);
    Q_INVOKABLE void paste();
    Q_INVOKABLE void toggleTaskAt(int pos);
    /// Insert or toggle markup at the cursor / selection. `kind`: "wrap"
    /// (arg = marker), "line" (arg = line prefix), "inline", "block" and
    /// "newblock" (arg = template, U+0001 marks the content), "link",
    /// "footnote", "frontmatter".
    Q_INVOKABLE bool insertMarkup(const QString &kind, const QString &arg);
    /// Apply pending block spacing now (so positions can be measured).
    Q_INVOKABLE void flushLayout();
    /// {found, wiki, embed, start, end, resolved, target}
    Q_INVOKABLE QVariantMap linkAt(int pos) const;
    /// The link at `pos` as written, without looking for its target:
    /// {found, start, end, wiki, editable, plain, text, target}
    Q_INVOKABLE QVariantMap linkInfo(int pos) const;
    /// Change the link at `pos`; the cursor stays where it was.
    Q_INVOKABLE void setLink(int pos, const QString &text, const QString &target);
    /// Replace the link at `pos` by its text.
    Q_INVOKABLE void removeLink(int pos);
    /// Replace [start, end) by a link.
    Q_INVOKABLE void addLink(int start, int end, const QString &text, const QString &target);
    /// Footnote reference or definition label at `pos`:
    /// {found, def, start, end, target, text}
    Q_INVOKABLE QVariantMap footnoteAt(int pos) const;
    /// The text inside the inline markup around `pos` (bold, italic, code,
    /// highlight, links …), innermost first: [{start, end}, …].
    Q_INVOKABLE QVariantList markupAt(int pos) const;
    /// The callout around `pos`: {found, start, end, name, kind, source}.
    /// `source`: its first line is showing as written.
    Q_INVOKABLE QVariantMap calloutAt(int pos) const;
    /// Give the callout at `pos` another type; "" makes it plain text.
    Q_INVOKABLE void setCallout(int pos, const QString &name);
    /// Every callout type: [{name, kind, color, icon, alias}]. Types of the
    /// same kind look alike and follow each other; `alias` is false for the
    /// first one.
    Q_INVOKABLE QVariantList calloutTypes();
    Q_INVOKABLE void copyText(const QString &text) const;
    /// The clipboard's text if it is a web address, else "".
    Q_INVOKABLE QString clipboardUrl() const;
    /// [{level, line, text, position}]
    Q_INVOKABLE QVariantList headings() const;
    /// Document position of the start of `line`.
    Q_INVOKABLE int lineStart(int line) const;
    /// Next match of `needle` from `from` ({start, end} or {start:-1}).
    Q_INVOKABLE QVariantMap find(const QString &needle, int from, bool backwards, bool caseSensitive) const;
    /// Replace [start, end) with `text` as one undo step.
    Q_INVOKABLE void replaceRange(int start, int end, const QString &text);
    /// Replace every match; returns the count.
    Q_INVOKABLE int replaceAll(const QString &needle, const QString &text, bool caseSensitive);
    Q_INVOKABLE void setPrefs(bool smartLists, bool pairBrackets, bool pairMarkdown, bool indentTabs, int tabSize);
    /// Reload from disk after a conflict, dropping local edits.
    Q_INVOKABLE void reloadFromDisk();
    /// For --selftest: the engine's text mirror and the document's text.
    Q_INVOKABLE QString mirrorText() const;
    Q_INVOKABLE QString documentText() const;
    /// For --selftest: how many lines the grids in view consist of.
    Q_INVOKABLE int tableDrawingLines() const { return int(m_tableDrawing.lines.size()); }
    /// For --selftest: `line` as displayed, without its collapsed markers.
    Q_INVOKABLE QString shownLine(int line) const;

signals:
    void textDocumentChanged();
    void cursorPositionChanged();
    void selectionChanged();
    void modeChanged();
    void holdRevealChanged();
    void themeChanged();
    void viewportChanged();
    void autosaveChanged();
    void fileChanged();
    void dirtyChanged();
    void statsChanged();
    void undoStateChanged();
    void decorationsChanged();
    void embedsChanged();
    void folderListed(const QString &folder);
    void tablesChanged();
    /// What is above the viewport grew by `dy`.
    void contentShifted(qreal dy);
    /// Ask the TextEdit to select [anchor, cursor] (cursor last).
    void requestSelection(int anchor, int cursor);
    /// The file changed on disk while there were unsaved edits (conflict =
    /// true), or was deleted (conflict = false).
    void externalChange(bool conflict);
    void saved();

private:
    void onContentsChange(int pos, int removed, int added);
    void analyzeAndFormat();
    /// Apply layout formats to blocks whose hash or revealed markup changed
    /// (or all when `force`); returns whether any did. Must not edit the
    /// document (safe inside contentsChange).
    bool applyLayoutFormats(bool force);
    /// Lines to check in the next applyLayoutFormats(false), besides those
    /// the cursor's markup was and is shown on, tables and embeds;
    /// `m_formatAll`: all.
    void noteChangedLines();
    void formatBlock(QTextBlock &block, int line);
    struct StyledRange {
        int start, length;
        QTextCharFormat format;
        bool hidden;
        quint32 style;
    };
    /// The formats of `line` as if it wasn't part of a table.
    QList<StyledRange> styledRanges(int line, const QTextBlock &block) const;
    /// Whether the cursor or selection touches the segment's element.
    bool segRevealed(const LineInfo &li, const Seg &s) const;
    /// Hash of the revealed segments of `line`; 0 when none are.
    quint32 revealKey(int line) const;
    /// Block formats (spacing, indents) — edits the document, so deferred.
    void applyBlockFormats();
    /// `all`: every line, else those noted as changed and the special ones.
    void scheduleBlockFormats(bool all = true);
    /// The line at height `y` of the TextEdit, or the nearest.
    QTextBlock blockAt(qreal y) const;
    void scheduleDecorations();
    void decorate();
    void updateReveal();
    void applyResult(const EditResult &r);
    void applyOps(const EditResult &r, bool record);
    /// Replace a range without moving the cursor out of its place, and keep
    /// the result displayed as rendered.
    void replaceQuietly(int start, int end, const QString &text);
    void rebuildFormats();
    QColor calloutColor(int kind) const;
    /// Address of a callout's icon in its colour (see CalloutIcons).
    QString calloutIcon(int kind);
    /// Space for the icon before a callout's title.
    qreal iconSlot() const { return std::round(m_fontPx * 1.5); }
    /// Text size of a footnote's number in text of size `px`, and the room it
    /// gets.
    qreal numberPx(qreal px, bool def) const { return def ? px : std::max<qreal>(8, std::round(px * 0.72)); }
    qreal numberWidth(quint32 style, qreal px) const;
    /// Reformat everything if the theme changed since the last time.
    void applyTheme();
    /// `ghostChar`: the one character a ghost format is for (see charFormat()).
    QTextCharFormat charFormat(quint32 style, int kind, int level, bool hidden, bool ghost, quint16 flags,
                               bool quote, QChar ghostChar = QChar()) const;
    /// A file that embeds refer to.
    struct EmbedFile {
        int kind = 0; // 0 nothing to show (yet), 1 picture, 2 note
        QString path;
        QString source; // address of the picture
        QSize size;
        bool turned = false; // by its EXIF orientation
        bool operator==(const EmbedFile &) const = default;
    };
    struct Placed {
        const Embed *embed;
        const EmbedFile *file;
        QRectF rect;
    };
    /// The embeds of `line`: [first, last).
    std::pair<const Embed *, const Embed *> embedsOf(int line) const;
    /// The file to show for an embed, or null.
    const EmbedFile *shownFile(const Embed &e) const;
    /// Whether the file stands in place of the embed's source.
    bool embedReplaced(int line, const Embed &e) const;
    /// Hash of the embeds of `line` whose source is hidden; 0 when none is.
    quint32 embedKey(int line) const;
    /// Whether `line` shows nothing but files.
    bool onlyFiles(int line) const;
    /// Where the files of `line` start: below the text of a list item.
    qreal embedIndent(const QTextBlock &block) const;
    /// Width of the spaces before a line that continues a list item.
    qreal leadingSpace(const QTextBlock &block) const;
    /// Arrange the files of `line` in rows of `width`; returns their height.
    qreal placeEmbeds(int line, qreal width, QList<Placed> *out) const;
    // ---- tables
    enum RowMode {
        GridRow,   // the TextEdit's text, its pipes stretched to fill the columns
        DrawnRow,  // a cell needs several lines: drawn by TableLayer
        SourceRow, // such a row with the cursor in it
        HiddenRow, // the delimiter row
    };
    struct RowLayout {
        RowMode mode = GridRow;
        QList<std::pair<int, int>> cells; // in the line
        QList<qreal> x;                   // where each cell's text starts, from that of the first column
        QList<qreal> pads;                // what the pipe before each cell is stretched by
        QList<qreal> widths;              // of the text in each cell
        qreal height = 0;
        quint32 textKey = 0; // what the cells look like
        quint32 key = 0;     // what the line's formats depend on
    };
    struct TableLayout {
        int first = 0;
        qreal left = 0;
        QList<qreal> x; // column edges, one more than there are columns
        QList<quint8> aligns;
        QList<RowLayout> rows;
    };
    void layoutTables();
    const TableLayout *tableOf(int line) const;
    const RowLayout *rowOf(int line) const;
    /// Left and right margins that `line` has from quotes, callouts and lists.
    std::pair<qreal, qreal> tableInsets(const QTextBlock &block) const;
    std::shared_ptr<DrawnCell> layoutCell(const QTextBlock &block, std::pair<int, int> cell, qreal width, int align) const;
    /// Move the cursor out of the hidden space between two cells.
    void leaveGap(int from);
    bool tableKey(int key, const QString &text);
    /// Up or Down to the same column of another row.
    bool moveRow(int dir);
    /// Where to go from the first or last cell of `line`.
    int rowBeyond(int line, int dir) const;

    void findEmbeds(bool again);
    void gotEmbeds(const QHash<QString, EmbedFile> &files);
    void forgetEmbeds();
    /// Make room for embeds whose size changed; what is in view stays there.
    void layoutEmbeds();
    void setEmbeds(const QList<QVariantMap> &shown);
    void showText(const rust::Vec<uint16_t> &text);
    void markSaved(const QString &err);
    void watchFile();
    void onFileChanged();
    void restartAutosave();
    QString fullText() const;

    Engine *m_engine = nullptr;
    QPointer<QQuickTextDocument> m_quickDoc;
    QPointer<QTextDocument> m_doc;
    int m_cursor = 0;
    int m_selStart = 0;
    int m_selEnd = 0;
    int m_mode = 0;
    QVariantMap m_theme;
    qreal m_vpTop = 0;
    qreal m_vpHeight = 1000;
    qreal m_textWidth = 700;
    bool m_autosave = true;
    int m_autosaveDelay = 1000;
    QString m_error;
    bool m_writeError = false;

    // Re-entrancy guards.
    bool m_formatting = false; // applying layout/block formats
    bool m_loading = false;    // setPlainText of a load / reload
    bool m_replaying = false;  // applying undo/redo ops (not recorded)

    // What the displayed markup reflects: the cursor and selection as of the
    // last updateReveal(), and the lines they cover.
    bool m_holdReveal = false;
    int m_quietPos = -1; // no markup is shown while the cursor rests here
    int m_revealCursor = 0;
    int m_revealA = 0;
    int m_revealB = 0;
    int m_revealLine = -1;
    int m_revealLine2 = -1;

    QVariantList m_bullets, m_tasks, m_blocks, m_bars, m_rules, m_heads, m_notes, m_embeds;
    QList<TableLayout> m_tables;
    TableDrawing m_tableDrawing;
    struct SeenRow {
        qreal top, bottom;
        int line;
        QList<std::shared_ptr<DrawnCell>> cells;
    };
    QList<SeenRow> m_seenRows;
    QHash<quint64, std::shared_ptr<DrawnCell>> m_drawnCells; // the visible ones
    quint32 m_formatRun = 0; // changes with the fonts and colours
    int m_typedSpace = -1;   // the cursor is behind a space just typed here
    int m_settled = 0;       // the cursor, as of the last leaveGap()
    bool m_nested = false;
    struct FolderEntry {
        QString name;
        bool folder;
        bool note;
    };
    QList<FolderEntry> m_folderEntries;
    QList<std::pair<int, int>> m_dirtyLines;
    bool m_formatAll = true;
    bool m_lastAnalysisAll = true;
    QList<std::pair<int, int>> m_blockLines;
    bool m_blockAll = true;
    // Lines whose markup was shown when formats were last applied.
    int m_shownLine = -1;
    int m_shownLine2 = -1;
    bool m_makingRoom = false;
    QString m_section; // of an openEmbed()
    bool m_excerpt = false;
    QHash<QString, EmbedFile> m_embedFiles; // by embedId()
    QHash<QString, qreal> m_noteHeights;
    int m_embedRun = 0; // results of earlier notes are dropped
    QTimer m_findTimer;
    QTimer m_embedTimer;
    QTimer m_blockFmtTimer;
    QTimer m_decoTimer;
    QTimer m_themeTimer;
    bool m_themeDirty = false;
    QTimer m_autosaveTimer;
    QTimer m_analyzeTimer;
    QFileSystemWatcher m_watcher;
    QTimer m_watchDebounce;
    bool m_lastDirty = false;
    bool m_lastCanUndo = false;
    bool m_lastCanRedo = false;

    // Theme-derived.
    QFont m_font;
    QFont m_mono;
    QColor m_text, m_muted, m_faint, m_accent, m_codeBg, m_highlight, m_tagBg, m_tagText, m_link;
    QColor m_headingColor[7]; // by level; [0] unused
    QColor m_syntax[11];      // by kind of token in code; [0] unused
    QColor m_bold, m_italic, m_code, m_quote, m_list, m_marker;
    qreal m_scale = 1; // zoom, for paddings and indents
    qreal m_fontPx = 16;
    bool m_dark = true;
    mutable QHash<quint64, QTextCharFormat> m_fmtCache;
};

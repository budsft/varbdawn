#include "mdeditor.h"

#include "varbdawn/src/bridge/ffi.cxx.h"

#include <QtCore/QBuffer>
#include <QtCore/QFile>
#include <QtCore/QDateTime>
#include <QtCore/QDir>
#include <QtCore/QDirListing>
#include <QtCore/QFileInfo>
#include <QtCore/QRegularExpression>
#include <QtCore/QThreadPool>
#include <QtCore/QUrl>
#include <QtGui/QAbstractTextDocumentLayout>
#include <QtGui/QClipboard>
#include <QtGui/QFontMetricsF>
#include <QtGui/QGuiApplication>
#include <QtGui/QImageReader>
#include <QtGui/QTextBlock>
#include <QtGui/QTextCursor>
#include <QtGui/QTextDocument>
#include <QtGui/QTextLayout>
#include <QtQml/QQmlEngine>
#include <QtQuick/QQuickImageProvider>
#include <QtQuick/QQuickItem>
#include <algorithm>
#include <cmath>

namespace {

// ---- mirrored from src/md/mod.rs
namespace St {
constexpr quint32 Bold = 1u << 0, Italic = 1u << 1, Strike = 1u << 2, Code = 1u << 3, Highlight = 1u << 4,
                  Link = 1u << 5, Url = 1u << 6, Marker = 1u << 7, Collapse = 1u << 8, Ghost = 1u << 9,
                  Tag = 1u << 10, Comment = 1u << 11, Math = 1u << 12, Html = 1u << 13, Footnote = 1u << 14,
                  Wikilink = 1u << 15, Done = 1u << 16, Embed = 1u << 17, ListNumber = 1u << 18,
                  CalloutTitle = 1u << 19, Numbered = 1u << 20, NumberDef = 1u << 31;
constexpr int NumberShift = 21;
constexpr quint32 NumberMax = 1023;
constexpr int TokenShift = NumberShift; // in code blocks
}
namespace K {
constexpr int Para = 0, Heading = 1, Fence = 2, Code = 3, Hr = 4, Table = 5, TableDelim = 6, FmFence = 7, Fm = 8,
              Blank = 9, Html = 10, MathFence = 11, Math = 12, FootDef = 13, Setext = 14;
}
namespace L {
constexpr int None = 0, Bullet = 1, Ordered = 2, Task = 3, TaskDone = 4, Cont = 5;
}
namespace F {
constexpr quint16 CalloutHead = 1 << 0, Callout = 1 << 1, BlockFirst = 1 << 2, BlockLast = 1 << 3, Comment = 1 << 4,
                  TableHead = 1 << 5, Embed = 1 << 6, EmbedOnly = 1 << 7;
}

// Obsidian 1.x default theme (app.css): heading sizes, weights, line heights.
constexpr qreal kHSize[7] = {1.0, 1.618, 1.462, 1.318, 1.188, 1.076, 1.0};
constexpr int kHWeight[7] = {400, 700, 680, 660, 640, 620, 600};
constexpr qreal kHLine[7] = {1.5, 1.2, 1.2, 1.3, 1.4, 1.5, 1.5};
constexpr qreal kLineHeight = 1.5;
constexpr qreal kSmaller = 0.875;   // --font-smaller (code, tags)
constexpr qreal kQuoteIndent = 20;  // per blockquote level
constexpr qreal kCodePadX = 16;     // code block padding (--size-4-4)
constexpr qreal kCodePadY = 8;      // (--size-4-2)
constexpr qreal kCalloutPadL = 24;  // callout padding (--size-4-6 / --size-4-3)
constexpr qreal kCalloutPad = 12;
constexpr qreal kTablePadX = 8;     // table cells (--size-4-2 / --size-4-1)
constexpr qreal kTablePadY = 4;
constexpr qreal kEmbedGap = 8;      // around and between embedded files

// Callout colours (Obsidian --callout-*) for light and dark themes.
// Index = callout type, see CALLOUT_TYPES in src/md/obsidian.rs.
enum { Blue, Cyan, Green, Orange, Red, Purple, Grey };
constexpr QRgb kColors[2][7] = {
    {0xff086ddd, 0xff00bfbc, 0xff08b94e, 0xffec7500, 0xffe93147, 0xff7852ee, 0xff9e9e9e},
    {0xff027aff, 0xff53dfdd, 0xff44cf6e, 0xffe9973f, 0xfffb464c, 0xffa882ff, 0xff9e9e9e},
};
constexpr int kCalloutKinds = 14;
constexpr int kCallout[kCalloutKinds] = {Blue,   Blue,   Cyan, Blue, Blue, Cyan,   Green,
                                         Orange, Orange, Red,  Red,  Red,  Purple, Grey};

/// `image://callout/<name>/<rrggbb>`: an icon of assets/icons/callouts in that
/// colour, and `image://files/…` one of assets/icons/files. Registered when the
/// first one is needed.
class CalloutIcons : public QQuickImageProvider
{
public:
    explicit CalloutIcons(const QString &folder = QStringLiteral("callouts"))
        : QQuickImageProvider(QQuickImageProvider::Image)
        , m_folder(folder)
    {
    }
    QImage requestImage(const QString &id, QSize *size, const QSize &requested) override
    {
        QFile file(QStringLiteral(":/qt/qml/Varbdawn/assets/icons/%1/%2.svg").arg(m_folder, id.section(QLatin1Char('/'), 0, 0)));
        if (!file.open(QIODevice::ReadOnly))
            return {};
        QByteArray svg = file.readAll();
        svg.replace("currentColor", "#" + id.section(QLatin1Char('/'), 1, 1).toLatin1());
        QBuffer buffer(&svg);
        QImageReader reader(&buffer, "svg");
        reader.setScaledSize(requested.isEmpty() ? QSize(48, 48) : requested);
        const QImage image = reader.read();
        if (size)
            *size = image.size();
        return image;
    }

private:
    QString m_folder;
};

/// Per-block bookkeeping (QTextBlock::userState holds the layout key).
class BlockData : public QTextBlockUserData
{
public:
    int blockKey = 0;
    // Table rows: how wide the text in the cells is, and how high the row gets
    // in columns of a certain width.
    quint32 cellsKey = 0;
    QList<qreal> cellWidths;
    QList<qreal> wordWidths; // about that of the longest word
    quint32 wrapKey = 0;
    qreal wrapHeight = 0;
};

QString fromRust(const rust::Vec<uint16_t> &v)
{
    return QString(reinterpret_cast<const QChar *>(v.data()), qsizetype(v.size()));
}

rust::Slice<const uint16_t> toSlice(const QString &s)
{
    return {reinterpret_cast<const uint16_t *>(s.utf16()), size_t(s.size())};
}

QString fromRust(const rust::String &s)
{
    return QString::fromUtf8(s.data(), qsizetype(s.size()));
}

/// Names what an embed refers to, however often it occurs.
QString embedId(bool wiki, const rust::String &target)
{
    return (wiki ? QLatin1Char('w') : QLatin1Char('m')) + fromRust(target);
}

QColor col(const QVariantMap &m, const char *key, const QColor &def)
{
    const QVariant v = m.value(QLatin1String(key));
    if (!v.isValid())
        return def;
    QColor c = v.value<QColor>();
    return c.isValid() ? c : QColor(v.toString());
}

} // namespace

MdEditor::MdEditor(QObject *parent)
    : QObject(parent)
{
    m_engine = engine_new().into_raw();
    m_blockFmtTimer.setSingleShot(true);
    m_blockFmtTimer.setInterval(0);
    connect(&m_blockFmtTimer, &QTimer::timeout, this, &MdEditor::applyBlockFormats);
    m_decoTimer.setSingleShot(true);
    m_decoTimer.setInterval(0);
    connect(&m_decoTimer, &QTimer::timeout, this, &MdEditor::decorate);
    m_themeTimer.setSingleShot(true);
    m_themeTimer.setInterval(0);
    connect(&m_themeTimer, &QTimer::timeout, this, &MdEditor::applyTheme);
    m_autosaveTimer.setSingleShot(true);
    connect(&m_autosaveTimer, &QTimer::timeout, this, [this] {
        if (m_autosave)
            flush();
    });
    m_analyzeTimer.setSingleShot(true);
    m_analyzeTimer.setInterval(16);
    connect(&m_analyzeTimer, &QTimer::timeout, this, &MdEditor::analyzeAndFormat);
    m_watchDebounce.setSingleShot(true);
    m_watchDebounce.setInterval(150);
    connect(&m_watcher, &QFileSystemWatcher::fileChanged, this, [this] { m_watchDebounce.start(); });
    connect(&m_watchDebounce, &QTimer::timeout, this, &MdEditor::onFileChanged);
    m_findTimer.setSingleShot(true);
    connect(&m_findTimer, &QTimer::timeout, this, [this] { findEmbeds(false); });
    m_embedTimer.setSingleShot(true);
    m_embedTimer.setInterval(0);
    connect(&m_embedTimer, &QTimer::timeout, this, &MdEditor::layoutEmbeds);
    rebuildFormats();
}

MdEditor::~MdEditor()
{
    (void)rust::Box<Engine>::from_raw(m_engine);
}

// ---------------------------------------------------------------- properties

void MdEditor::setTextDocument(QQuickTextDocument *d)
{
    if (m_quickDoc == d)
        return;
    if (m_doc)
        disconnect(m_doc, nullptr, this, nullptr);
    m_quickDoc = d;
    m_doc = d ? d->textDocument() : nullptr;
    if (m_doc) {
        // We own undo (see src/text.rs); block formats would otherwise be
        // undo steps and clear the redo stack.
        m_doc->setUndoRedoEnabled(false);
        // Draw only the text near the viewport. TextEdit turns this on itself
        // when a long text is set as its `text`, but we fill the document
        // directly; without it every edit rebuilds and redraws the whole note.
        if (auto *item = qobject_cast<QQuickItem *>(d->parent()))
            item->setFlag(QQuickItem::ItemObservesViewport);
        connect(m_doc, &QTextDocument::contentsChange, this, &MdEditor::onContentsChange);
        connect(m_doc->documentLayout(), &QAbstractTextDocumentLayout::documentSizeChanged, this,
                &MdEditor::scheduleDecorations);
        m_engine->reset_text(toSlice(fullText()));
        rebuildFormats();
        analyzeAndFormat();
    }
    emit textDocumentChanged();
}

void MdEditor::setCursorPosition(int p)
{
    if (m_cursor == p)
        return;
    // A cursor jump (not caused by typing) starts a new undo group.
    if (m_engine)
        m_engine->break_group();
    m_cursor = p;
    if (p != m_typedSpace)
        m_typedSpace = -1;
    emit cursorPositionChanged();
    updateReveal();
}

void MdEditor::setSelectionStart(int p)
{
    if (m_selStart == p)
        return;
    m_selStart = p;
    emit selectionChanged();
    updateReveal();
}

void MdEditor::setSelectionEnd(int p)
{
    if (m_selEnd == p)
        return;
    m_selEnd = p;
    emit selectionChanged();
    updateReveal();
}

void MdEditor::setHoldReveal(bool hold)
{
    if (m_holdReveal == hold)
        return;
    m_holdReveal = hold;
    emit holdRevealChanged();
    if (hold)
        m_quietPos = -1;
    else // queued: the TextEdit handles the release (final cursor) first
        QMetaObject::invokeMethod(this, &MdEditor::updateReveal, Qt::QueuedConnection);
}

void MdEditor::setMode(int m)
{
    if (m_mode == m)
        return;
    m_mode = m;
    m_fmtCache.clear();
    emit modeChanged();
    applyLayoutFormats(true);
    scheduleBlockFormats();
    scheduleDecorations();
}

void MdEditor::setTheme(const QVariantMap &t)
{
    if (m_theme == t)
        return;
    m_theme = t;
    // Switching themes changes many colours one by one; reformat once.
    m_themeDirty = true;
    m_themeTimer.start();
    emit themeChanged();
}

void MdEditor::applyTheme()
{
    if (!m_themeDirty)
        return;
    m_themeDirty = false;
    m_themeTimer.stop();
    rebuildFormats();
    if (!m_doc)
        return;
    for (QTextBlock b = m_doc->begin(); b.isValid(); b = b.next())
        if (auto *bd = static_cast<BlockData *>(b.userData()))
            bd->blockKey = 0;
    applyLayoutFormats(true);
    scheduleBlockFormats();
    scheduleDecorations();
}

void MdEditor::setViewportTop(qreal v)
{
    if (qFuzzyCompare(m_vpTop, v))
        return;
    m_vpTop = v;
    emit viewportChanged();
    scheduleDecorations();
}

void MdEditor::setViewportHeight(qreal v)
{
    if (qFuzzyCompare(m_vpHeight, v))
        return;
    m_vpHeight = v;
    emit viewportChanged();
    scheduleDecorations();
}

void MdEditor::setTextWidth(qreal w)
{
    if (qFuzzyCompare(m_textWidth, w))
        return;
    m_textWidth = w;
    emit viewportChanged();
    if (!m_tables.isEmpty())
        m_embedTimer.start();
    else if (!m_engine->embeds().empty())
        scheduleBlockFormats();
    scheduleDecorations();
}

void MdEditor::setAutosave(bool a)
{
    if (m_autosave == a)
        return;
    m_autosave = a;
    emit autosaveChanged();
    if (a)
        restartAutosave();
}

void MdEditor::setAutosaveDelay(int ms)
{
    if (m_autosaveDelay == ms)
        return;
    m_autosaveDelay = std::max(100, ms);
    emit autosaveChanged();
}

QString MdEditor::filePath() const { return QString::fromStdString(std::string(m_engine->path())); }
QString MdEditor::fileName() const { return QString::fromStdString(std::string(m_engine->file_name())); }
bool MdEditor::hasFile() const { return m_engine->has_path(); }
bool MdEditor::readOnly() const { return m_engine->is_read_only(); }
bool MdEditor::dirty() const { return m_engine->is_dirty(); }
int MdEditor::wordCount() const { return int(m_engine->words()); }
int MdEditor::charCount() const { return int(m_engine->chars()); }
bool MdEditor::canUndo() const { return m_engine->can_undo(); }
bool MdEditor::canRedo() const { return m_engine->can_redo(); }

QString MdEditor::saveState() const
{
    if (m_writeError)
        return QStringLiteral("error");
    return dirty() ? QStringLiteral("unsaved") : QStringLiteral("saved");
}

QString MdEditor::mirrorText() const
{
    const auto t = m_engine->text();
    return QString(reinterpret_cast<const QChar *>(t.data()), qsizetype(t.size()));
}

QString MdEditor::documentText() const
{
    return fullText();
}

QString MdEditor::shownLine(int line) const
{
    if (!m_doc)
        return {};
    const QTextBlock b = m_doc->findBlockByNumber(line);
    if (!b.isValid())
        return {};
    const QString t = b.text();
    QList<bool> hidden(t.size(), false);
    for (const QTextLayout::FormatRange &r : b.layout()->formats())
        for (int i = r.start; i < std::min<int>(r.start + r.length, t.size()); ++i)
            hidden[i] = r.format.intProperty(QTextFormat::FontPixelSize) == 1;
    QString out;
    const auto lines = m_engine->lines();
    const auto segs = m_engine->segs();
    if (size_t(line) >= lines.size())
        return {};
    const LineInfo &li = lines[size_t(line)];
    for (int i = 0; i < t.size(); ++i) {
        if (!hidden[i])
            out += t[i];
        // The footnote number drawn in its place.
        for (uint32_t k = li.seg_start; hidden[i] && k < li.seg_start + li.seg_count; ++k) {
            const Seg &s = segs[k];
            if (int(s.start) == i && (s.style & St::Numbered))
                out += QString::number((s.style >> St::NumberShift) & St::NumberMax) + (s.style & St::NumberDef ? QStringLiteral(".") : QString());
        }
    }
    return out;
}

QString MdEditor::fullText() const
{
    if (!m_doc)
        return {};
    QString t = m_doc->toRawText();
    t.replace(QChar::ParagraphSeparator, QLatin1Char('\n'));
    return t;
}

// ---------------------------------------------------------------- sync

void MdEditor::onContentsChange(int pos, int removed, int added)
{
    if (m_formatting || m_loading || !m_doc)
        return;
    m_quietPos = -1;
    const int docLen = m_doc->characterCount() - 1;
    const int mirrorLen = int(m_engine->text_len());
    bool ok = false;
    // QTextDocument sometimes counts the final paragraph separator in both
    // `removed` and `added`; trim it when the numbers don't add up.
    if (mirrorLen - removed + added != docLen && removed > 0 && added > 0
        && mirrorLen - (removed - 1) + (added - 1) == docLen) {
        removed -= 1;
        added -= 1;
    }
    if (mirrorLen - removed + added == docLen && pos + added <= docLen) {
        QTextCursor c(m_doc);
        c.setPosition(pos);
        c.setPosition(pos + added, QTextCursor::KeepAnchor);
        QString ins = c.selectedText();
        ins.replace(QChar::ParagraphSeparator, QLatin1Char('\n'));
        m_typedSpace = !m_replaying && added > 0 && ins.trimmed().isEmpty() && !ins.contains(QLatin1Char('\n')) ? pos + added : -1;
        if (ins.size() == added)
            ok = m_engine->apply_change(size_t(pos), size_t(removed), toSlice(ins), !m_replaying, size_t(m_cursor));
    }
    if (!ok)
        m_engine->resync(toSlice(fullText()), !m_replaying, size_t(m_cursor));

    m_writeError = false;
    // Only the lines around a change are analysed again, unless something
    // could have changed further away; in long notes that is worth waiting
    // for the next key press.
    if (m_engine->text_len() > 400000 && m_lastAnalysisAll)
        m_analyzeTimer.start();
    else
        analyzeAndFormat();
    restartAutosave();
}

void MdEditor::analyzeAndFormat()
{
    if (!m_doc)
        return;
    m_engine->analyze();
    noteChangedLines();
    if (int(m_engine->lines().size()) != m_doc->blockCount()) {
        // Mirror out of sync (e.g. U+2028 from an input method): resync.
        m_engine->resync(toSlice(fullText()), false, size_t(m_cursor));
        m_engine->analyze();
        m_formatAll = true;
    }
    applyLayoutFormats(false);
    scheduleBlockFormats(false);
    scheduleDecorations();
    for (const Embed &e : m_engine->embeds()) {
        if (!m_embedFiles.contains(embedId(e.wiki, e.target))) {
            // Not for every letter of a name that is being typed.
            m_findTimer.start(m_embedFiles.isEmpty() ? 0 : 300);
            break;
        }
    }
    emit statsChanged();
    const bool d = dirty();
    if (d != m_lastDirty) {
        m_lastDirty = d;
        emit dirtyChanged();
    }
    if (canUndo() != m_lastCanUndo || canRedo() != m_lastCanRedo) {
        m_lastCanUndo = canUndo();
        m_lastCanRedo = canRedo();
        emit undoStateChanged();
    }
}

// ---------------------------------------------------------------- formats

void MdEditor::rebuildFormats()
{
    const QVariantMap &t = m_theme;
    const bool dark = m_dark = t.value(QStringLiteral("dark"), true).toBool();
    m_text = col(t, "text", dark ? QColor("#dadada") : QColor("#222222"));
    m_muted = col(t, "muted", dark ? QColor("#b3b3b3") : QColor("#5c5c5c"));
    m_faint = col(t, "faint", dark ? QColor("#666666") : QColor("#ababab"));
    m_accent = col(t, "accent", QColor::fromHslF(258 / 360.0, 0.88, 0.66));
    m_link = col(t, "link", m_accent);
    m_codeBg = col(t, "codeBg", dark ? QColor("#232323") : QColor("#fafafa"));
    m_highlight = col(t, "highlight", dark ? QColor(224, 222, 113, 77) : QColor(224, 172, 0, 77));
    m_tagBg = col(t, "tagBg", QColor(m_accent.red(), m_accent.green(), m_accent.blue(), 38));
    m_tagText = col(t, "tagText", m_accent);
    for (int i = 1; i <= 6; ++i)
        m_headingColor[i] = col(t, QByteArray("h").append(char('0' + i)).constData(), m_text);
    // By token; see `token` in src/md/code.rs.
    static constexpr const char *syntax[] = {"",         "codeComment",  "codeKeyword", "codeString",   "codeValue",      "codeFunction",
                                             "codeType", "codeProperty", "codeTag",     "codeOperator", "codePunctuation"};
    static_assert(std::size(syntax) == std::size(decltype(m_syntax){}));
    for (size_t i = 1; i < std::size(syntax); ++i)
        m_syntax[i] = col(t, syntax[i], m_text);
    m_bold = col(t, "bold", m_text);
    m_italic = col(t, "italic", m_text);
    m_code = col(t, "code", m_text);
    m_quote = col(t, "quote", m_text);
    m_list = col(t, "list", m_faint);
    m_marker = col(t, "marker", m_faint);
    m_scale = std::clamp<qreal>(t.value(QStringLiteral("scale"), 1.0).toReal(), 0.25, 5);
    m_fontPx = t.value(QStringLiteral("fontSize"), 16.0).toReal();
    m_font = QFont(t.value(QStringLiteral("fontFamily")).toString());
    if (m_font.family().isEmpty())
        m_font = QGuiApplication::font();
    m_font.setPixelSize(int(std::lround(m_fontPx)));
    const QString mono = t.value(QStringLiteral("monoFamily")).toString();
    m_mono = QFont(mono.isEmpty() ? QStringLiteral("monospace") : mono);
    m_mono.setStyleHint(QFont::Monospace);
    m_fmtCache.clear();
    ++m_formatRun;
}

QColor MdEditor::calloutColor(int kind) const
{
    return QColor::fromRgb(kColors[m_dark][kCallout[std::clamp(kind, 0, kCalloutKinds - 1)]]);
}

QString MdEditor::calloutIcon(int kind)
{
    static const QStringList names = [] {
        QStringList out(kCalloutKinds);
        for (const CalloutType &t : callout_types())
            if (out[t.kind].isEmpty())
                out[t.kind] = QString::fromUtf8(t.name.data(), qsizetype(t.name.size()));
        return out;
    }();
    QQmlEngine *engine = qmlEngine(this);
    if (engine && !engine->imageProvider(QStringLiteral("callout")))
        engine->addImageProvider(QStringLiteral("callout"), new CalloutIcons);
    return QStringLiteral("image://callout/%1/%2")
        .arg(names[std::clamp(kind, 1, kCalloutKinds - 1)], calloutColor(kind).name().mid(1));
}

QString MdEditor::fileIcon(const QString &name, const QColor &color)
{
    QQmlEngine *engine = qmlEngine(this);
    if (engine && !engine->imageProvider(QStringLiteral("files")))
        engine->addImageProvider(QStringLiteral("files"), new CalloutIcons(QStringLiteral("files")));
    return QStringLiteral("image://files/%1/%2").arg(name, color.name().mid(1));
}

qreal MdEditor::numberWidth(quint32 style, qreal px) const
{
    const bool def = style & St::NumberDef;
    QFont f = m_font;
    f.setPixelSize(int(numberPx(px, def)));
    const QString n = QString::number((style >> St::NumberShift) & St::NumberMax);
    // A reference gets a little air, so that two in a row stay apart.
    return QFontMetricsF(f).horizontalAdvance(def ? n + QLatin1Char('.') : n) + (def ? 0 : px * 0.15);
}

QTextCharFormat MdEditor::charFormat(quint32 style, int kind, int level, bool hidden, bool ghost, quint16 flags,
                                     bool quote, QChar ghostChar) const
{
    const bool comment = (flags & F::Comment) || (style & St::Comment);
    const bool head = flags & F::TableHead;
    const quint64 key = quint64(style) | (quint64(kind & 0x1f) << 32) | (quint64(level & 0x1f) << 37)
                        | (quint64(hidden) << 42) | (quint64(ghost) << 43) | (quint64(comment) << 44)
                        | (quint64(quote) << 45) | (quint64(head) << 46) | (quint64(ghostChar.unicode()) << 47);
    auto it = m_fmtCache.constFind(key);
    if (it != m_fmtCache.constEnd())
        return *it;

    QTextCharFormat f;
    // QtQuick's text node engine only honours additional formats that carry
    // a foreground or background brush (strike-through, underline and
    // backgrounds of other ranges are dropped), so always set one.
    f.setForeground(quote ? m_quote : m_text);
    qreal px = m_fontPx;
    // ---- line kind
    switch (kind) {
    case K::Heading:
        px = m_fontPx * kHSize[std::clamp(level, 1, 6)];
        f.setFontWeight(kHWeight[std::clamp(level, 1, 6)]);
        f.setForeground(m_headingColor[std::clamp(level, 1, 6)]);
        break;
    case K::Code:
    case K::Fence:
    case K::Fm:
    case K::FmFence:
        f.setFontFamilies({m_mono.family()});
        f.setFontFixedPitch(true);
        px = m_fontPx * kSmaller;
        if (kind == K::Fm)
            f.setForeground(m_muted);
        if (kind == K::Code && !(style & St::Numbered))
            if (const quint32 token = (style >> St::TokenShift) & St::NumberMax; token > 0 && token < std::size(m_syntax))
                f.setForeground(m_syntax[token]);
        break;
    case K::Math:
    case K::MathFence:
        f.setForeground(m_muted);
        break;
    default:
        break;
    }
    if (head && m_mode != 1)
        f.setFontWeight(600);
    // ---- inline styles
    // Emphasis keeps the colour of the heading or quote it is in, unless it
    // has one of its own.
    const bool ownColor = kind != K::Heading;
    if (style & St::Italic) {
        f.setFontItalic(true);
        if (ownColor && m_italic != m_text)
            f.setForeground(m_italic);
    }
    if (style & St::Bold) {
        f.setFontWeight(kind == K::Heading ? std::min(900, kHWeight[std::clamp(level, 1, 6)] + 100) : head ? 700 : 600);
        if (ownColor && m_bold != m_text)
            f.setForeground(m_bold);
    }
    if (style & (St::Strike | St::Done))
        f.setFontStrikeOut(true);
    if (style & St::Done)
        f.setForeground(m_muted);
    if (style & St::Code && kind != K::Code && kind != K::Fence) {
        f.setFontFamilies({m_mono.family()});
        f.setFontFixedPitch(true);
        px *= kSmaller;
        f.setBackground(m_codeBg);
        if (m_code != m_text && !(style & St::Done))
            f.setForeground(m_code);
    }
    if (style & St::Highlight) {
        f.setBackground(m_highlight);
        f.setForeground(m_text);
    }
    if (style & (St::Link | St::Wikilink | St::Embed)) {
        f.setForeground(m_link);
        f.setFontUnderline(true);
        f.setUnderlineColor(QColor(m_link.red(), m_link.green(), m_link.blue(), 110));
    }
    if (style & St::Tag) {
        f.setForeground(m_tagText);
        f.setBackground(m_tagBg);
        px *= kSmaller;
    }
    if (style & (St::Math))
        f.setForeground(m_muted);
    if (style & St::Html)
        f.setForeground(m_faint);
    if (style & St::Footnote)
        f.setForeground(m_link);
    if (style & St::ListNumber)
        f.setForeground(m_list);
    if (style & St::CalloutTitle) {
        f.setFontWeight(600);
        f.setForeground(calloutColor(level));
    }
    if (style & (St::Marker | St::Url)) {
        f.setForeground(m_marker);
        if (!(style & (St::Code | St::Highlight | St::Tag)))
            f.clearBackground();
        if (style & St::Url)
            f.setFontUnderline(false);
    }
    if (comment) {
        f.setForeground(m_faint);
        f.clearBackground();
    }
    if (ghost) {
        f.setForeground(Qt::transparent);
        if (!hidden && !ghostChar.isNull()) {
            // A selection paints its text in its own colour, transparent or
            // not, so a bullet's `*` would show beside the dot. Shrink the
            // character to 1 px and keep its width in letter spacing.
            QFont full = f.font().resolve(m_font);
            full.setPixelSize(int(std::max<qreal>(1, std::lround(px))));
            QFont tiny = full;
            tiny.setPixelSize(1);
            f.setFontLetterSpacingType(QFont::AbsoluteSpacing);
            f.setFontLetterSpacing(QFontMetricsF(full).horizontalAdvance(ghostChar) - QFontMetricsF(tiny).horizontalAdvance(ghostChar));
            px = 1;
        }
    }
    if (hidden) {
        // Collapse to (almost) zero width: transparent, 1 px, letter spacing
        // 1 % of the advance. (Negative absolute spacing would be exact, but
        // QtQuick's text node engine then misplaces backgrounds and
        // underlines of the neighbouring ranges.)
        f.setForeground(Qt::transparent);
        f.clearBackground();
        f.setFontUnderline(false);
        f.setFontStrikeOut(false);
        if (style & St::Numbered) {
            // Room for the footnote's number, which Decorations.qml draws.
            f.setFontLetterSpacingType(QFont::AbsoluteSpacing);
            f.setFontLetterSpacing(numberWidth(style, px));
        } else {
            f.setFontLetterSpacingType(QFont::PercentageSpacing);
            f.setFontLetterSpacing(1);
        }
        px = 1;
    }
    f.setProperty(QTextFormat::FontPixelSize, int(std::max<qreal>(1, std::lround(px))));
    m_fmtCache.insert(key, f);
    return f;
}

bool MdEditor::segRevealed(const LineInfo &li, const Seg &s) const
{
    const int start = int(li.start) + s.reveal_start, end = int(li.start) + s.reveal_end;
    return (m_revealCursor >= start && m_revealCursor <= end) || (m_revealA < end && m_revealB > start);
}

quint32 MdEditor::revealKey(int line) const
{
    if (m_mode != 0 || line < m_revealLine || line > m_revealLine2)
        return 0;
    const auto lines = m_engine->lines();
    const LineInfo &li = lines[size_t(line)];
    const auto segs = m_engine->segs();
    quint32 key = 0;
    for (uint32_t i = 0; i < li.seg_count; ++i) {
        const Seg &s = segs[li.seg_start + i];
        if ((s.style & St::Collapse) && segRevealed(li, s))
            key = (key ^ (i + 1)) * 16777619u + 1;
    }
    return key;
}

QList<MdEditor::StyledRange> MdEditor::styledRanges(int line, const QTextBlock &block) const
{
    QList<StyledRange> ranges;
    const auto lines = m_engine->lines();
    const auto segs = m_engine->segs();
    if (line < 0 || size_t(line) >= lines.size())
        return ranges;
    const LineInfo &li = lines[size_t(line)];
    const bool revealLine = line >= m_revealLine && line <= m_revealLine2;
    const bool quote = li.quote > 0 && !(li.flags & F::Callout);

    const bool base = li.kind == K::Heading || li.kind == K::Code || li.kind == K::Fence || li.kind == K::Fm
                      || li.kind == K::FmFence || li.kind == K::Math || li.kind == K::MathFence || quote
                      || (li.flags & (F::Comment | F::TableHead));
    // The line's own format goes between the segments, not under them: the
    // text node engine drops the rest of a range that another one overlaps.
    const auto [embed0, embed1] = embedsOf(line);
    QString lineText;
    int at = 0;
    auto fillTo = [&](int end) {
        if (base && end > at)
            ranges.append({at, end - at, charFormat(0, li.kind, li.level, false, false, li.flags, quote), false, 0});
    };
    for (uint32_t i = li.seg_start; i < li.seg_start + li.seg_count; ++i) {
        const Seg &s = segs[i];
        const bool revealed = revealLine && segRevealed(li, s);
        const bool always = (s.style & St::Collapse) && (s.style & St::Ghost);
        bool hidden = (s.style & St::Collapse) && ((m_mode == 0 && (!revealed || always)) || m_mode == 2);
        for (const Embed *e = embed0; e != embed1 && !hidden; ++e)
            hidden = s.start >= e->start && s.start < e->end && embedReplaced(line, *e);
        const bool ghost = (s.style & St::Ghost) && m_mode != 1;
        fillTo(int(s.start));
        if (ghost && !hidden) {
            // Each character gets its own width; see charFormat().
            if (lineText.isNull())
                lineText = block.text();
            for (int k = int(s.start); k < int(s.start + s.len); ++k)
                ranges.append({k, 1, charFormat(s.style, li.kind, li.level, false, true, li.flags, quote, k < lineText.size() ? lineText.at(k) : QChar(u' ')), false, s.style});
        } else {
            ranges.append({int(s.start), int(s.len), charFormat(s.style, li.kind, li.level, hidden, ghost, li.flags, quote), hidden, s.style});
        }
        at = int(s.start + s.len);
    }
    fillTo(int(li.len));
    return ranges;
}

void MdEditor::formatBlock(QTextBlock &block, int line)
{
    QList<QTextLayout::FormatRange> ranges;
    const RowLayout *row = rowOf(line);
    const int length = block.length() - 1;
    if (row && row->mode != SourceRow && length > 0) {
        const QTextCharFormat gone = charFormat(St::Marker | St::Collapse, K::Table, 0, true, false, 0, false);
        if (row->mode == GridRow && !row->cells.isEmpty()) {
            const QList<StyledRange> styled = styledRanges(line, block);
            int at = 0;
            for (qsizetype c = 0; c <= row->cells.size(); ++c) {
                // The space before the cell, or behind the last one.
                const bool end = c == row->cells.size();
                const int to = end ? length : row->cells[c].first;
                if (!end && to > at) {
                    if (to - at > 1)
                        ranges.append({at, to - at - 1, gone});
                    QTextCharFormat pad = gone;
                    pad.setFontLetterSpacingType(QFont::AbsoluteSpacing);
                    pad.setFontLetterSpacing(row->pads[c]);
                    ranges.append({to - 1, 1, pad});
                } else if (to > at) {
                    ranges.append({at, to - at, gone});
                }
                if (end)
                    break;
                at = row->cells[c].second;
                for (const StyledRange &r : styled) {
                    const int a = std::max(r.start, to), b = std::min(r.start + r.length, at);
                    if (a < b)
                        ranges.append({a, b - a, r.format});
                }
            }
        } else {
            ranges.append({0, length, gone});
        }
    } else {
        for (const StyledRange &r : styledRanges(line, block))
            ranges.append({r.start, r.length, r.format});
    }
    block.layout()->setFormats(ranges);
}

void MdEditor::noteChangedLines()
{
    const ChangedLines c = m_engine->changed_lines();
    m_lastAnalysisAll = c.all;
    if (c.all) {
        m_formatAll = m_blockAll = true;
        return;
    }
    if (c.from == c.to && c.delta == 0)
        return;
    // Lines behind the change moved.
    auto move = [&](int &l) {
        if (l >= int(c.to) - c.delta)
            l += c.delta;
        else if (l >= int(c.from))
            l = int(c.from);
    };
    move(m_shownLine);
    move(m_shownLine2);
    for (QList<std::pair<int, int>> *list : {&m_dirtyLines, &m_blockLines}) {
        for (auto &[from, to] : *list) {
            move(from);
            move(to);
        }
        list->append({int(c.from), int(c.to)});
    }
}

bool MdEditor::applyLayoutFormats(bool force)
{
    if (!m_doc)
        return false;
    const auto lines = m_engine->lines();
    if (int(lines.size()) != m_doc->blockCount())
        return false;
    layoutTables();
    m_formatting = true;
    bool any = false;
    QList<QTextBlock> changed;
    int runStart = -1, runEnd = -1;
    auto flush = [&] {
        if (runStart >= 0)
            m_doc->markContentsDirty(runStart, runEnd - runStart);
        runStart = runEnd = -1;
    };
    // Which lines to look at: all, or those whose formats may have changed.
    QList<std::pair<int, int>> ranges;
    if (force || m_formatAll) {
        ranges.append({0, m_doc->blockCount()});
    } else {
        ranges = m_dirtyLines;
        if (m_shownLine >= 0)
            ranges.append({m_shownLine, m_shownLine2 + 1});
        if (m_revealLine >= 0)
            ranges.append({m_revealLine, m_revealLine2 + 1});
        for (const TableLayout &t : std::as_const(m_tables))
            ranges.append({t.first, t.first + int(t.rows.size())});
        for (const Embed &e : m_engine->embeds())
            ranges.append({int(e.line), int(e.line) + 1});
        std::sort(ranges.begin(), ranges.end());
    }
    m_formatAll = false;
    m_dirtyLines.clear();
    m_shownLine = m_mode == 0 ? m_revealLine : -1;
    m_shownLine2 = m_mode == 0 ? m_revealLine2 : -1;
    int i = -1;
    QTextBlock b;
    for (const auto &[from, to] : std::as_const(ranges)) {
        for (int at = std::max({from, i + 1, 0}); at < std::min(to, m_doc->blockCount()); ++at) {
            b = at == i + 1 && b.isValid() ? b.next() : m_doc->findBlockByNumber(at);
            i = at;
            // Equal keys mean equal formats, so a line can't keep showing
            // markup that the cursor has left.
            const RowLayout *row = rowOf(i);
            const int key = int(lines[size_t(i)].hash ^ revealKey(i) ^ embedKey(i) ^ (row ? row->key : 0));
            if (!force && b.userState() == key)
                continue;
            any = true;
            changed.append(b);
            formatBlock(b, i);
            b.setUserState(key);
            if (runStart >= 0 && b.position() <= runEnd) {
                runEnd = b.position() + b.length();
            } else {
                flush();
                runStart = b.position();
                runEnd = b.position() + b.length();
            }
        }
    }
    flush();
    // markContentsDirty() lays the lines out again, but the TextEdit rebuilds
    // their scene graph nodes only when told so; without this, markup that the
    // cursor has left stays on screen.
    QAbstractTextDocumentLayout *lay = m_doc->documentLayout();
    for (const QTextBlock &b : std::as_const(changed))
        emit lay->updateBlock(b);
    m_formatting = false;
    return any;
}

void MdEditor::updateReveal()
{
    if (m_holdReveal || !m_doc || m_engine->lines().size() != size_t(m_doc->blockCount()))
        return;
    // The TextEdit reports cursor and selection one after the other; wait
    // until they agree.
    if (m_selStart > m_selEnd || (m_cursor != m_selStart && m_cursor != m_selEnd))
        return;
    int la = m_doc->findBlock(m_selStart).blockNumber();
    int lb = m_doc->findBlock(m_selEnd).blockNumber();
    if (la < 0 || lb < 0)
        return;
    lb = std::min(lb, la + 300); // keep huge selections cheap
    const auto lines = m_engine->lines();
    // Inside a fenced code block, the whole block is "revealed" so both fence
    // lines show (Obsidian shows them only while the cursor is in the block).
    auto codeish = [&](int l) {
        return l >= 0 && size_t(l) < lines.size() && (lines[size_t(l)].kind == K::Code || lines[size_t(l)].kind == K::Fence);
    };
    if (codeish(la)) {
        for (int n = 0; n < 5000 && la > 0 && !(lines[size_t(la)].flags & F::BlockFirst) && codeish(la - 1); ++n)
            --la;
    }
    if (codeish(lb)) {
        for (int n = 0; n < 5000 && size_t(lb + 1) < lines.size() && !(lines[size_t(lb)].flags & F::BlockLast)
                        && codeish(lb + 1);
             ++n)
            ++lb;
    }
    m_revealCursor = m_cursor;
    m_revealA = m_selStart;
    m_revealB = m_selEnd;
    m_revealLine = la;
    m_revealLine2 = lb;
    if (m_quietPos >= 0 && m_cursor == m_quietPos && m_selStart == m_selEnd)
        m_revealLine = m_revealLine2 = -1;
    else
        m_quietPos = -1;
    if (applyLayoutFormats(false)) {
        if (!m_engine->embeds().empty() || !m_tables.isEmpty())
            scheduleBlockFormats(false); // a line with nothing but a picture has no height
        scheduleDecorations();
    }
    if (m_selStart == m_selEnd && m_cursor != m_settled)
        leaveGap(std::exchange(m_settled, m_cursor));
}

// ---------------------------------------------------------------- block formats

void MdEditor::scheduleBlockFormats(bool all)
{
    m_blockAll |= all;
    if (!m_blockFmtTimer.isActive())
        m_blockFmtTimer.start();
}

void MdEditor::applyBlockFormats()
{
    if (!m_doc)
        return;
    const auto lines = m_engine->lines();
    if (int(lines.size()) != m_doc->blockCount())
        return;
    const QFontMetricsF fm(m_font);
    const qreal tab = fm.horizontalAdvance(QLatin1Char(' ')) * 4;
    m_formatting = true;
    int i = 0;
    QTextCursor cur(m_doc);
    cur.beginEditBlock(); // one layout pass for all of them
    bool any = false;
    auto topMargin = [&](int n) -> qreal {
        if (n <= 0 && lines[0].kind == K::Heading)
            return 0;
        const LineInfo &li = lines[size_t(n)];
        qreal top = 0;
        if (li.kind == K::Heading)
            top = m_fontPx * (li.level <= 2 ? 1.0 : 0.75);
        else if ((li.kind == K::Code || li.kind == K::Fence || li.kind == K::Fm || li.kind == K::FmFence) && (li.flags & F::BlockFirst))
            top = kCodePadY * m_scale;
        if (li.quote > 0 && (li.flags & F::CalloutHead))
            top += kCalloutPad * m_scale;
        if ((li.flags & F::TableHead) && rowOf(n))
            top += 2 * kTablePadY * m_scale;
        return top;
    };
    // All lines, or those that changed and those whose room depends on more.
    QList<std::pair<int, int>> ranges;
    if (m_blockAll) {
        ranges.append({0, m_doc->blockCount()});
    } else {
        for (const auto &[from, to] : std::as_const(m_blockLines))
            ranges.append({from - 1, to}); // a callout's last line depends on the next
        for (const TableLayout &t : std::as_const(m_tables))
            ranges.append({t.first, t.first + int(t.rows.size())});
        for (const Embed &e : m_engine->embeds())
            ranges.append({int(e.line), int(e.line) + 1});
        std::sort(ranges.begin(), ranges.end());
    }
    m_blockAll = false;
    m_blockLines.clear();
    i = -1;
    QTextBlock b;
    for (const auto &[from, to] : std::as_const(ranges)) {
        for (int at = std::max({from, i + 1, 0}); at < std::min(to, m_doc->blockCount()); ++at) {
            b = at == i + 1 && b.isValid() ? b.next() : m_doc->findBlockByNumber(at);
            i = at;
            const LineInfo &li = lines[size_t(i)];
            // Reading view drops the fence lines. Live Preview only blanks their
            // text, so a code block keeps its size when the cursor leaves it.
            const bool fenceHidden = li.kind == K::Fence && m_mode == 2;
            const int key = (int(li.hash * 2654435761u) ^ (m_mode << 1) ^ int(m_fontPx * 64) ^ (fenceHidden << 9)) | 1;
            auto *bd = static_cast<BlockData *>(b.userData());
            // The room for embeds depends on more than the line.
            const RowLayout *row = rowOf(i);
            if (bd && bd->blockKey == key && !(li.flags & F::Embed) && !row)
                continue;

            QTextBlockFormat f;
            qreal lh = kLineHeight * m_fontPx;
            const qreal top = topMargin(i);
            qreal bottom = 0, left = 0, right = 0, indent = 0;
            if (li.kind == K::Heading) {
                const int lv = std::clamp<int>(li.level, 1, 6);
                lh = kHLine[lv] * m_fontPx * kHSize[lv];
            } else if (li.kind == K::Code || li.kind == K::Fence || li.kind == K::Fm || li.kind == K::FmFence) {
                lh = kLineHeight * m_fontPx * kSmaller;
                left = right = kCodePadX * m_scale;
                if (li.flags & F::BlockLast)
                    bottom = kCodePadY * m_scale;
            }
            if (li.quote > 0) {
                if (li.flags & F::Callout) {
                    left += (kCalloutPadL + (li.quote - 1) * kQuoteIndent) * m_scale;
                    right += kCalloutPad * m_scale;
                    if ((li.flags & F::CalloutHead) && m_mode != 1)
                        left += iconSlot();
                    const bool last = size_t(i + 1) >= lines.size() || !(lines[size_t(i + 1)].flags & F::Callout)
                                      || (lines[size_t(i + 1)].flags & F::CalloutHead);
                    if (last)
                        bottom += kCalloutPad * m_scale;
                } else {
                    left += li.quote * kQuoteIndent * m_scale;
                }
            }
            if (m_mode != 1 && (li.list == L::Bullet || li.list == L::Ordered || li.list == L::Task || li.list == L::TaskDone)) {
                // Hanging indent: wrapped lines line up with the item text.
                const QString line = b.text();
                qreal w = 0;
                const int upto = std::min<int>(li.text_start, line.size());
                int qskip = 0;
                if (li.quote > 0) {
                    // The `> ` prefix is collapsed; don't count it.
                    while (qskip < upto && (line[qskip] == QLatin1Char('>') || line[qskip] == QLatin1Char(' ')))
                        ++qskip;
                }
                // Task lines: the `- ` before the box is collapsed.
                const bool task = li.list == L::Task || li.list == L::TaskDone;
                const int boxStart = line.indexOf(QLatin1Char('['), li.marker_start);
                for (int k = qskip; k < upto; ++k) {
                    if (task && k >= li.marker_start && k < boxStart)
                        continue;
                    if (line[k] == QLatin1Char('\t'))
                        w = (std::floor(w / tab) + 1) * tab;
                    else
                        w += fm.horizontalAdvance(line[k]);
                }
                left += w;
                indent = -w;
            }
            // Embedded files go into the space below the line; alone in a list item,
            // beside its marker.
            const bool bare = onlyFiles(i);
            if (const qreal files = placeEmbeds(i, m_textWidth - left - right - embedIndent(b), nullptr); files > 0) {
                const qreal gap = kEmbedGap * m_scale;
                // Of two margins that meet, only the larger one counts.
                const qreal next = size_t(i + 1) < lines.size() ? topMargin(i + 1) : 0;
                bottom += (bare && li.list != L::None ? std::max<qreal>(0, files - lh) : files + gap / 2) + std::max(gap, next);
            }
            if (row) {
                const qreal pad = 2 * kTablePadY * m_scale;
                const RowLayout *next = rowOf(i + 1);
                left += kTablePadX * m_scale + (li.list == L::Cont ? tableInsets(b).first - left : 0);
                if (row->mode == DrawnRow)
                    bottom += row->height - 1;
                // The hidden delimiter row takes one pixel.
                bottom += row->mode == HiddenRow ? 0 : next && next->mode == HiddenRow ? pad - 1 : next ? pad : pad / 2 + 1;
                f.setNonBreakableLines(row->mode == GridRow);
            }
            if (fenceHidden || (bare && li.list == L::None) || (row && (row->mode == DrawnRow || row->mode == HiddenRow)))
                f.setLineHeight(1, QTextBlockFormat::FixedHeight);
            else
                f.setLineHeight(lh, QTextBlockFormat::MinimumHeight);
            f.setTopMargin(top);
            f.setBottomMargin(bottom);
            f.setLeftMargin(left);
            f.setRightMargin(right);
            f.setTextIndent(indent);

            const QTextBlockFormat old = b.blockFormat();
            if (old.lineHeight() != f.lineHeight() || old.lineHeightType() != f.lineHeightType()
                || old.topMargin() != top || old.bottomMargin() != bottom || old.leftMargin() != left
                || old.rightMargin() != right || old.textIndent() != indent || old.nonBreakableLines() != f.nonBreakableLines()) {
                cur.setPosition(b.position());
                cur.setBlockFormat(f);
                any = true;
            }
            if (!bd) {
                bd = new BlockData;
                b.setUserData(bd);
            }
            bd->blockKey = key;
        }
    }
    cur.endEditBlock();
    m_formatting = false;
    if (any)
        scheduleDecorations();
}

// ---------------------------------------------------------------- decorations

QTextBlock MdEditor::blockAt(qreal y) const
{
    // The layout's own hitTest() goes through the lines one by one.
    QAbstractTextDocumentLayout *lay = m_doc->documentLayout();
    int lo = 0, hi = m_doc->blockCount() - 1;
    while (lo < hi) {
        const int mid = (lo + hi + 1) / 2;
        if (lay->blockBoundingRect(m_doc->findBlockByNumber(mid)).top() <= y)
            lo = mid;
        else
            hi = mid - 1;
    }
    return m_doc->findBlockByNumber(lo);
}

void MdEditor::scheduleDecorations()
{
    if (!m_decoTimer.isActive())
        m_decoTimer.start();
}

void MdEditor::decorate()
{
    QVariantList bullets, tasks, blocks, bars, rules, heads, notes;
    QList<QVariantMap> files;
    TableDrawing grid;
    QList<SeenRow> seenRows;
    QHash<quint64, std::shared_ptr<DrawnCell>> drawnCells;
    if (m_doc && m_engine->lines().size() == size_t(m_doc->blockCount())) {
        const auto lines = m_engine->lines();
        const auto segs = m_engine->segs();
        QAbstractTextDocumentLayout *lay = m_doc->documentLayout();
        const qreal top = m_vpTop - m_vpHeight, bottom = m_vpTop + 2 * m_vpHeight;
        QTextBlock b = blockAt(top);
        if (!b.isValid())
            b = m_doc->begin();
        // Start a little earlier so groups (code blocks, quotes) that begin
        // above the viewport are complete.
        for (int back = 0; back < 200 && b.previous().isValid(); ++back) {
            const LineInfo &li = lines[size_t(b.blockNumber())];
            if (li.kind != K::Code && li.kind != K::Fence && li.kind != K::Fm && li.quote == 0)
                break;
            b = b.previous();
        }
        // Above a picture or note that reaches into the viewport.
        if (b.previous().isValid() && (lines[size_t(b.blockNumber() - 1)].flags & F::Embed))
            b = b.previous();
        const QFontMetricsF fm(m_font);
        const qreal xh = fm.xHeight();
        const qreal width = m_textWidth;
        // Open groups: background block and quote bars per depth.
        struct Group {
            qreal y0 = -1, y1 = 0;
            QColor color;
            int kind = 0; // 1 code, 2 front matter, 3 callout
        } grp;
        auto closeGroup = [&] {
            if (grp.y0 >= 0) {
                QVariantMap m;
                m[QStringLiteral("y")] = grp.y0;
                m[QStringLiteral("h")] = grp.y1 - grp.y0;
                m[QStringLiteral("color")] = grp.color;
                m[QStringLiteral("kind")] = grp.kind;
                blocks.append(m);
            }
            grp = Group{};
        };
        qreal barY0[8], barY1[8];
        int barX[8];
        for (int d = 0; d < 8; ++d)
            barY0[d] = -1, barY1[d] = 0, barX[d] = 0;
        auto closeBar = [&](int d) {
            if (barY0[d] >= 0) {
                QVariantMap m;
                m[QStringLiteral("x")] = barX[d];
                m[QStringLiteral("y")] = barY0[d];
                m[QStringLiteral("h")] = barY1[d] - barY0[d];
                bars.append(m);
            }
            barY0[d] = -1;
        };

        // Upright lines of the table at hand, by column edge: where they began.
        constexpr qreal kNone = -1e9; // a table at the top starts above 0
        const TableLayout *table = nullptr;
        QList<qreal> upright;
        qreal tableBottom = 0;
        auto closeUpright = [&](bool inner) {
            for (qsizetype c = inner ? 1 : 0; table && c < upright.size() - (inner ? 1 : 0); ++c) {
                if (upright[c] > kNone)
                    grid.lines.append(QRectF(std::round(table->left + table->x[c]), upright[c], 1, tableBottom - upright[c] + 1));
                upright[c] = kNone;
            }
        };

        for (; b.isValid(); b = b.next()) {
            const int ln = b.blockNumber();
            const LineInfo &li = lines[size_t(ln)];
            const QRectF br = lay->blockBoundingRect(b);
            if (br.top() > bottom) {
                break;
            }
            QTextLayout *tl = b.layout();
            // The space the block takes up. blockBoundingRect() leaves out
            // the margins and what the line height adds around the text.
            const QTextBlockFormat bf = b.blockFormat();
            const qreal boxTop = std::max<qreal>(0, br.top() - bf.topMargin());
            qreal textBottom = br.bottom();
            if (tl && tl->lineCount() > 0) {
                const QTextLine last = tl->lineAt(tl->lineCount() - 1);
                textBottom = br.top() + last.y() + last.height();
            }
            const bool bare = onlyFiles(ln);
            if (bare && li.list == L::None)
                textBottom = br.top() + 1;
            const RowLayout *row = rowOf(ln);
            if (tableOf(ln) != table) {
                closeUpright(false);
                table = tableOf(ln);
                upright = QList<qreal>(table ? table->x.size() : 0, kNone);
            }
            if (row && row->mode == HiddenRow) {
                textBottom = br.top() + 1;
            } else if (row) {
                if (row->mode == DrawnRow)
                    textBottom = br.top() + row->height;
                const qreal padY = kTablePadY * m_scale, padX = kTablePadX * m_scale;
                const qreal rowTop = std::round(br.top() - padY) - 1, rowBottom = std::round(textBottom + padY) - 1;
                const qreal x0 = std::round(table->left), x1 = std::round(table->left + table->x.last());
                if (upright[0] <= kNone)
                    grid.lines.append(QRectF(x0, rowTop, x1 - x0, 1));
                if (row->mode == SourceRow)
                    closeUpright(true); // it isn't in columns
                for (qsizetype c = 0; c < upright.size(); ++c)
                    if (upright[c] <= kNone && (row->mode != SourceRow || c == 0 || c == upright.size() - 1))
                        upright[c] = rowTop;
                tableBottom = rowBottom;
                grid.lines.append(QRectF(x0, rowBottom, x1 - x0, 1));
                SeenRow seen{rowTop, rowBottom, ln, {}};
                for (qsizetype c = 0; row->mode == DrawnRow && c < row->cells.size(); ++c) {
                    const qreal width = table->x[c + 1] - table->x[c] - 2 * padX;
                    const int align = table->aligns.value(c);
                    const quint64 id = qHashMulti(size_t(m_formatRun), row->textKey, c, width, align);
                    std::shared_ptr<DrawnCell> cell = m_drawnCells.value(id);
                    if (!cell)
                        cell = layoutCell(b, row->cells[c], width, align);
                    drawnCells.insert(id, cell);
                    seen.cells.append(cell);
                    grid.cells.append({QPointF(table->left + table->x[c] + padX, br.top()), cell});
                }
                seenRows.append(seen);
            }
            const qreal boxBottom = textBottom + bf.bottomMargin();

            // Background groups.
            int gk = 0;
            QColor gc;
            if (m_mode != 1 && (li.kind == K::Code || li.kind == K::Fence)) {
                gk = 1;
                gc = m_codeBg;
            } else if (m_mode != 1 && (li.kind == K::Fm || li.kind == K::FmFence)) {
                gk = 2;
                gc = m_codeBg;
            } else if (m_mode != 1 && (li.flags & F::Callout)) {
                gk = 3;
                QColor c = calloutColor(li.level);
                c.setAlpha(26);
                gc = c;
            }
            const bool startsNew = (li.flags & (F::BlockFirst | F::CalloutHead)) != 0;
            if (gk != grp.kind || startsNew || gc != grp.color)
                closeGroup();
            if (gk) {
                if (grp.y0 < 0) {
                    grp.y0 = boxTop;
                    grp.kind = gk;
                    grp.color = gc;
                }
                grp.y1 = boxBottom;
            }

            // Quote bars (not for callouts).
            const int depth = (li.flags & F::Callout) || m_mode == 1 ? 0 : std::min<int>(li.quote, 8);
            for (int d = 0; d < 8; ++d) {
                if (d < depth) {
                    if (barY0[d] < 0) {
                        barY0[d] = boxTop;
                        barX[d] = int(d * kQuoteIndent * m_scale);
                    }
                    barY1[d] = boxBottom;
                } else {
                    closeBar(d);
                }
            }

            if (m_mode == 1 || !tl || tl->lineCount() == 0)
                continue;
            const QTextLine first = tl->lineAt(0);
            const qreal lineTop = br.top() + first.y();
            const qreal mid = lineTop + first.ascent() - xh / 2;

            QList<Placed> placed;
            const qreal filesLeft = bf.leftMargin() + embedIndent(b);
            if (placeEmbeds(ln, m_textWidth - filesLeft - bf.rightMargin(), &placed) > 0) {
                const qreal y = bare && li.list != L::None ? br.top() : textBottom + kEmbedGap * m_scale / 2;
                for (const Placed &p : std::as_const(placed)) {
                    const QString target = fromRust(p.embed->target);
                    const QString section = target.contains(QLatin1Char('#')) ? target.section(QLatin1Char('#'), 1) : QString();
                    const QString id = embedId(p.embed->wiki, p.embed->target);
                    files.append({
                        {QStringLiteral("kind"), p.file->kind},
                        {QStringLiteral("x"), filesLeft + p.rect.x()},
                        {QStringLiteral("y"), y + p.rect.y()},
                        {QStringLiteral("w"), p.rect.width()},
                        {QStringLiteral("h"), p.rect.height()},
                        {QStringLiteral("id"), id},
                        {QStringLiteral("source"), p.file->source},
                        {QStringLiteral("turned"), p.file->turned},
                        {QStringLiteral("path"), p.file->path},
                        {QStringLiteral("section"), p.embed->wiki ? section : QUrl::fromPercentEncoding(section.toUtf8())},
                        {QStringLiteral("name"), p.file->kind == 2 ? QFileInfo(p.file->path).completeBaseName() : QFileInfo(p.file->path).fileName()},
                        {QStringLiteral("start"), b.position() + int(p.embed->start)},
                        {QStringLiteral("end"), b.position() + int(p.embed->end)},
                    });
                }
            }

            if (li.list == L::Bullet) {
                const qreal x0 = first.cursorToX(li.marker_start);
                const qreal x1 = first.cursorToX(li.marker_start + 1);
                QVariantMap m;
                m[QStringLiteral("x")] = br.left() + (x0 + x1) / 2;
                m[QStringLiteral("y")] = mid;
                bullets.append(m);
            } else if (li.list == L::Task || li.list == L::TaskDone) {
                const int box = std::max<int>(li.marker_start, b.text().indexOf(QLatin1Char('['), li.marker_start));
                QVariantMap m;
                m[QStringLiteral("x")] = br.left() + first.cursorToX(box);
                m[QStringLiteral("y")] = mid;
                m[QStringLiteral("checked")] = li.list == L::TaskDone;
                m[QStringLiteral("pos")] = b.position();
                tasks.append(m);
            }
            if (li.flags & F::CalloutHead) {
                const CalloutHit c = m_engine->callout_at(size_t(b.position()));
                const bool untitled = !c.titled && revealKey(ln) == 0;
                // A line with nothing but collapsed markup has a tiny font of
                // its own; text sits at the bottom of a line.
                const qreal base = untitled ? lineTop + first.height() - fm.descent() : lineTop + first.ascent();
                const rust::String title = untitled ? callout_title(c.name) : rust::String();
                heads.append(QVariantMap{
                    {QStringLiteral("x"), br.left() + first.cursorToX(0)},
                    {QStringLiteral("y"), base - fm.capHeight() / 2},
                    {QStringLiteral("base"), base},
                    {QStringLiteral("slot"), iconSlot()},
                    {QStringLiteral("icon"), calloutIcon(li.level)},
                    {QStringLiteral("color"), calloutColor(li.level)},
                    {QStringLiteral("title"), QString::fromUtf8(title.data(), qsizetype(title.size()))},
                });
            }
            const bool mayReveal = m_mode == 0 && ln >= m_revealLine && ln <= m_revealLine2;
            for (uint32_t i = li.seg_start; i < li.seg_start + li.seg_count; ++i) {
                const Seg &s = segs[i];
                if (!(s.style & St::Numbered) || (mayReveal && segRevealed(li, s)) || (row && row->mode == DrawnRow))
                    continue;
                const QTextLine at = tl->lineForTextPosition(int(s.start));
                if (!at.isValid())
                    continue;
                const bool def = s.style & St::NumberDef;
                const qreal px = li.kind == K::Heading ? m_fontPx * kHSize[std::clamp<int>(li.level, 1, 6)] : m_fontPx;
                const QString n = QString::number((s.style >> St::NumberShift) & St::NumberMax);
                notes.append(QVariantMap{
                    {QStringLiteral("x"), br.left() + at.cursorToX(int(s.start)) + (def ? 0 : px * 0.06)},
                    // Raised so that its top is level with that of the capitals.
                    {QStringLiteral("base"), br.top() + at.y() + at.ascent() - (def ? 0 : px * 0.28)},
                    {QStringLiteral("px"), int(numberPx(px, def))},
                    {QStringLiteral("text"), def ? n + QLatin1Char('.') : n},
                    {QStringLiteral("def"), def},
                });
            }
            if (li.kind == K::Hr && revealKey(ln) == 0) {
                QVariantMap m;
                m[QStringLiteral("y")] = (br.top() + textBottom) / 2;
                rules.append(m);
            }
        }
        closeGroup();
        closeUpright(false);
        for (int d = 0; d < 8; ++d)
            closeBar(d);
        Q_UNUSED(width);
    }
    m_bullets = bullets;
    m_tasks = tasks;
    m_blocks = blocks;
    m_bars = bars;
    m_rules = rules;
    m_heads = heads;
    m_notes = notes;
    emit decorationsChanged();
    setEmbeds(files);
    m_seenRows = seenRows;
    m_drawnCells = drawnCells;
    if (grid != m_tableDrawing) {
        m_tableDrawing = grid;
        emit tablesChanged();
    }
}

// ---------------------------------------------------------------- tables

const MdEditor::TableLayout *MdEditor::tableOf(int line) const
{
    auto it = std::upper_bound(m_tables.cbegin(), m_tables.cend(), line, [](int l, const TableLayout &t) { return l < t.first; });
    if (it == m_tables.cbegin())
        return nullptr;
    --it;
    return line < it->first + it->rows.size() ? &*it : nullptr;
}

const MdEditor::RowLayout *MdEditor::rowOf(int line) const
{
    const TableLayout *t = tableOf(line);
    return t ? &t->rows[line - t->first] : nullptr;
}

std::pair<qreal, qreal> MdEditor::tableInsets(const QTextBlock &block) const
{
    const auto lines = m_engine->lines();
    const LineInfo &li = lines[size_t(block.blockNumber())];
    qreal left = leadingSpace(block), right = 0;
    if (li.quote > 0 && (li.flags & F::Callout)) {
        left += (kCalloutPadL + (li.quote - 1) * kQuoteIndent) * m_scale;
        right += kCalloutPad * m_scale;
    } else {
        left += li.quote * kQuoteIndent * m_scale;
    }
    return {left, right};
}

std::shared_ptr<MdEditor::DrawnCell> MdEditor::layoutCell(const QTextBlock &block, std::pair<int, int> cell, qreal width, int align) const
{
    auto out = std::make_shared<DrawnCell>();
    const QString line = block.text();
    QString text;
    QList<QTextLayout::FormatRange> formats;
    qreal extra = 0;
    auto add = [&](int from, int to) {
        for (int i = from; i < to; ++i) {
            text += line[i];
            out->pos.append(i);
        }
    };
    int at = cell.first;
    for (const StyledRange &r : styledRanges(block.blockNumber(), block)) {
        const int a = std::max(r.start, at), b = std::min(r.start + r.length, cell.second);
        if (a >= b)
            continue;
        add(at, a);
        at = b;
        const int start = int(text.size());
        if (!r.hidden) {
            add(a, b);
            formats.append({start, b - a, r.format});
        } else if (r.style & St::Numbered) {
            // A footnote's number; see Decorations.qml.
            const QString n = QString::number((r.style >> St::NumberShift) & St::NumberMax);
            for (const QChar c : n) {
                text += c;
                out->pos.append(a);
            }
            QTextCharFormat f;
            f.setForeground(m_link);
            f.setProperty(QTextFormat::FontPixelSize, int(numberPx(m_fontPx, false)));
            formats.append({start, int(n.size()), f});
            extra += m_fontPx * 0.15;
        }
    }
    add(at, cell.second);
    out->pos.append(cell.second);

    QTextLayout &l = out->layout;
    l.setText(text);
    l.setFont(m_doc->defaultFont());
    l.setFormats(formats);
    QTextOption option = m_doc->defaultTextOption();
    option.setUseDesignMetrics(m_doc->useDesignMetrics());
    option.setWrapMode(width > 0 ? QTextOption::WrapAtWordBoundaryOrAnywhere : QTextOption::NoWrap);
    option.setAlignment(Qt::AlignLeft);
    l.setTextOption(option);
    l.setCacheEnabled(true);
    const qreal pitch = kLineHeight * m_fontPx;
    l.beginLayout();
    for (QTextLine tl = l.createLine(); tl.isValid(); tl = l.createLine()) {
        tl.setLineWidth(width > 0 ? width : 1e6);
        const qreal room = width > 0 ? std::max<qreal>(0, width - tl.naturalTextWidth()) : 0;
        const qreal h = std::max(pitch, tl.height());
        // Text sits at the bottom of a line, like in the TextEdit.
        tl.setPosition(QPointF(align == 3 ? room : align == 2 ? room / 2 : 0, out->height + h - tl.height()));
        out->height += h;
    }
    l.endLayout();
    if (width <= 0) // only to measure it; with the spaces at its end
        out->height = l.lineCount() > 0 ? l.lineAt(0).cursorToX(int(text.size())) + extra : 0;
    return out;
}

void MdEditor::layoutTables()
{
    const bool had = !m_tables.isEmpty();
    m_tables.clear();
    const auto tables = m_engine->tables();
    if (m_mode == 1 || tables.empty()) {
        if (had)
            emit tablesChanged();
        return;
    }
    const auto lines = m_engine->lines();
    const auto rows = m_engine->table_rows();
    const auto cells = m_engine->cells();
    const qreal padX = kTablePadX * m_scale;
    const QFont font = m_doc->defaultFont();
    const QFontMetricsF fm(font);
    QFont tiny = font;
    tiny.setPixelSize(1);
    const QFontMetricsF tinyFm(tiny);
    for (const Table &t : tables) {
        TableLayout out;
        out.first = int(t.first);
        for (const uint8_t a : t.aligns)
            out.aligns.append(a);
        const int cols = int(t.cols);
        QTextBlock b = m_doc->findBlockByNumber(out.first);
        const auto [left, right] = tableInsets(b);
        out.left = left;
        QList<qreal> widths(cols, 1.5 * m_fontPx), words = widths;
        for (uint32_t r = 0; r < t.rows; ++r, b = b.next()) {
            const int line = out.first + int(r);
            const LineInfo &li = lines[size_t(line)];
            const TableRow &tr = rows[t.row_start + r];
            RowLayout row;
            const bool cursorIn = m_mode == 0 && line >= m_revealLine && line <= m_revealLine2;
            if (li.kind == K::TableDelim) {
                // Not for a selection that goes across it.
                row.mode = cursorIn && m_revealA == m_revealB ? SourceRow : HiddenRow;
                row.key = 0x5bd1e995u * (row.mode + 1);
                out.rows.append(row);
                continue;
            }
            row.mode = cursorIn ? SourceRow : DrawnRow; // unless it fits
            const QString text = b.text();
            for (uint32_t c = 0; c < tr.cells; ++c) {
                const Cell &cell = cells[tr.cell_start + c];
                int end = int(cell.end);
                // Spaces count while they are being typed.
                const int typed = m_typedSpace - int(li.start);
                if (m_typedSpace >= 0 && typed > end && typed <= text.size() && QStringView(text).mid(end, typed - end).trimmed().isEmpty())
                    end = typed;
                row.cells.append({int(cell.start), end});
            }
            row.textKey = quint32(qHashMulti(size_t(m_formatRun), text, li.hash, revealKey(line), m_typedSpace < 0 ? 0 : m_typedSpace - int(li.start)));
            auto *bd = static_cast<BlockData *>(b.userData());
            if (!bd) {
                bd = new BlockData;
                b.setUserData(bd);
            }
            if (bd->cellsKey != row.textKey || bd->cellWidths.size() != row.cells.size()) {
                bd->cellsKey = row.textKey;
                bd->cellWidths.clear();
                bd->wordWidths.clear();
                const bool plain = !(li.flags & F::TableHead) && li.quote == 0;
                for (const auto &cell : std::as_const(row.cells)) {
                    const auto segs = m_engine->segs();
                    const bool styled = !plain || std::any_of(segs.data() + li.seg_start, segs.data() + li.seg_start + li.seg_count, [&](const Seg &s) {
                        return int(s.start) < cell.second && int(s.start + s.len) > cell.first;
                    });
                    const QString plainText = text.mid(cell.first, cell.second - cell.first);
                    const qreal width = styled ? layoutCell(b, cell, 0, 0)->height : fm.horizontalAdvance(plainText);
                    bd->cellWidths.append(width);
                    QStringView longest;
                    for (const QStringView word : QStringView(plainText).split(QLatin1Char(' ')))
                        if (word.size() > longest.size())
                            longest = word;
                    bd->wordWidths.append(longest.size() == plainText.size() ? width : std::min(width, fm.horizontalAdvance(longest.toString()) * (styled ? 1.1 : 1)));
                }
            }
            row.widths = bd->cellWidths;
            for (qsizetype c = 0; c < row.widths.size(); ++c) {
                widths[c] = std::max(widths[c], std::ceil(row.widths[c]) + 1);
                words[c] = std::max(words[c], std::ceil(bd->wordWidths[c]) + 1);
            }
            out.rows.append(row);
        }
        // Narrow columns get what they need, the others share the rest, but
        // words stay whole if there is room for that.
        qreal room = m_textWidth - left - right - 2 * padX * cols - 1;
        const qreal most = room * 0.4;
        QList<int> wide;
        for (int c = 0; c < cols; ++c)
            wide.append(c);
        for (bool again = true; again && !wide.isEmpty();) {
            again = false;
            const qreal share = room / wide.size();
            for (qsizetype i = wide.size() - 1; i >= 0; --i) {
                if (widths[wide[i]] <= share) {
                    room -= widths[wide[i]];
                    wide.removeAt(i);
                    again = true;
                }
            }
        }
        qreal needed = 0;
        for (const int c : std::as_const(wide))
            needed += std::min(words[c], most);
        for (bool again = needed <= room; again && !wide.isEmpty();) {
            again = false;
            for (qsizetype i = wide.size() - 1; i >= 0; --i) {
                const qreal word = std::min(words[wide[i]], most);
                if (word > room / wide.size()) {
                    widths[wide[i]] = word;
                    room -= word;
                    wide.removeAt(i);
                    again = true;
                }
            }
        }
        for (const int c : std::as_const(wide))
            widths[c] = std::max(2 * m_fontPx, std::floor(room / wide.size()));
        out.x.append(0);
        for (int c = 0; c < cols; ++c)
            out.x.append(out.x.last() + widths[c] + 2 * padX);

        b = m_doc->findBlockByNumber(out.first);
        for (RowLayout &row : out.rows) {
            const QTextBlock block = b;
            b = b.next();
            if (row.mode == HiddenRow || lines[size_t(block.blockNumber())].kind == K::TableDelim)
                continue;
            bool fits = true;
            for (qsizetype c = 0; c < row.cells.size(); ++c)
                fits &= row.widths[c] <= widths[c];
            if (fits) {
                row.mode = GridRow;
                const QString text = block.text();
                qreal at = 0;
                for (qsizetype c = 0; c < row.cells.size(); ++c) {
                    const int start = row.cells[c].first;
                    const bool gap = start > (c ? row.cells[c - 1].second : 0);
                    const int align = out.aligns.value(c);
                    const qreal free = widths[c] - row.widths[c];
                    // Without a pipe before it there is nothing to stretch.
                    const qreal x = gap ? out.x[c] + (align == 3 ? free : align == 2 ? std::round(free / 2) : 0) : at;
                    row.x.append(x);
                    row.pads.append(gap ? std::max<qreal>(0, x - at - tinyFm.horizontalAdvance(text[start - 1])) : 0);
                    at = x + row.widths[c];
                }
            } else if (row.mode == DrawnRow) {
                auto *bd = static_cast<BlockData *>(block.userData());
                const quint32 key = quint32(qHashMulti(size_t(row.textKey), qHashRange(widths.cbegin(), widths.cend())));
                if (bd->wrapKey != key || bd->wrapHeight <= 0) {
                    bd->wrapKey = key;
                    bd->wrapHeight = kLineHeight * m_fontPx;
                    for (qsizetype c = 0; c < row.cells.size(); ++c)
                        bd->wrapHeight = std::max(bd->wrapHeight, std::ceil(layoutCell(block, row.cells[c], widths[c], 0)->height));
                }
                row.height = bd->wrapHeight;
            }
            row.key = quint32(qHashMulti(size_t(row.mode + 1), qHashRange(row.pads.cbegin(), row.pads.cend()), row.mode == GridRow && m_typedSpace >= 0 ? row.textKey : 0));
        }
        m_tables.append(out);
    }
    if (!had)
        emit tablesChanged();
}

QVariantMap MdEditor::cellAt(qreal x, qreal y) const
{
    auto result = [](int pos, bool on) { return QVariantMap{{QStringLiteral("pos"), pos}, {QStringLiteral("on"), on}}; };
    for (const SeenRow &seen : m_seenRows) {
        if (y < seen.top || y >= seen.bottom)
            continue;
        const TableLayout *t = tableOf(seen.line);
        const RowLayout *row = rowOf(seen.line);
        const QTextBlock b = m_doc->findBlockByNumber(seen.line);
        if (!row || row->cells.isEmpty() || !b.isValid() || x < t->left || x > t->left + t->x.last())
            break;
        const qreal padX = kTablePadX * m_scale;
        qsizetype c = 0;
        while (c + 1 < row->cells.size() && x >= t->left + t->x[c + 1])
            ++c;
        if (row->mode == GridRow && c < row->x.size()) {
            const qreal from = t->left + padX + row->x[c], to = from + row->widths[c];
            const QRectF br = m_doc->documentLayout()->blockBoundingRect(b);
            if (x >= from && x <= to && y >= br.top() && y <= br.bottom())
                break; // the TextEdit knows
            const QTextLine line = b.layout()->lineCount() > 0 ? b.layout()->lineAt(0) : QTextLine();
            const int at = line.isValid() ? line.xToCursor(x - br.left()) : 0;
            return result(b.position() + (x < from ? row->cells[c].first : x > to ? row->cells[c].second : std::clamp(at, row->cells[c].first, row->cells[c].second)), false);
        }
        if (row->mode == DrawnRow && c < seen.cells.size()) {
            const DrawnCell &cell = *seen.cells[c];
            const QPointF p(x - t->left - t->x[c] - padX, y - seen.top - kTablePadY * m_scale - 1);
            int n = 0;
            while (n + 1 < cell.layout.lineCount() && p.y() >= cell.layout.lineAt(n).y() + cell.layout.lineAt(n).height())
                ++n;
            if (cell.layout.lineCount() == 0)
                return result(b.position() + row->cells[c].first, false);
            const QTextLine line = cell.layout.lineAt(n);
            const bool on = p.x() >= line.x() && p.x() <= line.x() + line.naturalTextWidth();
            // The character under the point, or the nearest place for the cursor.
            const int i = line.xToCursor(p.x(), on ? QTextLine::CursorOnCharacter : QTextLine::CursorBetweenCharacters);
            return result(b.position() + cell.pos[std::clamp<int>(i, 0, int(cell.pos.size()) - 1)], on);
        }
        break;
    }
    return result(-1, false);
}

QVariantMap MdEditor::tableAt(int pos) const
{
    const QTextBlock b = m_doc ? m_doc->findBlock(pos) : QTextBlock();
    const TableLayout *t = b.isValid() ? tableOf(b.blockNumber()) : nullptr;
    if (!t)
        return {{QStringLiteral("found"), false}, {QStringLiteral("row"), 0}, {QStringLiteral("align"), 0}};
    const RowLayout *row = rowOf(b.blockNumber());
    qsizetype c = 0;
    while (c + 1 < row->cells.size() && pos - b.position() > row->cells[c].second)
        ++c;
    return {{QStringLiteral("found"), true}, {QStringLiteral("row"), b.blockNumber() - t->first}, {QStringLiteral("align"), int(t->aligns.value(c))}};
}

void MdEditor::editTable(const QString &what)
{
    // Codes: see src/table.rs.
    static const QHash<QString, uint8_t> ops = {
        {QStringLiteral("rowAbove"), 10},    {QStringLiteral("rowBelow"), 11},  {QStringLiteral("columnLeft"), 12},
        {QStringLiteral("columnRight"), 13}, {QStringLiteral("deleteRow"), 14}, {QStringLiteral("deleteColumn"), 15},
        {QStringLiteral("left"), 16},        {QStringLiteral("center"), 17},    {QStringLiteral("right"), 18},
    };
    if (!m_doc || readOnly() || !ops.contains(what))
        return;
    applyResult(m_engine->table_edit(ops.value(what), size_t(m_cursor)));
}

int MdEditor::rowBeyond(int line, int dir) const
{
    line += dir;
    const RowLayout *row = rowOf(line);
    if (row && row->mode == HiddenRow) {
        line += dir;
        row = rowOf(line);
    }
    const QTextBlock b = m_doc->findBlockByNumber(line);
    if (!b.isValid())
        return -1;
    if (!row || row->cells.isEmpty())
        return b.position() + (dir > 0 ? 0 : b.length() - 1);
    return b.position() + (dir > 0 ? row->cells.first().first : row->cells.last().second);
}

void MdEditor::leaveGap(int from)
{
    const QTextBlock b = m_doc->findBlock(m_cursor);
    const RowLayout *row = b.isValid() ? rowOf(b.blockNumber()) : nullptr;
    if (!row || row->mode != GridRow || row->cells.isEmpty())
        return;
    const int at = m_cursor - b.position();
    qsizetype next = 0; // the cell behind the cursor
    while (next < row->cells.size() && row->cells[next].first <= at) {
        if (at <= row->cells[next].second)
            return;
        ++next;
    }
    const bool first = next == 0, last = next == row->cells.size();
    const int before = first ? 0 : row->cells[next - 1].second, behind = last ? 0 : row->cells[next].first;
    const bool sameRow = m_doc->findBlock(from) == b;
    const int old = from - b.position();
    int to = -1;
    if (last) {
        // Right goes on to the next row, End stays in this one.
        const bool step = sameRow && old == before && (at == before + 1);
        to = step ? rowBeyond(b.blockNumber(), 1) : -1;
        if (to < 0)
            to = b.position() + before;
    } else if (first) {
        const bool step = sameRow && old == behind && at == behind - 1;
        to = step ? rowBeyond(b.blockNumber(), -1) : -1;
        if (to < 0)
            to = b.position() + behind;
    } else if (sameRow) {
        to = b.position() + (at > old ? behind : before);
    } else {
        const int pipe = int(b.text().indexOf(QLatin1Char('|'), before));
        to = b.position() + (at <= pipe ? before : behind);
    }
    // The TextEdit is still busy with the key that moved the cursor.
    QMetaObject::invokeMethod(
        this,
        [this, was = m_cursor, to] {
            if (m_cursor == was && m_selStart == m_selEnd)
                emit requestSelection(to, to);
        },
        Qt::QueuedConnection);
}

bool MdEditor::moveRow(int dir)
{
    const QTextBlock b = m_doc->findBlock(m_cursor);
    const RowLayout *row = rowOf(b.blockNumber());
    if (!row || row->mode != GridRow || row->cells.isEmpty() || b.layout()->lineCount() == 0)
        return false;
    int line = b.blockNumber() + dir;
    const RowLayout *next = rowOf(line);
    if (next && next->mode == HiddenRow) {
        line += dir;
        next = rowOf(line);
        if (!next) { // nothing below the delimiter row
            const int to = rowBeyond(b.blockNumber(), dir);
            if (to >= 0)
                emit requestSelection(to, to);
            return true;
        }
    }
    if (!next || next->cells.isEmpty())
        return false;
    qsizetype c = 0;
    while (c + 1 < row->cells.size() && m_cursor - b.position() > row->cells[c].second)
        ++c;
    c = std::min(c, next->cells.size() - 1);
    const QTextBlock target = m_doc->findBlockByNumber(line);
    const auto [start, end] = next->cells[c];
    int at = start;
    if (next->mode == GridRow && target.layout()->lineCount() > 0)
        at = std::clamp(target.layout()->lineAt(0).xToCursor(b.layout()->lineAt(0).cursorToX(m_cursor - b.position())), start, end);
    emit requestSelection(target.position() + at, target.position() + at);
    return true;
}

bool MdEditor::tableKey(int key, const QString &text)
{
    if (m_mode != 0 || m_tables.isEmpty() || m_selStart != m_selEnd)
        return false;
    if (m_analyzeTimer.isActive()) {
        m_analyzeTimer.stop();
        analyzeAndFormat();
    }
    if (!rowOf(m_doc->findBlock(m_cursor).blockNumber()))
        return false;
    // Codes: see src/table.rs.
    int op = -1;
    switch (key) {
    case Qt::Key_Up:
        return moveRow(-1);
    case Qt::Key_Down:
        return moveRow(1);
    case Qt::Key_Return:
    case Qt::Key_Enter:
        op = 0;
        break;
    case Qt::Key_Tab:
        op = 1;
        break;
    case Qt::Key_Backtab:
        op = 2;
        break;
    case Qt::Key_Backspace:
        op = 3;
        break;
    case Qt::Key_Delete:
        op = 4;
        break;
    default:
        if (text == QLatin1String("|"))
            op = 5;
    }
    if (op < 0)
        return false;
    const EditResult r = m_engine->table_edit(uint8_t(op), size_t(m_cursor));
    applyResult(r);
    return r.valid;
}

// ---------------------------------------------------------------- link completion

QVariantMap MdEditor::linkQuery() const
{
    QVariantMap none{{QStringLiteral("found"), false}};
    if (!m_doc || m_mode == 2 || readOnly() || !hasFile() || m_selStart != m_selEnd)
        return none;
    const QTextBlock b = m_doc->findBlock(m_cursor);
    const QString line = b.text();
    const int at = m_cursor - b.position();
    const int open = int(line.lastIndexOf(QLatin1String("[["), at - 1));
    if (open < 0 || at - open > 300)
        return none;
    const int start = open + 2;
    const QStringView typed = QStringView(line).mid(start, at - start);
    // Past the name: an alias, a heading, or the link's end.
    for (const QChar c : typed)
        if (c == QLatin1Char(']') || c == QLatin1Char('|') || c == QLatin1Char('#') || c == QLatin1Char('['))
            return none;
    int end = at;
    while (end < line.size() && !QStringLiteral("]|#[").contains(line[end]))
        ++end;
    return {
        {QStringLiteral("found"), true},
        {QStringLiteral("start"), b.position() + start},
        {QStringLiteral("end"), b.position() + end},
        {QStringLiteral("query"), typed.toString()},
        {QStringLiteral("embed"), open > 0 && line[open - 1] == QLatin1Char('!')},
        {QStringLiteral("closed"), QStringView(line).mid(end).startsWith(QLatin1String("]]"))},
    };
}

void MdEditor::listFolder(const QString &folder)
{
    const QString base = QFileInfo(filePath()).absolutePath();
    QThreadPool::globalInstance()->start([self = QPointer<MdEditor>(this), folder, dir = QDir(base).filePath(folder)] {
        // Names and kinds only: no file status of each entry.
        QList<FolderEntry> entries;
        for (const QDirListing::DirEntry &e : QDirListing(dir, QDirListing::IteratorFlag::Default)) {
            const QString name = e.fileName();
            if (name.startsWith(QLatin1Char('.')))
                continue;
            const bool folder = e.isDir();
            const bool note = !folder && (name.endsWith(QLatin1String(".md"), Qt::CaseInsensitive) || name.endsWith(QLatin1String(".markdown"), Qt::CaseInsensitive));
            entries.append({name, folder, note});
            if (entries.size() >= 20000)
                break;
        }
        std::sort(entries.begin(), entries.end(), [](const FolderEntry &a, const FolderEntry &b) {
            return a.folder != b.folder ? a.folder : a.name.compare(b.name, Qt::CaseInsensitive) < 0;
        });
        QMetaObject::invokeMethod(
            qApp,
            [self, folder, entries] {
                if (!self)
                    return;
                self->m_folderEntries = entries;
                emit self->folderListed(folder);
            },
            Qt::QueuedConnection);
    });
}

QVariantList MdEditor::folderMatches(const QString &typed, bool files) const
{
    QVariantList first, then;
    auto item = [](const QString &label, const QString &name, bool folder, bool note) {
        return QVariantMap{{QStringLiteral("label"), label}, {QStringLiteral("name"), name}, {QStringLiteral("folder"), folder}, {QStringLiteral("note"), note}};
    };
    if (QStringLiteral("..").startsWith(typed))
        first.append(item(QStringLiteral("../"), QStringLiteral(".."), true, false));
    for (const FolderEntry &e : m_folderEntries) {
        if (!e.folder && !e.note && !files)
            continue; // links go to notes; `![[` shows any file
        QString label = e.name;
        if (e.note)
            label.truncate(label.lastIndexOf(QLatin1Char('.')));
        if (e.folder)
            label += QLatin1Char('/');
        if (label.startsWith(typed, Qt::CaseInsensitive))
            first.append(item(label, e.name, e.folder, e.note));
        else if (!typed.isEmpty() && then.size() < 60 && label.contains(typed, Qt::CaseInsensitive))
            then.append(item(label, e.name, e.folder, e.note));
        if (first.size() >= 60)
            break;
    }
    return (first + then).mid(0, 60);
}

void MdEditor::completeLink(int start, int end, const QString &text, bool closed)
{
    if (!m_doc || readOnly() || start < 0 || end < start)
        return;
    // "" is the note's own folder, after going up out of one.
    const bool folder = text.isEmpty() || text.endsWith(QLatin1Char('/'));
    EditResult r;
    r.valid = true;
    EditOp op;
    op.pos = size_t(start);
    op.remove = size_t(end - start);
    const QString insert = folder || closed ? text : text + QStringLiteral("]]");
    for (const QChar c : insert)
        op.insert.push_back(c.unicode());
    r.ops.push_back(std::move(op));
    r.cursor = r.anchor = size_t(start + text.size() + (folder ? 0 : 2));
    applyResult(r);
}

// ---------------------------------------------------------------- embeds

std::pair<const Embed *, const Embed *> MdEditor::embedsOf(int line) const
{
    const auto lines = m_engine->lines();
    if (line < 0 || size_t(line) >= lines.size() || !(lines[size_t(line)].flags & F::Embed))
        return {nullptr, nullptr};
    const auto all = m_engine->embeds();
    const Embed *end = all.data() + all.size();
    const Embed *first = std::lower_bound(all.data(), end, uint32_t(line), [](const Embed &e, uint32_t l) { return e.line < l; });
    const Embed *last = first;
    while (last != end && last->line == uint32_t(line))
        ++last;
    return {first, last};
}

const MdEditor::EmbedFile *MdEditor::shownFile(const Embed &e) const
{
    if (m_mode == 1)
        return nullptr;
    const auto it = m_embedFiles.constFind(embedId(e.wiki, e.target));
    return it == m_embedFiles.constEnd() || it->kind == 0 || (it->kind == 2 && m_nested) ? nullptr : &*it;
}

bool MdEditor::embedReplaced(int line, const Embed &e) const
{
    if (!shownFile(e))
        return false;
    if (m_mode == 2 || line < m_revealLine || line > m_revealLine2)
        return true;
    // A line of nothing but files shows all of its source or none.
    const auto lines = m_engine->lines();
    const LineInfo &li = lines[size_t(line)];
    const bool whole = li.flags & F::EmbedOnly;
    const int start = int(li.start + (whole ? 0 : e.start)), end = int(li.start + (whole ? li.len : e.end));
    return !((m_revealCursor >= start && m_revealCursor <= end) || (m_revealA < end && m_revealB > start));
}

quint32 MdEditor::embedKey(int line) const
{
    quint32 key = 0, i = 0;
    const auto [first, last] = embedsOf(line);
    for (const Embed *e = first; e != last; ++e) {
        ++i;
        if (embedReplaced(line, *e))
            key = (key ^ i) * 2654435761u + 1;
    }
    return key;
}

bool MdEditor::onlyFiles(int line) const
{
    const auto [first, last] = embedsOf(line);
    return first != last && (m_engine->lines()[size_t(line)].flags & F::EmbedOnly)
           && std::all_of(first, last, [&](const Embed &e) { return embedReplaced(line, e); });
}

qreal MdEditor::embedIndent(const QTextBlock &block) const
{
    const auto lines = m_engine->lines();
    return lines[size_t(block.blockNumber())].flags & F::Embed ? leadingSpace(block) : 0;
}

qreal MdEditor::leadingSpace(const QTextBlock &block) const
{
    const auto lines = m_engine->lines();
    if (lines[size_t(block.blockNumber())].list != L::Cont)
        return 0;
    const qreal space = QFontMetricsF(m_font).horizontalAdvance(QLatin1Char(' '));
    qreal w = 0;
    for (const QChar c : block.text()) {
        if (c == QLatin1Char('\t'))
            w = (std::floor(w / (4 * space)) + 1) * 4 * space;
        else if (c == QLatin1Char(' '))
            w += space;
        else
            break;
    }
    return w;
}

qreal MdEditor::placeEmbeds(int line, qreal width, QList<Placed> *out) const
{
    const qreal gap = kEmbedGap * m_scale;
    width = std::max<qreal>(40, width);
    qreal x = 0, y = 0, row = 0;
    const auto [first, last] = embedsOf(line);
    for (const Embed *e = first; e != last; ++e) {
        const EmbedFile *f = shownFile(*e);
        if (!f)
            continue;
        qreal w = width, h = 0;
        if (f->kind == 2) {
            h = m_noteHeights.value(embedId(e->wiki, e->target), 3 * kLineHeight * m_fontPx);
        } else {
            w = (e->width ? e->width : f->size.width()) * m_scale;
            h = e->height ? e->height * m_scale : w * f->size.height() / f->size.width();
            if (w > width) {
                h *= width / w;
                w = width;
            }
            w = std::max<qreal>(1, std::round(w));
            h = std::max<qreal>(1, std::round(h));
        }
        if (x > 0 && x + w > width) {
            x = 0;
            y += row + gap;
            row = 0;
        }
        if (out)
            out->append({e, f, QRectF(x, y, w, h)});
        x += w + gap;
        row = std::max(row, h);
    }
    return y + row;
}

void MdEditor::findEmbeds(bool again)
{
    rust::Vec<EmbedTarget> targets;
    QStringList ids;
    for (const Embed &e : m_engine->embeds()) {
        const QString id = embedId(e.wiki, e.target);
        if (ids.contains(id) || (!again && m_embedFiles.contains(id)))
            continue;
        ids.append(id);
        targets.push_back(EmbedTarget{e.wiki, e.target});
        if (!m_embedFiles.contains(id))
            m_embedFiles.insert(id, {}); // being looked for
    }
    if (ids.isEmpty())
        return;
    // Files may be anywhere in a large vault or on a slow disk.
    QThreadPool::globalInstance()->start([self = QPointer<MdEditor>(this), run = m_embedRun, note = filePath().toUtf8(), ids, targets = std::move(targets)] {
        const rust::Vec<rust::String> paths = find_embeds(rust::Str(note.constData(), size_t(note.size())), targets);
        QHash<QString, EmbedFile> files;
        for (qsizetype i = 0; i < ids.size(); ++i) {
            EmbedFile &f = files[ids[i]];
            const QString path = fromRust(paths[size_t(i)]);
            const QFileInfo info(path);
            const QString suffix = info.suffix().toLower();
            if (path.isEmpty() || !info.isFile() || suffix == QLatin1String("pdf"))
                continue;
            if (suffix == QLatin1String("md") || suffix == QLatin1String("markdown")) {
                f.kind = 2;
                f.path = path;
                continue;
            }
            QImageReader reader(path);
            if (!reader.canRead())
                continue;
            f.size = reader.size();
            f.turned = reader.transformation() & QImageIOHandler::TransformationRotate90;
            if (!f.size.isValid()) // the format doesn't tell
                f.size = reader.read().size();
            if (f.turned)
                f.size.transpose();
            if (f.size.isEmpty())
                continue;
            f.kind = 1;
            f.path = path;
            // The time makes a changed picture load again.
            QUrl url = QUrl::fromLocalFile(path);
            url.setQuery(QString::number(info.lastModified().toMSecsSinceEpoch()));
            f.source = QString::fromLatin1(url.toEncoded());
        }
        QMetaObject::invokeMethod(
            qApp,
            [self, run, files] {
                if (self && self->m_embedRun == run)
                    self->gotEmbeds(files);
            },
            Qt::QueuedConnection);
    });
}

void MdEditor::gotEmbeds(const QHash<QString, EmbedFile> &files)
{
    bool any = false;
    for (auto it = files.cbegin(); it != files.cend(); ++it) {
        EmbedFile &f = m_embedFiles[it.key()];
        any |= f != *it;
        f = *it;
    }
    if (any)
        layoutEmbeds();
}

void MdEditor::refreshEmbeds()
{
    if (!m_embedFiles.isEmpty())
        findEmbeds(true);
}

void MdEditor::forgetEmbeds()
{
    ++m_embedRun;
    m_embedFiles.clear();
    m_noteHeights.clear();
}

void MdEditor::setNoteHeight(const QString &id, qreal height)
{
    height = std::ceil(height);
    if (height <= 0 || m_noteHeights.value(id) == height)
        return;
    m_noteHeights[id] = height;
    m_embedTimer.start(); // several notes may report at once
}

void MdEditor::layoutEmbeds()
{
    if (!m_doc)
        return;
    QAbstractTextDocumentLayout *lay = m_doc->documentLayout();
    QTextBlock seen;
    qreal before = 0;
    if (m_vpTop > 0) {
        seen = blockAt(m_vpTop);
        before = lay->blockBoundingRect(seen).top();
    }
    m_makingRoom = true;
    applyLayoutFormats(false);
    m_blockFmtTimer.stop();
    applyBlockFormats();
    m_makingRoom = false;
    scheduleDecorations();
    if (seen.isValid()) {
        const qreal dy = lay->blockBoundingRect(seen).top() - before;
        if (std::abs(dy) > 0.5)
            emit contentShifted(dy);
    }
}

void MdEditor::setEmbeds(const QList<QVariantMap> &shown)
{
    // What is drawn for an embed loads a file, so it has to stay with it while
    // others come and go.
    const QString idKey = QStringLiteral("id");
    QVariantList places(m_embeds.size(), QVariantMap());
    QList<QVariantMap> added;
    auto isFree = [&](qsizetype i) { return places[i].toMap().isEmpty(); };
    for (const QVariantMap &m : shown) {
        qsizetype i = 0;
        while (i < places.size() && !(isFree(i) && m_embeds[i].toMap().value(idKey) == m.value(idKey)))
            ++i;
        if (i < places.size())
            places[i] = m;
        else
            added.append(m);
    }
    qsizetype i = 0;
    for (const QVariantMap &m : std::as_const(added)) {
        while (i < places.size() && !isFree(i))
            ++i;
        if (i < places.size())
            places[i] = m;
        else
            places.append(m);
    }
    if (places == m_embeds)
        return;
    m_embeds = places;
    emit embedsChanged();
}

// ---------------------------------------------------------------- editing

void MdEditor::applyOps(const EditResult &r, bool record)
{
    if (!m_doc)
        return;
    const bool wasReplaying = m_replaying;
    m_replaying = !record;
    QTextCursor c(m_doc);
    c.beginEditBlock();
    for (const EditOp &op : r.ops) {
        c.setPosition(int(op.pos));
        if (op.remove)
            c.setPosition(int(op.pos + op.remove), QTextCursor::KeepAnchor);
        c.insertText(fromRust(op.insert));
    }
    c.endEditBlock();
    m_replaying = wasReplaying;
}

void MdEditor::applyResult(const EditResult &r)
{
    if (!r.valid)
        return;
    m_engine->begin_compound();
    applyOps(r, true);
    m_engine->end_compound();
    emit requestSelection(int(r.anchor), int(r.cursor));
}

void MdEditor::undo()
{
    EditResult r = m_engine->undo();
    if (!r.valid)
        return;
    applyOps(r, false);
    analyzeAndFormat();
    emit requestSelection(int(r.cursor), int(r.cursor));
}

void MdEditor::redo()
{
    EditResult r = m_engine->redo();
    if (!r.valid)
        return;
    applyOps(r, false);
    analyzeAndFormat();
    emit requestSelection(int(r.cursor), int(r.cursor));
}

bool MdEditor::key(int key, int modifiers, const QString &text)
{
    if (!m_doc || readOnly() || m_mode == 2)
        return false;
    const bool ctrl = modifiers & Qt::ControlModifier;
    const bool shift = modifiers & Qt::ShiftModifier;
    const bool alt = modifiers & Qt::AltModifier;
    const size_t cur = size_t(m_cursor);
    // TextEdit's anchor is whichever selection end isn't the cursor.
    const size_t anc = size_t(m_selStart == m_cursor ? m_selEnd : m_selStart);
    auto smart = [&](uint8_t op, uint16_t ch = 0) {
        EditResult r = m_engine->smart(op, cur, anc, ch, rust::Str());
        if (!r.valid)
            return false;
        applyResult(r);
        return true;
    };

    if (ctrl && !alt) {
        switch (key) {
        case Qt::Key_Z:
            shift ? redo() : undo();
            return true;
        case Qt::Key_Y:
            redo();
            return true;
        case Qt::Key_B:
            return smart(5);
        case Qt::Key_I:
            return smart(6);
        case Qt::Key_K:
            return smart(10);
        case Qt::Key_L:
            return smart(12);
        case Qt::Key_Return:
        case Qt::Key_Enter:
            smart(13);
            return true;
        case Qt::Key_V:
            if (shift)
                return false;
            paste();
            return true;
        default:
            return false;
        }
    }
    if (alt)
        return false;
    if (!((key == Qt::Key_Up || key == Qt::Key_Down) && shift) && tableKey(key, text))
        return true;
    switch (key) {
    case Qt::Key_Return:
    case Qt::Key_Enter:
        if (smart(0))
            return true;
        {
            // Plain newline. Shift+Enter would insert U+2028 otherwise.
            EditResult r;
            r.valid = true;
            const size_t a = std::min(cur, anc), b = std::max(cur, anc);
            EditOp op;
            op.pos = a;
            op.remove = b - a;
            op.insert.push_back(uint16_t('\n'));
            r.ops.push_back(std::move(op));
            r.cursor = r.anchor = a + 1;
            applyResult(r);
        }
        return true;
    case Qt::Key_Tab:
        return smart(1);
    case Qt::Key_Backtab:
        return smart(2);
    case Qt::Key_Backspace:
        return smart(3);
    case Qt::Key_Insert:
        if (shift) {
            paste();
            return true;
        }
        return false;
    default:
        break;
    }
    if (text.size() == 1) {
        const QChar ch = text.at(0);
        if (QStringLiteral("([{)]}*_~=`$").contains(ch))
            return smart(4, ch.unicode());
    }
    return false;
}

void MdEditor::paste()
{
    if (!m_doc || readOnly())
        return;
    QString clip = QGuiApplication::clipboard()->text();
    if (m_mode == 0 && rowOf(m_doc->findBlock(m_selStart).blockNumber()) && m_doc->findBlock(m_selStart) == m_doc->findBlock(m_selEnd)) {
        // A cell is one line, and a pipe would end it.
        static const QRegularExpression pipe(QStringLiteral("(?<!\\\\)\\|"));
        clip = clip.trimmed().replace(QRegularExpression(QStringLiteral("\\s*\\n\\s*")), QStringLiteral(" ")).replace(pipe, QStringLiteral("\\|"));
    }
    if (clip.isEmpty())
        return;
    const size_t cur = size_t(m_cursor);
    const size_t anc = size_t(m_selStart == m_cursor ? m_selEnd : m_selStart);
    const QByteArray utf8 = clip.toUtf8();
    EditResult r = m_engine->smart(11, cur, anc, 0, rust::Str(utf8.constData(), size_t(utf8.size())));
    applyResult(r);
}

void MdEditor::toggleTaskAt(int pos)
{
    if (readOnly())
        return;
    EditResult r = m_engine->smart(13, size_t(pos), size_t(pos), 0, rust::Str());
    if (!r.valid)
        return;
    m_engine->begin_compound();
    applyOps(r, true);
    m_engine->end_compound();
}

bool MdEditor::insertMarkup(const QString &kind, const QString &arg)
{
    if (!m_doc || readOnly())
        return false;
    // Codes: see src/engine.rs.
    static const QHash<QString, uint8_t> ops = {
        {QStringLiteral("link"), 10},     {QStringLiteral("wrap"), 14},     {QStringLiteral("line"), 15},
        {QStringLiteral("inline"), 16},   {QStringLiteral("block"), 17},    {QStringLiteral("newblock"), 18},
        {QStringLiteral("footnote"), 19}, {QStringLiteral("frontmatter"), 20},
    };
    const auto op = ops.constFind(kind);
    if (op == ops.constEnd())
        return false;
    const size_t anc = size_t(m_selStart == m_cursor ? m_selEnd : m_selStart);
    const QByteArray utf8 = arg.toUtf8();
    const EditResult r = m_engine->smart(*op, size_t(m_cursor), anc, 0, rust::Str(utf8.constData(), size_t(utf8.size())));
    applyResult(r);
    return r.valid;
}

void MdEditor::flushLayout()
{
    applyTheme();
    m_blockFmtTimer.stop();
    applyBlockFormats();
}

QVariantMap MdEditor::linkAt(int pos) const
{
    const LinkHit h = m_engine->link_at(size_t(std::max(0, pos)));
    QVariantMap m;
    m[QStringLiteral("found")] = h.found;
    m[QStringLiteral("wiki")] = h.wiki;
    m[QStringLiteral("embed")] = h.embed;
    m[QStringLiteral("start")] = int(h.start);
    m[QStringLiteral("end")] = int(h.end);
    m[QStringLiteral("resolved")] = QString::fromUtf8(h.resolved.data(), qsizetype(h.resolved.size()));
    m[QStringLiteral("target")] = QString::fromUtf8(h.target.data(), qsizetype(h.target.size()));
    return m;
}

QVariantMap MdEditor::linkInfo(int pos) const
{
    const LinkInfo l = m_engine->link_info(size_t(std::max(0, pos)));
    return {
        {QStringLiteral("found"), l.found},
        {QStringLiteral("start"), int(l.start)},
        {QStringLiteral("end"), int(l.end)},
        {QStringLiteral("wiki"), l.wiki},
        {QStringLiteral("editable"), l.editable},
        {QStringLiteral("plain"), l.plain},
        {QStringLiteral("text"), QString::fromUtf8(l.text.data(), qsizetype(l.text.size()))},
        {QStringLiteral("target"), QString::fromUtf8(l.target.data(), qsizetype(l.target.size()))},
    };
}

void MdEditor::replaceQuietly(int start, int end, const QString &text)
{
    if (readOnly() || !m_doc)
        return;
    const int newEnd = start + int(text.size());
    auto moved = [&](int p) { return p >= end ? p + newEnd - end : p > start ? newEnd : p; };
    EditResult r;
    r.valid = true;
    EditOp op;
    op.pos = size_t(start);
    op.remove = size_t(end - start);
    for (QChar ch : text)
        op.insert.push_back(ch.unicode());
    r.ops.push_back(std::move(op));
    r.cursor = size_t(moved(m_cursor));
    r.anchor = size_t(moved(m_selStart == m_cursor ? m_selEnd : m_selStart));
    applyResult(r);
    // Rendered right away, even if the cursor touches it.
    if (m_cursor >= start && m_cursor <= newEnd && m_selStart == m_selEnd) {
        m_quietPos = m_cursor;
        updateReveal();
    }
}

void MdEditor::setLink(int pos, const QString &text, const QString &target)
{
    const LinkInfo l = m_engine->link_info(size_t(std::max(0, pos)));
    if (!l.editable)
        return;
    const QByteArray t = text.toUtf8(), d = target.toUtf8();
    const rust::String src = m_engine->link_source(size_t(pos), rust::Str(t.constData(), size_t(t.size())),
                                                   rust::Str(d.constData(), size_t(d.size())));
    replaceQuietly(int(l.start), int(l.end), QString::fromUtf8(src.data(), qsizetype(src.size())));
}

void MdEditor::removeLink(int pos)
{
    const LinkInfo l = m_engine->link_info(size_t(std::max(0, pos)));
    if (l.editable)
        replaceQuietly(int(l.start), int(l.end), QString::fromUtf8(l.text.data(), qsizetype(l.text.size())));
}

void MdEditor::addLink(int start, int end, const QString &text, const QString &target)
{
    const QByteArray t = text.toUtf8(), d = target.toUtf8();
    const rust::String src = m_engine->new_link_source(rust::Str(t.constData(), size_t(t.size())),
                                                       rust::Str(d.constData(), size_t(d.size())));
    const QString link = QString::fromUtf8(src.data(), qsizetype(src.size()));
    // The cursor goes behind the new link, ready to type on.
    emit requestSelection(end, end);
    replaceQuietly(start, end, link);
}

QVariantMap MdEditor::footnoteAt(int pos) const
{
    const FootnoteHit f = m_engine->footnote_at(size_t(std::max(0, pos)));
    return {
        {QStringLiteral("found"), f.found},
        {QStringLiteral("def"), f.def},
        {QStringLiteral("start"), int(f.start)},
        {QStringLiteral("end"), int(f.end)},
        {QStringLiteral("target"), int(f.target)},
        {QStringLiteral("text"), QString::fromUtf8(f.text.data(), qsizetype(f.text.size()))},
    };
}

QVariantList MdEditor::markupAt(int pos) const
{
    QVariantList out;
    if (!m_doc)
        return out;
    const auto lines = m_engine->lines();
    const auto segs = m_engine->segs();
    const int line = m_doc->findBlock(pos).blockNumber();
    if (line < 0 || size_t(line) >= lines.size())
        return out;
    // Markup that hides: `**`, `[`, and a link's `(url)` or `target|`.
    auto marker = [](const Seg &s) { return (s.style & (St::Marker | St::Url)) && (s.style & St::Collapse); };
    auto ownedBy = [](const LineInfo &l, const Seg &s, int a, int b) {
        return int(l.start) + s.reveal_start == a && int(l.start) + s.reveal_end == b;
    };
    // The markers of an element collapse together: they share its range.
    QList<std::pair<int, int>> elements;
    const LineInfo &li = lines[size_t(line)];
    for (uint32_t i = li.seg_start; i < li.seg_start + li.seg_count; ++i) {
        const Seg &s = segs[i];
        const std::pair<int, int> e{int(li.start) + s.reveal_start, int(li.start) + s.reveal_end};
        if (marker(s) && e.first <= pos && pos <= e.second && !elements.contains(e))
            elements.append(e);
    }
    std::sort(elements.begin(), elements.end(), [](auto a, auto b) { return a.second - a.first < b.second - b.first; });
    for (const auto &[a, b] : std::as_const(elements)) {
        // The text starts behind the markers at the element's start (`**`,
        // `[[target|`) and ends before those at its end (`**`, `](url)`).
        // Markers of elements inside it that touch those count too.
        int from = -1, to = -1;
        const LineInfo &l0 = lines[size_t(m_doc->findBlock(a).blockNumber())];
        for (uint32_t i = l0.seg_start; i < l0.seg_start + l0.seg_count; ++i) {
            const Seg &s = segs[i];
            const int start = int(l0.start + s.start);
            if (from < 0 ? start == a && marker(s) && ownedBy(l0, s, a, b) : start == from && marker(s))
                from = start + int(s.len);
        }
        const LineInfo &l1 = lines[size_t(m_doc->findBlock(b).blockNumber())];
        for (uint32_t i = l1.seg_start + l1.seg_count; i-- > l1.seg_start;) {
            const Seg &s = segs[i];
            const int end = int(l1.start + s.start + s.len);
            if (to < 0 ? end == b && marker(s) && ownedBy(l1, s, a, b) : end == to && marker(s))
                to = end - int(s.len);
        }
        // A heading's `# ` has nothing at the end; a fence line is one marker.
        if (from < 0 || to < 0 || from > to)
            continue;
        const QVariantMap r{{QStringLiteral("start"), from}, {QStringLiteral("end"), to}};
        if (!out.contains(r))
            out.append(r);
    }
    return out;
}

QVariantMap MdEditor::calloutAt(int pos) const
{
    const CalloutHit c = m_engine->callout_at(size_t(std::max(0, pos)));
    return {
        {QStringLiteral("found"), c.found},
        {QStringLiteral("start"), int(c.start)},
        {QStringLiteral("end"), int(c.end)},
        {QStringLiteral("name"), QString::fromUtf8(c.name.data(), qsizetype(c.name.size()))},
        {QStringLiteral("kind"), int(c.kind)},
        {QStringLiteral("source"), c.found && (m_mode == 1 || revealKey(int(c.line)) != 0)},
    };
}

void MdEditor::setCallout(int pos, const QString &name)
{
    if (!m_doc || readOnly())
        return;
    const QByteArray n = name.toUtf8();
    const size_t anc = size_t(m_selStart == m_cursor ? m_selEnd : m_selStart);
    applyResult(m_engine->set_callout(size_t(std::max(0, pos)), rust::Str(n.constData(), size_t(n.size())), size_t(m_cursor), anc));
}

QVariantList MdEditor::calloutTypes()
{
    QVariantList out;
    int last = 0;
    for (const CalloutType &t : callout_types()) {
        out.append(QVariantMap{
            {QStringLiteral("name"), QString::fromUtf8(t.name.data(), qsizetype(t.name.size()))},
            {QStringLiteral("kind"), int(t.kind)},
            {QStringLiteral("color"), calloutColor(t.kind)},
            {QStringLiteral("icon"), calloutIcon(t.kind)},
            {QStringLiteral("alias"), t.kind == last},
        });
        last = t.kind;
    }
    return out;
}

void MdEditor::copyText(const QString &text) const
{
    QGuiApplication::clipboard()->setText(text);
}

QString MdEditor::clipboardUrl() const
{
    const QString t = QGuiApplication::clipboard()->text().trimmed();
    const bool url = t.startsWith(QLatin1String("https://")) || t.startsWith(QLatin1String("http://"));
    return url && t.size() < 4000 && !t.contains(QLatin1Char(' ')) && !t.contains(QLatin1Char('\n')) ? t : QString();
}

QVariantList MdEditor::headings() const
{
    QVariantList out;
    for (const HeadingItem &h : m_engine->headings()) {
        QVariantMap m;
        m[QStringLiteral("level")] = int(h.level);
        m[QStringLiteral("line")] = int(h.line);
        m[QStringLiteral("text")] = QString::fromUtf8(h.text.data(), qsizetype(h.text.size()));
        m[QStringLiteral("position")] = lineStart(int(h.line));
        out.append(m);
    }
    return out;
}

int MdEditor::lineStart(int line) const
{
    if (!m_doc)
        return 0;
    const QTextBlock b = m_doc->findBlockByNumber(line);
    return b.isValid() ? b.position() : 0;
}

QVariantMap MdEditor::find(const QString &needle, int from, bool backwards, bool caseSensitive) const
{
    QVariantMap m;
    m[QStringLiteral("start")] = -1;
    if (needle.isEmpty() || !m_doc)
        return m;
    const QString t = fullText();
    const Qt::CaseSensitivity cs = caseSensitive ? Qt::CaseSensitive : Qt::CaseInsensitive;
    int i = backwards ? t.lastIndexOf(needle, std::max(0, from - 1), cs) : t.indexOf(needle, from, cs);
    if (i < 0) // wrap around
        i = backwards ? t.lastIndexOf(needle, -1, cs) : t.indexOf(needle, 0, cs);
    if (i >= 0) {
        m[QStringLiteral("start")] = i;
        m[QStringLiteral("end")] = i + int(needle.size());
    }
    return m;
}

void MdEditor::replaceRange(int start, int end, const QString &text)
{
    if (readOnly())
        return;
    EditResult r;
    r.valid = true;
    EditOp op;
    op.pos = size_t(start);
    op.remove = size_t(end - start);
    for (QChar ch : text)
        op.insert.push_back(ch.unicode());
    r.ops.push_back(std::move(op));
    r.cursor = r.anchor = size_t(start + text.size());
    applyResult(r);
}

int MdEditor::replaceAll(const QString &needle, const QString &text, bool caseSensitive)
{
    if (needle.isEmpty() || readOnly() || !m_doc)
        return 0;
    const QString t = fullText();
    const Qt::CaseSensitivity cs = caseSensitive ? Qt::CaseSensitive : Qt::CaseInsensitive;
    EditResult r;
    r.valid = true;
    int shift = 0, n = 0;
    for (int i = t.indexOf(needle, 0, cs); i >= 0; i = t.indexOf(needle, i + int(needle.size()), cs)) {
        EditOp op;
        op.pos = size_t(i + shift);
        op.remove = size_t(needle.size());
        for (QChar ch : text)
            op.insert.push_back(ch.unicode());
        r.ops.push_back(std::move(op));
        shift += int(text.size() - needle.size());
        ++n;
    }
    if (n) {
        r.cursor = r.anchor = size_t(std::clamp(m_cursor, 0, int(t.size() + shift)));
        applyResult(r);
    }
    return n;
}

void MdEditor::setPrefs(bool smartLists, bool pairBrackets, bool pairMarkdown, bool indentTabs, int tabSize)
{
    m_engine->set_prefs(smartLists, pairBrackets, pairMarkdown, indentTabs, uint32_t(std::max(1, tabSize)));
}

// ---------------------------------------------------------------- files

bool MdEditor::open(const QString &path)
{
    const QByteArray p = path.toUtf8();
    LoadResult r = m_engine->load(rust::Str(p.constData(), size_t(p.size())));
    if (!r.ok) {
        m_error = QString::fromUtf8(r.error.data(), qsizetype(r.error.size()));
        m_writeError = true;
        emit dirtyChanged();
        return false;
    }
    m_excerpt = false;
    showText(r.text);
    return true;
}

bool MdEditor::openEmbed(const QString &path, const QString &section)
{
    m_excerpt = true;
    m_section = section;
    const QByteArray p = path.toUtf8(), s = section.toUtf8();
    const LoadResult r = m_engine->load_embed(rust::Str(p.constData(), size_t(p.size())), rust::Str(s.constData(), size_t(s.size())));
    showText(r.text);
    m_error = fromRust(r.error);
    emit dirtyChanged();
    return r.ok;
}

void MdEditor::showText(const rust::Vec<uint16_t> &text)
{
    m_error.clear();
    m_writeError = false;
    forgetEmbeds();
    applyTheme();
    if (m_doc) {
        m_loading = true;
        m_doc->setPlainText(fromRust(text));
        m_loading = false;
        // setPlainText turns lone CRs into block breaks; keep the mirror
        // identical to what the document holds.
        const QString t = fullText();
        if (t != fromRust(text))
            m_engine->resync(toSlice(t), false, 0);
        m_revealLine = m_revealLine2 = -1;
        m_cursor = m_selStart = m_selEnd = 0;
        analyzeAndFormat();
        applyLayoutFormats(true);
        applyBlockFormats();
        decorate();
        emit requestSelection(0, 0);
    }
    m_lastDirty = false;
    watchFile();
    emit fileChanged();
    emit dirtyChanged();
}

void MdEditor::markSaved(const QString &err)
{
    m_error = err;
    m_writeError = !err.isEmpty();
    m_lastDirty = dirty();
    emit dirtyChanged();
    if (!m_writeError)
        emit saved();
}

bool MdEditor::save()
{
    m_autosaveTimer.stop();
    if (!hasFile()) {
        m_error = QStringLiteral("No file name");
        return false;
    }
    m_watcher.blockSignals(true);
    const rust::String e = m_engine->save();
    m_watcher.blockSignals(false);
    markSaved(QString::fromUtf8(e.data(), qsizetype(e.size())));
    watchFile();
    return !m_writeError;
}

bool MdEditor::saveAs(const QString &path)
{
    const QByteArray p = path.toUtf8();
    m_watcher.blockSignals(true);
    const rust::String e = m_engine->save_as(rust::Str(p.constData(), size_t(p.size())));
    m_watcher.blockSignals(false);
    markSaved(QString::fromUtf8(e.data(), qsizetype(e.size())));
    watchFile();
    emit fileChanged();
    // Looked up from another folder now.
    forgetEmbeds();
    findEmbeds(false);
    return !m_writeError;
}

void MdEditor::flush()
{
    if (hasFile() && dirty() && !readOnly())
        save();
}

QString MdEditor::suggestedPath() const
{
    const rust::String s = m_engine->untitled_path();
    return QString::fromUtf8(s.data(), qsizetype(s.size()));
}

void MdEditor::restartAutosave()
{
    if (m_autosave && hasFile() && dirty())
        m_autosaveTimer.start(m_autosaveDelay);
}

void MdEditor::watchFile()
{
    if (!m_watcher.files().isEmpty())
        m_watcher.removePaths(m_watcher.files());
    const QString p = filePath();
    if (!p.isEmpty() && QFileInfo::exists(p))
        m_watcher.addPath(p);
}

void MdEditor::onFileChanged()
{
    const uint8_t r = m_engine->check_disk();
    watchFile(); // an atomic replace drops the watch
    if (m_excerpt) {
        if (r == 1)
            openEmbed(filePath(), m_section);
        return;
    }
    if (r == 1) {
        const int keep = m_cursor;
        rust::Vec<uint16_t> t = m_engine->reload_text();
        m_loading = true;
        m_doc->setPlainText(fromRust(t));
        m_loading = false;
        const QString full = fullText();
        if (full != fromRust(t))
            m_engine->resync(toSlice(full), false, 0);
        m_revealLine = m_revealLine2 = -1;
        analyzeAndFormat();
        applyLayoutFormats(true);
        applyBlockFormats();
        const int c = std::clamp(keep, 0, m_doc->characterCount() - 1);
        emit requestSelection(c, c);
    } else if (r == 2) {
        emit externalChange(true);
    } else if (r == 3) {
        emit externalChange(false);
    }
}

void MdEditor::reloadFromDisk()
{
    const QString p = filePath();
    const int keep = m_cursor;
    open(p);
    if (m_doc) {
        const int c = std::clamp(keep, 0, m_doc->characterCount() - 1);
        emit requestSelection(c, c);
    }
}

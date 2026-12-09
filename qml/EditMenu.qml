import QtQuick
import QtQuick.Controls as QQC2
import Varbdawn

// The right-click menu of the text. On a word without a selection it acts on
// that word. Loaded on first use, like the app menu.
Item {
    id: root

    required property MdEditor md
    required property var win
    required property TextEdit edit
    readonly property alias open: menu.visible
    readonly property alias popup: menu // for --selftest

    /// Footnote or link under the pointer (see EditorWindow.hitAt).
    property var hit: null
    /// The word was selected by the right click, not by the user.
    property bool autoWord: false
    property int clicked: 0
    /// Where the cursor goes when nothing is chosen.
    property int back: 0
    property bool used: false
    readonly property bool onLink: hit !== null && hit.kind === "link"
    readonly property bool onFootnote: hit !== null && hit.kind === "footnote"
    readonly property bool canEdit: md.mode !== 2 && !md.readOnly
    property bool hasSelection: false
    /// calloutAt() of the rendered callout under the pointer, or null.
    property var callout: null
    /// tableAt() of the clicked cell.
    property var table: ({ found: false, row: 0, align: 0 })
    function editTable(what) {
        act(() => { dropWord(clicked); md.editTable(what); });
    }
    /// The cursor before the click.
    property int before: 0

    function openAt(sx, sy) {
        const p = edit.mapFromItem(null, sx, sy);
        before = edit.cursorPosition;
        hit = win.hitAt(p.x, p.y);
        clicked = hit && hit.embedded ? hit.end : win.posAt(p.x, p.y);
        table = canEdit && md.mode === 0 ? md.tableAt(clicked) : { found: false, row: 0, align: 0 };
        used = false;
        autoWord = false;
        edit.forceActiveFocus();
        const m = root.mapFromItem(null, sx, sy);
        menu.popup(m.x, m.y); // first: while it is open no markup shows or hides
        const c = md.calloutAt(clicked), line = edit.positionToRectangle(clicked);
        // positionAt() finds the nearest text, however far away.
        callout = c.found && !c.source && !md.readOnly && p.y > line.y - 16 && p.y < line.y + line.height + 16 ? c : null;
        types = callout ? md.calloutTypes().filter(t => common.includes(t.name) || t.name === c.name.toLowerCase()) : [];
        for (let i = 0; i < menu.count; i++) {
            const item = menu.itemAt(i);
            if (item.subMenu === typeMenu || item.subMenu === tableMenu) {
                item.visible = item.subMenu === typeMenu ? callout !== null : table.found;
                item.height = item.visible ? item.implicitHeight : 0;
            }
        }
        const inSelection = edit.selectionStart < edit.selectionEnd && clicked >= edit.selectionStart && clicked <= edit.selectionEnd;
        if (!inSelection) {
            back = hit ? before : clicked;
            win.pinned(() => {
                edit.cursorPosition = clicked;
                const around = edit.getText(Math.max(0, clicked - 1), clicked + 1);
                // A letter or digit of any script (no \p{L} in QML's regular expressions).
                if (!onFootnote && !(hit && hit.embedded) && /[^\s\u2028\u2029!-\/:-@\[-`{-~]/.test(around)) {
                    edit.selectWord();
                    autoWord = edit.selectedText !== "";
                }
            });
        }
        hasSelection = edit.selectedText !== "";
    }
    /// For actions that aren't about the selected word.
    function dropWord(pos) {
        if (autoWord || edit.selectedText === "")
            win.pinned(() => edit.cursorPosition = pos);
        autoWord = false;
    }
    function act(f) {
        used = true;
        f();
    }
    /// The types offered directly, besides the current one; the picker has all.
    readonly property var common: ["note", "info", "tip", "success", "question", "warning", "danger", "example", "quote"]
    property var types: []
    function setCallout(name) {
        const at = callout.start;
        win.pinned(() => md.setCallout(at, name));
    }
    /// A new block goes below the clicked line, or around what the user selected.
    function insertBlock(kind, arg) {
        act(() => { dropWord(clicked); win.insertMarkup(kind, arg); });
    }
    function insert(kind, arg) { act(() => win.insertMarkup(kind, arg)) }

    component Entry: QQC2.MenuItem {
        property bool when: true
        visible: when
        height: when ? implicitHeight : 0
    }
    component Line: QQC2.MenuSeparator {
        property bool when: true
        visible: when
        height: when ? implicitHeight : 0
    }

    QQC2.Menu {
        id: menu
        onClosed: {
            if (!root.used && (root.autoWord || root.hit))
                root.dropWord(root.back);
            if (!root.win.linkCardOpen && !root.win.markupOpen && !root.win.calloutOpen)
                root.win.focusEditor();
        }

        Entry {
            when: root.onLink
            text: "Open link"
            icon.name: "document-open"
            onTriggered: root.act(() => { root.dropWord(root.back); root.win.followLink(root.hit.start); })
        }
        Entry {
            when: root.onLink && root.hit.editable && root.canEdit
            text: "Edit link…"
            icon.name: "document-edit"
            onTriggered: root.act(() => { root.dropWord(root.back); root.win.editLink(root.hit); })
        }
        Entry {
            when: root.onLink && root.hit.target !== ""
            text: "Copy link address"
            icon.name: "edit-copy"
            onTriggered: root.act(() => { root.dropWord(root.back); root.md.copyText(root.hit.target); })
        }
        Entry {
            when: root.onLink && root.hit.editable && !root.hit.plain && root.canEdit
            text: "Remove link"
            icon.name: "edit-clear"
            onTriggered: root.act(() => { root.dropWord(root.back); root.win.pinned(() => root.md.removeLink(root.hit.start)); })
        }
        Entry {
            when: root.onFootnote
            text: root.onFootnote && root.hit.def ? "Back to the text" : "Go to footnote"
            icon.name: "go-jump"
            onTriggered: root.act(() => root.win.goToFootnote(root.hit))
        }
        QQC2.Menu {
            id: typeMenu
            title: "Callout type"
            icon.name: "format-text-blockquote"
            Instantiator {
                model: root.types
                delegate: QQC2.MenuItem {
                    required property var modelData
                    text: modelData.name[0].toUpperCase() + modelData.name.slice(1)
                    icon.source: modelData.icon
                    font.bold: root.callout !== null && modelData.name === root.callout.name.toLowerCase()
                    onTriggered: root.act(() => { root.dropWord(root.before); root.setCallout(modelData.name); })
                }
                onObjectAdded: (i, o) => typeMenu.insertItem(i, o)
                onObjectRemoved: (i, o) => typeMenu.removeItem(o)
            }
            QQC2.MenuSeparator {}
            QQC2.MenuItem {
                text: "All types…"
                icon.name: "view-list-details"
                onTriggered: root.act(() => { root.dropWord(root.before); root.win.pickCallout(root.callout.name, root.setCallout); })
            }
            QQC2.MenuItem {
                text: "Remove callout"
                icon.name: "edit-clear"
                onTriggered: root.act(() => { root.dropWord(root.before); root.setCallout(""); })
            }
        }
        QQC2.Menu {
            id: tableMenu
            title: "Table"
            icon.name: "table"
            QQC2.MenuItem { text: "Add row above"; icon.name: "edit-table-insert-row-above"; enabled: root.table.row > 1; onTriggered: root.editTable("rowAbove") }
            QQC2.MenuItem { text: "Add row below"; icon.name: "edit-table-insert-row-below"; onTriggered: root.editTable("rowBelow") }
            QQC2.MenuItem { text: "Add column to the left"; icon.name: "edit-table-insert-column-left"; onTriggered: root.editTable("columnLeft") }
            QQC2.MenuItem { text: "Add column to the right"; icon.name: "edit-table-insert-column-right"; onTriggered: root.editTable("columnRight") }
            QQC2.MenuSeparator {}
            QQC2.MenuItem { text: "Align left"; icon.name: "format-justify-left"; font.bold: root.table.align === 1; onTriggered: root.editTable("left") }
            QQC2.MenuItem { text: "Centre"; icon.name: "format-justify-center"; font.bold: root.table.align === 2; onTriggered: root.editTable("center") }
            QQC2.MenuItem { text: "Align right"; icon.name: "format-justify-right"; font.bold: root.table.align === 3; onTriggered: root.editTable("right") }
            QQC2.MenuSeparator {}
            QQC2.MenuItem { text: "Delete row"; icon.name: "edit-table-delete-row"; enabled: root.table.row > 1; onTriggered: root.editTable("deleteRow") }
            QQC2.MenuItem { text: "Delete column"; icon.name: "edit-table-delete-column"; onTriggered: root.editTable("deleteColumn") }
        }
        Line { when: root.hit !== null || root.callout !== null || root.table.found }

        Entry { text: "Cut"; icon.name: "edit-cut"; enabled: root.hasSelection && root.canEdit; onTriggered: root.act(() => root.edit.cut()) }
        Entry { text: "Copy"; icon.name: "edit-copy"; enabled: root.hasSelection; onTriggered: root.act(() => root.edit.copy()) }
        Entry {
            text: "Paste"
            icon.name: "edit-paste"
            enabled: root.canEdit && root.edit.canPaste
            // At the click; only a selection the user made is replaced.
            onTriggered: root.act(() => { root.dropWord(root.clicked); root.md.paste(); })
        }
        Entry { text: "Select all"; icon.name: "edit-select-all"; onTriggered: root.act(() => root.win.pinned(() => root.edit.selectAll())) }
        Line { when: root.canEdit }

        QQC2.Menu {
            title: "Format"
            icon.name: "format-text-bold"
            enabled: root.canEdit
            QQC2.MenuItem { text: "Bold"; icon.name: "format-text-bold"; onTriggered: root.insert("wrap", "**") }
            QQC2.MenuItem { text: "Italic"; icon.name: "format-text-italic"; onTriggered: root.insert("wrap", "*") }
            QQC2.MenuItem { text: "Strikethrough"; icon.name: "format-text-strikethrough"; onTriggered: root.insert("wrap", "~~") }
            QQC2.MenuItem { text: "Highlight"; icon.name: "draw-highlight"; onTriggered: root.insert("wrap", "==") }
            QQC2.MenuItem { text: "Inline code"; icon.name: "format-text-code"; onTriggered: root.insert("wrap", "`") }
            QQC2.MenuItem { text: "Hidden comment"; icon.name: "view-hidden"; onTriggered: root.insert("wrap", "%%") }
        }
        QQC2.Menu {
            title: "Paragraph"
            icon.name: "format-justify-left"
            enabled: root.canEdit
            Instantiator {
                model: 6
                delegate: QQC2.MenuItem {
                    required property int index
                    text: "Heading " + (index + 1)
                    onTriggered: root.insert("line", "#".repeat(index + 1) + " ")
                }
                onObjectAdded: (i, o) => paragraph.insertItem(i, o)
                onObjectRemoved: (i, o) => paragraph.removeItem(o)
            }
            id: paragraph
            QQC2.MenuSeparator {}
            QQC2.MenuItem { text: "Bullet list"; icon.name: "format-list-unordered"; onTriggered: root.insert("line", "- ") }
            QQC2.MenuItem { text: "Numbered list"; icon.name: "format-list-ordered"; onTriggered: root.insert("line", "1. ") }
            QQC2.MenuItem { text: "Task"; icon.name: "checkbox"; onTriggered: root.insert("line", "- [ ] ") }
            QQC2.MenuItem { text: "Quote"; icon.name: "format-text-blockquote"; onTriggered: root.insert("line", "> ") }
        }
        QQC2.Menu {
            title: "Insert"
            icon.name: "list-add"
            enabled: root.canEdit
            // Behind the clicked word.
            QQC2.MenuItem { text: "Footnote"; icon.name: "format-text-superscript"; onTriggered: root.insert("footnote") }
            QQC2.MenuItem { text: "Callout…"; icon.name: "documentinfo"; onTriggered: root.act(() => { root.dropWord(root.clicked); root.win.pickCallout("", root.win.insertCallout); }) }
            QQC2.MenuItem { text: "Table"; icon.name: "insert-table"; onTriggered: root.insertBlock("newblock", "| \u0001Column\u0001 | Column |\n| ------ | ------ |\n|        |        |") }
            QQC2.MenuItem { text: "Code block"; icon.name: "format-text-code"; onTriggered: root.insertBlock("block", "```\n\u0001\n```") }
            QQC2.MenuItem { text: "Math block"; icon.name: "insert-math-expression"; onTriggered: root.insertBlock("block", "$$\n\u0001\n$$") }
            QQC2.MenuItem { text: "Horizontal line"; icon.name: "insert-horizontal-rule"; onTriggered: root.insertBlock("newblock", "---\n\u0001") }
            QQC2.MenuSeparator {}
            QQC2.MenuItem { text: "Image or file"; icon.name: "insert-image"; onTriggered: root.act(() => { root.dropWord(root.clicked); root.win.insertMarkup("inline", "![[\u0001]]"); }) }
            QQC2.MenuItem { text: "Properties"; icon.name: "document-properties"; onTriggered: root.act(() => root.win.insertMarkup("frontmatter")) }
            QQC2.MenuSeparator {}
            QQC2.MenuItem { text: "All markup…"; icon.name: "view-list-details"; onTriggered: root.act(() => root.win.openMarkup()) }
        }
        Entry {
            when: root.canEdit && !root.onLink
            text: "Add external link…"
            icon.name: "insert-link"
            enabled: root.edit.selectedText.indexOf(" ") < 0 && root.edit.selectedText.indexOf("\n") < 0
            onTriggered: root.act(() => root.win.newLink(root.edit.selectionStart, root.edit.selectionEnd))
        }
        Entry {
            when: root.canEdit && !root.onLink
            text: "Link to note"
            icon.name: "link"
            onTriggered: root.insert("inline", "[[\u0001]]")
        }
        Line { when: root.canEdit }
        Entry { when: root.canEdit; text: "Undo"; icon.name: "edit-undo"; enabled: root.md.canUndo; onTriggered: root.act(() => { root.dropWord(root.clicked); root.md.undo(); }) }
        Entry { when: root.canEdit; text: "Redo"; icon.name: "edit-redo"; enabled: root.md.canRedo; onTriggered: root.act(() => { root.dropWord(root.clicked); root.md.redo(); }) }
    }
}

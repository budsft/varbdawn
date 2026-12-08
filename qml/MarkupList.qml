import QtQuick

// Everything that can be typed here, in one list (Ctrl+/). Clicking an entry
// (or Enter) puts it at the cursor or around the selection.
Item {
    id: root

    required property var win
    required property Theme theme
    property bool opened: false
    property int selected: 0

    property var types: []

    // `s` marks where the cursor or selection goes (see src/edit.rs).
    readonly property string s: "\u0001"
    readonly property var groups: [
        { title: "Text", items: [
            { name: "Bold", code: "**text**", keys: "Ctrl+B", kind: "wrap", arg: "**", look: "bold" },
            { name: "Italic", code: "*text*", keys: "Ctrl+I", kind: "wrap", arg: "*", look: "italic" },
            { name: "Bold italic", code: "***text***", kind: "wrap", arg: "***", look: "bolditalic" },
            { name: "Strikethrough", code: "~~text~~", kind: "wrap", arg: "~~", look: "strike" },
            { name: "Highlight", code: "==text==", kind: "wrap", arg: "==", look: "highlight" },
            { name: "Inline code", code: "`code`", kind: "wrap", arg: "`", look: "code" },
            { name: "Hidden comment", code: "%%text%%", kind: "wrap", arg: "%%" },
            { name: "Inline math", code: "$x^2$", kind: "wrap", arg: "$" }
        ] },
        { title: "Headings", items: [1, 2, 3, 4, 5, 6].map(n => (
            { name: "Heading " + n, code: "#".repeat(n) + " text", kind: "line", arg: "#".repeat(n) + " ", look: "h" + n })) },
        { title: "Lists and quotes", items: [
            { name: "Bullet list", code: "- item", kind: "line", arg: "- " },
            { name: "Numbered list", code: "1. item", kind: "line", arg: "1. " },
            { name: "Task", code: "- [ ] task", keys: "Ctrl+L", kind: "line", arg: "- [ ] " },
            { name: "Quote", code: "> text", kind: "line", arg: "> ", look: "quote" }
        ] },
        { title: "Blocks", items: [
            { name: "Code block", code: "``` ⏎ ```", kind: "block", arg: "```\n" + s + "\n```" },
            { name: "Table", code: "| a | b |", kind: "newblock", arg: "| " + s + "Column" + s + " | Column |\n| ------ | ------ |\n|        |        |" },
            { name: "Horizontal line", code: "---", kind: "newblock", arg: "---\n" + s },
            { name: "Math block", code: "$$ ⏎ $$", kind: "block", arg: "$$\n" + s + "\n$$" },
            { name: "Properties", code: "--- ⏎ tags:", kind: "frontmatter" }
        ] },
        { title: "Callouts", items: types.map(c => (
            { name: c.name[0].toUpperCase() + c.name.slice(1), code: "> [!" + c.name + "]", find: "callout", kind: "block", arg: "> [!" + c.name + "]\n> " + s,
              icon: c.icon, color: c.color, alias: c.alias })) },
        { title: "Links", items: [
            { name: "Link", code: "[text](url)", keys: "Ctrl+K", kind: "link" },
            { name: "Note link", code: "[[note]]", find: "wikilink", kind: "inline", arg: "[[" + s + "]]" },
            { name: "Note link with text", code: "[[note|text]]", find: "wikilink alias", kind: "inline", arg: "[[" + s + "note" + s + "|text]]" },
            { name: "Embed", code: "![[file]]", find: "image", kind: "inline", arg: "![[" + s + "]]" },
            { name: "Image", code: "![alt](path)", kind: "inline", arg: "![" + s + "](path)" },
            { name: "Tag", code: "#tag", kind: "inline", arg: "#" + s },
            { name: "Footnote", code: "[^1]", kind: "footnote" }
        ] }
    ]
    /// Groups that match the search; every item knows its place in the flat
    /// order the arrow keys follow.
    readonly property var shown: {
        const q = search.text.trim().toLowerCase();
        const out = [];
        let n = 0;
        for (const g of groups) {
            // Other names for the same thing only show up in a search.
            const items = g.items.filter(i => q === "" ? !i.alias : (i.name + " " + i.code + " " + (i.find || "") + " " + g.title).toLowerCase().includes(q))
                                 .map(i => Object.assign({ index: n++ }, i));
            if (items.length > 0)
                out.push({ title: g.title, items: items });
        }
        return out;
    }
    readonly property var flat: shown.reduce((a, g) => a.concat(g.items), [])

    function open() {
        types = win.calloutTypes(); // in the colours of the current theme
        search.text = "";
        selected = 0;
        view.contentY = 0;
        opened = true;
        search.forceActiveFocus();
    }
    function close() {
        opened = false;
        win.focusEditor();
    }
    function use(item) {
        if (!item)
            return;
        close();
        win.insertMarkup(item.kind, item.arg);
    }
    function move(d) {
        selected = Math.max(0, Math.min(flat.length - 1, selected + d));
    }
    /// Scroll so that an entry is visible.
    function reveal(item) {
        const y = item.mapToItem(list, 0, 0).y;
        if (y < view.contentY + 24)
            view.contentY = Math.max(0, y - 24);
        else if (y + item.height > view.contentY + view.height)
            view.contentY = y + item.height - view.height;
    }

    visible: opacity > 0.01
    opacity: opened ? 1 : 0
    Behavior on opacity { NumberAnimation { duration: 120 } }

    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        onClicked: root.close()
        onWheel: (w) => w.accepted = true
    }

    Rectangle {
        id: card
        readonly property int columns: width > 440 ? 2 : 1
        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.max(12, (parent.height - height) * 0.4)
        width: Math.min(parent.width - 24, 580)
        height: Math.min(parent.height - 24, 560)
        radius: 14
        color: root.theme.panelBg
        border.color: root.theme.panelBorder
        scale: root.opened ? 1 : 0.98
        Behavior on scale { NumberAnimation { duration: 120; easing.type: Easing.OutQuad } }
        MouseArea { anchors.fill: parent }

        TextInput {
            id: search
            x: 20
            y: 16
            width: parent.width - 40
            color: root.theme.text
            selectionColor: root.theme.selection
            selectedTextColor: root.theme.text
            font.pixelSize: 15
            clip: true
            onTextChanged: root.selected = 0
            Keys.onEscapePressed: root.close()
            Keys.onReturnPressed: root.use(root.flat[root.selected])
            Keys.onEnterPressed: root.use(root.flat[root.selected])
            Keys.onUpPressed: root.move(-card.columns)
            Keys.onDownPressed: root.move(card.columns)
            Keys.onTabPressed: root.move(1)
            Keys.onBacktabPressed: root.move(-1)
            Text {
                visible: search.text === ""
                text: "Insert markup — type to search"
                color: root.theme.faint
                font: search.font
            }
        }
        Rectangle { id: line; y: 48; width: parent.width; height: 1; color: root.theme.panelBorder }

        Flickable {
            id: view
            anchors.top: line.bottom
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 8
            x: 10
            width: parent.width - 20
            contentHeight: list.height
            clip: true
            boundsBehavior: Flickable.StopAtBounds

            Column {
                id: list
                width: view.width
                Repeater {
                    model: root.shown
                    Column {
                        id: group
                        required property var modelData
                        width: list.width
                        Text {
                            text: group.modelData.title.toUpperCase()
                            color: root.theme.faint
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                            leftPadding: 10
                            topPadding: 12
                            bottomPadding: 4
                        }
                        Grid {
                            columns: card.columns
                            Repeater {
                                model: group.modelData.items
                                Rectangle {
                                    id: cell
                                    required property var modelData
                                    readonly property bool current: modelData.index === root.selected
                                    readonly property string look: modelData.look || ""
                                    width: list.width / card.columns
                                    height: 32
                                    radius: 8
                                    color: area.pressed ? root.theme.chromePressed : current ? root.theme.chromeHover : "transparent"
                                    onCurrentChanged: if (current && root.opened) root.reveal(cell)

                                    Rectangle {
                                        visible: cell.look === "highlight"
                                        anchors.fill: name
                                        anchors.margins: -2
                                        color: root.theme.highlight
                                    }
                                    Image {
                                        id: icon
                                        visible: source != ""
                                        anchors.verticalCenter: parent.verticalCenter
                                        x: 10
                                        width: 16
                                        height: 16
                                        sourceSize: Qt.size(16 * Screen.devicePixelRatio, 16 * Screen.devicePixelRatio)
                                        source: cell.modelData.icon || ""
                                    }
                                    Text {
                                        id: name
                                        anchors.verticalCenter: parent.verticalCenter
                                        x: icon.visible ? 34 : 10
                                        text: cell.modelData.name
                                        color: cell.modelData.color ? cell.modelData.color : ["bold", "italic", "code", "quote", "h1", "h2", "h3", "h4", "h5", "h6"].includes(cell.look)
                                               ? root.theme.elementColor(cell.look) : root.theme.text
                                        font.pixelSize: 13
                                        font.bold: /^(bold|h\d)/.test(cell.look)
                                        font.italic: /italic$/.test(cell.look)
                                        font.strikeout: cell.look === "strike"
                                        font.family: cell.look === "code" ? "monospace" : Qt.application.font.family
                                    }
                                    Text {
                                        anchors.left: name.right
                                        anchors.leftMargin: 8
                                        anchors.baseline: name.baseline
                                        text: cell.modelData.keys || ""
                                        color: root.theme.faint
                                        font.pixelSize: 10
                                    }
                                    Text {
                                        anchors.verticalCenter: parent.verticalCenter
                                        anchors.right: parent.right
                                        anchors.rightMargin: 12
                                        text: cell.modelData.code
                                        textFormat: Text.PlainText
                                        color: root.theme.muted
                                        font.family: "monospace"
                                        font.pixelSize: 12
                                    }
                                    MouseArea {
                                        id: area
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        onPositionChanged: root.selected = cell.modelData.index
                                        onClicked: root.use(cell.modelData)
                                    }
                                }
                            }
                        }
                    }
                }
                Text {
                    visible: root.flat.length === 0
                    text: "Nothing matches"
                    color: root.theme.muted
                    font.pixelSize: 13
                    padding: 12
                }
            }
        }
    }
}

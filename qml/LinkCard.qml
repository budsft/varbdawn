import QtQuick
import Varbdawn

// Edits a link where it stands: its text and its address. Enter saves,
// Escape or a click outside leaves it as it was.
Item {
    id: root

    required property MdEditor md
    required property var win
    required property Theme theme
    required property TextEdit editor

    property bool opened: false
    /// linkInfo() of the link being edited; null for a new one.
    property var link: null
    property int start: 0
    property int end: 0
    property string source // of the range, to notice that the file changed
    property rect target

    function place(s, e) {
        start = s;
        end = e;
        source = md.documentText().slice(s, e);
        const a = editor.positionToRectangle(s), p = editor.mapToItem(root, a.x, a.y);
        target = Qt.rect(p.x, p.y, 0, a.height);
        opened = true;
    }
    function edit(info) {
        link = info;
        textField.text = info.plain ? "" : info.text;
        addressField.text = info.target;
        place(info.start, info.end);
        addressField.input.forceActiveFocus();
        addressField.input.selectAll();
    }
    function create(s, e) {
        link = null;
        place(s, e);
        const isUrl = /^(https?:\/\/|www\.)\S+$/.test(source);
        textField.text = isUrl ? "" : source;
        addressField.text = isUrl ? source : md.clipboardUrl();
        const first = isUrl || source === "" ? textField : addressField;
        first.input.forceActiveFocus();
        first.input.selectAll();
    }
    function close() {
        opened = false;
        win.focusEditor();
    }
    function unchanged() {
        if (md.documentText().slice(start, end) === source)
            return true;
        close();
        win.toast("The note changed; nothing was edited");
        return false;
    }
    function save() {
        const address = addressField.text.trim();
        if (address === "" || !unchanged())
            return;
        win.pinned(() => {
            if (link)
                md.setLink(start, textField.text, address);
            else
                md.addLink(start, end, textField.text, address);
        });
        close();
    }
    function remove() {
        if (!unchanged())
            return;
        win.pinned(() => md.removeLink(start));
        close();
    }

    visible: opacity > 0.01
    opacity: opened ? 1 : 0
    Behavior on opacity { NumberAnimation { duration: 110 } }

    MouseArea {
        anchors.fill: parent
        enabled: root.opened
        hoverEnabled: true
        acceptedButtons: Qt.AllButtons
        onPressed: root.close()
        onWheel: (w) => w.accepted = true
    }

    component Field: Rectangle {
        id: field
        property alias text: input.text
        property alias input: input
        property string label
        property Item other
        width: parent.width
        height: 32
        radius: 7
        color: root.theme.bg
        border.color: input.activeFocus ? root.theme.accent : root.theme.panelBorder
        Text {
            id: caption
            x: 10
            width: 54
            anchors.verticalCenter: parent.verticalCenter
            text: field.label
            color: root.theme.faint
            font.pixelSize: 12
        }
        TextInput {
            id: input
            anchors.left: caption.right
            anchors.right: parent.right
            anchors.rightMargin: 10
            anchors.verticalCenter: parent.verticalCenter
            color: root.theme.text
            selectionColor: root.theme.selection
            selectedTextColor: root.theme.text
            selectByMouse: true
            clip: true
            font.pixelSize: 13
            Keys.onReturnPressed: root.save()
            Keys.onEnterPressed: root.save()
            Keys.onEscapePressed: root.close()
            Keys.onTabPressed: field.other.input.forceActiveFocus()
            Keys.onBacktabPressed: field.other.input.forceActiveFocus()
        }
    }

    Rectangle {
        id: card
        readonly property bool below: root.target.y + root.target.height + height + 14 < root.height
        x: Math.round(Math.max(8, Math.min(root.width - width - 8, root.target.x - 12)))
        y: Math.round(Math.max(8, below ? root.target.y + root.target.height + 6 : root.target.y - height - 6))
        width: Math.min(root.width - 16, 380)
        height: column.height + 20
        radius: 12
        color: root.theme.panelBg
        border.color: root.theme.panelBorder
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons }

        Column {
            id: column
            x: 10
            y: 10
            width: parent.width - 20
            spacing: 6
            Field { id: textField; label: "Text"; other: addressField }
            Field { id: addressField; label: root.link && root.link.wiki ? "Note" : "Address"; other: textField }
            Item {
                width: parent.width
                height: 28
                PanelButton {
                    anchors.bottom: parent.bottom
                    theme: root.theme
                    visible: root.link !== null && !root.link.plain
                    text: "Remove link"
                    onClicked: root.remove()
                }
                Row {
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    spacing: 4
                    PanelButton { theme: root.theme; text: "Cancel"; onClicked: root.close() }
                    PanelButton {
                        theme: root.theme
                        primary: true
                        enabled: addressField.text.trim() !== ""
                        text: root.link ? "Save" : "Add link"
                        onClicked: root.save()
                    }
                }
            }
        }
    }
}

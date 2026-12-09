import QtQuick
import Varbdawn

// Tables: the grid and the rows drawn over the text (TableLayer), and clicks
// on what the TextEdit doesn't know about (MdEditor.cellAt).
Item {
    id: root

    required property MdEditor md
    required property Theme theme
    required property TextEdit editor
    /// The window, or null inside an embedded note, where nothing is clickable.
    property var win: null
    readonly property alias selecting: mouse.selecting

    TableLayer {
        anchors.fill: parent
        md: root.md
        lineColor: root.theme.border
    }
    MouseArea {
        id: mouse
        anchors.fill: parent
        enabled: root.win !== null
        preventStealing: true
        property bool selecting: false
        property int from: 0
        // Before the press.
        property int anchor: 0
        property int cursor: 0
        onPressed: (m) => {
            const pos = root.md.cellAt(m.x, m.y).pos, edit = root.editor;
            if (pos < 0) {
                m.accepted = false;
                return;
            }
            root.win.hideHover();
            edit.forceActiveFocus();
            cursor = edit.cursorPosition;
            anchor = edit.selectionStart === cursor ? edit.selectionEnd : edit.selectionStart;
            from = m.modifiers & Qt.ShiftModifier ? anchor : pos;
            selecting = true;
            edit.select(from, pos);
        }
        onPositionChanged: (m) => root.editor.select(from, root.win.posAt(m.x, m.y))
        onReleased: (m) => {
            selecting = false;
            if (root.editor.selectedText === "")
                root.win.tapped(m.x, m.y, (m.modifiers & Qt.ControlModifier) !== 0, anchor, cursor);
        }
        onCanceled: selecting = false
    }
}

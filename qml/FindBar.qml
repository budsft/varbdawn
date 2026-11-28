import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import Varbdawn

// Find / replace bar at the top of the window (Ctrl+F / Ctrl+H).
Item {
    id: root

    required property MdEditor md
    required property TextEdit edit
    required property Theme theme
    property bool replacing: false

    function show(replace, selected) {
        replacing = replace;
        if (selected && selected.indexOf(" ") < 0)
            findField.text = selected;
        bar.visible = true;
        findField.forceActiveFocus();
        findField.selectAll();
    }
    function hide() {
        bar.visible = false;
        edit.forceActiveFocus();
    }
    function step(backwards) {
        const from = backwards ? Math.min(edit.selectionStart, edit.cursorPosition) : Math.max(edit.selectionEnd, edit.cursorPosition);
        const r = md.find(findField.text, from, backwards, caseBox.checked);
        if (r.start >= 0)
            edit.select(r.start, r.end);
        status.text = r.start >= 0 ? "" : "No results";
    }

    Rectangle {
        id: bar
        visible: false
        anchors.horizontalCenter: parent.horizontalCenter
        y: 36
        width: Math.min(parent.width - 32, layout.implicitWidth + 20)
        height: layout.implicitHeight + 14
        radius: 10
        color: root.theme.dark ? "#262626" : "#f6f6f6"
        border.color: root.theme.border

        ColumnLayout {
            id: layout
            anchors.centerIn: parent
            spacing: 6
            RowLayout {
                QQC2.TextField {
                    id: findField
                    placeholderText: "Find"
                    Layout.preferredWidth: 240
                    onTextChanged: status.text = ""
                    Keys.onReturnPressed: (e) => root.step(e.modifiers & Qt.ShiftModifier)
                    Keys.onEscapePressed: root.hide()
                }
                QQC2.ToolButton { icon.name: "go-up"; onClicked: root.step(true) }
                QQC2.ToolButton { icon.name: "go-down"; onClicked: root.step(false) }
                QQC2.CheckBox { id: caseBox; text: "Aa" }
                QQC2.Label { id: status; opacity: 0.7 }
                QQC2.ToolButton { icon.name: "window-close"; onClicked: root.hide() }
            }
            RowLayout {
                visible: root.replacing
                QQC2.TextField {
                    id: replaceField
                    placeholderText: "Replace"
                    Layout.preferredWidth: 240
                    Keys.onEscapePressed: root.hide()
                    Keys.onReturnPressed: replaceOne.clicked()
                }
                QQC2.Button {
                    id: replaceOne
                    text: "Replace"
                    onClicked: {
                        const sel = root.edit.selectedText;
                        const match = caseBox.checked ? sel === findField.text : sel.toLowerCase() === findField.text.toLowerCase();
                        if (sel.length > 0 && match)
                            root.md.replaceRange(root.edit.selectionStart, root.edit.selectionEnd, replaceField.text);
                        root.step(false);
                    }
                }
                QQC2.Button {
                    text: "All"
                    onClicked: status.text = root.md.replaceAll(findField.text, replaceField.text, caseBox.checked) + " replaced"
                }
            }
        }
    }
}

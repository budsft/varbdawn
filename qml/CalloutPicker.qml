import QtQuick
import Varbdawn

// Every callout type, one row per look: the icon, its name and the other
// names for it. Typing filters; a name that isn't there can be used as well.
Item {
    id: root

    required property MdEditor md
    required property var win
    required property Theme theme
    property bool opened: false
    /// The type to mark as the current one, "" for a new callout.
    property string current
    property var chosen: null
    property int selected: 0
    property var types: []

    readonly property string query: search.text.trim().toLowerCase()
    /// [{kind, color, icon, names: [{name, index}]}], `index` in `flat`.
    readonly property var rows: {
        const out = [];
        let n = 0;
        for (const t of types) {
            if (!t.name.includes(query))
                continue;
            if (out.length === 0 || out[out.length - 1].kind !== t.kind)
                out.push({ kind: t.kind, color: t.color, icon: t.icon, names: [] });
            out[out.length - 1].names.push({ name: t.name, index: n++ });
        }
        const own = query.replace(/\s+/g, "-").replace(/[!-,.\/:-@\[-^`{-~]/g, "");
        if (n === 0 && own !== "" && types.length > 0)
            out.push({ kind: 0, color: types[0].color, icon: types[0].icon, names: [{ name: own, index: 0 }] });
        return out;
    }
    readonly property var flat: rows.reduce((a, r) => a.concat(r.names.map(n => n.name)), [])

    /// Calls `f` with the chosen type's name.
    function open(name, f) {
        types = md.calloutTypes(); // in the colours of the current theme
        search.text = "";
        current = name.toLowerCase();
        chosen = f;
        selected = Math.max(0, flat.indexOf(current));
        view.contentY = 0;
        opened = true;
        search.forceActiveFocus();
    }
    function close() {
        opened = false;
        win.focusEditor();
    }
    function use(name) {
        if (!name || !opened)
            return;
        close();
        chosen(name);
    }
    function moveRow(d) {
        const at = rows.findIndex(r => r.names.some(n => n.index === selected));
        const to = rows[Math.max(0, Math.min(rows.length - 1, at + d))];
        if (to && to !== rows[at])
            selected = to.names[0].index;
    }
    function moveName(d) {
        selected = Math.max(0, Math.min(flat.length - 1, selected + d));
    }

    visible: opacity > 0.01
    opacity: opened ? 1 : 0
    Behavior on opacity { NumberAnimation { duration: 120 } }

    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.AllButtons
        onClicked: root.close()
        onWheel: (w) => w.accepted = true
    }

    Rectangle {
        id: card
        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.max(12, (parent.height - height) * 0.4)
        width: Math.min(parent.width - 24, 400)
        height: Math.min(parent.height - 24, 49 + 13 * 34 + 16)
        radius: 14
        color: root.theme.panelBg
        border.color: root.theme.panelBorder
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
            onTextEdited: root.selected = 0
            Keys.onEscapePressed: root.close()
            Keys.onReturnPressed: root.use(root.flat[root.selected])
            Keys.onEnterPressed: root.use(root.flat[root.selected])
            Keys.onUpPressed: root.moveRow(-1)
            Keys.onDownPressed: root.moveRow(1)
            Keys.onTabPressed: root.moveName(1)
            Keys.onBacktabPressed: root.moveName(-1)
            Text {
                visible: search.text === ""
                text: "Callout type — pick one or type a name"
                color: root.theme.faint
                font: search.font
            }
        }
        Rectangle { id: line; y: 48; width: parent.width; height: 1; color: root.theme.panelBorder }

        Flickable {
            id: view
            anchors.top: line.bottom
            anchors.topMargin: 8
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
                    model: root.rows
                    Row {
                        id: row
                        required property var modelData
                        readonly property bool holdsSelected: modelData.names.some(n => n.index === root.selected)
                        height: 34
                        leftPadding: 10
                        spacing: 4
                        onHoldsSelectedChanged: {
                            if (!holdsSelected || !root.opened)
                                return;
                            if (y < view.contentY)
                                view.contentY = y;
                            else if (y + height > view.contentY + view.height)
                                view.contentY = y + height - view.height;
                        }
                        Image {
                            anchors.verticalCenter: parent.verticalCenter
                            width: 18
                            height: 18
                            sourceSize: Qt.size(18 * Screen.devicePixelRatio, 18 * Screen.devicePixelRatio)
                            source: row.modelData.icon
                        }
                        Repeater {
                            model: row.modelData.names
                            Rectangle {
                                id: chip
                                required property var modelData
                                required property int index
                                anchors.verticalCenter: parent.verticalCenter
                                width: label.implicitWidth + 16
                                height: 28
                                radius: 8
                                color: area.pressed ? root.theme.chromePressed : modelData.index === root.selected ? root.theme.chromeHover : "transparent"
                                border.width: modelData.name === root.current ? 1 : 0
                                border.color: row.modelData.color
                                Text {
                                    id: label
                                    anchors.centerIn: parent
                                    text: chip.modelData.name
                                    textFormat: Text.PlainText
                                    color: chip.index === 0 ? row.modelData.color : root.theme.muted
                                    font.pixelSize: 13
                                    font.weight: chip.index === 0 ? Font.DemiBold : Font.Normal
                                }
                                MouseArea {
                                    id: area
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    onPositionChanged: root.selected = chip.modelData.index
                                    onClicked: root.use(chip.modelData.name)
                                }
                            }
                        }
                        Text {
                            visible: row.modelData.kind === 0
                            anchors.verticalCenter: parent.verticalCenter
                            text: "your own type, looks like a note"
                            color: root.theme.faint
                            font.pixelSize: 12
                        }
                    }
                }
            }
        }
    }
}

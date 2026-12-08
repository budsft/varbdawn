import QtQuick
import Varbdawn

// Shown above a footnote or link the pointer rests on: the footnote's text
// and a way to it, or the link's address with Edit and Copy.
Item {
    id: root

    required property MdEditor md
    required property var win
    required property Theme theme
    required property TextEdit edit

    property var hit: null
    property bool shown: false
    /// The footnote or link, in window coordinates.
    property rect target
    readonly property alias hovered: hover.hovered
    readonly property bool footnote: hit !== null && hit.kind === "footnote"

    function show(h) {
        const a = edit.positionToRectangle(h.start), b = edit.positionToRectangle(h.end);
        const oneLine = Math.abs(a.y - b.y) < 2;
        const p = edit.mapToItem(root, a.x, a.y);
        target = Qt.rect(p.x, p.y, oneLine ? b.x - a.x : edit.width - a.x, oneLine ? a.height : b.y + b.height - a.y);
        hit = h;
        shown = true;
    }
    function hide() { shown = false }
    /// Hide when the pointer has left both the target and the card.
    function pointerAt(x, y) {
        if (!shown || hover.hovered)
            return;
        const l = Math.min(target.x, card.x) - 8, r = Math.max(target.x + target.width, card.x + card.width) + 8;
        const t = Math.min(target.y, card.y) - 6, b = Math.max(target.y + target.height, card.y + card.height) + 6;
        const onTarget = x > target.x - 8 && x < target.x + target.width + 8 && y > t && y < b;
        const onCard = x > l && x < r && y > card.y - 8 && y < card.y + card.height + 8;
        if (!onTarget && !onCard)
            hide();
    }

    Connections {
        target: root.md
        enabled: root.shown
        function onStatsChanged() { root.hide() }
        function onModeChanged() { root.hide() }
    }

    Rectangle {
        id: card
        readonly property bool above: root.target.y - height - 4 > 4
        x: Math.round(Math.max(8, Math.min(root.width - width - 8, root.target.x + root.target.width / 2 - width / 2)))
        y: Math.round(above ? root.target.y - height - 4 : root.target.y + root.target.height + 4)
        width: body.width + buttons.width + 22
        height: Math.max(body.height + 14, 34)
        radius: 10
        color: root.theme.panelBg
        border.color: root.theme.panelBorder
        opacity: root.shown ? 1 : 0
        visible: opacity > 0.01
        Behavior on opacity { NumberAnimation { duration: 110; easing.type: Easing.OutQuad } }

        HoverHandler { id: hover }
        MouseArea { anchors.fill: parent }

        Text {
            id: body
            readonly property real room: Math.min(420, root.width - 40) - buttons.width
            x: 12
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, room)
            text: root.hit === null ? "" : root.footnote ? (root.win.plainText(root.hit.text) || "No text yet") : root.hit.target
            textFormat: Text.PlainText
            wrapMode: root.footnote ? Text.Wrap : Text.NoWrap
            maximumLineCount: root.footnote ? 6 : 1
            elide: root.footnote ? Text.ElideRight : Text.ElideMiddle
            color: root.footnote ? root.theme.text : root.theme.muted
            font.pixelSize: root.footnote ? 13 : 12
        }
        Row {
            id: buttons
            anchors.right: parent.right
            anchors.rightMargin: 4
            anchors.verticalCenter: parent.verticalCenter
            PanelButton {
                theme: root.theme
                visible: root.footnote && root.hit.target >= 0
                text: "Go to"
                onClicked: {
                    root.hide();
                    root.win.goToFootnote(root.hit);
                }
            }
            PanelButton {
                theme: root.theme
                visible: !root.footnote && root.hit !== null && root.hit.editable && root.md.mode !== 2 && !root.md.readOnly
                text: "Edit"
                onClicked: root.win.editLink(root.hit)
            }
            PanelButton {
                theme: root.theme
                visible: !root.footnote
                text: "Copy"
                onClicked: {
                    root.md.copyText(root.hit.target);
                    root.hide();
                    root.win.toast("Address copied");
                }
            }
        }
    }
}

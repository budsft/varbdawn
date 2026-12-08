import QtQuick

// A floating pane at the left or right edge, vertically centred. It slides in
// when `wanted` and stays while the pointer is on it.
Rectangle {
    id: pane

    required property Theme theme
    required property bool wanted
    property bool rightSide: false
    readonly property alias hovered: hover.hovered
    readonly property bool open: wanted || hover.hovered || linger.running
    readonly property real maxHeight: parent.height - 112

    x: (rightSide ? parent.width - width - 10 : 10) + (open ? 0 : rightSide ? 10 : -10)
    anchors.verticalCenter: parent.verticalCenter
    radius: 14
    color: theme.panelBg
    border.color: theme.panelBorder
    opacity: open ? 1 : 0
    visible: opacity > 0.01
    Behavior on opacity { NumberAnimation { duration: 140; easing.type: Easing.OutQuad } }
    Behavior on x { NumberAnimation { duration: 160; easing.type: Easing.OutQuad } }

    // A moment's grace, so crossing the gap to the pane doesn't close it.
    onWantedChanged: if (!wanted) linger.restart()
    Timer { id: linger; interval: 220 }
    HoverHandler { id: hover; onHoveredChanged: if (!hovered) linger.restart() }

    // Clicks and the wheel stay here instead of reaching the note.
    MouseArea {
        anchors.fill: parent
        onWheel: (w) => w.accepted = true
    }
}

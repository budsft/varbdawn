import QtQuick

// A round button of the window chrome; content is drawn by the user.
Rectangle {
    id: btn

    property bool shown: false
    property color baseColor
    property color hoverColor
    readonly property bool hovered: area.containsMouse
    signal clicked()

    width: 28
    height: 28
    radius: width / 2
    color: area.containsMouse ? hoverColor : baseColor
    opacity: shown || area.containsMouse ? 1 : 0
    visible: opacity > 0.01
    Behavior on opacity { NumberAnimation { duration: 140; easing.type: Easing.OutQuad } }

    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        onClicked: btn.clicked()
    }
}

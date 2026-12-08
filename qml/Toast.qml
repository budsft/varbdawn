import QtQuick

// Short-lived message at the bottom middle (zoom level, …).
Item {
    id: root

    required property Theme theme

    function show(text) {
        label.text = text;
        pill.opacity = 1;
        hide.restart();
    }

    Rectangle {
        id: pill
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 28
        width: label.implicitWidth + 28
        height: label.implicitHeight + 14
        radius: height / 2
        color: root.theme.panelBg
        border.color: root.theme.panelBorder
        opacity: 0
        visible: opacity > 0.01
        Behavior on opacity { NumberAnimation { duration: 140; easing.type: Easing.OutQuad } }
        Text {
            id: label
            anchors.centerIn: parent
            color: root.theme.text
            font.pixelSize: 14
            font.features: { "tnum": 1 }
        }
    }
    Timer { id: hide; interval: 1000; onTriggered: pill.opacity = 0 }
}

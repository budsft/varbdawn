import QtQuick

// A small text button on a floating panel.
Rectangle {
    id: btn

    required property Theme theme
    property alias text: label.text
    /// Filled with the accent colour.
    property bool primary: false
    signal clicked()

    width: label.implicitWidth + 18
    height: 26
    radius: 7
    opacity: enabled ? 1 : 0.45
    color: primary ? (area.containsMouse ? Qt.lighter(theme.accent, 1.1) : theme.accent)
                   : area.pressed ? theme.chromePressed : area.containsMouse ? theme.chromeHover : "transparent"

    Text {
        id: label
        anchors.centerIn: parent
        color: btn.primary ? (btn.theme.accent.hslLightness > 0.68 ? "#1a1a1a" : "white") : btn.theme.textAccent
        font.pixelSize: 12
        font.weight: Font.Medium
    }
    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        onClicked: btn.clicked()
    }
}

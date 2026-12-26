import QtQuick
import Varbdawn

// Close: top right. Light that rises as the pointer comes closer and fills the
// corner when it is on the button, with a × in it if the settings say so.
QuitGlow {
    id: button

    required property var win
    required property Theme theme
    // Starts dark, so that the first time fades in like all others.
    property bool ready: false
    readonly property bool lit: ready && (click.containsMouse || win.forceChrome)
    readonly property bool shown: ready && (win.nearTopRight || lit)
    // 0 at the edge of the zone, 1 at the button.
    readonly property real closeness: shown ? Math.max(0, 1 - Math.hypot(win.px - win.width + width - source.x, win.py - source.y) / 90) : 0

    Component.onCompleted: ready = true

    tone: Settings.quitGlow
    accent: theme.accent
    crossed: Settings.quitCross ? 1 : 0
    // Without the × the light alone has to show where the button is.
    heat: lit ? 1 : closeness * (Settings.quitCross ? 0.3 : 0.6)
    flare: click.pressed ? 1 : 0
    corner: win.radius
    source: Qt.point(width - 24, 24)

    width: 210
    height: 170
    opacity: shown ? 1 : 0
    visible: opacity > 0.01

    // Lights up quickly, cools down slowly. The durations go by targetValue:
    // one bound to `lit` would only change after the animation has started.
    Behavior on opacity {
        id: fading
        NumberAnimation { duration: fading.targetValue > 0 ? 160 : 520; easing.type: Easing.OutQuad }
    }
    Behavior on heat {
        id: heating
        NumberAnimation { duration: heating.targetValue === 1 ? 280 : 620; easing.type: Easing.OutCubic }
    }
    Behavior on flare { NumberAnimation { duration: 120; easing.type: Easing.OutQuad } }

    // The light stirs when lit and then comes to rest, rather than looping:
    // a running animation makes the render loop draw every vsync.
    onLitChanged: if (lit) {
        stir.to = drift + 1.5;
        stir.restart();
    }
    NumberAnimation {
        id: stir
        target: button
        property: "drift"
        duration: 5000
        easing.type: Easing.OutCubic
    }

    MouseArea {
        id: click
        x: button.width - 38
        y: 10
        width: 28
        height: 28
        hoverEnabled: true
        onClicked: button.win.close()
    }
}

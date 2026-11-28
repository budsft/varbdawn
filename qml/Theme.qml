import QtQuick
import Varbdawn

// Obsidian 1.x default theme colours (from its app.css), light and dark.
QtObject {
    property bool dark: true

    readonly property color bg: dark ? "#1c1c1c" : "#ffffff"
    readonly property color text: dark ? "#dadada" : "#222222"
    readonly property color muted: dark ? "#b3b3b3" : "#5c5c5c"
    readonly property color faint: dark ? "#666666" : "#ababab"
    // --interactive-accent hsl(258 88% 66%); --text-accent is --color-accent-1.
    readonly property color accent: Qt.hsla(258 / 360, 0.88, 0.66, 1)
    readonly property color textAccent: dark ? Qt.hsla(255 / 360, 0.8976, 0.759, 1) : Qt.hsla(257 / 360, 0.8888, 0.7095, 1)
    readonly property color codeBg: dark ? "#232323" : "#fafafa"
    readonly property color border: dark ? "#333333" : "#e4e4e4"
    readonly property color selection: Qt.rgba(accent.r, accent.g, accent.b, dark ? 0.33 : 0.2)
    readonly property color highlight: dark ? Qt.rgba(224 / 255, 222 / 255, 113 / 255, 0.3) : Qt.rgba(224 / 255, 172 / 255, 0, 0.3)
    readonly property color tagBg: Qt.rgba(accent.r, accent.g, accent.b, 0.15)
    readonly property color red: dark ? "#fb464c" : "#e93147"

    // Window chrome (drag pill, close and menu buttons).
    readonly property color chromeBg: dark ? Qt.rgba(1, 1, 1, 0.07) : Qt.rgba(0, 0, 0, 0.05)
    readonly property color chromeHover: dark ? Qt.rgba(1, 1, 1, 0.14) : Qt.rgba(0, 0, 0, 0.1)
    readonly property color frameBorder: dark ? Qt.rgba(1, 1, 1, 0.08) : Qt.rgba(0, 0, 0, 0.12)

    readonly property var editorTheme: ({
        dark: dark,
        text: text,
        muted: muted,
        faint: faint,
        accent: accent,
        link: textAccent,
        codeBg: codeBg,
        highlight: highlight,
        tagBg: tagBg,
        tagText: textAccent,
        fontSize: Settings.fontSize,
        fontFamily: Settings.fontFamily,
        monoFamily: ""
    })
}

import QtQuick
import Varbdawn

// What Live Preview draws in place of markup: code/callout backgrounds,
// quote bars, rules, bullets, task checkboxes, callout icons and footnote
// numbers. Positions come from
// MdEditor in TextEdit coordinates, for the visible area only.
Item {
    id: deco

    required property MdEditor md
    required property Theme theme
    required property real textWidth
    property string fontFamily: Qt.application.font.family
    /// The instance below the text (z < 0) draws backgrounds; the one above
    /// draws everything else.
    property bool below: false

    Repeater {
        model: deco.below ? deco.md.blocks : []
        Rectangle {
            required property var modelData
            y: modelData.y
            width: deco.textWidth
            height: modelData.h
            radius: 4
            color: modelData.color
        }
    }

    Repeater {
        model: deco.below ? [] : deco.md.bars
        Rectangle {
            required property var modelData
            x: modelData.x
            y: modelData.y
            width: 2
            height: modelData.h
            color: deco.theme.bar
        }
    }

    Repeater {
        model: deco.below ? [] : deco.md.rules
        Rectangle {
            required property var modelData
            x: 0
            y: Math.round(modelData.y) - 1
            width: deco.textWidth
            height: 2
            color: deco.theme.border
        }
    }

    Repeater {
        model: deco.below ? [] : deco.md.bullets
        Rectangle {
            required property var modelData
            // --list-bullet-size: .3em
            readonly property real d: Math.max(4, Math.round(deco.theme.px * 0.3))
            x: modelData.x - d / 2
            y: modelData.y - d / 2
            width: d
            height: d
            radius: d / 2
            color: deco.theme.list
        }
    }

    Repeater {
        model: deco.below ? [] : deco.md.tasks
        Rectangle {
            id: box
            required property var modelData
            readonly property real s: Math.round(deco.theme.px * 0.95)
            x: Math.round(modelData.x)
            y: Math.round(modelData.y - s / 2)
            width: s
            height: s
            radius: 4
            color: modelData.checked ? deco.theme.accent : "transparent"
            border.width: modelData.checked ? 0 : 1
            border.color: hover.hovered ? deco.theme.muted : deco.theme.faint

            // Check mark.
            Item {
                visible: box.modelData.checked
                anchors.centerIn: parent
                width: box.s * 0.55
                height: box.s * 0.4
                Rectangle {
                    x: 0; y: parent.height * 0.45
                    width: parent.width * 0.42; height: 2; radius: 1
                    color: deco.theme.bg
                    transformOrigin: Item.Left
                    rotation: 45
                }
                Rectangle {
                    x: parent.width * 0.3; y: parent.height * 0.95
                    width: parent.width * 0.85; height: 2; radius: 1
                    color: deco.theme.bg
                    transformOrigin: Item.Left
                    rotation: -50
                }
            }
            HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: deco.md.toggleTaskAt(box.modelData.pos) }
        }
    }

    // Callouts: the icon before the title, and a title where none is written.
    Repeater {
        model: deco.below ? [] : deco.md.heads
        Item {
            id: head
            required property var modelData
            readonly property real s: Math.round(deco.theme.px * 1.125)
            x: modelData.x
            Image {
                x: Math.round(-head.modelData.slot)
                y: Math.round(head.modelData.y - head.s / 2)
                width: head.s
                height: head.s
                sourceSize: Qt.size(head.s * Screen.devicePixelRatio, head.s * Screen.devicePixelRatio)
                source: head.modelData.icon
            }
            Text {
                visible: text !== ""
                y: head.modelData.base - baselineOffset
                text: head.modelData.title
                textFormat: Text.PlainText
                color: head.modelData.color
                font.family: deco.fontFamily
                font.pixelSize: deco.theme.px
                font.weight: Font.DemiBold
            }
        }
    }

    // Footnote numbers: raised in the text, `1.` before the footnote itself.
    Repeater {
        model: deco.below ? [] : deco.md.notes
        Text {
            required property var modelData
            x: modelData.x
            y: modelData.base - baselineOffset
            text: modelData.text
            color: modelData.def ? deco.theme.muted : deco.theme.textAccent
            font.family: deco.fontFamily
            font.pixelSize: modelData.px
        }
    }
}

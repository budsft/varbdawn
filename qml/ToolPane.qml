import QtQuick
import org.kde.kirigami as Kirigami
import Varbdawn

// Right pane: formatting, view mode, zoom, colours. Loaded on first use
// (Kirigami is only needed for the icons).
Item {
    id: root

    required property MdEditor md
    required property var win
    required property Theme theme
    readonly property alias hovered: pane.hovered
    property Item hoveredButton: null

    component Tool: Rectangle {
        id: tool
        property string icon
        property string tip
        property bool checked: false
        signal clicked()
        anchors.horizontalCenter: parent ? parent.horizontalCenter : undefined
        width: 32
        height: 32
        radius: 9
        color: area.pressed ? root.theme.chromePressed : area.containsMouse || checked ? root.theme.chromeHover : "transparent"
        Kirigami.Icon {
            anchors.centerIn: parent
            width: 18
            height: 18
            source: tool.icon
            isMask: true
            color: tool.checked ? root.theme.textAccent : root.theme.text
        }
        MouseArea {
            id: area
            anchors.fill: parent
            hoverEnabled: true
            onClicked: tool.clicked()
            onContainsMouseChanged: {
                if (containsMouse)
                    root.hoveredButton = tool;
                else if (root.hoveredButton === tool)
                    root.hoveredButton = null;
            }
        }
    }
    component Separator: Item {
        width: 32
        height: 9
        Rectangle { anchors.centerIn: parent; width: 22; height: 1; color: root.theme.panelBorder }
    }

    SidePane {
        id: pane
        theme: root.theme
        rightSide: true
        wanted: root.win.nearRight
        width: 44
        height: Math.min(maxHeight, tools.height + 12)

        Flickable {
            id: view
            anchors.fill: parent
            anchors.margins: 6
            contentHeight: tools.height
            clip: true
            interactive: contentHeight > height
            boundsBehavior: Flickable.StopAtBounds

            Column {
                id: tools
                width: view.width

                Tool { icon: "list-add"; tip: "All markup (Ctrl+/)"; onClicked: root.win.openMarkup() }
                Tool { icon: "format-text-bold"; tip: "Bold (Ctrl+B)"; onClicked: root.win.insertMarkup("wrap", "**") }
                Tool { icon: "format-text-italic"; tip: "Italic (Ctrl+I)"; onClicked: root.win.insertMarkup("wrap", "*") }
                Tool { icon: "draw-highlight"; tip: "Highlight"; onClicked: root.win.insertMarkup("wrap", "==") }
                Tool { icon: "format-text-code"; tip: "Inline code"; onClicked: root.win.insertMarkup("wrap", "`") }
                Tool { icon: "insert-link"; tip: "Link (Ctrl+K)"; onClicked: root.win.insertMarkup("link") }
                Separator {}
                Tool { icon: "document-edit"; tip: "Live Preview"; checked: root.md.mode === 0; onClicked: root.win.setMode(0) }
                Tool { icon: "code-context"; tip: "Source mode (Ctrl+Shift+E)"; checked: root.md.mode === 1; onClicked: root.win.setMode(1) }
                Tool { icon: "view-readermode"; tip: "Reading view (Ctrl+E)"; checked: root.md.mode === 2; onClicked: root.win.setMode(2) }
                Separator {}
                Tool { icon: "zoom-in"; tip: "Zoom in (Ctrl+wheel)"; onClicked: root.win.stepZoom(1) }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    height: 20
                    verticalAlignment: Text.AlignVCenter
                    text: Math.round(root.win.zoom * 100) + "%"
                    color: root.theme.muted
                    font.pixelSize: 10
                    MouseArea { anchors.fill: parent; onClicked: root.win.setZoom(1) }
                }
                Tool { icon: "zoom-out"; tip: "Zoom out (Ctrl+wheel)"; onClicked: root.win.stepZoom(-1) }
                Separator {}
                Tool { icon: "edit-find"; tip: "Find (Ctrl+F)"; onClicked: root.win.openFind(false) }
                Tool { icon: "color-management"; tip: "Colours"; onClicked: root.win.openSettings(1) }
            }
        }

        Rectangle {
            readonly property Item target: root.hoveredButton
            visible: target !== null && pane.open
            anchors.right: parent.left
            anchors.rightMargin: 6
            y: target ? view.y + target.y - view.contentY + (target.height - height) / 2 : 0
            width: tipText.implicitWidth + 14
            height: tipText.implicitHeight + 8
            radius: 6
            color: root.theme.panelBg
            border.color: root.theme.panelBorder
            Text {
                id: tipText
                anchors.centerIn: parent
                text: root.hoveredButton ? root.hoveredButton.tip : ""
                color: root.theme.text
                font.pixelSize: 11
            }
        }
    }
}

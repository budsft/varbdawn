import QtQuick
import Varbdawn

// Left pane: the note's outline (click to jump), recent notes and counts.
Item {
    id: root

    required property MdEditor md
    required property var win
    required property Theme theme
    required property TextEdit edit
    required property Flickable flick

    property var headings: []
    property int current: -1
    readonly property int minLevel: headings.reduce((m, h) => Math.min(m, h.level), 6)
    readonly property var recent: Array.from(Settings.recent).filter(p => p !== md.filePath).slice(0, 5)

    /// A heading without its inline markup.
    function plain(t) {
        return t.replace(/!?\[\[(?:[^\]|]*\|)?([^\]]*)\]\]/g, "$1").replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1").replace(/\*+|==|~~|`/g, "");
    }
    function refresh() {
        headings = md.headings();
        track();
    }
    /// The heading whose section is at the top of the window.
    function track() {
        const y = flick.contentY - edit.y + 48;
        let lo = 0, hi = headings.length;
        while (lo < hi) {
            const mid = (lo + hi) >> 1;
            if (edit.positionToRectangle(headings[mid].position).y <= y)
                lo = mid + 1;
            else
                hi = mid;
        }
        current = lo - 1;
    }

    Connections {
        target: root.md
        enabled: pane.open
        function onStatsChanged() { root.refresh() }
    }
    Connections {
        target: root.flick
        enabled: pane.open
        function onContentYChanged() { root.track() }
    }

    component Label: Text {
        color: root.theme.faint
        font.pixelSize: 11
        font.weight: Font.DemiBold
        leftPadding: 10
        bottomPadding: 4
    }
    component Entry: Rectangle {
        id: entry
        property alias text: entryText.text
        property alias textColor: entryText.color
        property alias weight: entryText.font.weight
        property real indent: 0
        signal clicked()
        width: list.width
        height: 26
        radius: 7
        color: area.pressed ? root.theme.chromePressed : area.containsMouse ? root.theme.chromeHover : "transparent"
        Text {
            id: entryText
            anchors.verticalCenter: parent.verticalCenter
            x: 10 + entry.indent
            width: parent.width - x - 8
            elide: Text.ElideRight
            textFormat: Text.PlainText
            color: root.theme.text
            font.pixelSize: 13
        }
        MouseArea {
            id: area
            anchors.fill: parent
            hoverEnabled: true
            onClicked: entry.clicked()
        }
    }

    SidePane {
        id: pane
        theme: root.theme
        wanted: root.win.nearLeft
        // Fits the empty space beside the text when there is enough of it.
        width: Math.min(root.width - 40, Math.max(210, Math.min(290, root.edit.x - 22)))
        height: Math.min(maxHeight, list.height + footer.height + 26)
        onOpenChanged: if (open) root.refresh()
        Component.onCompleted: root.refresh()

        Flickable {
            id: view
            x: 8
            y: 10
            width: parent.width - 16
            height: parent.height - footer.height - 22
            contentHeight: list.height
            clip: true
            interactive: contentHeight > height
            boundsBehavior: Flickable.StopAtBounds

            Column {
                id: list
                width: view.width
                Label { text: "OUTLINE" }
                Repeater {
                    model: root.headings
                    Entry {
                        required property var modelData
                        required property int index
                        text: root.plain(modelData.text) || "Untitled"
                        indent: (modelData.level - root.minLevel) * 12
                        textColor: index === root.current ? root.theme.textAccent : modelData.level === root.minLevel ? root.theme.text : root.theme.muted
                        weight: index === root.current ? Font.DemiBold : Font.Normal
                        onClicked: root.win.goTo(modelData.position)
                    }
                }
                Text {
                    visible: root.headings.length === 0
                    width: parent.width
                    leftPadding: 10
                    rightPadding: 10
                    wrapMode: Text.Wrap
                    text: "Start a line with # to add a heading."
                    color: root.theme.muted
                    font.pixelSize: 12
                }
                Item { width: 1; height: 12; visible: root.recent.length > 0 }
                Label { text: "RECENT"; visible: root.recent.length > 0 }
                Repeater {
                    model: root.recent
                    Entry {
                        required property string modelData
                        text: modelData.replace(/^.*\//, "").replace(/\.(md|markdown)$/i, "")
                        textColor: root.theme.muted
                        onClicked: root.win.openPath(modelData)
                    }
                }
            }
        }

        Text {
            id: footer
            anchors.bottom: parent.bottom
            x: 18
            width: parent.width - 36
            height: 30
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
            color: root.md.saveState === "error" ? root.theme.red : root.theme.faint
            font.pixelSize: 11
            text: root.md.wordCount.toLocaleString(Qt.locale(), "f", 0) + " words · "
                  + (root.md.saveState === "error" ? "Save failed" : root.md.dirty ? "Not saved" : root.md.hasFile ? "Saved" : "New note")
        }
    }
}

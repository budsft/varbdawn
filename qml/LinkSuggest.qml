import QtQuick
import QtQuick.Window
import Varbdawn

// Suggestions while a `[[link` is typed: the files of the note's folder, or of
// the folder typed so far (`example/`, `../`). Enter or Tab takes one, a
// folder goes into it; Escape closes the list. Loaded on the first `[[`.
Item {
    id: root

    required property MdEditor md
    required property var win
    required property Theme theme
    required property TextEdit editor

    property bool opened: false
    property var link: ({ found: false })
    /// Folder of the link typed so far, and what follows it.
    property string folder: ""
    property string prefix: ""
    property string listed: "\u0000"
    /// Bumped when a folder was listed.
    property int listing: 0
    property int selected: 0
    /// Escape closes the list until the cursor leaves that link.
    property int dismissed: -1

    readonly property var shown: listing >= 0 && opened ? md.folderMatches(prefix, link.embed) : []

    /// Look at the cursor again (after each change).
    function update() {
        const l = md.linkQuery();
        if (!l.found || l.start === dismissed) {
            if (!l.found)
                dismissed = -1;
            opened = false;
            return;
        }
        link = l;
        const slash = l.query.lastIndexOf("/");
        folder = l.query.slice(0, slash + 1);
        prefix = l.query.slice(slash + 1);
        if (folder !== listed) {
            listed = folder;
            md.listFolder(folder);
        }
        selected = Math.min(selected, Math.max(0, shown.length - 1));
        opened = true;
    }
    function close() {
        dismissed = link.start;
        opened = false;
    }
    function move(by) {
        selected = (selected + by + shown.length) % Math.max(1, shown.length);
        list.positionViewAtIndex(selected, ListView.Contain);
    }
    function accept(i) {
        const e = shown[i];
        if (!e)
            return false;
        const name = e.folder ? e.label : link.embed && !e.note ? e.name : e.label;
        selected = 0;
        md.completeLink(link.start, link.end, tidy(folder + name), link.closed);
        return true;
    }
    /// `example/../` is where it started: going up out of a folder that was
    /// gone into leaves no trace in the link. Leading `../` stay.
    function tidy(path) {
        const out = [];
        for (const part of path.split("/")) {
            const last = out[out.length - 1];
            if (part === ".." && out.length > 0 && last !== ".." && last !== "." && last !== "")
                out.pop();
            else
                out.push(part);
        }
        // A folder keeps its `/`; going up to the note's own folder leaves "".
        return out.join("/");
    }
    /// Keys the list takes while it is open; returns whether it did.
    function key(k) {
        if (!opened)
            return false;
        switch (k) {
        case Qt.Key_Down: move(1); return true;
        case Qt.Key_Up: move(-1); return true;
        case Qt.Key_Return:
        case Qt.Key_Enter:
        case Qt.Key_Tab: return shown.length > 0 && accept(selected);
        case Qt.Key_Escape: close(); return true;
        }
        return false;
    }

    Connections {
        target: root.md
        function onFolderListed(folder) {
            if (folder === root.listed)
                root.listing++;
        }
        function onModeChanged() { root.opened = false }
    }

    Rectangle {
        id: card
        readonly property rect at: {
            root.opened; // follow the cursor
            const r = root.editor.cursorRectangle, p = root.editor.mapToItem(root, r.x, r.y);
            return Qt.rect(p.x, p.y, r.width, r.height);
        }
        readonly property bool below: at.y + at.height + height + 8 < root.height
        x: Math.round(Math.max(8, Math.min(root.width - width - 8, at.x - 12)))
        y: Math.round(below ? at.y + at.height + 4 : at.y - height - 4)
        width: 300
        height: Math.min(list.contentHeight, 8 * 28) + 10
        radius: 10
        color: root.theme.panelBg
        border.color: root.theme.panelBorder
        visible: root.opened

        ListView {
            id: list
            anchors.fill: parent
            anchors.margins: 5
            clip: true
            model: root.shown
            currentIndex: root.selected
            boundsBehavior: Flickable.StopAtBounds
            delegate: Rectangle {
                id: row
                required property var modelData
                required property int index
                readonly property bool up: modelData.name === ".."
                readonly property bool picture: /\.(png|jpe?g|gif|svg|webp|bmp|avif)$/i.test(modelData.name)
                width: list.width
                height: 28
                radius: 6
                color: index === root.selected ? root.theme.chromeHover : "transparent"
                Image {
                    id: icon
                    anchors.left: parent.left
                    anchors.leftMargin: 8
                    anchors.verticalCenter: parent.verticalCenter
                    width: 16
                    height: 16
                    sourceSize: Qt.size(16 * Screen.devicePixelRatio, 16 * Screen.devicePixelRatio)
                    source: root.md.fileIcon(row.up ? "folder-up" : row.modelData.folder ? "folder" : row.modelData.note ? "file-text" : row.picture ? "image" : "file",
                                             row.modelData.folder ? root.theme.accent : root.theme.muted)
                }
                Text {
                    anchors.left: icon.right
                    anchors.right: chevron.visible ? chevron.left : parent.right
                    anchors.leftMargin: 8
                    anchors.rightMargin: 8
                    anchors.verticalCenter: parent.verticalCenter
                    // `/` is what gets written; the icon says it already.
                    text: row.modelData.folder ? row.modelData.label.replace(/\/$/, "") : row.modelData.label
                    textFormat: Text.PlainText
                    elide: Text.ElideMiddle
                    color: root.theme.text
                    font.pixelSize: 13
                }
                Image {
                    id: chevron
                    visible: row.modelData.folder
                    anchors.right: parent.right
                    anchors.rightMargin: 6
                    anchors.verticalCenter: parent.verticalCenter
                    width: 14
                    height: 14
                    sourceSize: Qt.size(14 * Screen.devicePixelRatio, 14 * Screen.devicePixelRatio)
                    source: visible ? root.md.fileIcon("chevron-right", root.theme.faint) : ""
                }
                MouseArea {
                    anchors.fill: parent
                    onClicked: {
                        root.accept(row.index);
                        root.editor.forceActiveFocus();
                    }
                }
            }
        }
        Text {
            visible: root.shown.length === 0
            anchors.centerIn: parent
            text: root.md.folderEmpty() && root.listing > 0 ? "Nothing in this folder" : "No match"
            color: root.theme.muted
            font.pixelSize: 13
        }
    }
}

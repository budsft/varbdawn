import QtQuick
import QtQuick.Window
import QtQuick.Controls as QQC2
import Varbdawn

// The bottom-left menu. Loaded on first use (QQC2 + the KDE desktop style
// aren't needed for the editor itself).
Item {
    id: root

    required property MdEditor md
    required property Window win
    required property Item anchorItem
    readonly property alias menuOpen: menu.visible

    function openAt(x, y) {
        menu.x = x;
        menu.y = Math.max(8, y - menu.implicitHeight - 6);
        menu.open();
    }

    function fmt(n) { return Number(n).toLocaleString(Qt.locale(), "f", 0) }

    QQC2.Menu {
        id: menu
        onClosed: root.win.contentItem.forceActiveFocus()

        QQC2.MenuItem { text: "New note"; icon.name: "document-new"; onTriggered: App.requestOpen("") }
        QQC2.MenuItem { text: "Open…"; icon.name: "document-open"; onTriggered: root.win.dialogs().open() }
        QQC2.Menu {
            id: recentMenu
            title: "Open recent"
            icon.name: "document-open-recent"
            enabled: Settings.recent.length > 0
            Instantiator {
                model: Settings.recent
                delegate: QQC2.MenuItem {
                    required property string modelData
                    text: modelData.replace(/^.*\//, "") + "  —  " + modelData.replace(/\/[^\/]*$/, "")
                    onTriggered: root.win.openPath(modelData)
                }
                onObjectAdded: (i, o) => recentMenu.insertItem(i, o)
                onObjectRemoved: (i, o) => recentMenu.removeItem(o)
            }
        }
        QQC2.MenuItem { text: "Save as…"; icon.name: "document-save-as"; onTriggered: root.win.saveAs() }
        QQC2.MenuItem {
            text: "Show in folder"
            icon.name: "folder-open"
            enabled: root.md.hasFile
            onTriggered: App.showInFolder(root.md.filePath)
        }
        QQC2.MenuSeparator {}
        QQC2.MenuItem { text: "Find…"; icon.name: "edit-find"; onTriggered: root.win.openFind(false) }
        QQC2.MenuItem { text: "Replace…"; icon.name: "edit-find-replace"; onTriggered: root.win.openFind(true) }
        QQC2.MenuItem { text: "Insert markup…"; icon.name: "insert-text"; onTriggered: root.win.openMarkup() }
        QQC2.Menu {
            id: outlineMenu
            title: "Outline"
            icon.name: "view-list-tree"
            onAboutToShow: outline.model = root.md.headings()
            Instantiator {
                id: outline
                delegate: QQC2.MenuItem {
                    required property var modelData
                    text: "    ".repeat(modelData.level - 1) + modelData.text
                    onTriggered: {
                        root.win.contentItem.forceActiveFocus();
                        root.md.requestSelection(modelData.position, modelData.position);
                    }
                }
                onObjectAdded: (i, o) => outlineMenu.insertItem(i, o)
                onObjectRemoved: (i, o) => outlineMenu.removeItem(o)
            }
        }
        QQC2.MenuSeparator {}
        QQC2.MenuItem { text: "Live Preview"; checkable: true; checked: root.md.mode === 0; onTriggered: root.win.setMode(0) }
        QQC2.MenuItem { text: "Source mode"; checkable: true; checked: root.md.mode === 1; onTriggered: root.win.setMode(1) }
        QQC2.MenuItem { text: "Reading view"; checkable: true; checked: root.md.mode === 2; onTriggered: root.win.setMode(2) }
        QQC2.MenuSeparator {}
        QQC2.MenuItem {
            text: "Fullscreen"
            icon.name: "view-fullscreen"
            checkable: true
            checked: root.win.fullscreen
            onTriggered: root.win.toggleFullscreen()
        }
        QQC2.MenuItem {
            text: "Always on top"
            icon.name: "window-keep-above"
            checkable: true
            checked: root.win.alwaysOnTop
            onTriggered: root.win.alwaysOnTop = !root.win.alwaysOnTop
        }
        QQC2.MenuItem { text: "Settings…"; icon.name: "configure"; onTriggered: root.win.openSettings() }
        QQC2.MenuSeparator {}
        QQC2.MenuItem {
            enabled: false
            text: root.fmt(root.md.wordCount) + " words · " + root.fmt(root.md.charCount) + " characters · "
                  + (root.md.saveState === "error" ? "Save failed" : root.md.dirty ? "Not saved" : "Saved")
        }
    }
}

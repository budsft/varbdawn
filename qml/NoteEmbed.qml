import QtQuick
import Varbdawn

// A note, or a section of one, shown inside another: its name and its text in
// Reading view. Follows the file on disk and is never saved from here.
Item {
    id: root

    /// The editor of the note around it.
    required property MdEditor host
    required property Theme theme
    required property TextEdit editor
    /// An entry of MdEditor.embeds.
    required property var file

    readonly property string path: file.path || ""
    readonly property string section: file.section || ""
    readonly property string fileId: file.id || ""
    readonly property real pad: Math.round(theme.px * 0.75)
    readonly property real titleHeight: title.y + title.height
    implicitHeight: pad / 2 + title.height + (problem.visible ? problem.height : text.contentHeight) + pad / 2

    function load() {
        if (path === "")
            return;
        md.openEmbed(path, section);
    }
    function report() {
        if (fileId !== "" && width > 0)
            host.setNoteHeight(fileId, implicitHeight);
    }
    // Once for several changes; a timer ends with the item, unlike callLater.
    Timer {
        id: later
        property bool reload: true
        interval: 0
        running: true
        onTriggered: {
            if (reload) {
                reload = false;
                root.load();
            }
            root.report();
        }
    }
    function reload() {
        later.reload = true;
        later.restart();
    }
    onPathChanged: reload()
    onSectionChanged: reload()
    onFileIdChanged: later.restart()
    onImplicitHeightChanged: later.restart()

    Rectangle {
        width: 2
        height: root.implicitHeight
        color: root.theme.accent
    }
    Text {
        id: title
        x: root.pad * 1.5
        y: root.pad / 2
        width: parent.width - x
        height: Math.round(root.theme.px * 1.75)
        text: (root.file.name || "") + (root.section !== "" ? " › " + root.section.replace(/^\^.*/, "block").replace(/#/g, " › ") : "")
        textFormat: Text.PlainText
        elide: Text.ElideRight
        color: root.theme.textAccent
        font.family: root.editor.font.family
        font.pixelSize: root.theme.px
        font.weight: Font.DemiBold
    }
    Text {
        id: problem
        visible: md.errorString !== ""
        anchors.left: title.left
        anchors.top: title.bottom
        width: title.width
        text: md.errorString
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: root.theme.muted
        font: text.font
    }
    TextEdit {
        id: text
        visible: !problem.visible
        anchors.left: title.left
        anchors.top: title.bottom
        width: title.width
        textFormat: TextEdit.PlainText
        wrapMode: TextEdit.Wrap
        font: root.editor.font
        color: root.theme.text
        readOnly: true
        selectByMouse: false
        activeFocusOnPress: false
        tabStopDistance: root.editor.tabStopDistance

        MdEditor {
            id: md
            nested: true
            mode: 2
            autosave: false
            textDocument: text.textDocument
            theme: root.theme.editorTheme
            viewportHeight: 100000 // all of it; excerpts are short
            textWidth: text.width
        }
        Decorations {
            anchors.fill: parent
            z: -1
            below: true
            md: md
            theme: root.theme
            textWidth: text.width
        }
        Decorations {
            anchors.fill: parent
            enabled: false // the checkboxes belong to the other note
            md: md
            theme: root.theme
            textWidth: text.width
            fontFamily: text.font.family
        }
        Loader {
            readonly property bool needed: md.hasTables
            anchors.fill: parent
            onNeededChanged: if (needed && !item) setSource("Tables.qml", { md: md, theme: root.theme, editor: text })
        }
        Loader {
            readonly property bool needed: md.embeds.length > 0
            anchors.fill: parent
            onNeededChanged: if (needed && !item) setSource("Embeds.qml", { md: md, theme: root.theme, editor: text })
        }
    }
}

import QtQuick
import Varbdawn

// The pictures and notes that `![[file]]` and `![alt](file)` show in the text.
// MdEditor says which and where (see MdEditor.embeds).
Item {
    id: root

    required property MdEditor md
    required property Theme theme
    required property TextEdit editor
    /// The window, or null inside an embedded note, where nothing is clickable.
    property var win: null

    // One entry per place in md.embeds. A list model, because the items of any
    // other are all created again when it changes.
    ListModel { id: places }
    function sync() {
        while (places.count < md.embeds.length)
            places.append({ place: places.count });
    }
    Component.onCompleted: sync()
    Connections {
        target: root.md
        function onEmbedsChanged() { root.sync() }
    }

    Repeater {
        model: places
        Item {
            id: embed
            required property int index
            readonly property var file: root.md.embeds[index] || {}
            readonly property int kind: file.kind || 0
            visible: kind !== 0
            x: file.x || 0
            y: file.y || 0
            width: file.w || 0
            height: file.h || 0

            Image {
                id: picture
                // Decoded at about the size shown, in steps, so that resizing
                // the window doesn't decode it over and over.
                readonly property real side: Math.ceil(Math.max(embed.width, embed.height) * Screen.devicePixelRatio / 128) * 128
                readonly property real ratio: side / Math.max(1, embed.width, embed.height)
                anchors.fill: parent
                asynchronous: true
                autoTransform: true
                retainWhileLoading: true
                source: embed.kind === 1 ? embed.file.source : ""
                // The size is that before turning; a square fits either way.
                sourceSize: embed.file.turned ? Qt.size(side, side) : Qt.size(Math.ceil(embed.width * ratio), Math.ceil(embed.height * ratio))
            }
            Text {
                visible: embed.kind === 1 && picture.status === Image.Error
                width: parent.width
                text: "Can't show " + (embed.file.name || "")
                textFormat: Text.PlainText
                elide: Text.ElideRight
                color: root.theme.muted
                font.pixelSize: root.theme.px
            }
            Loader {
                id: note
                readonly property bool needed: embed.kind === 2
                width: parent.width
                onNeededChanged: load()
                Component.onCompleted: load()
                function load() {
                    if (!needed)
                        source = "";
                    else if (!item && root.win)
                        setSource("NoteEmbed.qml", { host: root.md, theme: root.theme, editor: root.editor, file: Qt.binding(() => embed.file) });
                }
            }

            // Like a link in its place: a click shows the source, Ctrl+click
            // opens the file; in Reading view a click opens it.
            MouseArea {
                anchors.fill: parent
                enabled: root.win !== null
                readonly property bool opens: root.md.mode === 2
                cursorShape: opens ? Qt.PointingHandCursor : Qt.ArrowCursor
                onPressed: root.win.hideHover()
                onClicked: (m) => {
                    root.editor.forceActiveFocus();
                    const onTitle = note.item !== null && m.y < note.item.titleHeight;
                    if (opens || onTitle || (m.modifiers & Qt.ControlModifier))
                        root.win.followLink(embed.file.start);
                    else
                        root.editor.cursorPosition = embed.file.end;
                }
            }
        }
    }
}

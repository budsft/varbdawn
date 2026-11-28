import QtQuick
import QtQuick.Window
import Varbdawn

// One note. Deliberately only QtQuick + our module at startup: the menu,
// settings, find bar and dialogs (QQC2/Kirigami/Dialogs) load on first use.
Window {
    id: win

    property string initialPath
    readonly property string filePath: md.filePath
    readonly property bool fullscreen: visibility === Window.FullScreen
    readonly property bool maximized: visibility === Window.Maximized
    readonly property bool square: fullscreen || maximized
    readonly property real radius: square ? 0 : Settings.cornerRadius
    readonly property bool systemDark: Qt.styleHints.colorScheme === Qt.ColorScheme.Dark
        || (Qt.styleHints.colorScheme === Qt.ColorScheme.Unknown && palette.window.hslLightness < 0.5)
    readonly property bool dark: Settings.theme === 2 || (Settings.theme === 0 && systemDark)
    property bool typing: false
    property bool alwaysOnTop: false
    property bool forceClose: false
    property int shotArm: 0
    // --show-chrome (with --screenshot): draw the hover controls for testing.
    readonly property bool forceChrome: Qt.application.arguments.indexOf("--show-chrome") >= 0

    width: Settings.windowWidth
    height: Settings.windowHeight
    minimumWidth: 320
    minimumHeight: 200
    color: "transparent"
    flags: Qt.Window | Qt.FramelessWindowHint | (alwaysOnTop ? Qt.WindowStaysOnTopHint : 0)
    title: (md.dirty && !Settings.autosave ? "• " : "") + md.fileName + " — varbdawn"
    visible: true

    Theme { id: theme; dark: win.dark }

    function toggleFullscreen() {
        win.visibility = win.fullscreen ? Window.Windowed : Window.FullScreen;
    }
    function toggleMaximized() {
        win.visibility = win.maximized ? Window.Windowed : Window.Maximized;
    }
    function setMode(m) {
        md.mode = m;
        edit.forceActiveFocus();
    }
    function openPath(path) {
        // Replace an empty, untouched note; otherwise open another window.
        if (!md.hasFile && !md.dirty && edit.length === 0) {
            if (md.open(path))
                Settings.addRecent(md.filePath);
        } else {
            App.requestOpen(path);
        }
    }
    function lazy(loader, url, props) {
        if (!loader.item)
            loader.setSource(url, props || {});
        return loader.item;
    }
    function openMenu() {
        const m = lazy(menuLoader, "AppMenu.qml", { md: md, win: win, anchorItem: menuButton });
        m.openAt(menuButton.x, menuButton.y);
    }
    function openSettings() {
        lazy(settingsLoader, "SettingsCard.qml", { win: win, theme: theme }).open();
    }
    function openFind(replace) {
        const f = lazy(findLoader, "FindBar.qml", { md: md, edit: edit, theme: theme });
        f.show(replace, edit.selectedText);
    }
    function dialogs() {
        return lazy(dialogLoader, "Dialogs.qml", { md: md, win: win });
    }
    function saveAs() {
        dialogs().saveAs();
    }
    function save() {
        if (md.hasFile)
            md.save();
        else
            saveAs();
    }
    function followLink(pos) {
        const l = md.linkAt(pos);
        if (!l.found)
            return false;
        if (l.wiki || (l.resolved !== "" && !l.resolved.includes("://"))) {
            if (l.resolved === "")
                return false;
            if (/\.(md|markdown)$/i.test(l.resolved))
                App.requestOpen(l.resolved);
            else
                Qt.openUrlExternally("file://" + l.resolved);
        } else {
            Qt.openUrlExternally(l.resolved !== "" ? l.resolved : l.target);
        }
        return true;
    }

    onActiveChanged: if (!active && Settings.autosave) md.flush()
    onClosing: (close) => {
        if (win.forceClose)
            return;
        if (md.hasFile && (Settings.autosave || !md.dirty)) {
            md.flush();
        } else if (md.dirty && (md.hasFile || edit.length > 0)) {
            close.accepted = false;
            dialogs().confirmClose();
            return;
        }
        if (win.visibility === Window.Windowed) {
            Settings.windowWidth = win.width;
            Settings.windowHeight = win.height;
            Settings.save();
        }
    }

    Component.onCompleted: {
        md.setPrefs(Settings.smartLists, Settings.autoPairBrackets, Settings.autoPairMarkdown, Settings.indentTabs, Settings.tabSize);
        md.mode = Settings.defaultView;
        if (initialPath !== "" && md.open(initialPath))
            Settings.addRecent(md.filePath);
        edit.forceActiveFocus();
        // --cursor=N (testing): place the cursor, e.g. inside a code block.
        const ca = Qt.application.arguments.find(a => a.startsWith("--cursor="));
        if (ca)
            Qt.callLater(() => edit.cursorPosition = parseInt(ca.slice(9)));
    }

    // Bench / screenshot hooks.
    onFrameSwapped: {
        if (shotArm === 0) {
            shotArm = 1;
            if (App.bench) {
                App.log("bench: first frame " + App.elapsedMs().toFixed(1) + " ms after exec");
                Qt.quit();
            } else if (App.screenshot !== "") {
                shotTimer.start();
            } else if (App.selftest) {
                selfTestLoader.setSource("SelfTest.qml", { md: md, edit: edit });
            }
        }
    }
    Timer {
        id: shotTimer
        interval: 400
        onTriggered: win.contentItem.grabToImage(r => { r.saveToFile(App.screenshot); Qt.quit(); })
    }

    // ---- shortcuts
    Shortcut { sequences: [StandardKey.Save]; onActivated: win.save() }
    Shortcut { sequence: "Ctrl+Shift+S"; onActivated: win.saveAs() }
    Shortcut { sequences: [StandardKey.New]; onActivated: App.requestOpen("") }
    Shortcut { sequences: [StandardKey.Open]; onActivated: win.dialogs().open() }
    Shortcut { sequences: [StandardKey.Find]; onActivated: win.openFind(false) }
    Shortcut { sequence: "Ctrl+H"; onActivated: win.openFind(true) }
    Shortcut { sequence: "Ctrl+E"; onActivated: win.setMode(md.mode === 2 ? 0 : 2) }
    Shortcut { sequence: "Ctrl+Shift+E"; onActivated: win.setMode(md.mode === 1 ? 0 : 1) }
    Shortcut { sequence: "Ctrl+,"; onActivated: win.openSettings() }
    Shortcut { sequence: "F11"; onActivated: win.toggleFullscreen() }
    Shortcut { sequences: [StandardKey.Close]; onActivated: win.close() }
    Shortcut { sequences: [StandardKey.Quit]; onActivated: Qt.quit() }
    Shortcut { sequences: ["Ctrl+=", "Ctrl++"]; onActivated: Settings.fontSize = Math.min(40, Settings.fontSize + 1) }
    Shortcut { sequence: "Ctrl+-"; onActivated: Settings.fontSize = Math.max(8, Settings.fontSize - 1) }
    Shortcut { sequence: "Ctrl+0"; onActivated: Settings.fontSize = 16 }
    Shortcut { sequence: "Escape"; enabled: win.fullscreen; onActivated: win.toggleFullscreen() }
    Shortcut { sequence: "Menu"; onActivated: win.openMenu() }

    // ---- frame
    Rectangle {
        id: frame
        anchors.fill: parent
        radius: win.radius
        color: theme.bg
        border.width: win.square ? 0 : 1
        border.color: theme.frameBorder
    }

    Flickable {
        id: flick
        anchors.fill: parent
        // Inset by the corner radius so text never meets a rounded corner.
        anchors.topMargin: Math.max(1, win.radius * 0.5)
        anchors.bottomMargin: Math.max(1, win.radius * 0.5)
        clip: true
        contentWidth: width
        contentHeight: edit.y + edit.height + bottomPad
        boundsBehavior: Flickable.StopAtBounds
        flickableDirection: Flickable.VerticalFlick
        // --file-margins: 32px top, generous bottom like Obsidian.
        readonly property real topPad: 32
        readonly property real bottomPad: Math.max(64, height * 0.4)
        readonly property real sidePad: Math.max(32, win.radius + 16)

        function ensureVisible(r) {
            const top = edit.y + r.y, bottom = top + r.height;
            if (top < contentY + 8)
                contentY = Math.max(0, top - 8);
            else if (bottom > contentY + height - 8)
                contentY = Math.min(Math.max(0, contentHeight - height), bottom - height + 8);
        }

        TextEdit {
            id: edit
            x: Math.round((flick.width - width) / 2)
            y: flick.topPad
            width: Settings.readableLineLength ? Math.min(Settings.lineWidth, flick.width - 2 * flick.sidePad) : flick.width - 2 * flick.sidePad
            height: Math.max(contentHeight, flick.height - flick.topPad - flick.bottomPad)
            textFormat: TextEdit.PlainText
            wrapMode: TextEdit.Wrap
            font.family: Settings.fontFamily !== "" ? Settings.fontFamily : Qt.application.font.family
            font.pixelSize: Settings.fontSize
            color: theme.text
            selectionColor: theme.selection
            selectedTextColor: theme.text
            selectByMouse: true
            persistentSelection: true
            readOnly: md.mode === 2 || md.readOnly
            tabStopDistance: spaceMetrics.advanceWidth * Settings.tabSize
            onCursorRectangleChanged: flick.ensureVisible(cursorRectangle)
            Keys.onPressed: (e) => {
                win.typing = true;
                if (md.key(e.key, e.modifiers, e.text))
                    e.accepted = true;
            }

            TextMetrics { id: spaceMetrics; font: edit.font; text: " " }

            MdEditor {
                id: md
                textDocument: edit.textDocument
                cursorPosition: edit.cursorPosition
                selectionStart: edit.selectionStart
                selectionEnd: edit.selectionEnd
                theme: theme.editorTheme
                viewportTop: flick.contentY - edit.y
                viewportHeight: flick.height
                textWidth: edit.width
                autosave: Settings.autosave
                autosaveDelay: Settings.autosaveDelayMs
                onRequestSelection: (anchor, cursor) => {
                    if (anchor === cursor)
                        edit.cursorPosition = cursor;
                    else
                        edit.select(anchor, cursor);
                }
                onExternalChange: (conflict) => win.dialogs().externalChange(conflict)
            }

            Decorations {
                anchors.fill: parent
                z: -1
                below: true
                md: md
                theme: theme
                textWidth: edit.width
            }
            Decorations {
                anchors.fill: parent
                md: md
                theme: theme
                textWidth: edit.width
            }

            // Click a link in Live Preview / Reading, Ctrl+click in Source.
            TapHandler {
                acceptedButtons: Qt.LeftButton
                onTapped: (point) => {
                    const ctrl = point.modifiers & Qt.ControlModifier;
                    if (md.mode === 1 && !ctrl)
                        return;
                    const pos = edit.positionAt(point.position.x, point.position.y);
                    win.followLink(pos);
                }
            }
        }
    }

    // ---- pointer-near-edge chrome
    HoverHandler {
        id: hover
        onPointChanged: win.typing = false
    }
    readonly property real px: hover.point.position.x
    readonly property real py: hover.point.position.y
    readonly property bool nearTop: forceChrome || hover.hovered && !typing && py < 56 && Math.abs(px - width / 2) < 120
    readonly property bool nearTopRight: forceChrome || hover.hovered && !typing && py < 72 && px > width - 96
    readonly property bool nearBottomLeft: forceChrome || hover.hovered && !typing && py > height - 72 && px < 96

    // Drag handle: a pill with six dots, top middle.
    Rectangle {
        id: dragPill
        anchors.horizontalCenter: parent.horizontalCenter
        y: 8
        width: 52
        height: 20
        radius: height / 2
        color: dragArea.containsMouse ? theme.chromeHover : theme.chromeBg
        opacity: (win.nearTop || dragArea.pressed) && !win.fullscreen ? 1 : 0
        visible: opacity > 0.01
        Behavior on opacity { NumberAnimation { duration: 140; easing.type: Easing.OutQuad } }

        Grid {
            anchors.centerIn: parent
            columns: 3
            rowSpacing: 4
            columnSpacing: 5
            Repeater {
                model: 6
                Rectangle { width: 4; height: 4; radius: 2; color: theme.muted }
            }
        }
        MouseArea {
            id: dragArea
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.SizeAllCursor
            property point start
            onPressed: (m) => start = Qt.point(m.x, m.y)
            onPositionChanged: (m) => {
                if (pressed && Math.abs(m.x - start.x) + Math.abs(m.y - start.y) > 4)
                    win.startSystemMove();
            }
            onDoubleClicked: win.toggleMaximized()
        }
    }

    // Close: top right.
    ChromeButton {
        id: closeButton
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: 10
        shown: win.nearTopRight
        baseColor: theme.chromeBg
        hoverColor: theme.red
        onClicked: win.close()
        Repeater {
            model: [45, -45]
            Rectangle {
                required property int modelData
                anchors.centerIn: parent
                width: 12
                height: 2
                radius: 1
                rotation: modelData
                color: closeButton.hovered ? "white" : theme.muted
            }
        }
    }

    // Menu: bottom left.
    ChromeButton {
        id: menuButton
        anchors.left: parent.left
        anchors.bottom: parent.bottom
        anchors.margins: 10
        shown: win.nearBottomLeft || (menuLoader.item !== null && menuLoader.item.menuOpen)
        baseColor: theme.chromeBg
        hoverColor: theme.chromeHover
        onClicked: win.openMenu()
        Row {
            anchors.centerIn: parent
            spacing: 3
            Repeater {
                model: 3
                Rectangle { width: 4; height: 4; radius: 2; color: theme.muted }
            }
        }
    }

    // ---- resize from the edges (frameless windows have no borders)
    MouseArea {
        id: edges
        anchors.fill: parent
        z: -1
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton
        readonly property int band: 6
        function edgesAt(x, y) {
            if (win.square)
                return 0;
            let e = 0;
            if (x < band) e |= Qt.LeftEdge;
            if (x > width - band) e |= Qt.RightEdge;
            if (y < band) e |= Qt.TopEdge;
            if (y > height - band) e |= Qt.BottomEdge;
            return e;
        }
        cursorShape: {
            const e = edgesAt(mouseX, mouseY);
            if (e === (Qt.LeftEdge | Qt.TopEdge) || e === (Qt.RightEdge | Qt.BottomEdge)) return Qt.SizeFDiagCursor;
            if (e === (Qt.RightEdge | Qt.TopEdge) || e === (Qt.LeftEdge | Qt.BottomEdge)) return Qt.SizeBDiagCursor;
            if (e & (Qt.LeftEdge | Qt.RightEdge)) return Qt.SizeHorCursor;
            if (e & (Qt.TopEdge | Qt.BottomEdge)) return Qt.SizeVerCursor;
            return Qt.ArrowCursor;
        }
        onPressed: (m) => {
            const e = edgesAt(m.x, m.y);
            if (e)
                win.startSystemResize(e);
            else
                m.accepted = false;
        }
    }
    // The edge band must win over the editor, so it gets thin strips on top.
    Repeater {
        model: win.square ? [] : ["l", "r", "t", "b"]
        MouseArea {
            required property string modelData
            x: modelData === "r" ? win.width - edges.band : 0
            y: modelData === "b" ? win.height - edges.band : 0
            width: modelData === "l" || modelData === "r" ? edges.band : win.width
            height: modelData === "t" || modelData === "b" ? edges.band : win.height
            hoverEnabled: true
            cursorShape: {
                const e = edges.edgesAt(mouseX + x, mouseY + y);
                if (e === (Qt.LeftEdge | Qt.TopEdge) || e === (Qt.RightEdge | Qt.BottomEdge)) return Qt.SizeFDiagCursor;
                if (e === (Qt.RightEdge | Qt.TopEdge) || e === (Qt.LeftEdge | Qt.BottomEdge)) return Qt.SizeBDiagCursor;
                return modelData === "l" || modelData === "r" ? Qt.SizeHorCursor : Qt.SizeVerCursor;
            }
            onPressed: win.startSystemResize(edges.edgesAt(mouseX + x, mouseY + y))
        }
    }

    // ---- lazily loaded parts
    Loader { id: menuLoader }
    Loader { id: selfTestLoader }
    Loader { id: findLoader; anchors.fill: parent }
    Loader { id: settingsLoader; anchors.fill: parent; z: 10 }
    Loader { id: dialogLoader; anchors.fill: parent; z: 11 }

    Connections {
        target: Settings
        function onSmartListsChanged() { win.updatePrefs() }
        function onAutoPairBracketsChanged() { win.updatePrefs() }
        function onAutoPairMarkdownChanged() { win.updatePrefs() }
        function onIndentTabsChanged() { win.updatePrefs() }
        function onTabSizeChanged() { win.updatePrefs() }
    }
    function updatePrefs() {
        md.setPrefs(Settings.smartLists, Settings.autoPairBrackets, Settings.autoPairMarkdown, Settings.indentTabs, Settings.tabSize);
    }
}

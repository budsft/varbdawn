import QtQuick
import QtQuick.Window
import Varbdawn

// One note. Deliberately only QtQuick + our module at startup: the menu,
// settings, find bar and dialogs (QQC2/Kirigami/Dialogs) load on first use.
Window {
    id: win

    property string initialPath
    /// Text zoom of this window; new windows start with the last one used.
    property real zoom: 1
    readonly property var zoomSteps: [0.5, 0.67, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3]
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

    Theme { id: theme; dark: win.dark; zoom: win.zoom }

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
    /// `tab`: 0 Appearance (default), 1 Colours, 2 Editor, 3 Keys.
    function openSettings(tab) {
        lazy(settingsLoader, "SettingsCard.qml", { win: win, theme: theme }).open(tab || 0);
    }
    /// The list of everything markdown can do here; clicking inserts it.
    function openMarkup() {
        lazy(markupLoader, "MarkupList.qml", { win: win, theme: theme }).open();
    }
    function insertMarkup(kind, arg) {
        if (md.readOnly) {
            toast("This file is read-only");
            return;
        }
        if (md.mode === 2)
            md.mode = 0;
        edit.forceActiveFocus();
        md.insertMarkup(kind, arg || "");
    }
    function calloutTypes() { return md.calloutTypes() }
    /// Ask for a callout type; `f` gets its name. `current` is marked.
    function pickCallout(current, f) {
        lazy(calloutLoader, "CalloutPicker.qml", { md: md, win: win, theme: theme }).open(current, f);
    }
    /// A new callout at the cursor or around the selected lines.
    function insertCallout(name) {
        insertMarkup("block", "> [!" + name + "]\n> \u0001");
    }
    /// Text without its inline markup (outline, footnote popup).
    function plainText(t) {
        return t.replace(/!?\[\[(?:[^\]|]*\|)?([^\]]*)\]\]/g, "$1").replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1").replace(/\*+|==|~~|`/g, "");
    }
    function focusEditor() { edit.forceActiveFocus() }
    function suggestLinks() {
        if (suggestLoader.item)
            suggestLoader.item.update();
        else if (md.linkQuery().found)
            lazy(suggestLoader, "LinkSuggest.qml", { md: md, win: win, theme: theme, editor: edit }).update();
    }
    function toast(text) {
        lazy(toastLoader, "Toast.qml", { theme: theme }).show(text);
    }

    // Zoom scales the text, its spacing and the line width together, so lines
    // keep their breaks until the column fills the window. What is at `y`
    // (window coordinates) stays there.
    function setZoom(z, y) {
        z = Math.max(zoomSteps[0], Math.min(zoomSteps[zoomSteps.length - 1], z));
        if (z !== win.zoom) {
            const at = y === undefined ? flick.height / 2 : y - flick.y;
            const pos = edit.positionAt(edit.width / 2, flick.contentY + at - edit.y);
            const before = edit.positionToRectangle(pos);
            const rel = (flick.contentY + at - edit.y - before.y) / Math.max(1, before.height);
            const atTop = flick.contentY <= 0;
            flick.pinned = true;
            win.zoom = z;
            md.flushLayout();
            const after = edit.positionToRectangle(pos);
            const top = edit.y + after.y + rel * after.height - at;
            flick.contentY = atTop ? 0 : Math.max(0, Math.min(Math.max(0, flick.contentHeight - flick.height), top));
            flick.pinned = false;
            Settings.zoom = z;
            if (!App.selftest)
                zoomSave.restart();
        }
        toast(Math.round(win.zoom * 100) + " %");
    }
    function stepZoom(dir, y) {
        const next = dir > 0 ? zoomSteps.find(s => s > win.zoom + 0.001) : zoomSteps.slice().reverse().find(s => s < win.zoom - 0.001);
        setZoom(next || win.zoom, y);
    }
    Timer { id: zoomSave; interval: 600; onTriggered: Settings.save() }

    /// Scroll the line at `pos` to the top and put the cursor there.
    function goTo(pos) {
        edit.forceActiveFocus();
        edit.cursorPosition = pos;
        md.flushLayout();
        const y = edit.y + edit.positionToRectangle(pos).y - 24;
        flick.contentY = Math.max(0, Math.min(Math.max(0, flick.contentHeight - flick.height), y));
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
    // ---- links and footnotes
    readonly property bool contextOpen: contextLoader.item !== null && contextLoader.item.open
    readonly property bool markupOpen: markupLoader.item !== null && markupLoader.item.opened
    readonly property bool calloutOpen: calloutLoader.item !== null && calloutLoader.item.opened
    readonly property bool linkCardOpen: linkLoader.item !== null && linkLoader.item.opened

    /// The footnote or link drawn at a point of the text: linkInfo() or
    /// footnoteAt() with `kind`, or null. `embedded`: at the file it shows, or
    /// in a table cell that is drawn.
    function hitAt(x, y) {
        const e = md.embeds.find(e => e.kind && x >= e.x && x < e.x + e.w && y >= e.y && y < e.y + e.h);
        if (e) {
            const h = md.linkInfo(e.start);
            h.kind = "link";
            h.embedded = true;
            return h;
        }
        const cell = md.cellAt(x, y);
        if (cell.pos >= 0) {
            const f = md.footnoteAt(cell.pos), l = md.linkInfo(cell.pos), h = f.found ? f : l;
            if (!cell.on || !h.found)
                return null;
            h.kind = f.found ? "footnote" : "link";
            h.embedded = true;
            return h;
        }
        const pos = edit.positionAt(x, y);
        for (const p of [pos, pos - 1]) {
            if (p < 0)
                continue;
            for (const kind of ["footnote", "link"]) {
                const h = kind === "link" ? md.linkInfo(p) : md.footnoteAt(p);
                if (!h.found)
                    continue;
                // positionAt() finds the nearest text, however far away.
                const a = edit.positionToRectangle(h.start), b = edit.positionToRectangle(h.end), slack = kind === "link" ? 1 : 4;
                if (y < a.y || y > b.y + b.height || (y < a.y + a.height && x < a.x - slack) || (y > b.y && x > b.x + slack))
                    continue;
                h.kind = kind;
                return h;
            }
        }
        return null;
    }
    /// The position in the text nearest to a point.
    function posAt(x, y) {
        const cell = md.cellAt(x, y).pos;
        return cell >= 0 ? cell : edit.positionAt(x, y);
    }
    /// A click on the text. Live Preview: it opens a link, Ctrl+click shows its
    /// source; Ctrl+click goes to a footnote and back. Reading view: a click
    /// does either. Source mode: Ctrl+click does. Otherwise Ctrl+click selects
    /// the text inside the markup there. `anchor` and `cursor` are from before
    /// the click.
    function tapped(x, y, ctrl, anchor, cursor) {
        const hit = hitAt(x, y);
        if (hit && hit.kind === "footnote") {
            if (ctrl || md.mode === 2) {
                goToFootnote(hit);
                return;
            }
        } else if (hit && (md.mode === 2 || ctrl === (md.mode === 1))) {
            // Where the source is showing, a click just edits it.
            if (isRevealed(hit, cursor) || !followLink(hit.start))
                return;
            // Opening a link leaves the cursor where it was.
            pinned(() => edit.select(anchor, cursor));
            return;
        }
        if (ctrl)
            selectMarkup(x, y, anchor, cursor);
    }
    /// Select the text inside the bold, code, link … at a point; if that is
    /// what was selected, the markup around it.
    function selectMarkup(x, y, anchor, cursor) {
        // Where the press put the cursor: the point may show other text by now.
        const cell = md.cellAt(x, y).pos;
        const ranges = md.markupAt(cell >= 0 ? cell : edit.cursorPosition);
        if (ranges.length === 0)
            return;
        const a = Math.min(anchor, cursor), b = Math.max(anchor, cursor);
        const i = ranges.findIndex(r => r.start === a && r.end === b);
        const r = ranges[Math.min(i + 1, ranges.length - 1)];
        pinned(() => edit.select(r.start, r.end));
    }
    /// Whether the cursor is in it, so its source is showing.
    function isRevealed(hit, cursor) {
        return md.mode === 0 && cursor >= hit.start && cursor <= hit.end;
    }
    function followLink(pos) {
        const l = md.linkAt(pos);
        if (!l.found)
            return false;
        if (l.resolved === "") {
            if (l.target !== "")
                toast("Not found: " + l.target);
            return false;
        }
        if (l.resolved.startsWith("/")) {
            if (/\.(md|markdown)$/i.test(l.resolved))
                App.requestOpen(l.resolved);
            else
                Qt.openUrlExternally("file://" + l.resolved);
        } else if (App.selftest) {
            App.log("     would open " + l.resolved);
        } else {
            Qt.openUrlExternally(l.resolved);
        }
        return true;
    }
    function goToFootnote(hit) {
        if (hit.target >= 0)
            reveal(hit.target);
        else
            toast(hit.def ? "Nothing refers to this footnote" : "This footnote has no text yet");
    }
    /// Put the cursor at `pos`, scrolling only if it isn't well in view.
    function reveal(pos) {
        const y = edit.y + edit.positionToRectangle(pos).y - flick.contentY;
        if (y < 24 || y > flick.height - 80) {
            goTo(pos);
            flick.contentY = Math.max(0, flick.contentY - flick.height / 3);
        } else {
            edit.forceActiveFocus();
            edit.cursorPosition = pos;
        }
    }
    /// Run `f`, which changes text or cursor, without scrolling.
    function pinned(f) {
        const y = flick.contentY;
        flick.pinned = true;
        f();
        md.flushLayout();
        flick.contentY = y;
        flick.pinned = false;
    }
    function editLink(info) {
        hideHover();
        lazy(linkLoader, "LinkCard.qml", { md: md, win: win, theme: theme, editor: edit }).edit(info);
    }
    /// Link the range [start, end); asks for the address.
    function newLink(start, end) {
        lazy(linkLoader, "LinkCard.qml", { md: md, win: win, theme: theme, editor: edit }).create(start, end);
    }
    /// The right-click menu, for a point in scene coordinates.
    function openContext(sx, sy) {
        hideHover();
        lazy(contextLoader, "EditMenu.qml", { md: md, win: win, edit: edit }).openAt(sx, sy);
    }

    // Resting the pointer on a footnote or link shows its text or address.
    // While the pointer moves this only restarts a timer; nothing is looked
    // up before it rests, and nothing runs when it is still.
    Timer { id: hoverRest; interval: 350; onTriggered: win.showHover() }
    function hideHover() {
        hoverRest.stop();
        if (hoverLoader.item)
            hoverLoader.item.hide();
    }
    function showHover() {
        const busy = l => l.item !== null && l.item.opened;
        const onPane = l => l.item !== null && l.item.hovered;
        if (!hover.hovered || typing || md.holdReveal || busy(markupLoader) || busy(settingsLoader) || onPane(outlineLoader) || onPane(toolsLoader)
            || (menuLoader.item !== null && menuLoader.item.menuOpen) || (hoverLoader.item && hoverLoader.item.hovered))
            return;
        const p = edit.mapFromItem(null, px, py);
        const hit = hitAt(p.x, p.y);
        const useful = hit && !hit.embedded && (hit.kind === "footnote" ? !hit.def : md.mode !== 1 && hit.target !== "" && !isRevealed(hit, edit.cursorPosition));
        if (useful)
            lazy(hoverLoader, "HoverCard.qml", { md: md, win: win, theme: theme, edit: edit }).show(hit);
        else if (hoverLoader.item)
            hoverLoader.item.hide();
    }

    onActiveChanged: {
        if (active)
            md.refreshEmbeds();
        else if (Settings.autosave)
            md.flush();
    }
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
        // --show=markup|colors|dialogs (testing, with --screenshot). "dialogs"
        // only loads them, to see that the modules are there.
        if (Qt.application.arguments.includes("--show=dialogs"))
            Qt.callLater(win.dialogs);
        if (Qt.application.arguments.includes("--show=markup"))
            Qt.callLater(win.openMarkup);
        if (Qt.application.arguments.includes("--show=colors"))
            Qt.callLater(() => win.openSettings(1));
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
                selfTestLoader.setSource("SelfTest.qml", { md: md, edit: edit, win: win, flick: flick, theme: theme, outline: outlineLoader, tools: toolsLoader, markup: markupLoader, hoverCard: hoverLoader, linkCard: linkLoader, context: contextLoader, callouts: calloutLoader, suggest: suggestLoader });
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
    Shortcut { sequences: ["Ctrl+=", "Ctrl++"]; onActivated: win.stepZoom(1) }
    Shortcut { sequence: "Ctrl+-"; onActivated: win.stepZoom(-1) }
    Shortcut { sequence: "Ctrl+0"; onActivated: win.setZoom(1) }
    Shortcut { sequences: ["Ctrl+/", "F1"]; onActivated: win.openMarkup() }
    Shortcut { sequence: "Escape"; enabled: win.fullscreen; onActivated: win.toggleFullscreen() }
    Shortcut { sequence: "Menu"; onActivated: win.openMenu() }
    Shortcut {
        sequence: "Shift+F10"
        onActivated: {
            const r = edit.positionToRectangle(edit.cursorPosition), p = edit.mapToItem(null, r.x, r.y + r.height / 2);
            win.openContext(p.x, p.y);
        }
    }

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

        /// Keep the scroll position whatever the cursor does.
        property bool pinned: false

        // Ctrl + wheel zooms around the pointer.
        WheelHandler {
            acceptedModifiers: Qt.ControlModifier
            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
            property real turned: 0
            onActiveChanged: turned = 0
            onWheel: (e) => {
                turned += e.angleDelta.y;
                while (Math.abs(turned) >= 120) {
                    const dir = turned > 0 ? 1 : -1;
                    turned -= dir * 120;
                    win.stepZoom(dir, flick.y + point.position.y - (parent === flick.contentItem ? flick.contentY : 0));
                }
            }
        }

        TapHandler {
            acceptedButtons: Qt.RightButton
            onTapped: win.openContext(point.scenePosition.x, point.scenePosition.y)
        }
        onContentYChanged: win.hideHover()

        // Beside and below the text: a click goes to the nearest text (and so
        // leaves the markup the cursor was in); dragging selects.
        MouseArea {
            id: margins
            property bool selecting: false
            width: flick.width
            height: Math.max(flick.contentHeight, flick.height)
            enabled: md.mode !== 2
            preventStealing: true
            property int from: 0
            function posAt(m) {
                return win.posAt(Math.max(0, Math.min(edit.width, m.x - edit.x)), Math.max(0, m.y - edit.y));
            }
            onPressed: (m) => {
                edit.forceActiveFocus();
                from = m.modifiers & Qt.ShiftModifier ? (edit.cursorPosition === edit.selectionStart ? edit.selectionEnd : edit.selectionStart) : posAt(m);
                selecting = true;
                edit.select(from, posAt(m));
            }
            onPositionChanged: (m) => edit.select(from, posAt(m))
            onReleased: selecting = false
            onCanceled: selecting = false
        }

        function ensureVisible(r) {
            if (pinned || md.makingRoom || height <= 0) // not laid out yet
                return;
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
            width: Settings.readableLineLength ? Math.min(Settings.lineWidth * win.zoom, flick.width - 2 * flick.sidePad) : flick.width - 2 * flick.sidePad
            height: Math.max(contentHeight, flick.height - flick.topPad - flick.bottomPad)
            textFormat: TextEdit.PlainText
            wrapMode: TextEdit.Wrap
            font.family: Settings.fontFamily !== "" ? Settings.fontFamily : Qt.application.font.family
            font.pixelSize: theme.px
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
                win.hideHover();
                if (suggestLoader.item && suggestLoader.item.key(e.key)) {
                    e.accepted = true;
                    return;
                }
                // Ctrl+K in a link edits it.
                if (e.key === Qt.Key_K && e.modifiers === Qt.ControlModifier && md.mode !== 2 && !md.readOnly && edit.selectedText === "") {
                    const at = [edit.cursorPosition, edit.cursorPosition - 1].map(p => p < 0 ? { editable: false } : md.linkInfo(p)).find(l => l.editable);
                    if (at) {
                        win.editLink(at);
                        e.accepted = true;
                        return;
                    }
                }
                if (md.key(e.key, e.modifiers, e.text))
                    e.accepted = true;
            }

            TextMetrics { id: spaceMetrics; font: edit.font; text: " " }

            // `[[` suggestions: checked after each change of the cursor, loaded
            // on the first `[[`.
            onCursorPositionChanged: Qt.callLater(win.suggestLinks)
            onActiveFocusChanged: if (!activeFocus && suggestLoader.item) suggestLoader.item.opened = false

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
                holdReveal: press.active || margins.selecting || (tableLoader.item !== null && tableLoader.item.selecting) || win.contextOpen || win.linkCardOpen || win.calloutOpen
                autosave: Settings.autosave
                autosaveDelay: Settings.autosaveDelayMs
                onRequestSelection: (anchor, cursor) => {
                    if (anchor === cursor)
                        edit.cursorPosition = cursor;
                    else
                        edit.select(anchor, cursor);
                }
                onContentShifted: (dy) => flick.contentY = Math.max(0, flick.contentY + dy)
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
                fontFamily: edit.font.family
            }

            // Pictures and embedded notes; nothing of it loads before there is one.
            Loader {
                id: embedLoader
                readonly property bool needed: md.embeds.length > 0
                anchors.fill: parent
                onNeededChanged: if (needed && !item) setSource("Embeds.qml", { md: md, theme: theme, win: win, editor: edit })
            }

            Loader {
                id: tableLoader
                readonly property bool needed: md.hasTables
                anchors.fill: parent
                onNeededChanged: if (needed && !item) setSource("Tables.qml", { md: md, theme: theme, win: win, editor: edit })
            }

            // Passive; sees the press before the TextEdit moves the cursor.
            PointHandler {
                id: press
                property int anchor: 0
                property int cursor: 0
                acceptedButtons: Qt.LeftButton
                onActiveChanged: {
                    if (!active)
                        return;
                    win.hideHover();
                    cursor = edit.cursorPosition;
                    anchor = edit.selectionStart === cursor ? edit.selectionEnd : edit.selectionStart;
                }
            }

            TapHandler {
                acceptedButtons: Qt.LeftButton
                onTapped: (tap) => { // `tap` has no modifiers; the handler's `point` does
                    if (tapCount === 1)
                        win.tapped(tap.position.x, tap.position.y, (point.modifiers & Qt.ControlModifier) !== 0, press.anchor, press.cursor);
                }
            }
        }
    }

    // ---- pointer-near-edge chrome
    HoverHandler {
        id: hover
        property point last
        onPointChanged: {
            // Qt repeats the position after every repaint (cursor blink, …).
            if (point.position === last)
                return;
            last = point.position;
            win.typing = false;
            hoverRest.restart();
            if (hoverLoader.item)
                hoverLoader.item.pointerAt(point.position.x, point.position.y);
        }
        onHoveredChanged: if (!hovered) hoverRest.stop()
    }
    readonly property real px: hover.point.position.x
    readonly property real py: hover.point.position.y
    readonly property bool nearTop: forceChrome || hover.hovered && !typing && py < 56 && Math.abs(px - width / 2) < 120
    readonly property bool nearTopRight: forceChrome || hover.hovered && !typing && py < 72 && px > width - 96
    readonly property bool nearBottomLeft: forceChrome || hover.hovered && !typing && py > height - 72 && px < 96
    // The side panes open from the empty space beside the text; never while
    // selecting, and not from the corners, which have their own buttons.
    readonly property real sideZone: Math.max(24, Math.min(80, edit.x - 8))
    readonly property bool sideActive: hover.hovered && !typing && !md.holdReveal && py > 72 && py < height - 72
    readonly property bool nearLeft: forceChrome || sideActive && px < sideZone
    readonly property bool nearRight: forceChrome || sideActive && px > width - sideZone
    onNearLeftChanged: if (nearLeft) lazy(outlineLoader, "OutlinePane.qml", { md: md, win: win, theme: theme, edit: edit, flick: flick })
    onNearRightChanged: if (nearRight) lazy(toolsLoader, "ToolPane.qml", { md: md, win: win, theme: theme })

    // Drag handle, top middle: the app icon between dots, the name below.
    Item {
        id: dragPill
        property bool used: win.forceChrome // the icon loads on first use
        anchors.horizontalCenter: parent.horizontalCenter
        y: 8
        width: pill.width
        height: pill.height + 2 + appName.height
        opacity: (win.nearTop || dragArea.containsMouse || dragArea.pressed) && !win.fullscreen ? 1 : 0
        visible: opacity > 0.01
        onVisibleChanged: if (visible) used = true
        Behavior on opacity { NumberAnimation { duration: 140; easing.type: Easing.OutQuad } }

        Rectangle {
            id: pill
            width: grip.implicitWidth + 30
            height: 34
            radius: height / 2
            color: dragArea.containsMouse ? Qt.tint(theme.panelBg, theme.chromeHover) : theme.panelBg
            border.color: theme.panelBorder

            Row {
                id: grip
                anchors.centerIn: parent
                spacing: 10

                component Dots: Grid {
                    anchors.verticalCenter: parent.verticalCenter
                    columns: 3
                    rowSpacing: 4
                    columnSpacing: 5
                    Repeater {
                        model: 6
                        Rectangle { width: 4; height: 4; radius: 2; color: theme.muted }
                    }
                }

                Dots {}
                Image {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 20
                    height: 20
                    sourceSize: Qt.size(20, 20)
                    source: dragPill.used ? "qrc:/qt/qml/Varbdawn/assets/icons/varbdawn-small.svg" : ""
                }
                Dots {}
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
        Text {
            id: appName
            anchors.horizontalCenter: pill.horizontalCenter
            anchors.top: pill.bottom
            anchors.topMargin: 2
            text: "varbdawn"
            color: theme.text
            font.pixelSize: 11
            style: Text.Outline // readable over the note's text
            styleColor: theme.bg
        }
    }

    // Close: top right.
    ChromeButton {
        id: closeButton
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: 10
        shown: win.nearTopRight
        baseColor: theme.panelBg
        border.color: theme.panelBorder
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
        baseColor: theme.panelBg
        border.color: theme.panelBorder
        hoverColor: Qt.tint(theme.panelBg, theme.chromeHover)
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
    Loader { id: outlineLoader; anchors.fill: parent }
    Loader { id: toolsLoader; anchors.fill: parent }
    Loader { id: hoverLoader; anchors.fill: parent; z: 7 }
    Loader { id: suggestLoader; anchors.fill: parent; z: 8 }
    Loader { id: linkLoader; anchors.fill: parent; z: 8 }
    Loader { id: contextLoader; anchors.fill: parent }
    Loader { id: toastLoader; anchors.fill: parent; z: 9 }
    Loader { id: markupLoader; anchors.fill: parent; z: 10 }
    Loader { id: calloutLoader; anchors.fill: parent; z: 10 }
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

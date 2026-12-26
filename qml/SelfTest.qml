import QtCore
import QtQuick
import QtTest
import Varbdawn

// --selftest: edits through the real TextEdit (as typing would) and smart
// keys, checking after each step that the engine's mirror matches the
// document and that undo/redo restore the right text. Prints PASS/FAIL.
Item {
    id: t

    required property MdEditor md
    required property TextEdit edit
    required property var win
    required property Flickable flick
    required property Theme theme
    required property Loader outline
    required property Loader tools
    required property Loader markup
    required property Loader hoverCard
    required property Loader linkCard
    required property Loader context
    required property Loader callouts
    required property Loader suggest
    required property Loader quit
    property int failures: 0

    function check(name, cond, detail) {
        if (!cond) {
            failures++;
            App.log("FAIL " + name + (detail !== undefined ? ": " + detail : ""));
        } else {
            App.log("ok   " + name);
        }
    }
    function synced(name) {
        const m = md.mirrorText(), d = md.documentText();
        check(name + " (mirror in sync)", m === d, JSON.stringify(m) + " vs " + JSON.stringify(d));
    }
    function key(k, text, mods) {
        if (!md.key(k, mods || 0, text || ""))
            edit.insert(edit.cursorPosition, text);
    }
    function typeText(s) {
        for (const ch of s) {
            if (ch === "\n")
                key(Qt.Key_Return, "\n");
            else
                key(0, ch);
        }
    }

    Component.onCompleted: Qt.callLater(run)

    function run() {
        win.zoom = 1;
        Settings.palette = "obsidian";
        Settings.colors = [];
        longNote(); // first: setting edit.text changes how TextEdit draws
        edit.text = "";
        md.undo(); md.undo(); // nothing to undo is fine
        synced("empty");

        edit.cursorPosition = 0;
        typeText("# Title");
        synced("typing heading");
        check("heading text", md.documentText() === "# Title");

        typeText("\n- one\ntwo");
        synced("list typing");
        check("list continued", md.documentText() === "# Title\n- one\n- two", JSON.stringify(md.documentText()));

        key(Qt.Key_Return, "\n");
        key(Qt.Key_Return, "\n");
        synced("empty item ends list");
        check("list ended", md.documentText() === "# Title\n- one\n- two\n", JSON.stringify(md.documentText()));

        typeText("x (y");
        check("auto pair", md.documentText().endsWith("x (y)"), JSON.stringify(md.documentText()));
        typeText(")");
        check("overtype close", md.documentText().endsWith("x (y)") && edit.cursorPosition === md.documentText().length);
        synced("pairs");

        // Ctrl+B on the word under the cursor.
        edit.cursorPosition = 3;
        md.key(Qt.Key_B, Qt.ControlModifier, "");
        check("bold toggle", md.documentText().startsWith("# **Title**"), JSON.stringify(md.documentText()));
        synced("bold");

        // Undo everything step by step, then redo all.
        const final_ = md.documentText();
        let guard = 0;
        while (md.canUndo && guard++ < 100)
            md.undo();
        synced("after undo all");
        check("undo all → empty", md.documentText() === "", JSON.stringify(md.documentText()));
        guard = 0;
        while (md.canRedo && guard++ < 100)
            md.redo();
        synced("after redo all");
        check("redo all → final", md.documentText() === final_, JSON.stringify(md.documentText()));

        // Unicode + paste-like multi-line insert + removal.
        edit.insert(edit.length, "\n😀 é 中文 **b**\r\nnext");
        synced("unicode insert");
        edit.remove(2, 6);
        synced("remove");
        edit.select(0, edit.length);
        edit.insert(0, "");
        edit.remove(0, edit.length);
        synced("clear");

        // Task toggle.
        edit.text = "- [ ] task";
        synced("set text");
        md.toggleTaskAt(0);
        check("task toggled", md.documentText() === "- [x] task", JSON.stringify(md.documentText()));
        md.undo();
        check("task undo", md.documentText() === "- [ ] task", JSON.stringify(md.documentText()));
        synced("task");

        // ``` closes itself; Enter lands between the fences.
        edit.text = "";
        typeText("```");
        check("fence auto-close", md.documentText() === "```\n```", JSON.stringify(md.documentText()));
        check("cursor after opening fence", edit.cursorPosition === 3, edit.cursorPosition);
        typeText("js\ncode");
        check("enter inside fences", md.documentText() === "```js\ncode\n```", JSON.stringify(md.documentText()));
        synced("fences");

        // `-` then space; Backspace goes back one character at a time.
        edit.text = "";
        typeText("-");
        typeText(" ");
        key(Qt.Key_Backspace, "");
        if (md.documentText() === "- ")
            edit.remove(edit.cursorPosition - 1, edit.cursorPosition);
        check("backspace one char", md.documentText() === "-", JSON.stringify(md.documentText()));
        synced("backspace");

        stale();
        clicks();
        drawn();
        margins();
        codeBlock();
        zoom();
        panes();
        quitButton();
        markupList();
        colors();
        footnotes();
        links();
        selectedBullets();
        markupClicks();
        contextMenu();
        insertMenu();
        calloutTypes();
        codeColors();
        tables();
        embeds();
        linkSuggestions();

        App.log(failures === 0 ? "SELFTEST PASS" : "SELFTEST FAIL (" + failures + ")");
        Qt.exit(failures === 0 ? 0 : 1);
    }

    // Real mouse events, to check that one click shows an element's markup
    // and that clicking elsewhere hides it again.
    TestCase { id: mouse; when: false }
    function click(pos, jitter) {
        const r = edit.positionToRectangle(pos);
        const x = r.x + 2, y = r.y + r.height / 2;
        mouse.mousePress(edit, x, y);
        if (jitter)
            mouse.mouseMove(edit, x + 1, y, -1, Qt.LeftButton);
        mouse.mouseRelease(edit, x + (jitter ? 1 : 0), y);
        mouse.wait(1);
    }
    function stale() {
        const want = (name, line, shown) => check(name, md.shownLine(line) === shown, md.shownLine(line));
        // Markup that appears without the cursor moving (Delete joins it).
        edit.text = "ab `x`z` tail words";
        edit.cursorPosition = 5;
        mouse.wait(20);
        edit.remove(6, 8);
        mouse.wait(20);
        want("cursor in code", 0, "ab `x` tail words");
        edit.cursorPosition = 14;
        mouse.wait(20);
        want("left code after edit", 0, "ab x tail words");
        // A selection growing and shrinking over markup on one line.
        edit.text = "one `two` three **four** five";
        edit.select(0, 2);
        mouse.wait(20);
        want("selection before code", 0, "one two three four five");
        edit.select(0, 7);
        mouse.wait(20);
        want("selection reaches code", 0, "one `two` three four five");
        edit.select(0, 20);
        mouse.wait(20);
        want("selection reaches bold", 0, "one `two` three **four** five");
        edit.select(0, 2);
        mouse.wait(20);
        want("selection shrinks back", 0, "one two three four five");
        // Second line of a multi-line selection.
        edit.text = "first\none `two` three";
        edit.select(0, 8);
        mouse.wait(20);
        want("second line untouched", 1, "one two three");
        edit.select(0, 13);
        mouse.wait(20);
        want("second line reached", 1, "one `two` three");
        edit.select(0, 8);
        mouse.wait(20);
        want("second line left", 1, "one two three");
        // Lines that move: only those around a change are formatted again.
        edit.text = "top\n\npara\n\nsome **bold** here\n\n```\ncode\n```\n\nend";
        edit.cursorPosition = edit.text.indexOf("bold");
        mouse.wait(20);
        want("markup shown", 4, "some **bold** here");
        typeText("\n");
        edit.insert(0, "new\n\nlines\n\n");
        mouse.wait(20);
        edit.cursorPosition = 0;
        mouse.wait(20);
        want("moved line hides it again", 9, "bold** here");
        want("and the one before it", 8, "some **"); // nothing closes it any more
        edit.cursorPosition = edit.text.indexOf("code");
        mouse.wait(20);
        want("fence shows", 11, "```");
        edit.remove(0, 13);
        mouse.wait(20);
        edit.cursorPosition = edit.text.length;
        mouse.wait(20);
        want("fence hidden after moving up", 7, "");
        // A fence opened far above changes everything below it.
        edit.text = "a\n\n" + "**b** line\n\n".repeat(300) + "end";
        edit.cursorPosition = 0;
        mouse.wait(20);
        edit.insert(3, "```\n");
        mouse.wait(40);
        want("whole note is code", 401, "**b** line");
        edit.remove(3, 7);
        mouse.wait(40);
        want("and back", 400, "b line");
        synced("moving lines");
    }
    function clicks() {
        const line = "Some `code` then **bold** and plain words here";
        for (const jitter of [false, true]) {
            const j = jitter ? " (jitter)" : "";
            edit.text = line + "\n\nother `x` line\n\n```\nfenced\n```\nend";
            mouse.wait(600);
            const at = (s) => edit.text.indexOf(s);
            const steps = [
                ["end", "Some code then bold and plain words here", "other x line"],
                ["ode`", "Some `code` then bold and plain words here", "other x line"],
                ["words", "Some code then bold and plain words here", "other x line"],
                ["old**", "Some code then **bold** and plain words here", "other x line"],
                ["ode`", "Some `code` then bold and plain words here", "other x line"],
                ["x`", "Some code then bold and plain words here", "other `x` line"],
                ["her `x", "Some code then bold and plain words here", "other x line"],
                ["ode`", "Some `code` then bold and plain words here", "other x line"],
                ["end", "Some code then bold and plain words here", "other x line"]
            ];
            for (const s of steps) {
                click(at(s[0]), jitter);
                check("click " + s[0] + j, md.shownLine(0) === s[1] && md.shownLine(2) === s[2] && edit.selectedText === "",
                      [md.shownLine(0), md.shownLine(2), "cursor " + edit.cursorPosition, "wanted " + at(s[0]), "sel '" + edit.selectedText + "'"].join(" | "));
                mouse.wait(600); // not a double click
            }
        }
    }

    // Beside and below the text a click still moves the cursor.
    function margins() {
        edit.text = "see `code` here\n\nplain\n\nlast line";
        edit.cursorPosition = 6;
        mouse.wait(20);
        check("in code", md.shownLine(0) === "see `code` here", md.shownLine(0));
        const y = edit.y + edit.positionToRectangle(edit.text.indexOf("plain")).y + 8;
        mouse.mouseClick(flick, flick.width - 100 < edit.x + edit.width ? edit.x + edit.width + 12 : flick.width - 100, y - flick.contentY);
        mouse.wait(20);
        check("click beside the text", md.shownLine(0) === "see code here" && edit.cursorPosition === edit.text.indexOf("plain") + 5, md.shownLine(0) + " cursor " + edit.cursorPosition);
        edit.cursorPosition = 6;
        mouse.wait(600);
        mouse.mouseClick(flick, flick.width / 2, flick.height - 20);
        mouse.wait(20);
        check("click below the text", md.shownLine(0) === "see code here" && edit.cursorPosition === edit.length, md.shownLine(0) + " cursor " + edit.cursorPosition);
    }
    function codeBlock() {
        edit.text = "top\n\n```js\ncode\n```\n\nafter";
        const after = () => edit.positionToRectangle(edit.length).y;
        edit.cursorPosition = 0;
        mouse.wait(50);
        const closed = after();
        check("fences hidden", md.shownLine(2) === "" && md.shownLine(4) === "", md.shownLine(2));
        edit.cursorPosition = edit.text.indexOf("code");
        mouse.wait(50);
        check("fences shown", md.shownLine(2) === "```js" && md.shownLine(4) === "```", md.shownLine(2));
        check("code block keeps its size", Math.abs(after() - closed) < 0.5, closed + " vs " + after());
    }
    function zoom() {
        edit.text = Array.from({ length: 200 }, (_, i) => "Line " + i + " with `code` and some words").join("\n\n");
        mouse.wait(50);
        flick.contentY = 3000;
        mouse.wait(20);
        const y = 300, at = () => edit.positionAt(5, flick.contentY + y - edit.y);
        const before = at(), px = edit.font.pixelSize, w = edit.width;
        const t0 = App.elapsedMs();
        mouse.mouseWheel(flick, 300, y - flick.y, 0, 120, Qt.NoButton, Qt.ControlModifier);
        App.log("     one zoom step: " + (App.elapsedMs() - t0).toFixed(1) + " ms");
        mouse.wait(50);
        check("ctrl+wheel zooms", win.zoom === 1.1 && edit.font.pixelSize > px, win.zoom);
        check("zoom keeps the place", Math.abs(at() - before) < 60, before + " vs " + at());
        mouse.mouseWheel(flick, 300, y, 0, -120, Qt.NoButton, Qt.ControlModifier);
        mouse.wait(50);
        check("zoom out again", win.zoom === 1 && edit.font.pixelSize === px && edit.width === w, win.zoom);
        const cy = flick.contentY;
        mouse.mouseWheel(flick, 300, y, 0, -120);
        mouse.wait(400);
        check("plain wheel scrolls", win.zoom === 1 && flick.contentY > cy, flick.contentY + " from " + cy);
    }
    function panes() {
        edit.text = "# One\n\ntext\n\n## Two\n" + "\nmore text\n".repeat(80) + "\n## Three\n\nend" + "\n".repeat(60);
        flick.contentY = 0;
        const c = win.contentItem;
        mouse.mouseMove(c, win.width / 2, win.height / 2);
        mouse.wait(500);
        check("panes hidden", !win.nearLeft && !win.nearRight);
        mouse.mouseMove(c, 15, win.height / 2);
        mouse.wait(300);
        check("outline opens at the left", outline.item !== null && outline.item.children[0].visible && outline.item.headings.length === 3);
        mouse.mouseMove(c, 100, win.height / 2);
        mouse.wait(500);
        check("outline stays while pointed at", outline.item.children[0].open);
        win.goTo(outline.item.headings[2].position);
        mouse.wait(50);
        const top = edit.y + edit.positionToRectangle(outline.item.headings[2].position).y - flick.contentY;
        check("jump to heading", top >= 0 && top < 60, top);
        mouse.mouseMove(c, win.width / 2 + 60, win.height / 2);
        mouse.wait(700);
        check("outline closes", !outline.item.children[0].visible);
        mouse.mouseMove(c, win.width - 15, win.height / 2);
        mouse.wait(300);
        check("tools open at the right", tools.item !== null && tools.item.children[0].visible);
        mouse.mouseMove(c, win.width / 2, win.height / 2);
        mouse.wait(700);
        check("tools close", !tools.item.children[0].visible);
    }
    function quitButton() {
        const at = (x, y) => mouse.mouseMove(win.contentItem, win.width - x, y);
        const tone = Settings.quitGlow, cross = Settings.quitCross;
        at(300, 300);
        mouse.wait(700);
        check("quit button hidden", !quit.item || !quit.item.visible);
        at(70, 50);
        mouse.wait(20);
        const b = quit.item;
        check("quit button fades in", b !== null && b.opacity < 1, b && b.opacity);
        mouse.wait(700);
        const far = b.heat;
        at(45, 35);
        mouse.wait(700);
        check("its light rises with the pointer", b.opacity === 1 && far > 0 && b.heat > far && b.heat < 1, far + " " + b.heat);
        at(24, 24);
        mouse.wait(400);
        check("lit on the button", b.lit && b.heat === 1, b.heat);
        Settings.quitCross = false;
        check("light only", b.crossed === 0);
        Settings.quitCross = true;
        check("with an ×", b.crossed === 1);
        for (const [name, want] of [["blue", b.tones.blue.body], ["accent", theme.accent], ["#12ab9f", "#12ab9f"], ["nonsense", b.tones.amber.body]]) {
            Settings.quitGlow = name;
            check("light: " + name, Qt.colorEqual(b.body, want), b.body);
        }
        Settings.quitGlow = tone;
        Settings.quitCross = cross;
        let closes = 0;
        const stay = close => { closes++; close.accepted = false; };
        win.closing.connect(stay);
        win.forceClose = true; // don't ask about the unsaved text
        mouse.mouseClick(win.contentItem, win.width - 24, 60);
        check("a click beside it doesn't close", closes === 0);
        mouse.mouseClick(win.contentItem, win.width - 24, 24);
        mouse.wait(50);
        check("a click on it closes", closes === 1, closes);
        win.closing.disconnect(stay);
        win.forceClose = false;
        at(300, 300);
        mouse.wait(700);
        check("quit button fades out", !b.visible, b.opacity);
    }
    function markupList() {
        edit.text = "some word here";
        edit.select(5, 9);
        win.openMarkup();
        mouse.wait(200);
        const list = markup.item;
        check("list is complete", list.flat.length > 35, list.flat.length);
        mouse.keyClick("h"); mouse.keyClick("i"); mouse.keyClick("g"); mouse.keyClick("h");
        mouse.wait(50);
        check("search", list.flat.length === 1 && list.flat[0].name === "Highlight", list.flat.map(i => i.name).join());
        mouse.keyClick(Qt.Key_Return);
        mouse.wait(200);
        check("enter wraps the selection", edit.text === "some ==word== here" && !list.opened && edit.activeFocus, edit.text);
        md.undo();
        check("one undo step", edit.text === "some word here", edit.text);
        // Every entry works, in every situation, and undoes cleanly.
        for (const start of ["", "word", "a\nb\n\nc"]) {
            for (const item of list.flat.length > 35 ? list.flat : list.groups.reduce((a, g) => a.concat(g.items), [])) {
                for (const all of [false, true]) {
                    edit.text = start;
                    if (all) edit.selectAll(); else edit.cursorPosition = edit.length;
                    win.insertMarkup(item.kind, item.arg);
                    const after = md.documentText();
                    const ok = after !== start && md.mirrorText() === after && after.indexOf("\u0001") < 0;
                    md.undo();
                    if (!ok || md.documentText() !== start)
                        check("insert " + item.name, false, JSON.stringify([start, all, after, md.documentText()]));
                }
            }
        }
        // Click the second entry (Italic).
        edit.text = "word";
        edit.cursorPosition = 2;
        win.openMarkup();
        mouse.wait(300);
        const card = list.children[1];
        mouse.mouseClick(card, card.width * 0.75, 95);
        mouse.wait(200);
        check("click inserts", edit.text === "*word*", edit.text);
    }
    function colors() {
        const was = String(theme.elementColor("h1")), bg = String(theme.bg);
        theme.setColor("h1", "#123456");
        check("own colour", String(theme.editorTheme.h1) === "#123456", theme.editorTheme.h1);
        Settings.palette = "nord";
        check("other themes keep theirs", String(theme.elementColor("h1")) !== "#123456" && String(theme.bg) !== bg);
        Settings.palette = "obsidian";
        check("theme remembers it", String(theme.elementColor("h1")) === "#123456");
        theme.resetColors();
        check("reset", String(theme.elementColor("h1")) === was && Settings.colors.length === 0);
    }

    // What is on screen, not just what the formats say: after each click the
    // window must look the same as after repainting the whole text.
    function drawn() {
        edit.text = "# Title with `code`\n\nSome **bold**, *italic*, ==mark== and `inline code` words.\nNext **line** here.\n\n"
            + "- item `one`\n- item **two**\n\n> quote with **bold**\n\n```js\nlet a = 1;\nlet b = 2;\n```\n\nplain words\n\n---\n\nlast `x` line\n\n```\nsecond\n```\n\n> [!tip]\n> body `z`\n\nref[^n] and[^m] more\n\n[^n]: noted\n[^m]: also\n\nend of note";
        flick.contentY = 0;
        edit.cursorVisible = false;
        edit.cursorPosition = edit.length;
        mouse.wait(100);
        const grab = () => { edit.cursorVisible = false; mouse.wait(30); return mouse.grabImage(edit); };
        const words = ["itle", "ome", "old**,", "talic", "ark==", "nline", "words.", "ine**", "here", "one`", "two", "ote with", "old**\n\n```", "let a", "let b", "lain", "x` line", "ast `", "econd", "nd of", "!tip", "ody", "^n] and", "ore\n", "oted"];
        let seed = 7, bad = 0, last = "";
        for (let i = 0; i < 60; i++) {
            seed = (seed * 1103515245 + 12345) % 2147483648;
            const w = words[Math.floor(seed / 65536) % words.length];
            const pos = edit.text.indexOf(w);
            click(pos, false);
            const now = grab();
            edit.color = "#010203"; // marks every text node dirty
            edit.color = Qt.binding(() => theme.text);
            const full = grab();
            if (!now.equals(full)) {
                bad++;
                App.log("     stale after " + JSON.stringify(last) + " -> " + JSON.stringify(w) + " down=" + md.holdReveal + " sel='" + edit.selectedText + "'");
            }
            last = w;
            mouse.wait(450);
        }
        check("screen matches the formats", bad === 0, bad + " of 60 clicks left stale text");
    }

    // Only the part of a long note near the viewport is drawn. Wherever the
    // view goes, every line in it must be there and up to date.
    function longNote() {
        let text = "";
        for (let i = 0; i < 700; i++)
            text += ["## Heading " + i, "Some **bold** and `code` words, long enough to wrap onto a second line when the column is narrow, number " + i,
                     "- item " + i, "> quote " + i, "```\nlet a = " + i + ";\n```", ""][i % 6] + "\n";
        edit.insert(0, text);
        const w = win.width;
        const grab = () => { edit.cursorVisible = false; mouse.wait(60); return mouse.grabImage(win.contentItem); };
        const bottom = () => Math.max(0, flick.contentHeight - flick.height);
        // Visible lines without any ink.
        const blank = (img) => {
            const missing = [], doc = md.documentText();
            for (let y = flick.contentY + 20; y < flick.contentY + flick.height - 40; y += 12) {
                const pos = edit.positionAt(0, y - edit.y), r = edit.positionToRectangle(pos);
                const end = doc.indexOf("\n", pos), top = flick.y + edit.y + r.y - flick.contentY;
                if (end <= pos || !/[a-z]{3}/.test(doc.slice(pos, end)) || missing.includes(pos) || top < flick.y + 4 || top + r.height > flick.y + flick.height - 4)
                    continue;
                const x0 = Math.round(flick.x + edit.x + r.x), y0 = Math.round(top + r.height / 2), back = String(img.pixel(x0 + 2, Math.round(top) + 1));
                let ink = false;
                for (let x = x0; x < x0 + 120 && !ink; x++)
                    for (let dy = -4; dy <= 4 && !ink; dy += 2)
                        ink = String(img.pixel(x, y0 + dy)) !== back;
                if (!ink)
                    missing.push(pos);
            }
            return missing;
        };
        const same = (name) => {
            const now = grab(), gone = blank(now);
            edit.color = "#010203"; // marks every text node dirty
            edit.color = Qt.binding(() => theme.text);
            check("long note: " + name, gone.length === 0 && now.equals(grab()), gone.length + " lines missing at " + Math.round(flick.contentY));
        };
        mouse.mouseMove(win.contentItem, win.width / 2, win.height - 60);
        mouse.wait(1500); // the block formats and hover controls settle
        same("end, after inserting");
        edit.opacity = 0;
        check("long note: missing lines are noticed", blank(grab()).length > 5);
        edit.opacity = 1;
        for (const f of [0, 0.5, 0.93, 0.2, 1, 0]) {
            flick.contentY = Math.round(bottom() * f);
            same("jump to " + f * 100 + " %");
        }
        for (let i = 0; i < 40; i++) {
            flick.contentY += 90;
            mouse.wait(5);
        }
        same("scrolled down in steps");
        for (let i = 0; i < 25; i++) {
            flick.contentY -= 90;
            mouse.wait(5);
        }
        same("scrolled back up");
        edit.selectAll();
        flick.contentY = Math.round(bottom() * 0.4);
        same("everything selected");
        edit.select(0, 0);
        flick.contentY = Math.round(bottom() * 0.6);
        same("deselected");
        win.goTo(text.indexOf("## Heading 300"));
        typeText("new **words** ");
        same("typed in the middle");
        edit.insert(0, "\n\n\n");
        edit.remove(0, 3);
        flick.contentY = bottom();
        same("edited at the top, seen at the end");
        md.undo();
        same("undo");
        win.setZoom(1.5);
        mouse.wait(2500); // the zoom level fades out
        same("zoomed");
        win.setZoom(1);
        mouse.wait(2500);
        win.width = w - 260;
        mouse.wait(100);
        flick.contentY = Math.round(bottom() * 0.7);
        same("narrower window");
        win.width = w;
        mouse.wait(100);
        for (let n = 0; md.canUndo && n < 100; n++)
            md.undo();
        check("long note: undone", md.documentText() === "", md.documentText().length);
    }

    // `[[` lists the files around the note. Writes to the runtime folder.
    function linkSuggestions() {
        const dir = String(StandardPaths.writableLocation(StandardPaths.RuntimeLocation)).replace("file://", "") + "/varbdawn-selftest-links";
        // The notes the test needs, written by saving a note under each name.
        check("links: folders made", App.makeFolder(dir + "/here/sub"));
        for (const f of ["sub/Inner note.md", "Other.md", "apple.md", "pic.png", "../outside.md"]) {
            reset("x", 0);
            md.saveAs(dir + "/here/" + f);
        }
        reset("start\n", 0);
        check("links: note saved", md.saveAs(dir + "/here/Main.md"), md.errorString);
        edit.cursorPosition = edit.length;
        const shown = () => suggest.item && suggest.item.opened ? suggest.item.shown.map(e => e.label) : null;
        const t0 = Date.now();
        typeText("see [[");
        until(() => shown() && shown().length > 2);
        App.log("     list filled after " + (Date.now() - t0) + " ms");
        check("links: [[ opens the list", JSON.stringify(shown()) === JSON.stringify(["../", "sub/", "apple", "Main", "Other"]), JSON.stringify(shown()));
        check("links: brackets closed", edit.text === "start\nsee [[]]", JSON.stringify(edit.text));
        typeText("ot");
        mouse.wait(60);
        check("links: filtered", JSON.stringify(shown()) === JSON.stringify(["Other"]), JSON.stringify(shown()));
        press(Qt.Key_Return);
        check("links: chosen", edit.text === "start\nsee [[Other]]" && edit.cursorPosition === edit.length && !suggest.item.opened, JSON.stringify(edit.text) + " " + edit.cursorPosition);
        typeText(" and [[s");
        until(() => shown() && shown()[0] === "sub/");
        press(Qt.Key_Tab);
        until(() => shown() && shown().includes("Inner note"));
        check("links: into a folder", edit.text.endsWith("[[sub/]]") && JSON.stringify(shown()) === JSON.stringify(["../", "Inner note"]), JSON.stringify(shown()));
        // Up and back in again, twice: no `sub/../sub/` piles up.
        for (let i = 0; i < 2; i++) {
            press(Qt.Key_Return);
            until(() => shown() && shown().includes("apple"));
            check("links: back up out of the folder", edit.text.endsWith("and [[]]"), JSON.stringify(edit.text));
            typeText("s");
            until(() => shown() && shown()[0] === "sub/");
            press(Qt.Key_Tab);
            until(() => shown() && shown().includes("Inner note"));
            check("links: and into it again", edit.text.endsWith("and [[sub/]]"), JSON.stringify(edit.text));
        }
        press(Qt.Key_Down);
        press(Qt.Key_Return);
        check("links: note in a folder", edit.text.endsWith("and [[sub/Inner note]]"), JSON.stringify(edit.text));
        typeText(" [[../");
        until(() => shown() && shown().includes("outside"));
        check("links: the folder above", shown().includes("here/") && shown().includes("outside"), JSON.stringify(shown()));
        press(Qt.Key_Down);
        press(Qt.Key_Return); // here/
        until(() => shown() && shown().includes("apple"));
        press(Qt.Key_Return); // ../
        until(() => shown() && shown().includes("outside"));
        check("links: up again from a folder above", edit.text.endsWith("[[../]]"), JSON.stringify(edit.text));
        press(Qt.Key_Return); // ../ once more
        until(() => edit.text.endsWith("[[../../]]"));
        check("links: two folders up", edit.text.endsWith("[[../../]]"), JSON.stringify(edit.text));
        press(Qt.Key_Escape);
        check("links: escape closes", !suggest.item.opened && edit.text.endsWith("[[../../]]"), JSON.stringify(edit.text));
        typeText("o");
        mouse.wait(60);
        check("links: and it stays closed", !suggest.item.opened);
        edit.cursorPosition = 0;
        mouse.wait(60);
        reset("![[", 3);
        md.saveAs(dir + "/here/Main.md");
        edit.cursorPosition = 3;
        mouse.wait(60);
        typeText("x");
        md.undo();
        until(() => shown() && shown().length > 0);
        check("links: ![[ also shows other files", shown() !== null && shown().includes("pic.png"), JSON.stringify(shown()));
        // How long listing a folder takes.
        let got = 0;
        const done = () => got = Date.now();
        md.folderListed.connect(done);
        const t1 = Date.now();
        md.listFolder("");
        for (let i = 0; i < 500 && !got; i++)
            mouse.wait(1);
        md.folderListed.disconnect(done);
        App.log("     listing the folder took " + (got - t1) + " ms");
        md.open("");
        edit.insert(0, "[[no");
        edit.cursorPosition = 4;
        mouse.wait(60);
        check("links: none for an unsaved note", !md.hasFile && !suggest.item.opened);
    }
    /// Whether the text in [start, end) has ink of about this colour.
    function inked(start, end, want) {
        const a = edit.positionToRectangle(start), b = edit.positionToRectangle(end), img = mouse.grabImage(edit);
        want = Qt.color(String(want));
        for (let x = Math.ceil(a.x); x < b.x; x++)
            for (let y = Math.ceil(a.y); y < a.y + a.height; y++) {
                const c = Qt.color(String(img.pixel(x, y)));
                if (Math.abs(c.r - want.r) + Math.abs(c.g - want.g) + Math.abs(c.b - want.b) < 0.12)
                    return true;
            }
        return false;
    }
    function codeColors() {
        const text = "top\n\n```js\nreturn mmm 4848 \"www\"\nreturn mmm\n```\n\nend", at = s => text.indexOf(s);
        reset(text, 0);
        edit.cursorVisible = false;
        check("code: keyword", inked(at("return"), at("return") + 6, theme.elementColor("codeKeyword")));
        check("code: number", inked(at("4848"), at("4848") + 4, theme.elementColor("codeValue")));
        check("code: string", inked(at("\"www"), at("\"www") + 5, theme.elementColor("codeString")));
        check("code: plain name", inked(at("mmm"), at("mmm") + 3, theme.text) && !inked(at("mmm"), at("mmm") + 3, theme.elementColor("codeKeyword")));
        // Opening a comment recolours what is below it.
        const second = text.lastIndexOf("return") + 2;
        edit.insert(at("return"), "/*");
        mouse.wait(60);
        edit.cursorVisible = false;
        check("code: comment over several lines", inked(second, second + 6, theme.elementColor("codeComment")) && !inked(second, second + 6, theme.elementColor("codeKeyword")));
        md.undo();
        mouse.wait(60);
        edit.cursorVisible = false;
        check("code: and back", inked(second - 2, second + 4, theme.elementColor("codeKeyword")));
        synced("code");
    }
    function press(k, mods) {
        mouse.keyClick(k, mods || Qt.NoModifier);
        mouse.wait(30);
    }
    function tables() {
        const text = "top\n\n| Name | Price | Note |\n|---|--:|---|\n| Apple | 1 | **good** |\n| Pear and more | 300 | x |\n\nend";
        const at = (s, from) => edit.text.indexOf(s, from || 0), x = pos => edit.positionToRectangle(pos).x, y = pos => edit.positionToRectangle(pos).y;
        const near = (a, b) => Math.abs(a - b) < 1.5;
        const here = (name, pos) => check(name, edit.cursorPosition === pos, edit.cursorPosition + " instead of " + pos);
        reset(text, 0);
        check("table: pipes hidden", md.shownLine(2) === "NamePriceNote" && md.shownLine(3) === "" && md.shownLine(4) === "Apple1good", md.shownLine(4));
        check("table: columns line up", near(x(at("Note")), x(at("**good"))) && near(x(at("Note")), x(at("x |"))) && x(at("Note")) > x(at("Price")) + 40, [x(at("Note")), x(at("**good")), x(at("x |"))]);
        check("table: right aligned", near(x(at("Price") + 5), x(at("1 |") + 1)) && near(x(at("Price") + 5), x(at("300") + 3)), [x(at("Price") + 5), x(at("1 |") + 1), x(at("300") + 3)]);
        check("table: no room for the delimiter row", y(at("Apple")) - y(at("Name")) < 40, y(at("Apple")) - y(at("Name")));
        check("table: grid", md.hasTables && md.tableDrawingLines() === 8, md.tableDrawingLines());

        edit.select(at("Price"), at("300"));
        mouse.wait(60);
        check("table: a selection leaves the delimiter row hidden", md.shownLine(3) === "", md.shownLine(3));
        edit.cursorPosition = at("--:");
        mouse.wait(60);
        check("table: the cursor in it shows it", md.shownLine(3) === "|---|--:|---|", md.shownLine(3));
        reset("| a | b |\n|---|---|\n| c | d |", 0);
        check("table on the first line", md.tableDrawingLines() === 6, md.tableDrawingLines());
        reset(text, 0);

        // The cursor goes from cell to cell.
        edit.cursorPosition = at("Name") + 4;
        mouse.wait(30);
        press(Qt.Key_Right);
        here("right: next cell", at("Price"));
        press(Qt.Key_Left);
        here("left: back", at("Name") + 4);
        press(Qt.Key_End);
        here("end: last cell", at("Note") + 4);
        press(Qt.Key_Right);
        here("right: next row", at("Apple"));
        press(Qt.Key_Left);
        here("left: previous row", at("Note") + 4);
        press(Qt.Key_Home);
        here("home: first cell", at("Name"));
        press(Qt.Key_Left);
        here("left: out of the table", at("\n| Name"));
        press(Qt.Key_Right);
        here("right: into the table", at("Name"));
        edit.cursorPosition = at("Price") + 5;
        mouse.wait(30);
        press(Qt.Key_Down);
        here("down: same column", at("1 |") + 1);
        press(Qt.Key_Down);
        here("down again", at("300") + 3);
        press(Qt.Key_Up);
        press(Qt.Key_Up);
        here("up", at("Price") + 5);
        press(Qt.Key_Tab);
        here("tab", at("Note") + 4);
        press(Qt.Key_Tab);
        here("tab: next row", at("Apple") + 5);
        press(Qt.Key_Return);
        here("enter: cell below", at("more") + 4);
        check("moving changed nothing", edit.text === text, JSON.stringify(edit.text));

        // Typing.
        const before = edit.cursorRectangle.x;
        mouse.keyClick(" ");
        mouse.wait(30);
        check("a space shows while typing", edit.cursorRectangle.x > before + 2 && edit.text.includes("more  |"), edit.cursorRectangle.x + " vs " + before);
        for (const ch of "words")
            mouse.keyClick(ch);
        mouse.wait(30);
        check("typed into the cell", edit.text.includes("| Pear and more words | 300 |"), JSON.stringify(edit.text));
        check("columns follow", near(x(at("Note")), x(at("x |"))) && near(x(at("Note")), x(at("**good"))));
        synced("table typing");
        edit.cursorPosition = at("300");
        mouse.wait(30);
        press(Qt.Key_Backspace);
        check("backspace keeps the cells apart", edit.text.includes("words | 300 |"), JSON.stringify(edit.text));
        edit.cursorPosition = at("x |") + 1;
        mouse.wait(30);
        press(Qt.Key_Tab);
        for (const ch of "| a | b")
            mouse.keyClick(ch);
        mouse.wait(30);
        check("typing a row as written", /\| x \|\n\| +a +\| +b +\| +\|\n\nend/.test(edit.text), JSON.stringify(edit.text));
        press(Qt.Key_Return);
        press(Qt.Key_Return);
        check("an empty row ends the table", /b +\| +\|\n\n\n\nend/.test(edit.text) && md.tableAt(edit.cursorPosition).found === false, JSON.stringify(edit.text));
        synced("table rows");
        for (let n = 0; edit.text !== text && md.canUndo && n < 50; n++)
            md.undo();
        check("undone", edit.text === text, JSON.stringify(edit.text));

        // Clicks beside the text of a cell.
        reset(text, 0);
        const p = edit.positionToRectangle(at("Apple") + 5);
        mouse.mouseClick(edit, p.x + 40, p.y + 12);
        mouse.wait(60);
        here("click behind a cell's text", at("Apple") + 5);
        mouse.wait(500);
        const q = edit.positionToRectangle(at("1 |"));
        mouse.mouseClick(edit, q.x - 12, q.y + 12);
        mouse.wait(60);
        here("click before a cell's text", at("1 |"));

        // What is on screen is what a full repaint shows.
        const grab = () => { edit.cursorVisible = false; mouse.wait(40); return mouse.grabImage(edit); };
        for (const s of ["**good", "more", "Price", "end"]) {
            edit.cursorPosition = at(s) + 3;
            mouse.wait(40);
            const now = grab();
            edit.color = "#010203";
            edit.color = Qt.binding(() => theme.text);
            check("table drawn, cursor in " + s, now.equals(grab()));
        }

        // A row that needs more than one line.
        const wide = "top\n\n| A | B |\n|---|---|\n| first | " + "many words ".repeat(20) + "[site](https://x.org/wide) last |\n| s | t |\n\nend";
        reset(wide, 0);
        check("wide row is drawn", md.shownLine(4) === "" && y(at("s |")) - y(at("first")) > 55, md.shownLine(4) + " " + (y(at("s |")) - y(at("first"))));
        const ys = y(at("first")) + 12;
        check("drawn text is found", md.cellAt(12, ys).pos === at("first") && md.cellAt(12, ys).on, JSON.stringify(md.cellAt(12, ys)));
        let link = null;
        for (let cy = ys; cy < ys + 90 && !link; cy += 12)
            for (let cx = 60; cx < edit.width - 5 && !link; cx += 8)
                if (win.hitAt(cx, cy))
                    link = Qt.point(cx + 4, cy);
        check("link in a drawn cell", link !== null && win.hitAt(link.x, link.y).target === "https://x.org/wide");
        mouse.mouseClick(edit, link.x, link.y);
        mouse.wait(60);
        check("a click opens it", edit.cursorPosition === 0 && md.shownLine(4) === "", edit.cursorPosition);
        mouse.wait(500);
        mouse.mouseClick(edit, 150, ys + 24);
        mouse.wait(80);
        check("click shows the row's source", md.shownLine(4).startsWith("| first | many words") && edit.cursorPosition > at("many") && edit.cursorPosition < at("[site]"), edit.cursorPosition + md.shownLine(4));
        edit.cursorPosition = 0;
        mouse.wait(80);
        check("and leaving draws it again", md.shownLine(4) === "");
        win.setMode(1);
        mouse.wait(60);
        check("no grid in source mode", !md.hasTables && md.shownLine(3) === "|---|---|" && md.tableDrawingLines() === 0, md.tableDrawingLines());
        win.setMode(2);
        mouse.wait(60);
        check("grid in reading view", md.hasTables && md.shownLine(5) === "st", md.shownLine(5));
        win.setMode(0);

        // The menu.
        const menu = (what, name) => {
            reset(text, 0);
            clickAt(at(what) + 1, Qt.RightButton);
            mouse.wait(250);
            choose(name);
        };
        menu("Price", "Add column to the right");
        check("menu: column", edit.text.includes("| Name | Price |     | Note |\n|---|--:| --- |---|\n"), JSON.stringify(edit.text));
        synced("table column");
        menu("Apple", "Delete row");
        check("menu: delete row", !edit.text.includes("Apple") && edit.text.includes("--:|---|\n| Pear"), JSON.stringify(edit.text));
        menu("Note", "Centre");
        check("menu: align", edit.text.includes("|---|--:|:-:|"), JSON.stringify(edit.text));
        md.undo();
        check("menu: undo", edit.text === text, JSON.stringify(edit.text));
    }

    // Pictures and notes in the text. Writes its files to the runtime folder.
    Rectangle { id: sample; width: 120; height: 80; color: "#12ab34"; z: 100; visible: false; parent: t.win.contentItem }
    function shownEmbeds() { return md.embeds.filter(e => e.kind).map(e => Object.assign({}, e)) }
    function until(f) {
        for (let i = 0; i < 100 && !f(); i++)
            mouse.wait(20);
        mouse.wait(60);
        return f();
    }
    /// Colour on screen at a point of the text.
    function colorAt(x, y) {
        const p = edit.mapToItem(win.contentItem, x, y);
        return String(mouse.grabImage(win.contentItem).pixel(Math.round(p.x), Math.round(p.y)));
    }
    function embeds() {
        const dir = String(StandardPaths.writableLocation(StandardPaths.RuntimeLocation)).replace("file://", "");
        sample.visible = true;
        mouse.wait(60);
        mouse.grabImage(sample).save(dir + "/varbdawn-selftest.png");
        sample.visible = false;
        reset("# One\nfirst\n\n# Two\nsecond **part**\nline\n", 0);
        check("embeds: other note written", md.saveAs(dir + "/varbdawn-selftest-other.md"), md.errorString);
        const pic = "![[varbdawn-selftest.png]]";
        const text = "top\n\n" + pic + "\n\nmid ![a|60](varbdawn-selftest.png) words\n\n![[nothing.png]]\n\nend";
        reset(text, 0);
        check("embeds: note written", md.saveAs(dir + "/varbdawn-selftest.md"), md.errorString);
        check("pictures found", until(() => shownEmbeds().length === 2), JSON.stringify(md.embeds));
        const [a, b] = shownEmbeds(), mid = text.indexOf("mid"), y = pos => edit.positionToRectangle(pos).y;
        check("picture sizes", a.w === 120 && a.h === 80 && b.w === 60 && b.h === 40, JSON.stringify([a, b]));
        check("source hidden", md.shownLine(2) === "" && md.shownLine(4) === "mid  words", md.shownLine(2) + "|" + md.shownLine(4));
        check("missing file stays a link", md.shownLine(6) === "nothing.png", md.shownLine(6));
        check("text makes room", y(mid) >= a.y + a.h && y(text.indexOf("![[nothing")) >= b.y + b.h && b.y > y(mid), y(mid));
        until(() => colorAt(a.x + 60, a.y + 40) === "#12ab34");
        check("picture drawn", colorAt(a.x + 60, a.y + 40) === "#12ab34" && colorAt(b.x + 30, b.y + 20) === "#12ab34", colorAt(a.x + 60, a.y + 40));

        const before = y(mid);
        mouse.mouseClick(edit, a.x + 50, a.y + 30);
        mouse.wait(100);
        check("click shows the source", md.shownLine(2) === pic && edit.cursorPosition === text.indexOf(pic) + pic.length, md.shownLine(2) + " " + edit.cursorPosition);
        check("picture stays below it", shownEmbeds()[0].y >= y(text.indexOf(pic)) + 16 && y(mid) > before, JSON.stringify(shownEmbeds()[0]));
        edit.cursorPosition = 0;
        mouse.wait(100);
        check("leaving hides it again", md.shownLine(2) === "" && y(mid) === before, y(mid) + " vs " + before);

        typeText("x\n");
        mouse.wait(60);
        check("picture moves with the text", md.embeds[0].id === a.id && md.embeds[0].y > a.y, JSON.stringify(md.embeds[0]));
        synced("embeds");
        md.undo();
        while (md.documentText() !== text && md.canUndo)
            md.undo();
        win.setMode(1);
        mouse.wait(100);
        check("none in source mode", shownEmbeds().length === 0 && md.shownLine(2) === pic, shownEmbeds().length);
        win.setMode(2);
        mouse.wait(100);
        check("pictures in reading view", shownEmbeds().length === 2 && md.shownLine(2) === "");
        win.setMode(0);
        win.setZoom(2);
        mouse.wait(100);
        check("zoom scales pictures", shownEmbeds()[0].w === 240, JSON.stringify(shownEmbeds()[0]));
        win.setZoom(1);

        const note = "top\n\n![[varbdawn-selftest-other#Two]]\n\nend";
        reset(note, 0);
        until(() => shownEmbeds().length === 1 && shownEmbeds()[0].h !== 72);
        const n = shownEmbeds()[0];
        check("note embedded", n && n.kind === 2 && n.section === "Two" && n.name === "varbdawn-selftest-other", JSON.stringify(n));
        // Title, heading and two lines.
        check("room for its text", n.h > 100 && n.h < 200 && y(note.indexOf("end")) >= n.y + n.h, n.h);
        mouse.mouseClick(edit, n.x + 100, n.y + n.h - 20);
        mouse.wait(100);
        check("click shows the note's source", md.shownLine(2) === "![[varbdawn-selftest-other#Two]]", md.shownLine(2));

        // Files that change: a picture, and the note itself with a part of it
        // shown further up.
        reset("top\n\n" + pic + "\n\n![[#Part]]\n\n# Part\nwords", 0);
        md.save();
        until(() => shownEmbeds().length === 2 && shownEmbeds()[1].h !== 72);
        sample.width = 90;
        sample.color = "#ab1234";
        sample.visible = true;
        mouse.wait(60);
        mouse.grabImage(sample).save(dir + "/varbdawn-selftest.png");
        sample.visible = false;
        md.refreshEmbeds();
        until(() => shownEmbeds()[0].w === 90 && colorAt(40, shownEmbeds()[0].y + 40) === "#ab1234");
        check("changed picture loads again", shownEmbeds()[0].w === 90 && colorAt(40, shownEmbeds()[0].y + 40) === "#ab1234", colorAt(40, shownEmbeds()[0].y + 40));
        const part = shownEmbeds()[1].h;
        edit.insert(edit.length, "\nmore\nand more");
        md.save();
        check("embedded text follows its file", until(() => shownEmbeds()[1].h > part + 40), shownEmbeds()[1].h + " vs " + part);

        // A note far above the view grows: what is in view stays there.
        const far = "top\n\n![[varbdawn-selftest-other]]\n\n" + "line of text\n".repeat(200) + "\nend";
        reset(far, 0);
        until(() => shownEmbeds().length === 1 && shownEmbeds()[0].h !== 72);
        flick.contentY = 2000;
        mouse.wait(60);
        const at = edit.positionAt(5, flick.contentY - edit.y + 100), was = y(at) - flick.contentY;
        md.setNoteHeight("wvarbdawn-selftest-other", 900);
        mouse.wait(100);
        check("text in view stays put", Math.abs(y(at) - flick.contentY - was) < 1 && flick.contentY > 2400, (y(at) - flick.contentY) + " vs " + was + " at " + flick.contentY);
    }

    /// Centre of the character at `pos`, in edit coordinates.
    function spot(pos) {
        const a = edit.positionToRectangle(pos), b = edit.positionToRectangle(pos + 1);
        return Qt.point((a.x + b.x) / 2, a.y + a.height / 2);
    }
    function clickAt(pos, button, mods) {
        const p = spot(pos);
        mouse.mouseClick(edit, p.x, p.y, button || Qt.LeftButton, mods || Qt.NoModifier);
        mouse.wait(60);
    }
    function hoverAt(pos, ms) {
        const p = edit.mapToItem(win.contentItem, spot(pos).x, spot(pos).y);
        mouse.mouseMove(win.contentItem, p.x + 3, p.y + 30);
        mouse.mouseMove(win.contentItem, p.x, p.y);
        mouse.wait(ms);
    }
    function reset(text, cursor) {
        mouse.mouseMove(win.contentItem, win.width / 2, win.height - 60);
        mouse.wait(600); // not a double click
        edit.text = text;
        edit.cursorPosition = cursor;
        flick.contentY = 0;
        mouse.wait(60);
    }
    function footnotes() {
        const text = "Intro\n\nA claim[^1] here.\n" + "\nfiller\n".repeat(80) + "\n[^1]: The **source** of it.";
        reset(text, 0);
        const ref = text.indexOf("1]"), def = text.indexOf("[^1]:");
        const shown = () => hoverCard.item !== null && hoverCard.item.shown;
        hoverAt(ref, 150);
        check("no popup before the pointer rests", !shown());
        hoverAt(ref, 600);
        check("footnote popup", shown() && hoverCard.item.footnote && hoverCard.item.hit.text === "The **source** of it.", shown());
        check("hovering moves nothing", edit.cursorPosition === 0 && flick.contentY === 0);
        mouse.mouseMove(win.contentItem, win.width / 2, win.height - 60);
        mouse.wait(250);
        check("popup closes", !shown());
        hoverAt(text.indexOf("claim"), 600);
        check("no popup on plain text", !shown());
        clickAt(ref);
        check("plain click only edits", flick.contentY === 0 && md.shownLine(2) === "A claim[^1] here.", md.shownLine(2));
        reset(text, 0);
        clickAt(ref, Qt.LeftButton, Qt.ControlModifier);
        check("ctrl+click goes to the footnote", edit.cursorPosition === def + 6 && flick.contentY > 500, edit.cursorPosition + " y " + flick.contentY);
        mouse.wait(600);
        clickAt(def + 2, Qt.LeftButton, Qt.ControlModifier);
        check("and back", edit.cursorPosition === ref + 2 && flick.contentY < 100, edit.cursorPosition + " y " + flick.contentY);
        win.setMode(2);
        reset(text, 0);
        clickAt(ref);
        check("reading view: click goes there", flick.contentY > 500, flick.contentY);
        win.setMode(0);
    }
    // A selection paints text in its own colour: the `*` under a bullet dot
    // must stay hidden anyway, and keep its width.
    function selectedBullets() {
        reset("* one\n- two\n+ three\n- [ ] task", 0);
        edit.cursorVisible = false;
        const textInk = (pos) => {
            const a = edit.positionToRectangle(pos), b = edit.positionToRectangle(pos + 1), img = mouse.grabImage(edit);
            const want = Qt.color(String(theme.text));
            let n = 0;
            for (let x = Math.ceil(a.x); x < b.x; x++)
                for (let y = Math.ceil(a.y); y < a.y + a.height; y++) {
                    const c = Qt.color(String(img.pixel(x, y)));
                    if (Math.abs(c.r - want.r) + Math.abs(c.g - want.g) + Math.abs(c.b - want.b) < 0.12)
                        n++;
                }
            return n;
        };
        const marks = [0, 6, 12, 22, 24]; // `*`, `-`, `+`, `[`, `]`
        check("bullets drawn", md.bullets.length === 3, md.bullets.length);
        edit.select(0, edit.length);
        mouse.wait(100);
        const inked = marks.filter(p => textInk(p) > 0);
        check("selected markers stay hidden", inked.length === 0, JSON.stringify(inked));
        const widths = [0, 6, 12, 22, 23, 24];
        const live = widths.map(p => edit.positionToRectangle(p + 1).x - edit.positionToRectangle(p).x);
        win.setMode(1);
        mouse.wait(60);
        const source = widths.map(p => edit.positionToRectangle(p + 1).x - edit.positionToRectangle(p).x);
        win.setMode(0);
        check("hidden markers keep their width", live.every((w, i) => Math.abs(w - source[i]) < 1), JSON.stringify(live) + " vs " + JSON.stringify(source));
        edit.cursorVisible = true;
    }
    // Ctrl+click selects the text inside the markup; again, the next one out.
    function markupClicks() {
        const text = "start\n\nSome **bold *deep* text** and `code` and [the site](https://x.org) and [[Note|that]] and ==mark== end\n\n# Head";
        const at = s => text.indexOf(s);
        const selected = () => edit.selectedText;
        reset(text, 0);
        clickAt(at("deep") + 1, Qt.LeftButton, Qt.ControlModifier);
        check("ctrl+click selects inside", selected() === "deep", JSON.stringify(selected()));
        mouse.wait(600);
        clickAt(at("deep") + 1, Qt.LeftButton, Qt.ControlModifier);
        check("again: the markup around it", selected() === "bold *deep* text", JSON.stringify(selected()));
        for (const [w, want] of [["code`", "code"], ["he site", "the site"], ["hat]]", "that"], ["ark==", "mark"]]) {
            reset(text, 0);
            clickAt(at(w) + 1, Qt.LeftButton, Qt.ControlModifier);
            check("ctrl+click in " + want, selected() === want, JSON.stringify(selected()));
        }
        reset(text, 0);
        clickAt(at("end"), Qt.LeftButton, Qt.ControlModifier);
        check("ctrl+click on plain text selects nothing", selected() === "", JSON.stringify(selected()));
        reset(text, 0);
        clickAt(at("Head") + 1, Qt.LeftButton, Qt.ControlModifier);
        check("nor in a heading", selected() === "", JSON.stringify(selected()));
        win.setMode(1);
        reset(text, 0);
        clickAt(at("deep") + 1, Qt.LeftButton, Qt.ControlModifier);
        check("source mode too", selected() === "deep", JSON.stringify(selected()));
        win.setMode(0);
    }
    function links() {
        const text = "start\n\nSee [the site](https://x.org/a_(b)) and [[Note|that]] and https://bare.org now";
        const link = text.indexOf("the site") + 2;
        reset(text, 2);
        clickAt(link);
        check("click opens, cursor stays, source stays hidden", edit.cursorPosition === 2 && md.shownLine(2).startsWith("See the site and that"), edit.cursorPosition + " " + md.shownLine(2));
        reset(text, 2);
        clickAt(link, Qt.LeftButton, Qt.ControlModifier);
        check("ctrl+click shows the source", md.shownLine(2).startsWith("See [the site](https://x.org/a_(b)) and that"), md.shownLine(2));
        mouse.wait(600);
        clickAt(text.indexOf("x.org"));
        check("click in the source edits it", edit.cursorPosition >= text.indexOf("x.org") && edit.cursorPosition <= text.indexOf("x.org") + 1, edit.cursorPosition);
        // Straight from one popup to the next.
        reset("a[^1] and [site](https://x.org) b\n\n[^1]: note", 0);
        hoverAt(edit.text.indexOf("1]"), 600);
        hoverAt(edit.text.indexOf("site") + 1, 450);
        check("popup follows the pointer", hoverCard.item.shown && hoverCard.item.hit.kind === "link", hoverCard.item.shown);
        // Hover → Edit → change the address → Enter.
        reset(text, 2);
        hoverAt(link, 600);
        check("link popup", hoverCard.item.shown && hoverCard.item.hit.target === "https://x.org/a_(b)");
        win.editLink(hoverCard.item.hit);
        mouse.wait(200);
        check("editor opens", linkCard.item.opened && !hoverCard.item.shown);
        for (const ch of "new.org/p")
            mouse.keyClick(ch);
        mouse.keyClick(Qt.Key_Return);
        mouse.wait(200);
        check("address changed", edit.text === text.replace("https://x.org/a_(b)", "https://new.org/p"), edit.text);
        check("cursor kept, link rendered", edit.cursorPosition === 2 && !linkCard.item.opened && edit.activeFocus && md.shownLine(2).startsWith("See the site and"), edit.cursorPosition + md.shownLine(2));
        md.undo();
        check("one undo step", edit.text === text, edit.text);
        // Ctrl+K in a link; Escape changes nothing.
        edit.cursorPosition = link;
        mouse.keyClick(Qt.Key_K, Qt.ControlModifier);
        mouse.wait(150);
        check("ctrl+k edits", linkCard.item.opened && linkCard.item.link.target === "https://x.org/a_(b)");
        mouse.keyClick(Qt.Key_Escape);
        mouse.wait(150);
        check("escape cancels", !linkCard.item.opened && edit.text === text && edit.activeFocus);
        // A new link on a word is shown rendered at once, and typing goes on behind it.
        reset("make word linked", 0);
        win.newLink(5, 9);
        mouse.wait(150);
        linkCard.item.create(5, 9);
        for (let i = 0; i < 60; i++) mouse.keyClick(Qt.Key_Delete);
        for (const ch of "example.com/x")
            mouse.keyClick(ch);
        mouse.keyClick(Qt.Key_Return);
        mouse.wait(200);
        check("new link", edit.text === "make [word](https://example.com/x) linked", edit.text);
        check("new link is rendered", md.shownLine(0) === "make word linked", md.shownLine(0));
        mouse.keyClick("s");
        mouse.wait(60);
        check("typing goes on behind it", edit.text === "make [word](https://example.com/x)s linked", edit.text);
        md.removeLink(7);
        check("remove link", edit.text === "make words linked", edit.text);
    }
    function entry(name) {
        const find = m => {
            for (let i = 0; i < m.count; i++) {
                const it = m.itemAt(i);
                if (it.subMenu) {
                    const r = find(it.subMenu);
                    if (r) return r;
                } else if (it.text === name) {
                    return it;
                }
            }
            return null;
        };
        return find(context.item.popup);
    }
    function choose(name) {
        const it = entry(name);
        check("menu has " + name, it !== null && it.enabled);
        it.triggered();
        context.item.popup.close();
        mouse.wait(300);
    }
    function contextMenu() {
        const text = "some plain word and **bold** text\n\n[site](https://x.org) end";
        reset(text, 0);
        const word = text.indexOf("word") + 1;
        clickAt(word, Qt.RightButton);
        mouse.wait(250);
        check("menu opens on the word", context.item !== null && context.item.open && edit.selectedText === "word", edit.selectedText);
        check("no link entries there", !entry("Edit link…").when && entry("Add external link…").when);
        choose("Bold");
        check("bold on the word", edit.text === text.replace("word", "**word**"), edit.text);
        reset(text, 0);
        clickAt(word, Qt.RightButton);
        mouse.wait(250);
        mouse.keyClick(Qt.Key_Escape);
        mouse.wait(300);
        check("dismissing selects nothing", !context.item.open && edit.selectedText === "" && edit.activeFocus, edit.selectedText);
        mouse.keyClick("x");
        check("typing after it adds", edit.text.length === text.length + 1, edit.text);
        reset(text, 0);
        md.copyText("NEW");
        clickAt(word, Qt.RightButton);
        mouse.wait(250);
        choose("Paste");
        check("paste inserts, keeps the word", edit.text.length === text.length + 3 && edit.text.indexOf("NEW") > 0, edit.text);
        // The user's own selection is kept and replaced.
        reset(text, 0);
        edit.select(5, 15);
        clickAt(word, Qt.RightButton);
        mouse.wait(250);
        check("selection kept", edit.selectedText === "plain word", edit.selectedText);
        choose("Copy");
        check("still selected after copy", edit.selectedText === "plain word", edit.selectedText);
        mouse.wait(50);
        // Markup doesn't appear, and so move the text, while the menu is open.
        reset(text, 0);
        clickAt(text.indexOf("bold") + 1, Qt.RightButton);
        mouse.wait(250);
        check("text stays put under the menu", md.shownLine(0) === "some plain word and bold text" && edit.selectedText === "bold", md.shownLine(0));
        choose("Bold");
        check("bold off again", edit.text === text.replace("**bold**", "bold"), edit.text);
        reset(text, 0);
        clickAt(text.indexOf("site") + 1, Qt.RightButton);
        mouse.wait(250);
        check("link entries", entry("Edit link…").when && entry("Remove link").when && !entry("Add external link…").when);
        choose("Edit link…");
        check("edit link from the menu", linkCard.item.opened && linkCard.item.link.target === "https://x.org" && edit.cursorPosition === 0, edit.cursorPosition);
        linkCard.item.close();
        mouse.wait(150);
        check("link still rendered", md.shownLine(2) === "site end", md.shownLine(2));
        reset(text, 0);
        clickAt(text.indexOf("site") + 1, Qt.RightButton);
        mouse.wait(250);
        choose("Remove link");
        check("remove link from the menu", edit.text === text.replace("[site](https://x.org)", "site"), edit.text);
        check("menu: Heading 2 works", entry("Heading 2") !== null && entry("Quote") !== null);
    }

    function insertMenu() {
        // A footnote goes behind the clicked word; its number replaces the markup.
        reset("first words here\n\nlast[^a] line\n\n[^a]: old", 0);
        check("named footnotes are numbered", md.shownLine(2) === "last1 line" && md.shownLine(4) === "1. old", md.shownLine(2) + " | " + md.shownLine(4));
        clickAt(8, Qt.RightButton);
        mouse.wait(250);
        choose("Footnote");
        check("footnote behind the word", edit.text === "first words[^1] here\n\nlast[^a] line\n\n[^a]: old\n[^1]: " && edit.cursorPosition === edit.length, JSON.stringify(edit.text));
        check("numbers follow the text", md.shownLine(0) === "first words1 here" && md.shownLine(2) === "last2 line" && md.shownLine(4) === "2. old" && md.shownLine(5) === "[^1]: ", [0, 2, 4, 5].map(l => md.shownLine(l)).join(" | "));
        edit.cursorPosition = 0;
        mouse.wait(60);
        const n = md.notes, a = edit.positionToRectangle(11), b = edit.positionToRectangle(15);
        check("numbers are drawn", n.length === 4 && n.filter(i => i.def).length === 2 && n[0].text === "1", JSON.stringify(n));
        check("with room for them, above the baseline", b.x - a.x > 4 && b.x - a.x < 12 && Math.abs(n[0].x - a.x) < 2 && n[0].base < a.y + a.height * 0.65, JSON.stringify([a, b, n[0]]));
        edit.cursorPosition = 12;
        mouse.wait(60);
        check("cursor shows the source", md.shownLine(0) === "first words[^1] here" && md.notes.length === 3, md.shownLine(0));
        // Blocks go below the line, not around the clicked word.
        for (const [name, want] of [["Table", "some word\n\n| Column |"], ["Code block", "some word\n\n```\n\n```"], ["Horizontal line", "some word\n\n---\n"]]) {
            reset("some word", 0);
            clickAt(6, Qt.RightButton);
            mouse.wait(250);
            choose(name);
            check("insert " + name, edit.text.startsWith(want), JSON.stringify(edit.text));
        }
        reset("some word", 0);
        clickAt(6, Qt.RightButton);
        mouse.wait(250);
        choose("Callout…");
        check("picker opens", callouts.item.opened && callouts.item.flat.length === 27 && callouts.item.rows.length === 13, callouts.item.flat.length);
        for (const ch of "tld")
            mouse.keyClick(ch);
        check("picker finds", callouts.item.flat.join() === "tldr", callouts.item.flat.join());
        mouse.keyClick(Qt.Key_Return);
        mouse.wait(200);
        check("callout inserted", edit.text === "some word\n\n> [!tldr]\n> " && edit.cursorPosition === edit.length && edit.activeFocus, JSON.stringify(edit.text));
        mouse.keyClick("x");
        mouse.wait(60);
        check("typing goes into it", edit.text.endsWith("> x"), JSON.stringify(edit.text));
        check("title and icon stand in", md.heads.length === 1 && md.heads[0].title === "Tldr" && md.heads[0].icon.startsWith("image://callout/abstract/"), JSON.stringify(md.heads));
    }
    function typeMenuShown() {
        for (let i = 0; i < context.item.popup.count; i++) {
            const it = context.item.popup.itemAt(i);
            if (it.subMenu && it.subMenu.title === "Callout type")
                return it.visible && it.height > 0;
        }
        return false;
    }
    function calloutTypes() {
        const text = "top\n\n> [!tip] My title\n> body words\n\nend";
        const body = text.indexOf("words") + 1, open = (pos, cursor) => {
            reset(text, cursor);
            clickAt(pos, Qt.RightButton);
            mouse.wait(250);
        };
        open(1, 0);
        check("no callout entry on plain text", !typeMenuShown());
        context.item.popup.close();
        mouse.wait(200);
        open(body, text.indexOf("My"));
        check("no callout entry while its source shows", !typeMenuShown());
        context.item.popup.close();
        mouse.wait(200);
        open(body, 1);
        check("callout entry on a rendered callout", typeMenuShown());
        check("current type is marked", entry("Tip").font.bold && !entry("Warning").font.bold);
        choose("Warning");
        check("type changed", edit.text === text.replace("tip", "warning"), JSON.stringify(edit.text));
        check("cursor kept, callout rendered", edit.cursorPosition === 1 && edit.selectedText === "" && md.shownLine(2) === "My title", edit.cursorPosition + " " + md.shownLine(2));
        md.undo();
        check("one undo step", edit.text === text, edit.text);
        open(body, 1);
        choose("All types…");
        check("picker marks the current type", callouts.item.opened && callouts.item.flat[callouts.item.selected] === "tip", callouts.item.selected);
        mouse.keyClick(Qt.Key_Tab);
        mouse.keyClick(Qt.Key_Return);
        mouse.wait(200);
        check("picker changes the type", edit.text === text.replace("tip", "hint") && edit.cursorPosition === 1, JSON.stringify(edit.text));
        open(body, 1);
        choose("All types…");
        for (const ch of "my own!")
            mouse.keyClick(ch);
        mouse.keyClick(Qt.Key_Return);
        mouse.wait(200);
        check("a type of one's own", edit.text === text.replace("tip", "my-own"), JSON.stringify(edit.text));
        open(body, 1);
        choose("All types…");
        mouse.keyClick(Qt.Key_Escape);
        mouse.wait(200);
        check("escape changes nothing", edit.text === text && !callouts.item.opened && edit.activeFocus);
        open(body, 1);
        choose("Remove callout");
        check("remove callout keeps title and text", edit.text === "top\n\nMy title\nbody words\n\nend", JSON.stringify(edit.text));
        win.setMode(2);
        open(body, 1);
        check("reading view has it too", typeMenuShown());
        choose("Quote");
        check("type changed in reading view", edit.text.indexOf("[!quote]") > 0, edit.text);
        win.setMode(0);
        const bad = md.calloutTypes().filter(t => !/^image:\/\/callout\/[a-z]+\/[0-9a-f]{6}$/.test(t.icon));
        check("every type has an icon", bad.length === 0, JSON.stringify(bad));
        // All of them load.
        const probe = Qt.createQmlObject("import QtQuick; Image { width: 24; height: 24 }", t);
        for (const c of md.calloutTypes()) {
            probe.source = c.icon;
            if (probe.status !== Image.Ready || probe.implicitWidth < 10)
                check("icon " + c.name, false, probe.status);
        }
        probe.destroy();
    }
}

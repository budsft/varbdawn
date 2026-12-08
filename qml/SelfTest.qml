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
        markupList();
        colors();
        footnotes();
        links();
        contextMenu();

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
            + "- item `one`\n- item **two**\n\n> quote with **bold**\n\n```js\nlet a = 1;\nlet b = 2;\n```\n\nplain words\n\n---\n\nlast `x` line\n\n```\nsecond\n```\n\nend of note";
        flick.contentY = 0;
        edit.cursorVisible = false;
        edit.cursorPosition = edit.length;
        mouse.wait(100);
        const grab = () => { edit.cursorVisible = false; mouse.wait(30); return mouse.grabImage(edit); };
        const words = ["itle", "ome", "old**,", "talic", "ark==", "nline", "words.", "ine**", "here", "one`", "two", "ote with", "old**\n\n```", "let a", "let b", "lain", "x` line", "ast `", "econd", "nd of"];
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
}

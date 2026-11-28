import QtQuick
import Varbdawn

// --selftest: edits through the real TextEdit (as typing would) and smart
// keys, checking after each step that the engine's mirror matches the
// document and that undo/redo restore the right text. Prints PASS/FAIL.
Item {
    id: t

    required property MdEditor md
    required property TextEdit edit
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

        App.log(failures === 0 ? "SELFTEST PASS" : "SELFTEST FAIL (" + failures + ")");
        Qt.exit(failures === 0 ? 0 : 1);
    }
}

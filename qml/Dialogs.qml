import QtQuick
import QtQuick.Window
import QtQuick.Controls as QQC2
import QtQuick.Dialogs
import Varbdawn

// File dialogs and prompts; loaded on first use.
Item {
    id: root

    required property MdEditor md
    required property Window win
    property bool closeAfterSave: false

    function open() { openDialog.open() }
    function saveAs() {
        const p = md.hasFile ? md.filePath : md.suggestedPath();
        saveDialog.selectedFile = "file://" + p;
        saveDialog.currentFolder = "file://" + p.replace(/\/[^\/]*$/, "");
        saveDialog.open();
    }
    function confirmClose() { closePrompt.open() }
    function externalChange(conflict) {
        if (conflict)
            conflictPrompt.open();
        else
            deletedPrompt.open();
    }
    function localPath(url) {
        return decodeURIComponent(url.toString().replace(/^file:\/\//, ""));
    }

    FileDialog {
        id: openDialog
        title: "Open note"
        nameFilters: ["Markdown (*.md *.markdown *.mdown *.txt)", "All files (*)"]
        onAccepted: root.win.openPath(root.localPath(selectedFile))
    }

    FileDialog {
        id: saveDialog
        title: "Save note as"
        fileMode: FileDialog.SaveFile
        defaultSuffix: "md"
        nameFilters: ["Markdown (*.md)", "All files (*)"]
        onAccepted: {
            if (root.md.saveAs(root.localPath(selectedFile))) {
                Settings.addRecent(root.md.filePath);
                if (root.closeAfterSave) {
                    root.win.forceClose = true;
                    root.win.close();
                }
            }
            root.closeAfterSave = false;
        }
        onRejected: root.closeAfterSave = false
    }

    QQC2.Dialog {
        id: closePrompt
        anchors.centerIn: parent
        modal: true
        title: "Save changes to “" + root.md.fileName + "”?"
        standardButtons: QQC2.Dialog.Save | QQC2.Dialog.Discard | QQC2.Dialog.Cancel
        QQC2.Label { text: "Your changes will be lost if you don't save them." }
        onAccepted: {
            if (root.md.hasFile) {
                if (root.md.save()) {
                    root.win.forceClose = true;
                    root.win.close();
                }
            } else {
                root.closeAfterSave = true;
                root.saveAs();
            }
        }
        onDiscarded: {
            close();
            root.win.forceClose = true;
            root.win.close();
        }
    }

    QQC2.Dialog {
        id: conflictPrompt
        anchors.centerIn: parent
        modal: true
        title: "File changed on disk"
        standardButtons: QQC2.Dialog.Ok | QQC2.Dialog.Cancel
        QQC2.Label {
            width: 360
            wrapMode: Text.Wrap
            text: "“" + root.md.fileName + "” was changed by another program while you had unsaved edits.\nOK reloads it and drops your edits; Cancel keeps your version (saving overwrites the other change)."
        }
        onAccepted: root.md.reloadFromDisk()
    }

    QQC2.Dialog {
        id: deletedPrompt
        anchors.centerIn: parent
        modal: true
        title: "File removed"
        standardButtons: QQC2.Dialog.Save | QQC2.Dialog.Close
        QQC2.Label { text: "“" + root.md.fileName + "” was deleted or moved. Save it again?" }
        onAccepted: root.md.save()
    }
}

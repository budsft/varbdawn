import QtQuick
import Varbdawn

// Not a window itself: one process hosts every editor window (single
// instance), so a second note costs a few MB instead of a whole Qt process.
QtObject {
    id: root

    property var windows: []
    property Component windowComponent: Component { EditorWindow {} }

    function openWindow(path) {
        if (path !== "") {
            for (const w of windows) {
                if (w.filePath === path) {
                    w.raise();
                    w.requestActivate();
                    return;
                }
            }
        }
        const w = windowComponent.createObject(null, { initialPath: path, zoom: Settings.zoom });
        w.visibleChanged.connect(() => {
            if (!w.visible) {
                windows = windows.filter(x => x !== w);
                w.destroy();
            }
        });
        windows = windows.concat([w]);
    }

    property Connections appConnections: Connections {
        target: App
        function onOpenRequested(path) { root.openWindow(path) }
    }

    Component.onCompleted: {
        for (const p of App.initialPaths())
            openWindow(p);
    }
}

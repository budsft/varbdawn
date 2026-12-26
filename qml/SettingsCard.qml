import QtQuick
import QtQuick.Window
import QtQuick.Controls as QQC2
import QtQuick.Dialogs
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import Varbdawn

// Settings overlay (Ctrl+,). Loaded on first use; Kirigami gives it the
// Plasma look (FormLayout, theme colours) without costing editor startup.
Item {
    id: root

    required property Window win
    required property Theme theme
    property bool opened: false

    function open(tab) {
        tabs.currentIndex = tab;
        opened = true;
        forceActiveFocus();
    }
    function close() {
        opened = false;
        Settings.save();
        win.contentItem.forceActiveFocus();
    }

    /// Ask for the colour of an element, or of the close button's light ("quitGlow").
    function pickColor(element, current) {
        colorDialog.element = element;
        colorDialog.selectedColor = current;
        colorDialog.open();
    }

    visible: opacity > 0.01
    opacity: opened ? 1 : 0
    Behavior on opacity { NumberAnimation { duration: 120 } }
    Keys.onEscapePressed: close()

    Rectangle {
        anchors.fill: parent
        radius: root.win.radius
        color: "#8c000000"
        MouseArea {
            anchors.fill: parent
            onClicked: root.close()
            onWheel: (w) => w.accepted = true
        }
    }

    Rectangle {
        id: card
        anchors.centerIn: parent
        width: Math.min(parent.width - 32, 580)
        height: Math.min(parent.height - 32, 640)
        radius: 12
        Kirigami.Theme.colorSet: Kirigami.Theme.Window
        Kirigami.Theme.inherit: false
        color: Kirigami.Theme.backgroundColor
        border.color: Qt.rgba(Kirigami.Theme.textColor.r, Kirigami.Theme.textColor.g, Kirigami.Theme.textColor.b, 0.15)
        scale: root.opened ? 1 : 0.97
        Behavior on scale { NumberAnimation { duration: 120 } }
        MouseArea { anchors.fill: parent }

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: 16
            spacing: 8

            RowLayout {
                Kirigami.Heading { text: "Settings"; level: 2; Layout.fillWidth: true }
                QQC2.ToolButton { icon.name: "window-close"; onClicked: root.close() }
            }
            QQC2.TabBar {
                id: tabs
                Layout.fillWidth: true
                QQC2.TabButton { text: "Appearance" }
                QQC2.TabButton { text: "Colours" }
                QQC2.TabButton { text: "Editor" }
                QQC2.TabButton { text: "Keys" }
            }
            StackLayout {
                currentIndex: tabs.currentIndex
                Layout.fillWidth: true
                Layout.fillHeight: true

                QQC2.ScrollView {
                    Kirigami.FormLayout {
                        width: card.width - 48
                        QQC2.ComboBox {
                            Kirigami.FormData.label: "Light or dark:"
                            model: ["Follow system", "Light", "Dark"]
                            currentIndex: Settings.theme
                            onActivated: (i) => Settings.theme = i
                        }
                        QQC2.SpinBox {
                            Kirigami.FormData.label: "Font size:"
                            from: 8; to: 40
                            value: Settings.fontSize
                            onValueModified: Settings.fontSize = value
                        }
                        QQC2.SpinBox {
                            Kirigami.FormData.label: "Zoom (%):"
                            from: 50; to: 300; stepSize: 10
                            value: Math.round(root.win.zoom * 100)
                            onValueModified: root.win.setZoom(value / 100)
                        }
                        QQC2.TextField {
                            Kirigami.FormData.label: "Font family:"
                            placeholderText: "System default"
                            text: Settings.fontFamily
                            onEditingFinished: Settings.fontFamily = text
                        }
                        QQC2.CheckBox {
                            Kirigami.FormData.label: "Readable line length:"
                            checked: Settings.readableLineLength
                            onToggled: Settings.readableLineLength = checked
                        }
                        QQC2.SpinBox {
                            Kirigami.FormData.label: "Line width (px):"
                            enabled: Settings.readableLineLength
                            from: 400; to: 1600; stepSize: 20
                            value: Settings.lineWidth
                            onValueModified: Settings.lineWidth = value
                        }
                        QQC2.Slider {
                            Kirigami.FormData.label: "Corner radius:"
                            from: 0; to: 24; stepSize: 1
                            value: Settings.cornerRadius
                            onMoved: Settings.cornerRadius = value
                        }
                        QQC2.CheckBox {
                            Kirigami.FormData.label: "Close button:"
                            text: "Show an × in the light"
                            checked: Settings.quitCross
                            onToggled: Settings.quitCross = checked
                        }
                        GridLayout {
                            Kirigami.FormData.label: "Its light:"
                            columns: card.width > 480 ? 4 : 3
                            rowSpacing: Kirigami.Units.smallSpacing
                            columnSpacing: Kirigami.Units.smallSpacing
                            Repeater {
                                model: [
                                    { tone: "amber", name: "Amber" },
                                    { tone: "red", name: "Red" },
                                    { tone: "plum", name: "Plum" },
                                    { tone: "blue", name: "Blue" },
                                    { tone: "green", name: "Green" },
                                    { tone: "accent", name: "Accent of the colour theme" },
                                    { tone: "#", name: "Your own colour…" }
                                ]
                                // The lit window corner in miniature.
                                QQC2.AbstractButton {
                                    id: light
                                    required property var modelData
                                    readonly property bool own: modelData.tone === "#"
                                    readonly property bool current: own ? Settings.quitGlow.startsWith("#") : Settings.quitGlow === modelData.tone
                                    implicitWidth: 66
                                    implicitHeight: 44
                                    text: modelData.name
                                    Accessible.role: Accessible.RadioButton
                                    Accessible.checked: current
                                    onClicked: {
                                        if (own)
                                            root.pickColor("quitGlow", current ? Settings.quitGlow : root.theme.accent);
                                        else
                                            Settings.quitGlow = modelData.tone;
                                    }
                                    QQC2.ToolTip.text: text
                                    QQC2.ToolTip.visible: hovered
                                    QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
                                    background: Rectangle {
                                        radius: 6
                                        color: root.theme.bg
                                    }
                                    contentItem: Item {
                                        QuitGlow {
                                            anchors.fill: parent
                                            visible: !light.own || light.current
                                            tone: light.own ? Settings.quitGlow : light.modelData.tone
                                            accent: root.theme.accent
                                            crossed: Settings.quitCross ? 1 : 0
                                            heat: 1
                                            flare: light.down ? 1 : 0
                                            area: Qt.size(120, 80)
                                            corner: 6 * area.width / width
                                        }
                                        Kirigami.Icon {
                                            anchors.centerIn: parent
                                            width: 18
                                            height: 18
                                            visible: light.own
                                            source: "color-picker"
                                            color: root.theme.muted
                                            isMask: true
                                        }
                                        Rectangle {
                                            readonly property bool marked: light.current || light.visualFocus
                                            anchors.fill: parent
                                            radius: 6
                                            color: "transparent"
                                            border.width: marked ? 2 : 1
                                            border.color: marked ? Kirigami.Theme.highlightColor : Qt.rgba(0.5, 0.5, 0.5, 0.4)
                                        }
                                    }
                                }
                            }
                        }
                        QQC2.ComboBox {
                            Kirigami.FormData.label: "Default view:"
                            model: ["Live Preview", "Source mode", "Reading view"]
                            currentIndex: Settings.defaultView
                            onActivated: (i) => Settings.defaultView = i
                        }
                    }
                }

                // A colour theme, then single colours on top of it. Changes
                // are kept per theme and separately for light and dark.
                QQC2.ScrollView {
                    contentWidth: availableWidth
                    ColumnLayout {
                        width: card.width - 68 // beside the scroll bar
                        spacing: 10
                        Flow {
                            Layout.fillWidth: true
                            spacing: 8
                            Repeater {
                                model: root.theme.presetKeys
                                Rectangle {
                                    id: swatch
                                    required property string modelData
                                    readonly property var preset: root.theme.presets[modelData]
                                    readonly property var colors: Object.assign({}, root.theme.presets.obsidian[root.theme.variant], preset[root.theme.variant])
                                    readonly property bool current: root.theme.paletteKey === modelData
                                    width: 122
                                    height: 64
                                    radius: 8
                                    color: colors.bg
                                    border.width: current ? 2 : 1
                                    border.color: current ? Kirigami.Theme.highlightColor : Qt.rgba(0.5, 0.5, 0.5, 0.4)
                                    Text {
                                        x: 10; y: 10
                                        text: swatch.preset.name
                                        color: swatch.colors.h1 || swatch.colors.text
                                        font.pixelSize: 13
                                        font.bold: true
                                    }
                                    Row {
                                        x: 10; y: 40
                                        spacing: 5
                                        Repeater {
                                            model: ["h2", "h3", "h4", "h5", "bold", "accent"]
                                            Rectangle {
                                                required property string modelData
                                                width: 11; height: 11; radius: 6
                                                color: swatch.colors[modelData] || swatch.colors.text
                                            }
                                        }
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: Settings.palette = swatch.modelData
                                    }
                                }
                            }
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            QQC2.Label {
                                Layout.fillWidth: true
                                wrapMode: Text.Wrap
                                opacity: 0.7
                                text: "Click a colour to change it in " + root.theme.presets[root.theme.paletteKey].name + " (" + root.theme.variant + ")."
                            }
                            QQC2.Button {
                                text: "Reset all"
                                icon.name: "edit-undo"
                                enabled: Object.keys(root.theme.overrides).length > 0
                                onClicked: root.theme.resetColors()
                            }
                        }
                        GridLayout {
                            Layout.fillWidth: true
                            columns: card.width > 480 ? 2 : 1
                            columnSpacing: 20
                            rowSpacing: 2
                            Repeater {
                                model: root.theme.elements
                                RowLayout {
                                    id: element
                                    required property var modelData
                                    Layout.fillWidth: true
                                    Layout.preferredWidth: 1
                                    Layout.preferredHeight: 30
                                    spacing: 8
                                    Rectangle {
                                        implicitWidth: 34
                                        implicitHeight: 20
                                        radius: 5
                                        color: root.theme.elementColor(element.modelData.key)
                                        border.color: Qt.rgba(0.5, 0.5, 0.5, 0.5)
                                        MouseArea {
                                            anchors.fill: parent
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: root.pickColor(element.modelData.key, root.theme.elementColor(element.modelData.key))
                                        }
                                    }
                                    QQC2.Label { Layout.fillWidth: true; elide: Text.ElideRight; text: element.modelData.label }
                                    QQC2.ToolButton {
                                        visible: root.theme.overrides[element.modelData.key] !== undefined
                                        implicitWidth: 26
                                        implicitHeight: 26
                                        icon.name: "edit-undo"
                                        QQC2.ToolTip.text: "Back to the theme's colour"
                                        QQC2.ToolTip.visible: hovered
                                        onClicked: root.theme.setColor(element.modelData.key, "")
                                    }
                                    QQC2.Label { text: element.modelData.sample; textFormat: Text.PlainText; font.family: "monospace"; opacity: 0.55 }
                                }
                            }
                        }
                    }
                }

                QQC2.ScrollView {
                    Kirigami.FormLayout {
                        width: card.width - 48
                        QQC2.CheckBox {
                            Kirigami.FormData.label: "Autosave:"
                            text: "Save while typing, like Obsidian"
                            checked: Settings.autosave
                            onToggled: Settings.autosave = checked
                        }
                        QQC2.SpinBox {
                            Kirigami.FormData.label: "Autosave delay (ms):"
                            enabled: Settings.autosave
                            from: 200; to: 10000; stepSize: 100
                            value: Settings.autosaveDelayMs
                            onValueModified: Settings.autosaveDelayMs = value
                        }
                        QQC2.CheckBox {
                            Kirigami.FormData.label: "Smart lists:"
                            text: "Continue lists and quotes on Enter"
                            checked: Settings.smartLists
                            onToggled: Settings.smartLists = checked
                        }
                        QQC2.CheckBox {
                            Kirigami.FormData.label: "Auto-pair brackets:"
                            checked: Settings.autoPairBrackets
                            onToggled: Settings.autoPairBrackets = checked
                        }
                        QQC2.CheckBox {
                            Kirigami.FormData.label: "Auto-pair Markdown:"
                            text: "Wrap selections in * _ ~ = ` $"
                            checked: Settings.autoPairMarkdown
                            onToggled: Settings.autoPairMarkdown = checked
                        }
                        QQC2.CheckBox {
                            Kirigami.FormData.label: "Indent with tabs:"
                            checked: Settings.indentTabs
                            onToggled: Settings.indentTabs = checked
                        }
                        QQC2.SpinBox {
                            Kirigami.FormData.label: "Tab size:"
                            from: 1; to: 8
                            value: Settings.tabSize
                            onValueModified: Settings.tabSize = value
                        }
                        QQC2.Button {
                            Kirigami.FormData.label: " "
                            text: "Restore defaults"
                            onClicked: Settings.reset()
                        }
                        QQC2.Label {
                            Kirigami.FormData.label: "Config file:"
                            text: Settings.configPath()
                            opacity: 0.7
                        }
                    }
                }

                QQC2.ScrollView {
                    GridLayout {
                        width: card.width - 48
                        columns: 2
                        columnSpacing: 24
                        Repeater {
                            model: [
                                "Ctrl+/ or F1", "Insert markup (the full list)",
                                "Ctrl+B / Ctrl+I", "Bold / italic",
                                "Ctrl+K", "Insert link, or edit the one at the cursor",
                                "Ctrl+L", "Cycle checklist item",
                                "Ctrl+Enter", "Toggle checkbox",
                                "Tab / Shift+Tab", "Indent / outdent list item",
                                "Ctrl+E", "Reading view ↔ editing",
                                "Ctrl+Shift+E", "Source mode ↔ Live Preview",
                                "Ctrl+F / Ctrl+H", "Find / replace",
                                "Ctrl+S / Ctrl+Shift+S", "Save / save as",
                                "Ctrl+N / Ctrl+O", "New note / open",
                                "Ctrl+wheel, Ctrl+= / Ctrl+-", "Zoom",
                                "Ctrl+0", "Zoom back to 100 %",
                                "Ctrl+,", "Settings",
                                "F11", "Fullscreen",
                                "Ctrl+W / Ctrl+Q", "Close window / quit",
                                "Right-click / Shift+F10", "Edit menu",
                                "Click link", "Open (Ctrl+click in Source mode)",
                                "Ctrl+click link", "Select its text, show its source",
                                "Ctrl+click footnote", "Go to it and back",
                                "Ctrl+click bold, code, …", "Select the text inside (again: widen)"
                            ]
                            QQC2.Label {
                                required property string modelData
                                required property int index
                                text: modelData
                                font.bold: index % 2 === 0
                            }
                        }
                    }
                }
            }
        }
    }

    ColorDialog {
        id: colorDialog
        property string element
        onAccepted: {
            // "#rrggbb": no transparency.
            const c = String(Qt.rgba(selectedColor.r, selectedColor.g, selectedColor.b, 1));
            if (element === "quitGlow")
                Settings.quitGlow = c;
            else
                root.theme.setColor(element, c);
        }
    }
}

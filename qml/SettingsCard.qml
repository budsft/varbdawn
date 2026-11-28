import QtQuick
import QtQuick.Window
import QtQuick.Controls as QQC2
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

    function open() {
        opened = true;
        forceActiveFocus();
    }
    function close() {
        opened = false;
        Settings.save();
        win.contentItem.forceActiveFocus();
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
        width: Math.min(parent.width - 32, 560)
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
                            Kirigami.FormData.label: "Theme:"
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
                        QQC2.ComboBox {
                            Kirigami.FormData.label: "Default view:"
                            model: ["Live Preview", "Source mode", "Reading view"]
                            currentIndex: Settings.defaultView
                            onActivated: (i) => Settings.defaultView = i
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
                                "Ctrl+B / Ctrl+I", "Bold / italic",
                                "Ctrl+K", "Insert link",
                                "Ctrl+L", "Cycle checklist item",
                                "Ctrl+Enter", "Toggle checkbox",
                                "Tab / Shift+Tab", "Indent / outdent list item",
                                "Ctrl+E", "Reading view ↔ editing",
                                "Ctrl+Shift+E", "Source mode ↔ Live Preview",
                                "Ctrl+F / Ctrl+H", "Find / replace",
                                "Ctrl+S / Ctrl+Shift+S", "Save / save as",
                                "Ctrl+N / Ctrl+O", "New note / open",
                                "Ctrl+= / Ctrl+- / Ctrl+0", "Font size",
                                "Ctrl+,", "Settings",
                                "F11", "Fullscreen",
                                "Ctrl+W / Ctrl+Q", "Close window / quit",
                                "Click link", "Open (Ctrl+click in Source mode)"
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
}

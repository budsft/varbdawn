use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    let builder = CxxQtBuilder::new_qml_module(QmlModule::new("Varbdawn").qml_files([
        "qml/Main.qml",
        "qml/EditorWindow.qml",
        "qml/Theme.qml",
        "qml/ChromeButton.qml",
        "qml/Decorations.qml",
        "qml/AppMenu.qml",
        "qml/SettingsCard.qml",
        "qml/FindBar.qml",
        "qml/Dialogs.qml",
        "qml/SidePane.qml",
        "qml/OutlinePane.qml",
        "qml/ToolPane.qml",
        "qml/MarkupList.qml",
        "qml/Toast.qml",
        "qml/PanelButton.qml",
        "qml/HoverCard.qml",
        "qml/LinkCard.qml",
        "qml/EditMenu.qml",
        "qml/SelfTest.qml",
    ]))
    // Window icon for runs that are not installed (the theme icon wins when present).
    .qrc_resources(["assets/icons/varbdawn.svg", "assets/icons/varbdawn-small.svg"])
    .qt_module("Gui")
    .qt_module("Quick")
    .files(["src/bridge/app.rs", "src/bridge/settings.rs", "src/bridge/ffi.rs"])
    .cpp_files(["cpp/mdeditor.h", "cpp/mdeditor.cpp", "cpp/helpers.h", "cpp/helpers.cpp"]);

    let builder = unsafe {
        builder.cc_builder(|cc| {
            cc.flag_if_supported("-std=c++20");
            cc.flag_if_supported("-O2");
            cc.flag_if_supported("-Wno-unused-parameter");
        })
    };
    builder.build();
}

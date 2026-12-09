use cxx_qt_build::{CxxQtBuilder, QmlModule};

/// Lucide icons (ISC licence), named after the callout type they stand for.
/// For the `[[link` suggestions (Lucide too).
const FILE_ICONS: [&str; 6] = ["folder", "folder-up", "file-text", "file", "image", "chevron-right"];

const CALLOUT_ICONS: [&str; 13] =
    ["note", "abstract", "info", "todo", "tip", "success", "question", "warning", "failure", "danger", "bug", "example", "quote"];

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
        "qml/Embeds.qml",
        "qml/NoteEmbed.qml",
        "qml/Tables.qml",
        "qml/LinkSuggest.qml",
        "qml/HoverCard.qml",
        "qml/LinkCard.qml",
        "qml/EditMenu.qml",
        "qml/CalloutPicker.qml",
        "qml/SelfTest.qml",
    ]))
    // Window icon for runs that are not installed (the theme icon wins when present).
    .qrc_resources(
        ["varbdawn", "varbdawn-small"].map(String::from).into_iter().chain(CALLOUT_ICONS.map(|i| format!("callouts/{i}")))
            .chain(FILE_ICONS.map(|i| format!("files/{i}"))).map(|i| format!("assets/icons/{i}.svg")),
    )
    .qt_module("Gui")
    .qt_module("Quick")
    .files(["src/bridge/app.rs", "src/bridge/settings.rs", "src/bridge/ffi.rs"])
    .cpp_files(["cpp/mdeditor.h", "cpp/mdeditor.cpp", "cpp/tablelayer.h", "cpp/tablelayer.cpp", "cpp/helpers.h", "cpp/helpers.cpp"]);

    let builder = unsafe {
        builder.cc_builder(|cc| {
            cc.flag_if_supported("-std=c++20");
            cc.flag_if_supported("-O2");
            cc.flag_if_supported("-Wno-unused-parameter");
        })
    };
    builder.build();
}

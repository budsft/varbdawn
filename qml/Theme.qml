import QtQuick
import Varbdawn

// Colours of one window. Each is looked up in three places: what the user
// changed (Settings.colors, kept per theme and per light/dark), the chosen
// colour theme, and the Obsidian 1.x default theme (from its app.css).
QtObject {
    id: theme

    property bool dark: true
    /// Zoom of the window: scales the text, its spacing and the line width.
    property real zoom: 1
    /// Text size after zoom.
    readonly property int px: Math.max(6, Math.round(Settings.fontSize * zoom))

    /// Elements that can be coloured, in the order the settings list them.
    readonly property var elements: [
        { key: "h1", label: "Heading 1", sample: "# Heading" },
        { key: "h2", label: "Heading 2", sample: "## Heading" },
        { key: "h3", label: "Heading 3", sample: "### Heading" },
        { key: "h4", label: "Heading 4", sample: "#### Heading" },
        { key: "h5", label: "Heading 5", sample: "##### Heading" },
        { key: "h6", label: "Heading 6", sample: "###### Heading" },
        { key: "bold", label: "Bold", sample: "**bold**" },
        { key: "italic", label: "Italic", sample: "*italic*" },
        { key: "code", label: "Inline code", sample: "`code`" },
        { key: "codeKeyword", label: "Code: keywords", sample: "if return" },
        { key: "codeFunction", label: "Code: functions", sample: "main()" },
        { key: "codeType", label: "Code: types", sample: "String" },
        { key: "codeString", label: "Code: strings", sample: "\"text\"" },
        { key: "codeValue", label: "Code: constants", sample: "42 true" },
        { key: "codeProperty", label: "Code: keys, variables", sample: "key: $HOME" },
        { key: "codeTag", label: "Code: tags, removed lines", sample: "<div>" },
        { key: "codeOperator", label: "Code: operators", sample: "+ = &&" },
        { key: "codePunctuation", label: "Code: punctuation", sample: "( ) { } ;" },
        { key: "codeComment", label: "Code: comments", sample: "// note" },
        { key: "highlight", label: "Highlight", sample: "==highlight==" },
        { key: "quote", label: "Quote text", sample: "> quote" },
        { key: "bar", label: "Quote bar", sample: "> │" },
        { key: "list", label: "Bullets and numbers", sample: "-  1." },
        { key: "link", label: "Links", sample: "[[link]]" },
        { key: "tag", label: "Tags", sample: "#tag" },
        { key: "marker", label: "Markup symbols", sample: "# ** ` >" },
        { key: "accent", label: "Accent", sample: "☑" },
        { key: "text", label: "Text", sample: "text" },
        { key: "bg", label: "Background", sample: "" }
    ]

    readonly property var presetKeys: ["obsidian", "vivid", "varbdawn", "catppuccin", "rosepine", "nord", "gruvbox"]
    readonly property var presets: ({
        obsidian: {
            name: "Obsidian",
            dark: {
                bg: "#1c1c1c", text: "#dadada", muted: "#b3b3b3", faint: "#666666", accent: "#8a5cf5", link: "#a68af9",
                codeBg: "#232323", border: "#333333", highlight: "#e0de71",
                codeComment: "#7f7f7f", codeKeyword: "#fa99cd", codeString: "#44cf6e", codeValue: "#a882ff", codeFunction: "#e0de71",
                codeType: "#e9973f", codeProperty: "#53dfdd", codeTag: "#fb464c", codeOperator: "#fb464c", codePunctuation: "#b3b3b3"
            },
            light: {
                bg: "#ffffff", text: "#222222", muted: "#5c5c5c", faint: "#ababab", accent: "#8a5cf5", link: "#9873f7",
                codeBg: "#fafafa", border: "#e4e4e4", highlight: "#e0ac00",
                codeComment: "#8a8a8a", codeKeyword: "#d53984", codeString: "#078a3b", codeValue: "#7852ee", codeFunction: "#a67f00",
                codeType: "#c96400", codeProperty: "#008a88", codeTag: "#e93147", codeOperator: "#e93147", codePunctuation: "#5c5c5c"
            }
        },
        // Obsidian's own extended colours (--color-red … --color-purple).
        vivid: {
            name: "Obsidian Vivid",
            dark: {
                h1: "#fb464c", h2: "#e9973f", h3: "#e0de71", h4: "#44cf6e", h5: "#53dfdd", h6: "#a882ff",
                bold: "#e9973f", italic: "#fa99cd", code: "#53dfdd", quote: "#b3b3b3", bar: "#44cf6e", list: "#a882ff", tag: "#53dfdd"
            },
            light: {
                h1: "#e93147", h2: "#c96400", h3: "#a67f00", h4: "#078a3b", h5: "#008a88", h6: "#7852ee",
                bold: "#c96400", italic: "#d53984", code: "#008a88", quote: "#5c5c5c", bar: "#08b94e", list: "#7852ee", tag: "#008a88"
            }
        },
        varbdawn: {
            name: "Varbdawn",
            dark: {
                bg: "#17121f", text: "#ddd6ee", muted: "#a99fc2", faint: "#6a5f85", accent: "#9d7bff", link: "#b79cff",
                codeBg: "#211a2d", border: "#352b47", highlight: "#ffc978",
                h1: "#ffc978", h2: "#ff9e80", h3: "#f48fb1", h4: "#ce93f0", h5: "#a78bfa", h6: "#8ea2ff",
                bold: "#ffd9a0", italic: "#f0b3cc", code: "#8fd3ff", quote: "#b9aed4", bar: "#ff9e80", list: "#9d7bff", tag: "#f48fb1",
                codeComment: "#8a7da8", codeKeyword: "#f48fb1", codeString: "#a8dba8", codeValue: "#ce93f0", codeFunction: "#ffc978",
                codeType: "#8fd3ff", codeProperty: "#8ea2ff", codeTag: "#ff9e80", codeOperator: "#ff9e80", codePunctuation: "#a99fc2"
            },
            light: {
                bg: "#fdfbff", text: "#2b2438", muted: "#665c7a", faint: "#a59bb8", accent: "#7c4dff", link: "#6d3df0",
                codeBg: "#f4effc", border: "#e3daf2", highlight: "#f5b041",
                h1: "#b45309", h2: "#c2410c", h3: "#be185d", h4: "#a21caf", h5: "#7c3aed", h6: "#4f46e5",
                bold: "#92400e", italic: "#9d174d", code: "#0369a1", quote: "#5d5273", bar: "#c2410c", list: "#7c4dff", tag: "#be185d",
                codeComment: "#8f84a5", codeKeyword: "#be185d", codeString: "#2f7d32", codeValue: "#a21caf", codeFunction: "#b45309",
                codeType: "#0369a1", codeProperty: "#4f46e5", codeTag: "#c2410c", codeOperator: "#c2410c", codePunctuation: "#665c7a"
            }
        },
        catppuccin: {
            name: "Catppuccin",
            dark: {
                bg: "#1e1e2e", text: "#cdd6f4", muted: "#a6adc8", faint: "#6c7086", accent: "#cba6f7", link: "#89b4fa",
                codeBg: "#181825", border: "#313244", highlight: "#f9e2af",
                h1: "#f38ba8", h2: "#fab387", h3: "#f9e2af", h4: "#a6e3a1", h5: "#74c7ec", h6: "#b4befe",
                bold: "#fab387", italic: "#f5c2e7", code: "#a6e3a1", quote: "#a6adc8", bar: "#cba6f7", list: "#94e2d5", tag: "#89dceb",
                codeComment: "#7f849c", codeKeyword: "#cba6f7", codeString: "#a6e3a1", codeValue: "#fab387", codeFunction: "#89b4fa",
                codeType: "#f9e2af", codeProperty: "#b4befe", codeTag: "#f38ba8", codeOperator: "#89dceb", codePunctuation: "#9399b2"
            },
            light: {
                bg: "#eff1f5", text: "#4c4f69", muted: "#6c6f85", faint: "#9ca0b0", accent: "#8839ef", link: "#1e66f5",
                codeBg: "#e6e9ef", border: "#ccd0da", highlight: "#df8e1d",
                h1: "#d20f39", h2: "#d64f00", h3: "#b06d0f", h4: "#358a24", h5: "#1a83a3", h6: "#5c70e0",
                bold: "#d64f00", italic: "#b8459a", code: "#358a24", quote: "#6c6f85", bar: "#8839ef", list: "#179299", tag: "#04789f",
                codeComment: "#8c8fa1", codeKeyword: "#8839ef", codeString: "#358a24", codeValue: "#d64f00", codeFunction: "#1e66f5",
                codeType: "#b06d0f", codeProperty: "#5c70e0", codeTag: "#d20f39", codeOperator: "#04789f", codePunctuation: "#7c7f93"
            }
        },
        rosepine: {
            name: "Rosé Pine",
            dark: {
                bg: "#191724", text: "#e0def4", muted: "#908caa", faint: "#6e6a86", accent: "#c4a7e7", link: "#9ccfd8",
                codeBg: "#1f1d2e", border: "#26233a", highlight: "#f6c177",
                h1: "#eb6f92", h2: "#f6c177", h3: "#ebbcba", h4: "#9ccfd8", h5: "#c4a7e7", h6: "#908caa",
                bold: "#f6c177", italic: "#ebbcba", code: "#9ccfd8", quote: "#908caa", bar: "#c4a7e7", list: "#eb6f92", tag: "#c4a7e7",
                codeComment: "#6e6a86", codeKeyword: "#3e8fb0", codeString: "#f6c177", codeValue: "#f6c177", codeFunction: "#ebbcba",
                codeType: "#9ccfd8", codeProperty: "#c4a7e7", codeTag: "#eb6f92", codeOperator: "#908caa", codePunctuation: "#908caa"
            },
            light: {
                bg: "#faf4ed", text: "#575279", muted: "#797593", faint: "#9893a5", accent: "#907aa9", link: "#286983",
                codeBg: "#fffaf3", border: "#dfdad9", highlight: "#ea9d34",
                h1: "#b4637a", h2: "#b5701a", h3: "#b8605c", h4: "#286983", h5: "#7d6796", h6: "#797593",
                bold: "#b5701a", italic: "#b8605c", code: "#286983", quote: "#797593", bar: "#907aa9", list: "#b4637a", tag: "#7d6796",
                codeComment: "#9893a5", codeKeyword: "#286983", codeString: "#b5701a", codeValue: "#b5701a", codeFunction: "#b8605c",
                codeType: "#3f8490", codeProperty: "#7d6796", codeTag: "#b4637a", codeOperator: "#797593", codePunctuation: "#797593"
            }
        },
        nord: {
            name: "Nord",
            dark: {
                bg: "#2e3440", text: "#d8dee9", muted: "#aeb7c6", faint: "#6b7890", accent: "#88c0d0", link: "#88c0d0",
                codeBg: "#272c36", border: "#434c5e", highlight: "#ebcb8b",
                h1: "#88c0d0", h2: "#81a1c1", h3: "#8fbcbb", h4: "#a3be8c", h5: "#ebcb8b", h6: "#b48ead",
                bold: "#ebcb8b", italic: "#b48ead", code: "#a3be8c", quote: "#aeb7c6", bar: "#5e81ac", list: "#81a1c1", tag: "#8fbcbb",
                codeComment: "#7b88a1", codeKeyword: "#81a1c1", codeString: "#a3be8c", codeValue: "#b48ead", codeFunction: "#88c0d0",
                codeType: "#8fbcbb", codeProperty: "#8fbcbb", codeTag: "#d0737c", codeOperator: "#81a1c1", codePunctuation: "#aeb7c6"
            },
            light: {
                bg: "#eceff4", text: "#2e3440", muted: "#4c566a", faint: "#929cae", accent: "#5e81ac", link: "#4a6f9c",
                codeBg: "#e5e9f0", border: "#d8dee9", highlight: "#d9a93f",
                h1: "#3b6ea5", h2: "#4a6f9c", h3: "#2f7f7d", h4: "#577a3c", h5: "#96701b", h6: "#8a5c82",
                bold: "#a8502f", italic: "#8a5c82", code: "#577a3c", quote: "#4c566a", bar: "#5e81ac", list: "#4a6f9c", tag: "#2f7f7d",
                codeComment: "#7b88a1", codeKeyword: "#4a6f9c", codeString: "#577a3c", codeValue: "#8a5c82", codeFunction: "#2f7f8f",
                codeType: "#2f7f7d", codeProperty: "#2f7f7d", codeTag: "#a5424c", codeOperator: "#4a6f9c", codePunctuation: "#4c566a"
            }
        },
        gruvbox: {
            name: "Gruvbox",
            dark: {
                bg: "#282828", text: "#ebdbb2", muted: "#bdae93", faint: "#7c6f64", accent: "#d3869b", link: "#83a598",
                codeBg: "#1d2021", border: "#3c3836", highlight: "#fabd2f",
                h1: "#fb4934", h2: "#fe8019", h3: "#fabd2f", h4: "#b8bb26", h5: "#8ec07c", h6: "#83a598",
                bold: "#fe8019", italic: "#d3869b", code: "#b8bb26", quote: "#bdae93", bar: "#fabd2f", list: "#fe8019", tag: "#8ec07c",
                codeComment: "#928374", codeKeyword: "#fb4934", codeString: "#b8bb26", codeValue: "#d3869b", codeFunction: "#8ec07c",
                codeType: "#fabd2f", codeProperty: "#83a598", codeTag: "#fb4934", codeOperator: "#fe8019", codePunctuation: "#a89984"
            },
            light: {
                bg: "#fbf1c7", text: "#3c3836", muted: "#665c54", faint: "#a89984", accent: "#8f3f71", link: "#076678",
                codeBg: "#f2e5bc", border: "#d5c4a1", highlight: "#d79921",
                h1: "#9d0006", h2: "#af3a03", h3: "#9a6208", h4: "#6d680c", h5: "#427b58", h6: "#076678",
                bold: "#af3a03", italic: "#8f3f71", code: "#6d680c", quote: "#665c54", bar: "#b57614", list: "#af3a03", tag: "#427b58",
                codeComment: "#928374", codeKeyword: "#9d0006", codeString: "#6d680c", codeValue: "#8f3f71", codeFunction: "#427b58",
                codeType: "#9a6208", codeProperty: "#076678", codeTag: "#9d0006", codeOperator: "#af3a03", codePunctuation: "#665c54"
            }
        }
    })

    readonly property string paletteKey: presets[Settings.palette] ? Settings.palette : "obsidian"
    readonly property string variant: dark ? "dark" : "light"
    /// The user's changes to the current theme: element → "#rrggbb".
    readonly property var overrides: {
        const prefix = paletteKey + "/" + variant + "/", out = {};
        for (const c of Settings.colors) {
            const [key, value] = c.split("=");
            if (key.startsWith(prefix) && /^#[0-9a-f]{6}$/i.test(value || ""))
                out[key.slice(prefix.length)] = value;
        }
        return out;
    }

    /// Change the colour of an element; "" goes back to the theme's.
    function setColor(element, value) {
        const key = paletteKey + "/" + variant + "/" + element + "=";
        const rest = Array.from(Settings.colors).filter(c => !c.startsWith(key));
        Settings.colors = value === "" ? rest : rest.concat([key + value]);
    }
    function resetColors() {
        const prefix = paletteKey + "/" + variant + "/";
        Settings.colors = Array.from(Settings.colors).filter(c => !c.startsWith(prefix));
    }
    function pick(element, fallback) {
        return overrides[element] || presets[paletteKey][variant][element] || presets.obsidian[variant][element] || fallback;
    }
    function alpha(c, a) { return Qt.rgba(c.r, c.g, c.b, a) }

    readonly property color bg: pick("bg")
    readonly property color text: pick("text")
    readonly property color muted: pick("muted")
    readonly property color faint: pick("faint")
    readonly property color accent: pick("accent")
    readonly property color textAccent: pick("link")
    readonly property color codeBg: pick("codeBg")
    readonly property color border: pick("border")
    readonly property color highlightSolid: pick("highlight")
    readonly property color highlight: alpha(highlightSolid, 0.3)
    readonly property color selection: alpha(accent, dark ? 0.33 : 0.2)
    readonly property color tag: pick("tag", textAccent)
    readonly property color list: pick("list", faint)
    readonly property color bar: pick("bar", accent)
    readonly property color red: dark ? "#fb464c" : "#e93147"

    /// The colour an element is drawn in (for the settings).
    function elementColor(element) {
        switch (element) {
        case "highlight": return highlightSolid;
        case "tag": return tag;
        case "list": return list;
        case "bar": return bar;
        case "marker": return pick("marker", faint);
        default: return pick(element, text);
        }
    }

    // Window chrome: drag pill, buttons, side panes and the markup list. They
    // float over the text, so they are opaque.
    readonly property color panelBg: Qt.tint(bg, dark ? "#12ffffff" : "#08000000")
    readonly property color panelBorder: dark ? "#2effffff" : "#22000000"
    readonly property color chromeHover: dark ? "#26ffffff" : "#18000000"
    readonly property color chromePressed: dark ? "#40ffffff" : "#2a000000"
    readonly property color frameBorder: dark ? Qt.rgba(1, 1, 1, 0.08) : Qt.rgba(0, 0, 0, 0.12)

    readonly property var editorTheme: ({
        dark: dark,
        text: text,
        muted: muted,
        faint: faint,
        accent: accent,
        link: textAccent,
        codeBg: codeBg,
        highlight: highlight,
        tagBg: alpha(tag, 0.15),
        tagText: tag,
        h1: elementColor("h1"),
        h2: elementColor("h2"),
        h3: elementColor("h3"),
        h4: elementColor("h4"),
        h5: elementColor("h5"),
        h6: elementColor("h6"),
        bold: elementColor("bold"),
        italic: elementColor("italic"),
        code: elementColor("code"),
        codeComment: elementColor("codeComment"),
        codeKeyword: elementColor("codeKeyword"),
        codeString: elementColor("codeString"),
        codeValue: elementColor("codeValue"),
        codeFunction: elementColor("codeFunction"),
        codeType: elementColor("codeType"),
        codeProperty: elementColor("codeProperty"),
        codeTag: elementColor("codeTag"),
        codeOperator: elementColor("codeOperator"),
        codePunctuation: elementColor("codePunctuation"),
        quote: elementColor("quote"),
        list: list,
        marker: elementColor("marker"),
        scale: zoom,
        fontSize: px,
        fontFamily: Settings.fontFamily,
        monoFamily: ""
    })
}

import QtQuick

// The light of the quit button (shaders/glow.frag), without any behaviour:
// QuitButton animates it, the settings show it as a swatch.
ShaderEffect {
    id: glow

    /// One of the keys of `tones`, "accent" for the colour below, or
    /// "#rrggbb". Anything else is amber.
    property string tone: "amber"
    /// The colour theme's accent.
    property color accent

    // From the outermost trace of light to the brightest part, then the hot
    // edge around the × and the × itself.
    readonly property var tones: ({
        red: { rim: "#6d28a0", ember: "#c4122f", body: "#f5363d", core: "#ff8f78", wire: "#7d0416", strokes: "#fff1ec" },
        amber: { rim: "#8c339e", ember: "#ed5c14", body: "#ff9e21", core: "#ffc75c", wire: "#a83305", strokes: "#fff7e6" },
        plum: { rim: "#4c1d95", ember: "#74206f", body: "#a8389e", core: "#d873cb", wire: "#450a47", strokes: "#fdf0fd" },
        blue: { rim: "#5b2bb5", ember: "#1d55cf", body: "#2f93f5", core: "#86d0ff", wire: "#0a2f7d", strokes: "#eef7ff" },
        green: { rim: "#0b6a86", ember: "#0f8a55", body: "#2fbf6b", core: "#a5e887", wire: "#06472a", strokes: "#f1fff0" }
    })
    readonly property var colors: tones[tone]
        ?? (tone === "accent" ? toneOf(accent) : /^#[0-9a-f]{6}$/i.test(tone) ? toneOf(Qt.color(tone)) : tones.amber)

    /// A tone around one colour: darker and a little further round the colour
    /// wheel on the outside, lighter in the middle.
    function toneOf(c) {
        const h = Math.max(0, c.hslHue), s = c.hslSaturation, l = c.hslLightness;
        const shade = (turn, light) => Qt.hsla((h + turn + 1) % 1, s, Math.max(0, Math.min(1, light)), 1);
        return { rim: shade(0.07, l * 0.6), ember: shade(0.03, l * 0.8), body: c, core: shade(-0.03, l + (1 - l) * 0.45), wire: shade(0, l * 0.4), strokes: shade(0, 0.97) };
    }

    // Uniforms.
    property real heat: 0
    property real flare: 0
    property real drift: 0
    /// 1 draws the ×, 0 only the light.
    property real crossed: 0
    /// Radius of the corner the light must stay inside.
    property real corner: 0
    /// Size of the lit area in the shader's own units; larger than the item
    /// draws it scaled down.
    property size area: Qt.size(width, height)
    /// Where the light comes from, in the same units.
    property point source: Qt.point(area.width - 24, 24)
    readonly property color rim: colors.rim
    readonly property color ember: colors.ember
    readonly property color body: colors.body
    readonly property color core: colors.core
    readonly property color wire: colors.wire
    readonly property color strokes: colors.strokes

    fragmentShader: "qrc:/varbdawn/shaders/glow.frag.qsb"

    // Without a GPU (Qt's software renderer) there are no shaders: a plain disc.
    Rectangle {
        visible: GraphicsInfo.api === GraphicsInfo.Software
        x: glow.source.x * scale - width / 2
        y: glow.source.y * scale - height / 2
        width: 28
        height: 28
        radius: width / 2
        scale: glow.width / glow.area.width
        color: glow.body
        opacity: 0.4 + 0.6 * glow.heat
        Repeater {
            model: glow.crossed ? [45, -45] : []
            Rectangle {
                required property int modelData
                anchors.centerIn: parent
                width: 12
                height: 2
                radius: 1
                rotation: modelData
                color: glow.strokes
            }
        }
    }
}

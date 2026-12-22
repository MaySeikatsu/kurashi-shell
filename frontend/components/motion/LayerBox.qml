import QtQuick

// An item that is drawn as one picture while it `layered`: a card that fades, or moves in a masked shape form (`mask`, a
// FormMask). The picture lies as the window does (WindowLayer says why), so the paper's grain stays where it is when the
// layer comes and goes; the item stands at its window's corner. `mask` is given once: changing a layer's effect as it
// comes on crashed the scene graph.
Item {
    id: box
    property bool layered: false
    property Component mask: null
    readonly property bool turned: GraphicsInfo.api === GraphicsInfo.OpenGL || GraphicsInfo.api === GraphicsInfo.OpenGLRhi
    layer.enabled: layered
    layer.textureMirroring: turned ? ShaderEffectSource.NoMirroring : ShaderEffectSource.MirrorVertically
    layer.effect: mask ? mask : upright
    Component {
        id: upright
        ShaderEffect {
            property var source: null
            transform: Scale { yScale: box.turned ? -1 : 1; origin.y: height / 2 }
        }
    }
}

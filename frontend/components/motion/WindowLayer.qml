import QtQuick

// A layer the size and place of its window (SheetRest, SheetForm; W119). Reliefs and washes in it are placed by the
// window's pixel (gl_FragCoord: components/Relief.qml). OpenGL counts its rows from the bottom, and a layer is drawn
// upside down there so that it samples upright: the sheet lay mirrored in it, and the paper's dots and grain jumped as the
// form landed. So on OpenGL the layer is drawn as the window is, and who samples it turns it (`turned`: v → 1 − v).
ShaderEffectSource {
    readonly property bool turned: GraphicsInfo.api === GraphicsInfo.OpenGL || GraphicsInfo.api === GraphicsInfo.OpenGLRhi
    textureMirroring: turned ? ShaderEffectSource.NoMirroring : ShaderEffectSource.MirrorVertically
    live: true
    hideSource: true
    visible: false
}

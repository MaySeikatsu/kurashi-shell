#version 440
// A rounded box's soft shadow in one pass (components/RectShadow.qml, B156): the distance to a box drawn in by the blur,
// faded over the blur's width. No blur passes, no layer; the item is redrawn only when its size or the theme changes.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec4 uColor;   // premultiplied, as Qt hands a colour over
    vec4 uBox;     // xy the item (px), zw the drawn-in box's half size (px)
    vec2 uEdge;    // x the box's corner radius (px), y the fade's width (px)
};

void main() {
    vec2 p = abs((qt_TexCoord0 - 0.5) * uBox.xy) - uBox.zw + uEdge.x;
    float d = length(max(p, 0.0)) - uEdge.x;
    float a = 1.0 - smoothstep(0.0, uEdge.y, d);
    fragColor = uColor * (a * a * qt_Opacity);
}

#version 440
// The rest of a joined card while a sheet form warps its body (K83, W59.9a; Stage, BarMorph, the sidebar): the surface's
// whole drawing at rest (`source`, a layer of it) less the body's box `hole` — that part is the sheet form's capture,
// warped — so the bar's side of the hinge (the head, the rule, the neck) stays exactly the rest frame all through, and what
// the body casts or grows beside it (the join's fillets, which the surface sizes by the landing, the hard shadow) comes in
// with `k`. Analytic, item px:
//   hole   x0, y0, x1, y1: drawn by the sheet (nothing here);
//   hinge  x: the hinge's line (y), y: +1 when the bar lies above it (a top bar), −1 below (a bottom bar), z: k,
//   halo   x: how far a fillet reaches along the body's edge, y: the weight past it (k for the shadow and the line: they
//          come as the form lands, or the line stood at the body's edge before the paper had come there),
//          w: 1 when the layer lies upside down (WindowLayer.turned).
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 size;
    vec4 hole;
    vec4 hinge;
    vec4 halo;
};
layout(binding = 1) uniform sampler2D source;

void main() {
    vec2 p = qt_TexCoord0 * size;
    if (p.x >= hole.x && p.x < hole.z && p.y >= hole.y && p.y < hole.w) {
        fragColor = vec4(0.0);
        return;
    }
    // (beside the body, farther than a fillet from its corners, lies only its own line's outer half and its shadow)
    float along = p.x < hole.x || p.x >= hole.z ? min(p.y - hole.y, hole.w - p.y) : min(p.x - hole.x, hole.z - p.x);
    float a = (p.y - hinge.x) * hinge.y < 0.0 ? 1.0 : along > halo.x ? halo.y : hinge.z;
    vec2 uv = hinge.w > 0.5 ? vec2(qt_TexCoord0.x, 1.0 - qt_TexCoord0.y) : qt_TexCoord0;
    fragColor = texture(source, uv) * (a * qt_Opacity);
}

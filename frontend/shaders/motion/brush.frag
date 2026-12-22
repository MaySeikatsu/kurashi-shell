#version 440
// brush (I467, K114; reworked in W119 for B80; docs/ux/motion-engine.md §5 — a loaded brush painting the surface in):
// strokes laid one under another, forth, then back, slightly diagonal and bowed, each begun before the last has ended so the
// hand never stops. A stroke is made of its bristles: every one has its own load, so the edges fray in long streaks, the
// tail of the stroke runs dry in stripes, and the pigment is lighter and darker along it, with a wet rim where it pools.
// Fresh paint is the ink; it dries into the card bristle by bristle. The gaps the dry bristles left close as the form ends,
// so at p = 1 it is the card itself. Closing wipes it away the same way back.
// The uniform block is SheetForm's (identical in brush.vert).

layout(location = 0) in vec2 vUv;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec4 uSize;   // x, y the card (logical px)
    vec4 uAxes;
    vec4 uHinge;
    vec4 uLight;
    vec4 uBack;
    vec4 uCover;
    vec4 uMisc;   // x the fill's alpha (drawn solid), y p, z device px per px
    vec4 u0;      // x the number of strokes, y their slope (the rise over the card's width, in strokes), z bristle length (logical px)
    vec4 u1;      // rgb the ink
    vec4 u2;      // unused
    vec4 u3;      // x 1: the frame's y counts from the far side, y 1: the frame's y is the item's x
} ubuf;
layout(binding = 1) uniform sampler2D src;

float hash11(float k) { return fract(sin(k * 12.9898 + 78.233) * 43758.5453); }
float hash21(vec2 q) {
    q = fract(q * vec2(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}
// Value noise in [0, 1).
float vnoise(vec2 x) {
    vec2 i = floor(x);
    vec2 f = fract(x);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash21(i), hash21(i + vec2(1.0, 0.0)), u.x),
               mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), u.x), u.y);
}
// The capture, solid (a translucent fill at its opaque fallback), premultiplied.
vec4 solidAt(vec2 uv) {
    vec4 c = texture(src, uv);
    float a2 = clamp(c.a / ubuf.uMisc.x, 0.0, 1.0);
    if (c.a > 0.0) c.rgb *= a2 / c.a;
    c.a = a2;
    return c;
}

void main() {
    vec2 size = ubuf.uSize.xy;
    vec2 pos = vUv * size;
    // The form's frame (SheetForm's canonical one): x along the hinge, y away from the edge the surface comes from.
    if (ubuf.u3.y > 0.5) { pos = pos.yx; size = size.yx; }
    if (ubuf.u3.x > 0.5) pos.y = size.y - pos.y;
    float p = ubuf.uMisc.y;
    vec4 paper = solidAt(vUv);
    if (p >= 0.999) { fragColor = paper * ubuf.qt_Opacity; return; }
    float n = clamp(ubuf.u0.x, 2.0, 12.0);
    float band = size.y / n;
    // The strokes' frame: v runs down the card, tilted so a stroke rises `slope` strokes over the card's width.
    float tilt = ubuf.u0.y * band / size.x;
    float reach = clamp(size.x * 0.34, 3.0 * ubuf.u0.z, 420.0);    // how far the dry tail trails the head
    float settle = smoothstep(0.80, 0.97, p);                       // the gaps close
    float dur = min(1.0, 1.9 / n);                                  // a stroke's part of p; the next begins meanwhile
    float gap = (0.90 - dur) / max(1.0, n - 1.0);
    float cover = 0.0;
    float wet = 0.0;
    vec3 col = vec3(0.0);
    for (int i = 0; i < 12; i++) {
        float k = float(i);
        if (k >= n) break;
        float t0 = k * gap;
        float q = clamp((p - t0) / dur, 0.0, 1.0);
        if (q <= 0.0) break;
        float back = mod(k, 2.0);                       // odd strokes come back
        float u = back > 0.5 ? size.x - pos.x : pos.x;  // along the stroke, from where it starts
        float v = pos.y + (pos.x - size.x * 0.5) * tilt + band * 0.16 * sin(3.1416 * u / size.x + k);
        float row = (v - (k + 0.5) * band) / (band * 0.5);              // -1 … 1 over the stroke's own band
        if (abs(row) > 2.1) continue;
        // the bristles: hairs in tufts (across the stroke), the load each has left (long streaks along it)
        float hair = vnoise(vec2((v + k * 37.0) / 1.5, k * 11.0));
        float tuft = vnoise(vec2((v + k * 91.0) / 8.0, k * 5.0 + 3.0));
        float load = vnoise(vec2(u / 170.0 + k * 3.0, (v + k * 53.0) / 2.6));
        float rag = 1.0 - settle;
        float edge = 1.34 + rag * (0.34 * (load - 0.5) + 0.26 * (vnoise(vec2(u / 64.0, k * 9.0)) - 0.5)
            - 0.30 * hair * smoothstep(0.35, 1.0, u / size.x));
        float px = 2.0 / band;                                          // a pixel, in `row`
        float inside = clamp((edge - abs(row)) / (1.5 * px) + 0.5, 0.0, 1.0);
        // the head: eased along the stroke; a hair with little load stops short of it
        float e = q * q * (3.0 - 2.0 * q);
        float dry = pow(clamp(0.45 * hair + 0.70 * tuft, 0.0, 1.0), 2.2) * reach;
        float span = size.x + reach * 1.15 + 12.0;
        float head = e * span;
        float start = rag * 10.0 * tuft;                                // the ragged edge it was set down with
        float along = clamp((head - u - dry) / 3.0, 0.0, 1.0) * clamp((u - start) / 2.0 + 0.5 + settle * 8.0, 0.0, 1.0);
        // thin paint: where the load is low the ground shows through, in streaks
        float thin = 1.0 - rag * 0.6 * smoothstep(0.80, 1.02, load * 0.6 + hair * 0.5);
        float c = inside * along * thin;
        if (c <= 0.004) continue;
        // when the head passed here (the ease inverted), so how long this has been drying
        float eu = clamp((u + dry) / span, 0.0, 1.0);
        float since = p - (t0 + (0.5 - sin(asin(1.0 - 2.0 * eu) / 3.0)) * dur);
        float w = 1.0 - smoothstep(0.0, 1.0, (since - 0.10 - 0.12 * load - 0.03 * hair) / 0.07);
        // the pigment: streaks of more and less of it, darker where it pools along the edge
        float tone = clamp(0.5 + 1.1 * (load - 0.5) + 0.7 * (hair - 0.5), 0.0, 1.0);
        vec3 ink = mix(ubuf.u1.rgb * 0.78, mix(ubuf.u1.rgb, vec3(1.0), 0.22), tone);
        ink = mix(ink, ubuf.u1.rgb * 0.62, 0.55 * (1.0 - smoothstep(0.0, 0.16, edge - abs(row))));
        // over what is there already
        col = mix(col, ink, c);
        wet = mix(wet, w, c);
        cover = c + cover * (1.0 - c);
    }
    cover = max(cover, smoothstep(0.90, 0.995, p));
    vec4 paint = vec4(col * paper.a, paper.a);
    fragColor = mix(paper, paint, wet) * cover * ubuf.qt_Opacity;
}

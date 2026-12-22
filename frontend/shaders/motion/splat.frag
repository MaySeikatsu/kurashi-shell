#version 440
// splat (I467, K114; reworked in W119 for B80; docs/ux/motion-engine.md §5 — ink thrown at the surface): drops of ink hit
// one after another, the first where the card came from. A hit is a pool that bursts out with fingers — necks that thin
// and end in a bead — and beads thrown clear of it; it overshoots a little and draws back, as thick ink does. Pools flow
// into one another (a smooth union) and a last flood carries the ink past every corner, so at p = 1 the card is whole. The
// ink has a body: a lit rim toward the look's light, a dark one away from it. Where it landed `lead` of p ago the card
// comes through it. F is the texel's depth inside the ink in logical px (positive: inside). Closing runs it back.
// The uniform block is SheetForm's (identical in splat.vert).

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
    vec4 u0;      // xy where the first drop lands (logical px, in the form's frame), z the number of drops (≤ 12)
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

// B115: ink that reaches a free edge of the surface ends as ink does, in a wavy rim a little short of it, not in the
// straight cut of the surface's box; the rim runs out to the edge as the flood starts (all of it by q = 0.84, before the
// form counts as covering). The hinge (y = 0) is joined: no rim there.
float rimAt(vec2 pos, vec2 size, float q) {
    float k = 1.0 - smoothstep(0.62, 0.84, q);
    vec3 t = vec3(pos.x, pos.y + 40.0, pos.y + 90.0);
    vec3 w = k * (12.0 + 7.0 * sin(t / 23.0 + 1.3) + 4.0 * sin(t / 9.0));
    float d = min(size.y - pos.y - w.x, min(pos.x - w.y, size.x - pos.x - w.z));
    return d + 1.0 + 20.0 * (1.0 - k);
}

// The smooth union of two depths over k px.
float join(float a, float b, float k) {
    float h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(a, b, h) + k * h * (1.0 - h);
}
// The ink's depth at `pos` (logical px) when the form stands at `q`.
float inkAt(vec2 pos, vec2 size, float q) {
    float n = clamp(ubuf.u0.z, 3.0, 12.0);
    float diag = length(size);
    float flood = smoothstep(0.66, 1.0, q);
    float f = -1e6;
    for (int i = 0; i < 12; i++) {
        float k = float(i);
        if (k >= n) break;
        float age = clamp((q - 0.62 * k / n) / 0.24, 0.0, 1.0);
        if (age <= 0.0) break;                            // one after another
        // Where it lands: the first on the origin, the rest scattered (stratified, so no corner waits for the flood).
        vec2 cell = vec2(mod(k, 3.0), floor(k / 3.0));
        vec2 c = i == 0 ? ubuf.u0.xy
            : (cell + 0.15 + 0.7 * vec2(hash11(k * 3.1 + 1.0), hash11(k * 5.7 + 2.0))) / vec2(3.0, ceil(n / 3.0)) * size;
        float a1 = age - 1.0;
        float burst = 1.0 + 2.4 * a1 * a1 * a1 + 1.4 * a1 * a1;            // out fast, a little too far, back
        float big = (0.13 + 0.10 * hash11(k * 7.3)) * diag;
        float r = big * burst + diag * 1.1 * flood;
        vec2 d = pos - c;
        float len = length(d);
        if (len > r + big * 2.2) continue;
        float ang = atan(d.y, d.x);
        // the pool: a slow wobble round it
        float fi = r * (1.0 + (1.0 - flood) * (0.07 * sin(ang * 3.0 + k * 2.4) + 0.05 * sin(ang * 7.0 + k))) - len;
        if (flood < 0.98) {
            for (int j = 0; j < 7; j++) {
                float h = hash11(k * 13.0 + float(j) * 3.7);
                float a = 6.2832 * (float(j) + 0.75 * h) / 7.0 + k;
                vec2 dir = vec2(cos(a), sin(a));
                float reach = big * (0.35 + 0.95 * hash11(k * 1.9 + float(j) * 7.1)) * burst;
                float wide = big * (0.09 + 0.09 * h) * smoothstep(0.0, 0.35, age);
                // the finger: a neck that thins, a bead at its end
                float t = clamp(dot(d, dir) - r * 0.8, 0.0, reach + r * 0.2);
                float s = t / max(1.0, reach + r * 0.2);
                float neck = mix(wide * 1.3, wide * 0.42, s) - length(d - dir * (r * 0.8 + t));
                float bead = wide - length(d - dir * (r + reach));
                fi = join(fi, join(neck, bead, wide * 0.7), big * 0.12);
                // one bead in two thrown clear of it
                if (h > 0.5) fi = max(fi, wide * 0.62 * step(0.15, age) - length(d - dir * (r + reach * 1.0 + wide * (2.0 + 2.5 * h) * burst)));
            }
        }
        f = join(f, fi, 10.0);
    }
    float e = rimAt(pos, size, q);
    float g = clamp(0.5 + 0.5 * (e - f) / 8.0, 0.0, 1.0);
    return mix(e, f, g) - 8.0 * g * (1.0 - g);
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
    const float lead = 0.16;
    float depth = inkAt(pos, size, p);
    // The ink's rim: which way its depth falls off, in the item's own axes, against the light.
    vec2 g = vec2(dFdx(depth) / max(1e-5, abs(dFdx(vUv.x))) * sign(dFdx(vUv.x)) / ubuf.uSize.x,
                  dFdy(depth) / max(1e-5, abs(dFdy(vUv.y))) * sign(dFdy(vUv.y)) / ubuf.uSize.y);
    if (depth <= -0.5) { fragColor = vec4(0.0); return; }
    float cover = clamp(depth + 0.5, 0.0, 1.0);
    float inner = p <= lead ? -1e6 : inkAt(pos, size, p - lead);
    float card = clamp(inner / 5.0, 0.0, 1.0);                       // the card inside it, soft
    vec2 l = ubuf.uLight.xy;
    l = length(l) > 0.05 ? normalize(l) : vec2(-0.6, -0.8);
    float slope = 1.0 - smoothstep(0.0, 9.0, depth);
    float lit = dot(-g / max(0.3, length(g)), l) * slope;
    vec3 ink = ubuf.u1.rgb * (0.93 + 0.12 * vnoise(pos / 90.0));
    ink = mix(ink, ubuf.u1.rgb * 0.55, 0.65 * clamp(-lit, 0.0, 1.0));
    ink = mix(ink, vec3(1.0), 0.60 * pow(clamp(lit, 0.0, 1.0), 2.0) * smoothstep(0.8, 3.0, depth));
    vec4 wet = vec4(ink * paper.a, paper.a);                         // ink only where the card has something
    fragColor = mix(wet, paper, card) * cover * ubuf.qt_Opacity;
}

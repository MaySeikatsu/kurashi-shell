#version 440
// snake (I467, K114; reworked in W119 for B80; docs/ux/motion-engine.md §5 — the snake game): the card is a grid of large
// cells and the snake draws it, along the first row, down one, back along the next, and so on. The snake is one round body
// that glides along the path, bends through the corners and thins to its tail, with a head that looks where it goes; the
// card stands in the cells it has passed. (Until W119 it was small square cells a step at a time: three or four of them a
// frame, which read as a flickering row, not as a snake.) At p = 1 its tail has left the last cell: the card itself.
// Closing, it eats the card the same way back.
// The uniform block is SheetForm's (identical in snake.vert).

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
    vec4 u0;      // x the cell (logical px), y the snake's length in cells, z 1: it starts at the far corner
    vec4 u1;      // rgb the ink
    vec4 u2;      // rgb the head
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

// The path's middle at `s` (in cells: cell i spans i - 0.5 … i + 0.5), in cells of the grid; `nx` cells to a row.
vec2 pathAt(float s, float nx) {
    float i = max(0.0, floor(s + 0.5)), f = s + 0.5 - i;
    float row = floor(i / nx), c = i - row * nx;
    vec2 l = vec2(f, 0.5);
    float a = clamp(f, 0.0, 1.0) * 1.5708;
    if (c > nx - 1.5) l = vec2(0.5 * sin(a), 1.0 - 0.5 * cos(a));                    // the row's last: turns down
    else if (c < 0.5 && row > 0.5) l = vec2(1.0 - 0.5 * cos(a), 0.5 * sin(a));       // the next one's first: turns on
    float x = c + l.x;
    return vec2(mod(row, 2.0) < 0.5 ? x : nx - x, row + l.y);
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
    if (ubuf.u0.z > 0.5) pos.x = size.x - pos.x;
    float cell = max(12.0, ubuf.u0.x);
    vec2 n = max(vec2(2.0, 1.0), floor(size / cell + 0.5));
    vec2 cs = size / n;                                 // the cells fill the card exactly
    float unit = min(cs.x, cs.y);
    vec2 g = pos / cs;
    vec2 id = clamp(floor(g), vec2(0.0), n - 1.0);
    vec2 l = g - id;
    bool forth = mod(id.y, 2.0) < 0.5;
    if (!forth) { l.x = 1.0 - l.x; id.x = n.x - 1.0 - id.x; }
    // where this texel lies on the path (s) and how far from its middle (in cells)
    float f = l.x, off = abs(l.y - 0.5);
    if (id.x > n.x - 1.5) { vec2 d = vec2(l.x, 1.0 - l.y); f = atan(d.x, d.y) / 1.5708; off = abs(length(d) - 0.5); }
    else if (id.x < 0.5 && id.y > 0.5) { vec2 d = vec2(1.0 - l.x, l.y); f = atan(d.y, d.x) / 1.5708; off = abs(length(d) - 0.5); }
    float s = id.y * n.x + id.x - 0.5 + f;
    float len = max(1.0, ubuf.u0.y);
    float head = p * (n.x * n.y + len + 0.6) - 0.6;     // the tail leaves the last cell at p = 1
    float behind = head - s;
    float px = 1.0 / unit;
    // the card, from under the head on
    float card = clamp(behind / px * 0.5 + 0.5, 0.0, 1.0);
    // the body: round, thinning to the tail
    float along = clamp(behind / len, 0.0, 1.0);
    float wide = 0.34 * sqrt(max(0.0, 1.0 - along * along * along));
    float body = behind > 0.0 && behind < len ? clamp((wide - off) / px + 0.5, 0.0, 1.0) : 0.0;
    float belly = 0.5 + 0.5 * cos(6.2832 * s * 2.0);
    vec3 skin = mix(ubuf.u1.rgb * 0.82, mix(ubuf.u1.rgb, vec3(1.0), 0.14), smoothstep(0.35, 0.65, belly));
    skin = mix(skin, ubuf.u1.rgb * 0.62, smoothstep(wide * 0.55, wide, off));
    // the head: a disc over the body, two eyes toward where it goes
    vec2 at = pathAt(head, n.x), to = pathAt(head + 0.12, n.x) - at;
    vec2 dir = length(to) > 1e-4 ? normalize(to) : vec2(0.0, 1.0);
    vec2 d = (g - at) * cs / unit;
    float disc = clamp((0.42 - length(d)) / px + 0.5, 0.0, 1.0);
    vec2 e = vec2(dot(d, dir), abs(dot(d, vec2(-dir.y, dir.x))));
    float eye = clamp((0.095 - length(e - vec2(0.12, 0.17))) / px + 0.5, 0.0, 1.0);
    vec3 face = mix(ubuf.u2.rgb, ubuf.uBack.rgb, eye);
    vec4 c = paper * card;
    c = mix(c, vec4(skin * paper.a, paper.a), body);
    c = mix(c, vec4(face * paper.a, paper.a), disc);
    fragColor = c * ubuf.qt_Opacity;
}

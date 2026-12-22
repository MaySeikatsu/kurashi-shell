#version 440
// Still water under a scene (Mizukagami): the scene above the horizon, mirrored, refracted by a height field and lost
// with depth. The field is a fixed swell plus up to eight rings; the only thing that moves is uClock, and only while a
// ring lives. Premultiplied.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec4 uSize;    // x, y the water (px); z the scene's height above it (px); w the bottom corners' radius (px)
    vec4 uDeep;    // the water's own colour (straight alpha)
    vec4 uLight;   // the crests' colour; a = how strong
    float uClock;  // seconds
    float uSwell;  // the fixed swell, 0..1
    float uSquash; // how many px of the scene one px of water mirrors
    vec4 uR0; vec4 uR1; vec4 uR2; vec4 uR3; vec4 uR4; vec4 uR5; vec4 uR6; vec4 uR7;  // x, y (px), born (s), strength
} u;
layout(binding = 1) uniform sampler2D scene;

const float FLAT = 0.36;   // the plane is seen at a low angle: a ring is an ellipse
const float SPEED = 150.0;

// The slope a ring gives at p (px): along the ring's radius, a short packet of waves that runs out and dies.
vec2 ring(vec4 r, vec2 p) {
    if (r.w <= 0.0) return vec2(0.0);
    float age = u.uClock - r.z;
    if (age <= 0.0 || age > 4.0) return vec2(0.0);
    vec2 d = vec2(p.x - r.x, (p.y - r.y) / FLAT);
    float dist = length(d) + 0.001;
    float front = age * SPEED;
    float w = 22.0 + age * 26.0;
    float env = exp(-pow((dist - front) / w, 2.0)) * exp(-age * 1.25) * smoothstep(4.0, 3.0, age);
    return d / dist * cos((dist - front) * 0.17) * env * r.w;
}

void main() {
    vec2 p = qt_TexCoord0 * u.uSize.xy;
    float depth = p.y / max(u.uSize.y, 1.0);
    vec2 s = ring(u.uR0, p) + ring(u.uR1, p) + ring(u.uR2, p) + ring(u.uR3, p)
           + ring(u.uR4, p) + ring(u.uR5, p) + ring(u.uR6, p) + ring(u.uR7, p);
    // The swell: a few long waves that stand still, closer together towards the horizon.
    float yy = 90.0 * log(1.0 + p.y / 14.0);
    vec2 sw = vec2(sin(yy * 0.21 + sin(p.x * 0.011) * 1.7), cos(yy * 0.33 + p.x * 0.017)) * u.uSwell;
    vec2 off = s * vec2(15.0, 20.0) + sw * vec2(1.6, 1.1) * (0.3 + 1.7 * depth);

    // The mirror: at depth y the scene y above the horizon, softened a little with depth.
    float spread = 0.4 + 3.2 * depth;
    vec4 m = vec4(0.0);
    for (int i = 0; i < 5; i++) {
        float k = float(i) - 2.0;
        vec2 q = vec2(p.x + off.x + k * spread * 0.5, u.uSize.z - 1.0 - p.y * u.uSquash - off.y + k * spread);
        vec2 t = q / vec2(u.uSize.x, u.uSize.z);
        float in01 = step(0.0, t.y) * step(t.y, 1.0) * step(0.0, t.x) * step(t.x, 1.0);
        m += texture(scene, clamp(t, 0.0, 1.0)) * in01 * (i == 2 ? 0.32 : 0.17);
    }
    float keep = mix(0.74, 0.16, smoothstep(0.0, 1.0, depth));
    float da = u.uDeep.a * mix(0.55, 1.0, depth);
    vec4 deep = vec4(u.uDeep.rgb * da, da);
    vec4 c = m * keep + deep * (1.0 - m.a * keep);

    // Light on the crests that lean to the horizon, and the waterline itself.
    float lean = max(0.0, -(s.y * 1.0 + sw.y * 0.05 * (1.0 - depth)));
    float glint = clamp(pow(lean, 1.5) * 0.9 + max(0.0, s.x) * 0.12, 0.0, 0.8) * u.uLight.a;
    float line = smoothstep(1.6, 0.2, p.y + s.y * 3.0) * 0.75 * u.uLight.a;
    float g = max(glint, line);
    c = c * (1.0 - g) + vec4(u.uLight.rgb, 1.0) * g;

    // The bottom corners.
    float r = u.uSize.w;
    vec2 e = vec2(min(p.x, u.uSize.x - p.x), u.uSize.y - p.y);
    vec2 cr = max(vec2(r) - e, 0.0);
    float cover = 1.0 - smoothstep(r - 0.75, r + 0.75, length(cr));
    fragColor = c * (r > 0.0 ? cover : 1.0) * u.qt_Opacity;
}

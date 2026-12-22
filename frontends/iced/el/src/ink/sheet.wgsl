// The sheet as it is seen. The grid is coarse; what it carries is smooth (which ring a place belongs to), and the lines are
// drawn from that at the output's own pixels, so they are sharp at any size.
struct Wash {
    paper: vec4f,
    ink: vec4f,
    accent: vec4f,
    alarm: vec4f,
    card: vec4f,   // where the part that is drawn begins in the sheet, and the sheet's size
    region: vec4f, // the size of the part, corner radius, hairline
    levels: vec4f, // how strong ink may be under words, elsewhere; wetness; opacity
    front: vec4f,  // the drop's place, how far it came, how uneven
    more: vec4f,   // seed
}
@group(0) @binding(0) var<uniform> wash: Wash;
@group(0) @binding(1) var smooth_: sampler;
@group(0) @binding(2) var ink: texture_2d<f32>;
@group(0) @binding(3) var calm: texture_2d<f32>;

struct Out {
    @builtin(position) at: vec4f,
    @location(0) p: vec2f,
}

@vertex
fn corner(@builtin(vertex_index) i: u32) -> Out {
    let c = vec2f(f32(i & 1u), f32(i >> 1u));
    return Out(vec4f(c.x * 2.0 - 1.0, 1.0 - c.y * 2.0, 0.0, 1.0), wash.card.xy + c * wash.region.xy);
}

// A cubic B-spline over the cells: the lines have no corners where two cells meet.
fn soft(uv: vec2f) -> vec4f {
    let grid = vec2i(textureDimensions(ink));
    let at = uv * vec2f(grid) - 0.5;
    let i = vec2i(floor(at));
    let f = at - floor(at);
    let wx = weights(f.x);
    let wy = weights(f.y);
    var sum = vec4f(0.0);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            sum += textureLoad(ink, clamp(i + vec2i(x, y) - 1, vec2i(0), grid - 1), 0) * wx[x] * wy[y];
        }
    }
    return sum;
}
fn weights(f: f32) -> vec4f {
    let g = 1.0 - f;
    return vec4f(g * g * g, 4.0 + f * f * (3.0 * f - 6.0), 4.0 + g * g * (3.0 * g - 6.0), f * f * f) / 6.0;
}

fn rounded(p: vec2f, mid: vec2f, r: f32) -> f32 {
    let q = abs(p) - mid + r;
    return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

@fragment
fn sheet(in: Out) -> @location(0) vec4f {
    let p = in.p;
    let size = wash.card.zw;
    let c = soft(p / size);
    let amount = max(c.x, 1e-3);
    let ring = c.y / amount + 0.22 * noise(p / 70.0 + wash.more.x);
    let there = fwidth(c.x) + 0.02;
    let width = max(fwidth(ring), 1e-4);

    let n = floor(ring);
    let f = ring - n;
    let kind = vec2i(i32(n), i32(wash.more.x * 97.0));
    let duty = 0.12 + 0.42 * hash(kind);
    var line = smoothstep(0.0, width, f) * (1.0 - smoothstep(duty - width * 0.5, duty + width * 0.5, f));
    // (where two drops press against each other the rings would be finer than a pixel: paper stays between them)
    line *= 1.0 - smoothstep(0.22, 0.5, width);
    // Pigment gathers at a line's edges as it dries.
    let edge = pow(abs(2.0 * clamp(f / duty, 0.0, 1.0) - 1.0), 4.0);
    let wet = wash.levels.z;
    let tone = mix(0.62, 1.0, max(edge, wet * 0.8)) * (0.86 + 0.14 * hash(kind + 5));
    let inked = smoothstep(0.5 - there, 0.5 + there, c.x) * line * tone;

    let coloured = clamp(c.z / amount, 0.0, 1.0) * step(0.62, hash(kind + 11));
    var pigment = mix(wash.ink.rgb, wash.accent.rgb, coloured);
    pigment = mix(pigment, wash.alarm.rgb, clamp(c.w / amount, 0.0, 1.0));

    // Under words the ink stays at the strength they can be read on.
    let most = mix(wash.levels.y, wash.levels.x, textureSampleLevel(calm, smooth_, p / size, 0.0).x);

    // Kozo: long fibres in the sheet.
    let fibre = noise(vec2f(p.x * 0.05 + p.y * 0.021, p.y * 0.9 - p.x * 0.3)) + noise(p * 0.7) - 1.0;
    let paper = wash.paper.rgb * (1.0 + 0.012 * fibre);

    // The sheet's edge, or the ink's front while it still runs.
    let d = rounded(p - size * 0.5, size * 0.5, wash.region.z);
    let uneven = (folds(p / 60.0 + wash.more.x * 3.0) - 0.5) * wash.front.w;
    let front = distance(p, wash.front.xy) - wash.front.z + uneven;
    let cover = clamp(0.5 - max(d, front), 0.0, 1.0);
    let rim = smoothstep(-16.0, 0.0, front) * min(wash.front.w / 40.0, 1.0);

    var colour = mix(paper, pigment, inked * most);
    colour = mix(colour, mix(wash.ink.rgb, wash.accent.rgb, 0.45), rim * 0.62);
    colour = mix(colour, wash.ink.rgb, wash.region.w * smoothstep(-1.5, -0.5, d));
    return vec4f(colour, 1.0) * cover * wash.levels.w;
}

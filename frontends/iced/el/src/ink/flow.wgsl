// Stable fluids (Stam 1999) on one coarse grid. Lengths are the sheet's pixels.
//   flow: velocity (xy), pressure (z), divergence (w)
//   ink:  how much ink (x), its ring (y), its accent (z), its alarm (w); y, z and w times x
struct Drop {
    at: vec2f,
    core: f32,
    flux: f32, // px² a second
    base: f32,  // the number of its outermost ring
    rings: f32,
    out: f32,   // how much of it came out, 0 to 1
    reach: f32,
    accent: f32,
    alarm: f32,
    live: f32,
    pad: f32,
}
struct Turn {
    grid: vec2f,
    cell: f32,
    dt: f32,
    damp: f32,
    breath: f32,
    seed: f32,
    age: f32,
    from_to: vec4f,
    push: vec4f,
    drops: array<Drop, 4>,
}
@group(0) @binding(0) var<uniform> turn: Turn;
@group(0) @binding(1) var smooth_: sampler;
@group(0) @binding(2) var src: texture_2d<f32>;
@group(0) @binding(3) var flow: texture_2d<f32>;
@group(0) @binding(4) var dst: texture_storage_2d<rgba16float, write>;
@group(0) @binding(4) var stained: texture_storage_2d<rgba32float, write>;

fn place(id: vec3u) -> vec2f {
    return (vec2f(id.xy) + 0.5) * turn.cell;
}
fn uv(p: vec2f) -> vec2f {
    return p / (turn.grid * turn.cell);
}
fn cell_of(tex: texture_2d<f32>, id: vec3u, by: vec2i) -> vec4f {
    return textureLoad(tex, clamp(vec2i(id.xy) + by, vec2i(0), vec2i(turn.grid) - 1), 0);
}

// Where what is at `p` was before this turn: the water's own movement, then what the drops push aside. A drop moves every
// circle round it by the same area, so that part is exact however long the turn is.
fn flows(p: vec2f) -> vec2f {
    let there = p - textureSampleLevel(flow, smooth_, uv(p), 0.0).xy * turn.dt * 0.5;
    return p - textureSampleLevel(flow, smooth_, uv(there), 0.0).xy * turn.dt;
}
fn came(d: Drop) -> f32 {
    return d.flux * d.live * turn.dt / 3.1415927;
}
fn back(p: vec2f) -> vec2f {
    var q = flows(p);
    for (var i = 0; i < 4; i++) {
        let d = turn.drops[i];
        let r = q - d.at;
        let far = max(dot(r, r), 1e-3);
        q = d.at + r * sqrt(max(far - came(d), 0.0) / far);
    }
    return q;
}

@compute @workgroup_size(8, 8)
fn carry(@builtin(global_invocation_id) id: vec3u) {
    let p = place(id);
    let was = textureSampleLevel(src, smooth_, uv(back(p)), 0.0);
    var v = was.xy * turn.damp;
    // A breath over the water: a gust without divergence, from a noise that drifts.
    let q = p / 210.0 + vec2f(turn.seed * 7.3, turn.age * 0.35);
    let e = 0.05;
    let gust = vec2f(folds(q + vec2f(0.0, e)) - folds(q - vec2f(0.0, e)), folds(q - vec2f(e, 0.0)) - folds(q + vec2f(e, 0.0)));
    v += gust / (2.0 * e) * turn.breath * turn.dt;
    // The pointer, along the way it went.
    let along = turn.from_to.zw - turn.from_to.xy;
    let t = clamp(dot(p - turn.from_to.xy, along) / max(dot(along, along), 1e-3), 0.0, 1.0);
    let off = p - turn.from_to.xy - along * t;
    v = mix(v, turn.push.xy, turn.push.w * exp(-dot(off, off) / (turn.push.z * turn.push.z)));
    textureStore(dst, id.xy, vec4f(v, was.z, 0.0));
}

@compute @workgroup_size(8, 8)
fn diverge(@builtin(global_invocation_id) id: vec3u) {
    let c = cell_of(src, id, vec2i(0));
    let x = cell_of(src, id, vec2i(1, 0)).x - cell_of(src, id, vec2i(-1, 0)).x;
    let y = cell_of(src, id, vec2i(0, 1)).y - cell_of(src, id, vec2i(0, -1)).y;
    textureStore(dst, id.xy, vec4f(c.xyz, (x + y) * 0.5));
}

@compute @workgroup_size(8, 8)
fn relax(@builtin(global_invocation_id) id: vec3u) {
    let c = cell_of(src, id, vec2i(0));
    let sum = cell_of(src, id, vec2i(1, 0)).z + cell_of(src, id, vec2i(-1, 0)).z
        + cell_of(src, id, vec2i(0, 1)).z + cell_of(src, id, vec2i(0, -1)).z;
    textureStore(dst, id.xy, vec4f(c.xy, (sum - c.w) * 0.25, c.w));
}

@compute @workgroup_size(8, 8)
fn project(@builtin(global_invocation_id) id: vec3u) {
    let c = cell_of(src, id, vec2i(0));
    let x = cell_of(src, id, vec2i(1, 0)).z - cell_of(src, id, vec2i(-1, 0)).z;
    let y = cell_of(src, id, vec2i(0, 1)).z - cell_of(src, id, vec2i(0, -1)).z;
    textureStore(dst, id.xy, vec4f(c.xy - vec2f(x, y) * 0.5, c.z, 0.0));
}

// Catmull-Rom, held between its four nearest: a plain linear sample would wash the rings out within a second.
fn sharp(p: vec2f) -> vec4f {
    let at = p / turn.cell - 0.5;
    let i = vec2i(floor(at));
    let f = at - floor(at);
    let wx = weights(f.x);
    let wy = weights(f.y);
    var sum = vec4f(0.0);
    var low = vec4f(1e9);
    var high = vec4f(-1e9);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let c = textureLoad(src, clamp(i + vec2i(x, y) - 1, vec2i(0), vec2i(turn.grid) - 1), 0);
            sum += c * wx[x] * wy[y];
            if (x == 1 || x == 2) && (y == 1 || y == 2) {
                low = min(low, c);
                high = max(high, c);
            }
        }
    }
    return clamp(sum, low, high);
}
fn weights(f: f32) -> vec4f {
    return vec4f(
        f * (-0.5 + f * (1.0 - 0.5 * f)),
        1.0 + f * f * (-2.5 + 1.5 * f),
        f * (0.5 + f * (2.0 - 1.5 * f)),
        f * f * (-0.5 + 0.5 * f),
    );
}

@compute @workgroup_size(8, 8)
fn stain(@builtin(global_invocation_id) id: vec3u) {
    let p = place(id);
    var ink = sharp(back(p));
    let q = flows(p);
    for (var i = 0; i < 4; i++) {
        let d = turn.drops[i];
        let r = distance(q, d.at);
        // The core, and what left it in this turn.
        let fresh = sqrt(min(d.core * d.core + came(d), d.out * d.reach * d.reach));
        let in_ = (1.0 - smoothstep(fresh - turn.cell, fresh + turn.cell * 0.5, r)) * d.live;
        // Which ring this ink is of: evenly spaced ones when all of the drop is out. It is the same in every turn.
        let later = d.out - r * r / (d.reach * d.reach);
        let ring = d.base + d.rings * (1.0 - sqrt(1.0 - clamp(later, 0.0, 1.0)));
        ink = mix(ink, vec4f(1.0, ring, d.accent, d.alarm), in_);
    }
    textureStore(stained, id.xy, ink);
}

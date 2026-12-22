fn hash(p: vec2i) -> f32 {
    var h = (bitcast<u32>(p.x) * 0x27d4eb2du) ^ (bitcast<u32>(p.y) * 0x165667b1u);
    h = (h ^ (h >> 15u)) * 0x85ebca6bu;
    h = (h ^ (h >> 13u)) * 0xc2b2ae35u;
    return f32((h ^ (h >> 16u)) & 0xffffffu) / 16777215.0;
}

fn noise(p: vec2f) -> f32 {
    let i = vec2i(floor(p));
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(
        mix(hash(i), hash(i + vec2i(1, 0)), u.x),
        mix(hash(i + vec2i(0, 1)), hash(i + vec2i(1, 1)), u.x),
        u.y,
    );
}

fn folds(p: vec2f) -> f32 {
    return noise(p) * 0.6 + noise(p * 2.3 + 17.0) * 0.28 + noise(p * 5.1 + 41.0) * 0.12;
}

// Enlarges the picture, then applies the shadow, the glow, the grid, the lines and the picture settings.
// Light is computed in linear values.
//
// The numbers of `Look` come from `Enlarger::draw` in enlarger.rs: the order must stay the same in both places.
// The strengths (0.35, 0.15, 0.6, 0.75...) are choices of style. None is a measure of a real screen.
// Wiki: Video-Pipeline.

struct Look {
    // Of the picture, in its own pixels, then on the screen.
    size: vec2f,
    area: vec2f,
    // The lightest colour of the theme: what a screen shows between its pixels.
    paper: vec4f,
    grid: f32,
    brightness: f32,
    contrast: f32,
    saturation: f32,
    gamma: f32,
    warmth: f32,
    shadow: f32,
    lines: f32,
    glow: f32,
    curve: f32,
    // Pixels of the picture for one of the console, in each direction.
    detail: f32,
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var smooth_: sampler;
@group(0) @binding(2) var<uniform> look: Look;

struct Corner { @builtin(position) position: vec4f, @location(0) uv: vec2f }

// One triangle that covers the whole area.
@vertex fn corner(@builtin(vertex_index) i: u32) -> Corner {
    let uv = vec2f(f32(i & 1u) * 2.0, f32(i >> 1u) * 2.0);
    return Corner(vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0), uv);
}

fn encoded(light: vec3f) -> vec3f {
    let low = light * 12.92;
    let high = 1.055 * pow(light, vec3f(1.0 / 2.4)) - 0.055;
    return select(high, low, light <= vec3f(0.0031308));
}

fn luminance(light: vec3f) -> f32 {
    return dot(light, vec3f(0.2126, 0.7152, 0.0722));
}

// The picture at a place, with edges of this width.
fn sampled(place: vec2f, soft: vec2f) -> vec3f {
    let edge = floor(place + 0.5);
    let sharp = edge + clamp((place - edge) / soft, vec2f(-0.5), vec2f(0.5));
    return textureSampleLevel(picture, smooth_, sharp / look.size, 0.0).rgb;
}

@fragment fn pixel(in: Corner) -> @location(0) vec4f {
    let scale = look.area / look.size;
    var uv = in.uv;
    if look.curve > 0.0 {
        let centred = uv * 2.0 - 1.0;
        uv = (centred * (1.0 + 0.12 * look.curve * centred.yx * centred.yx) + 1.0) / 2.0;
        if any(uv < vec2f(0.0)) || any(uv > vec2f(1.0)) {
            return vec4f(0.0, 0.0, 0.0, 1.0);
        }
    }
    let place = uv * look.size;

    // Only the screen pixel on an edge is a mix of both sides. With a whole-number scale, there is none.
    var light = sampled(place, 1.0 / scale);

    if look.shadow > 0.0 {
        let above = sampled(place - 0.35 * look.detail, vec2f(0.3 * look.detail));
        let part = min(luminance(above) / max(luminance(light), 0.0001), 1.0);
        light *= mix(1.0, part, 0.5 * look.shadow);
    }

    if look.glow > 0.0 {
        var around = vec3f(0.0);
        for (var i = 0; i < 16; i++) {
            let angle = f32(i) * 0.785398;
            let far = select(1.0, 2.0, i >= 8) * look.detail;
            let near = (place + far * vec2f(cos(angle), sin(angle))) / look.size;
            around += textureSampleLevel(picture, smooth_, near, 0.0).rgb / 16.0;
        }
        light = max(light, mix(light, around, 0.15 * look.glow));
    }

    // Below three times the size, the lines would hide the picture.
    if look.grid > 0.0 && min(scale.x, scale.y) >= 3.0 {
        let thickness = max(1.0, floor(min(scale.x, scale.y) / 8.0));
        let inside = fract(place) * scale;
        if inside.x < thickness || inside.y < thickness {
            light = mix(light, look.paper.rgb, look.grid * 0.6);
        }
    }

    if look.lines > 0.0 && scale.y * look.detail >= 3.0 {
        let from_middle = abs(fract(place.y / look.detail) - 0.5) * 2.0;
        light *= (1.0 + 0.15 * look.lines) * (1.0 - 0.75 * look.lines * smoothstep(0.3, 1.0, from_middle));
    }

    light *= exp2(look.brightness);
    light = 0.18 * pow(light / 0.18, vec3f(exp2(look.contrast)));
    let grey = luminance(light);
    light = max(mix(vec3f(grey), light, 1.0 + look.saturation), vec3f(0.0));
    light = pow(light, vec3f(exp2(-look.gamma)));
    light *= vec3f(1.0 + 0.3 * look.warmth, 1.0, 1.0 - 0.3 * look.warmth);
    return vec4f(encoded(clamp(light, vec3f(0.0), vec3f(1.0))), 1.0);
}

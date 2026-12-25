struct Viewport {
    size: vec2<f32>,
    origin: vec2<f32>,
    scale: f32,
}

@group(0) @binding(0)
var<uniform> viewport: Viewport;

@group(1) @binding(0)
var t: texture_2d<f32>;
@group(1) @binding(1)
var s: sampler;

struct Vertex {
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
}

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
}

@vertex
fn vertex(vertex: Vertex) -> VertexOut {
    let pos = vertex.pos * viewport.scale + viewport.origin;
    let ndc = vec2<f32>(
        (pos.x / viewport.size.x) * 2.0 - 1.0,
        1.0 - (pos.y / viewport.size.y) * 2.0,
    );

    return VertexOut(
        vec4<f32>(ndc, 0.0, 1.0),
        vertex.uv,
        vertex.color,
    );
}

@fragment
fn fragment(vertex: VertexOut) -> @location(0) vec4<f32> {
    let base = textureSample(t, s, vertex.uv);
    let out = base * vertex.color;
    return vec4<f32>(out.rgb, out.a);
}

@fragment
fn main_menu_fragment(vertex: VertexOut) -> @location(0) vec4<f32> {
    let base = textureSample(t, s, vertex.uv);
    return vec4<f32>(mix(vertex.color.rgb, base.rgb, base.a), vertex.color.a);
}

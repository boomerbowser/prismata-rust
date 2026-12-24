//! Builds one small render pipeline per name, to find what a driver's compiler cannot take. One process for each,
//! because a driver that fails takes the process with it: `s05-probe <vulkan|gl> <name | file.wgsl entry-suffix>`.
const HEAD: &str = "
@group(0) @binding(0) var t: texture_2d<f32>; @group(0) @binding(1) var s: sampler; @group(0) @binding(2) var u: texture_2d<u32>;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { return vec4<f32>(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0); }
";
const PROBES: &[(&str, &str)] = &[
    ("direct-sample", "@fragment fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> { return textureSampleLevel(t, s, p.xy, 0.0); }"),
    ("direct-load", "@fragment fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> { return textureLoad(t, vec2<u32>(p.xy), 0); }"),
    ("argument-load", "fn f(a: texture_2d<f32>, p: vec2<f32>) -> vec4<f32> { return textureLoad(a, vec2<u32>(p), 0); } @fragment fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> { return f(t, p.xy); }"),
    ("argument-load-uint", "fn f(a: texture_2d<u32>, p: vec2<f32>) -> vec4<f32> { return vec4<f32>(textureLoad(a, vec2<u32>(p), 0)); } @fragment fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> { return f(u, p.xy); }"),
    ("argument-texture", "fn f(a: texture_2d<f32>, p: vec2<f32>) -> vec4<f32> { return textureSampleLevel(a, s, p, 0.0); } @fragment fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> { return f(t, p.xy); }"),
    ("argument-sampler", "fn f(b: sampler, p: vec2<f32>) -> vec4<f32> { return textureSampleLevel(t, b, p, 0.0); } @fragment fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> { return f(s, p.xy); }"),
    ("argument-both", "fn f(a: texture_2d<f32>, b: sampler, p: vec2<f32>) -> vec4<f32> { return textureSampleLevel(a, b, p, 0.0); } @fragment fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> { return f(t, s, p.xy); }"),
    ("argument-twice", "fn g(a: texture_2d<f32>, b: sampler, p: vec2<f32>) -> vec4<f32> { return textureSampleLevel(a, b, p, 0.0); } fn f(a: texture_2d<f32>, b: sampler, p: vec2<f32>) -> vec4<f32> { return g(a, b, p) + g(a, b, p * 2.0); } @fragment fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> { return f(t, s, p.xy); }"),
    ("round", "@fragment fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> { return round(p) / 4.0; }"),
];
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.is_empty() { for (n, _) in PROBES { println!("{n}"); } return; }
    let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
    d.backends = if a[0] == "gl" { wgpu::Backends::GL } else { wgpu::Backends::VULKAN }; d.flags = wgpu::InstanceFlags::empty();
    let i = wgpu::Instance::new(d);
    let ad = pollster::block_on(i.request_adapter(&wgpu::RequestAdapterOptions::default())).unwrap();
    let (dev, _q) = pollster::block_on(ad.request_device(&wgpu::DeviceDescriptor { required_limits: ad.limits(), ..Default::default() })).unwrap();
    let body = PROBES.iter().find(|p| p.0 == a[1]).unwrap().1;
    let m = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(format!("{HEAD}{body}").into()) });
    let _p = dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None, layout: None,
        vertex: wgpu::VertexState { module: &m, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())] }),
        primitive: Default::default(), depth_stencil: None, multisample: Default::default(), multiview_mask: None, cache: None,
    });
    println!("{} {}: compiled", a[0], a[1]);
}

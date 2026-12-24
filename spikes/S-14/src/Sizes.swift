import SwiftUI
#if !os(macOS)
import MetalKit
#endif

/// A sheet, a menu and a control at their real sizes, over a busier ground: does a system change its glass with size?
struct Sizes: View {
    static let panes: [(Kind, CGRect, Double)] = [(.frost, CGRect(x: 30, y: 40, width: 380, height: 560), 34), (.frost, CGRect(x: 450, y: 40, width: 240, height: 260), 34), (.resin, CGRect(x: 450, y: 340, width: 240, height: 44), 22), (.resin, CGRect(x: 450, y: 420, width: 380, height: 64), 32)]
    let mode: Mode; let fill: Fill
    struct Ground: View { let mode: Mode; var body: some View { if let g = arg("ground") { Color(.sRGB, white: g == "white" ? 1 : 0).frame(width: 1100, height: 720) } else { cells } }
        var cells: some View { VStack(spacing: 0) { ForEach(0..<4, id: \.self) { _ in HStack(spacing: 0) { ForEach(0..<5, id: \.self) { _ in CellContent(mode: mode) } } } } .frame(width: 1100, height: 720) } }
    var body: some View {
        let ground = KnownGround(Ground(mode: mode))
        ZStack(alignment: .topLeading) {
            Ground(mode: mode)
            ForEach(0..<Self.panes.count, id: \.self) { i in
                let (k, r, radius) = Self.panes[i]
                Group {
                    if case .system(let n) = fill { NativePane(name: n, kind: k, mode: mode, radius: radius) } else { KnownGlass(kind: k, mode: mode, ground: ground, radius: radius) }
                }.frame(width: r.width, height: r.height).offset(x: r.minX, y: r.minY)
            }
        }.coordinateSpace(.named("ground")).frame(width: 1100, height: 720, alignment: .topLeading).clipped()
    }
}

#if os(iOS)
/// The library's drawing in two GPU layers with a native pane between them, sliding as a drawer does. The upper layer draws
/// a bar that should touch the pane's left edge in every frame. `--together yes` presents it inside the pane's transaction.
final class Moving: UIView {
    let device = MTLCreateSystemDefaultDevice()!, metal = CAMetalLayer(), pane = UIVisualEffectView(effect: UIGlassEffect(style: .regular))
    lazy var queue = device.makeCommandQueue()!
    lazy var pipe: MTLRenderPipelineState = {
        let lib = try! device.makeLibrary(source: "#include <metal_stdlib>\nusing namespace metal; vertex float4 v(uint i [[vertex_id]], constant float4& r [[buffer(0)]]) { float2 p = float2(i & 1, i >> 1); return float4(mix(r.x, r.z, p.x), mix(r.y, r.w, p.y), 0, 1); } fragment float4 f() { return float4(1, 0, 1, 1); }", options: nil)
        let d = MTLRenderPipelineDescriptor(); d.vertexFunction = lib.makeFunction(name: "v"); d.fragmentFunction = lib.makeFunction(name: "f"); d.colorAttachments[0].pixelFormat = .bgra8Unorm
        return try! device.makeRenderPipelineState(descriptor: d)
    }()
    let together = arg("together") == "yes"; var t0 = 0.0, frames = 0
    override func didMoveToWindow() {
        backgroundColor = .white
        pane.contentView.backgroundColor = UIColor(red: 0, green: 0.8, blue: 0, alpha: 1); addSubview(pane)
        metal.device = device; metal.pixelFormat = .bgra8Unorm; metal.isOpaque = false; metal.contentsScale = 2; metal.presentsWithTransaction = together
        layer.addSublayer(metal); metal.zPosition = 1
        CADisplayLink(target: self, selector: #selector(tick)).add(to: .main, forMode: .common)
    }
    override func layoutSubviews() { metal.frame = bounds; metal.drawableSize = CGSize(width: bounds.width * 2, height: bounds.height * 2) }
    @objc func tick(_ l: CADisplayLink) {
        if t0 == 0 { t0 = l.targetTimestamp }
        let t = (l.targetTimestamp - t0).truncatingRemainder(dividingBy: 1.6), out = t > 0.8, s = out ? t - 0.8 : t
        let k = 1 - (1 + 12 * s) * exp(-12 * s), x = 200 + (out ? 1 - k : k) * 500                     // a critically damped slide
        CATransaction.begin(); CATransaction.setDisableActions(true)
        pane.frame = CGRect(x: x, y: 200, width: 300, height: 400)
        if let d = metal.nextDrawable(), let b = queue.makeCommandBuffer() {
            let p = MTLRenderPassDescriptor(); p.colorAttachments[0].texture = d.texture; p.colorAttachments[0].loadAction = .clear; p.colorAttachments[0].clearColor = MTLClearColor(red: 0, green: 0, blue: 0, alpha: 0)
            let e = b.makeRenderCommandEncoder(descriptor: p)!, w = bounds.width, h = bounds.height
            var r = SIMD4<Float>(Float((x - 20) / w * 2 - 1), Float(1 - 300 / h * 2), Float(x / w * 2 - 1), Float(1 - 500 / h * 2))
            e.setRenderPipelineState(pipe); e.setVertexBytes(&r, length: 16, index: 0); e.drawPrimitives(type: .triangleStrip, vertexStart: 0, vertexCount: 4); e.endEncoding()
            if together { b.commit(); b.waitUntilScheduled(); d.present() } else { b.present(d); b.commit() }
        }
        CATransaction.commit()
    }
}
struct Move: UIViewRepresentable { func makeUIView(context: Context) -> Moving { Moving() }; func updateUIView(_ v: Moving, context: Context) {} }
#endif

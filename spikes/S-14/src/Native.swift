// Spike S-14: a system's own material standing in for Frost or Resin, with as much of Prismata's paint over it as asked.
// Vendor names appear here because this is the evidence (ruling N-1). Throwaway.
import SwiftUI

func number(_ n: String, _ d: Double) -> Double { arg(n).flatMap(Double.init) ?? d }

/// `name` is `what:paint`. What: glass, clear, or one of the system's blurs. Paint: all, edge (no fill), none.
/// `--tint k` tints the glass with the recipe's own fill at k times its alpha; `--fillscale k` does the same to the paint.
struct NativePane: View {
    let name: String; let kind: Kind; let mode: Mode; let radius: Double
    var body: some View {
        let part = name.split(separator: ":").map(String.init), shape = RoundedRectangle(cornerRadius: radius, style: .circular)
        let layers = (kind == .frost ? mode.frost : mode.resin).layers
        return Group {
            switch part[0] {
            case "glass", "clear": Color.clear.glassEffect(glass(part[0]), in: shape)
            case "ultraThin": Rectangle().fill(.ultraThinMaterial).clipShape(shape)
            case "thin": Rectangle().fill(.thinMaterial).clipShape(shape)
            case "regular": Rectangle().fill(.regularMaterial).clipShape(shape)
            case "none": Color.clear
            default: other(part[0]).clipShape(shape)
            }
        }
        .overlay { if part[1] == "all" { PanePaint(kind: kind, mode: mode, radius: radius) } else if part[1] == "edge" { EdgePaint(kind: kind, mode: mode, radius: radius) } }
        .background { if part[1] != "none" { OuterLayers(layers: layers, radius: radius) } }
    }
    func glass(_ n: String) -> Glass {
        var g: Glass = n == "clear" ? .clear : .regular
        if let k = arg("tint").flatMap(Double.init) {
            let c = mode.colours[kind == .frost ? "frost-fill" : "resin-fill"]!
            g = g.tint(Color(.sRGB, red: c[0], green: c[1], blue: c[2], opacity: min(1, c[3] * k)))
        }
        return arg("interactive") != nil ? g.interactive() : g
    }
    @ViewBuilder func other(_ n: String) -> some View {
#if os(macOS)
        Effect(name: n)
#else
        Color.red
#endif
    }
}

/// Prismata's paint without its fill: sheen, inner light, rim, grain.
struct EdgePaint: View {
    let kind: Kind; let mode: Mode; let radius: Double
    var body: some View {
        let m = kind == .frost ? mode.frost : mode.resin, shape = RoundedRectangle(cornerRadius: radius, style: .circular)
        ZStack {
            if kind == .resin { GeometryReader { g in
                let e = ends(Values.shared.sheen.angle, g.size.width, g.size.height)
                shape.fill(LinearGradient(stops: Values.shared.sheen.stops.map { .init(color: .white.opacity($0[1]), location: $0[0]) }, startPoint: e.0, endPoint: e.1))
            } }
            InnerLayers(layers: m.layers, radius: radius)
            shape.strokeBorder(mode.colour("rim"), lineWidth: 1)
        }
    }
}

#if os(macOS)
struct Effect: NSViewRepresentable {
    let name: String
    func makeNSView(context: Context) -> NSVisualEffectView {
        let v = NSVisualEffectView(); v.blendingMode = .withinWindow; v.state = .active
        v.material = ["menu": .menu, "popover": .popover, "sidebar": .sidebar, "hud": .hudWindow, "sheet": .sheet, "header": .headerView, "under": .underWindowBackground, "content": .contentBackground][name] ?? .popover
        return v
    }
    func updateNSView(_ v: NSVisualEffectView, context: Context) {}
}
#endif

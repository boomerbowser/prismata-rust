import SwiftUI
import UniformTypeIdentifiers

// One picture per launch: simctl passes the arguments, and `run.py` takes the picture.
let args = CommandLine.arguments
func arg(_ n: String) -> String? { args.firstIndex(of: "--" + n).flatMap { $0 + 1 < args.count ? args[$0 + 1] : nil } }
func write(_ image: CGImage, _ path: String) {
    let d = CGImageDestinationCreateWithURL(URL(fileURLWithPath: path) as CFURL, UTType.png.identifier as CFString, 1, nil)!
    CGImageDestinationAddImage(d, image, nil); CGImageDestinationFinalize(d)
}
let night = arg("mode") == "dark"

struct Still: View {
    var body: some View {
        let mode = Values.shared.modes[night ? "dark" : "light"]!, f = arg("fill") ?? "own"
        let fill: Fill = f == "own" ? .known(bend: true, own: true) : f == "opaque" ? .opaque : .system(f)
        if arg("view") == "sizes" { Sizes(mode: mode, fill: fill) } else { BoardScene(mode: mode, fill: fill, grounds: BoardScene.grounds(mode, fill)).environment(\.colorScheme, night ? .dark : .light) }
    }
}
struct Root: View {
    @ViewBuilder var what: some View {
#if os(iOS)
        if arg("view") == "move" { Move() } else { Still() }
#else
        Still()
#endif
    }
    var body: some View {
        what.frame(maxWidth: .infinity, maxHeight: .infinity).background(Color(.sRGB, white: 0.5)).ignoresSafeArea().environment(\.colorScheme, night ? .dark : .light)
#if os(iOS)
            .statusBarHidden().persistentSystemOverlays(.hidden)
#endif
    }
}
#if os(macOS)
/// Behind every other window, never in front and never the active application (c65g4).
@main struct Main {
    @MainActor static func main() {
        if let out = arg("render") { let r = ImageRenderer(content: Still()); r.scale = 2; write(r.cgImage!, out); return }
        let app = NSApplication.shared; app.setActivationPolicy(.accessory)
        let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1376, height: 760), styleMask: [.borderless], backing: .buffered, defer: false)
        w.appearance = NSAppearance(named: night ? .darkAqua : .aqua); w.colorSpace = .sRGB; w.ignoresMouseEvents = true
        w.contentView = NSHostingView(rootView: Root()); w.orderBack(nil)
        print("window \(w.windowNumber)"); fflush(stdout)
        app.run()
    }
}
#else
@main struct S14: App { var body: some Scene { WindowGroup { Root().preferredColorScheme(night ? .dark : .light) } } }
#endif

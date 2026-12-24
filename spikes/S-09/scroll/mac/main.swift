// Spike S-09, scrolling on macOS: what NSScrollView does past its limit. The window is never put on screen and no event
// is posted: each one is handed to the view itself, so nothing on the Mac moves. Throwaway.
import AppKit
setvbuf(stdout, nil, _IOLBF, 0)
final class Page: NSView { override var isFlipped: Bool { true }; override class var isCompatibleWithResponsiveScrolling: Bool { false } }
// The newer path reads the Mac's own event queue; this asks for the one that takes what it is handed.
final class Scroll: NSScrollView { override class var isCompatibleWithResponsiveScrolling: Bool { false } }
let app = NSApplication.shared; app.setActivationPolicy(.prohibited)
let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 400, height: 800), styleMask: [.borderless], backing: .buffered, defer: false)
let scroll = Scroll(frame: window.contentView!.bounds)
scroll.documentView = Page(frame: NSRect(x: 0, y: 0, width: 400, height: 20000))
scroll.verticalScrollElasticity = .allowed; scroll.hasVerticalScroller = true
window.contentView!.addSubview(scroll)
func y() -> CGFloat { scroll.contentView.bounds.origin.y }
func send(_ dy: Double, phase: Int64, momentum: Int64 = 0) {
    let e = CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 1, wheel1: Int32(dy), wheel2: 0, wheel3: 0)!
    e.setIntegerValueField(.scrollWheelEventIsContinuous, value: 1)
    e.setDoubleValueField(.scrollWheelEventPointDeltaAxis1, value: dy)
    e.setIntegerValueField(CGEventField(rawValue: 99)!, value: phase)       // began 1, changed 2, ended 4
    e.setIntegerValueField(CGEventField(rawValue: 123)!, value: momentum)   // began 1, changed 2, ended 3
    e.timestamp = clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
    scroll.scrollWheel(with: NSEvent(cgEvent: e)!)
}
func wait(_ s: Double) { RunLoop.main.run(until: Date(timeIntervalSinceNow: s)) }
let t0 = CACurrentMediaTime()
func watch(_ s: Double, _ name: String) { let a = CACurrentMediaTime(); while CACurrentMediaTime() - a < s { wait(0.008); print(String(format: "%@ t=%.4f y=%.3f", name, CACurrentMediaTime() - a, y())) } }
print("height=\(scroll.contentView.bounds.height)")
send(10, phase: 1); var sum = 10.0; print("pull sum=\(sum) y=\(y())")
for _ in 0..<250 { wait(0.008); send(10, phase: 2); sum += 10; print("pull sum=\(sum) y=\(y())") }
wait(0.3); print("held y=\(y())")
send(0, phase: 4); watch(1.2, "back")
// A glide into the top: the system's inertia arrives as events that get smaller.
scroll.contentView.scroll(to: NSPoint(x: 0, y: 200)); scroll.reflectScrolledClipView(scroll.contentView)
wait(0.3); send(1, phase: 1); wait(0.008)
for _ in 0..<5 { send(20, phase: 2); wait(0.008) }
print("glide start y=\(y())"); send(0, phase: 4); send(20, phase: 0, momentum: 1)
var v = 20.0; let g0 = CACurrentMediaTime()
for _ in 0..<80 { wait(0.008); v *= 0.98; send(v, phase: 0, momentum: 2); print(String(format: "glide t=%.4f v=%.2f y=%.3f", CACurrentMediaTime() - g0, v, y())) }
send(0, phase: 0, momentum: 3); watch(0.6, "after")

// Spike S-09, scrolling on iOS: UIScrollView's own movement, written down frame by frame, for `fit.py` to hold the
// model against. Throwaway. Arguments: `top` starts at the top edge, `fast` uses the fast deceleration rate.
import UIKit

let args = CommandLine.arguments

final class Lines: UIView {
    override func draw(_ rect: CGRect) {
        UIColor.white.setFill(); UIRectFill(rect)
        for i in Int(rect.minY / 50)...Int(rect.maxY / 50) {
            ("\(i)" as NSString).draw(at: CGPoint(x: 20, y: CGFloat(i) * 50 + 14))
        }
    }
    override class var layerClass: AnyClass { CATiledLayer.self }
}

final class Host: UIViewController, UIScrollViewDelegate {
    let scroll = UIScrollView()
    var was = ""
    func say(_ s: String) { print(s); fflush(stdout) }
    override func viewDidLoad() {
        scroll.contentInsetAdjustmentBehavior = .never
        scroll.alwaysBounceVertical = true
        scroll.decelerationRate = args.contains("fast") ? .fast : .normal
        scroll.delegate = self
        view.addSubview(scroll)
        let l = CADisplayLink(target: self, selector: #selector(tick))
        l.preferredFrameRateRange = CAFrameRateRange(minimum: 60, maximum: 120, preferred: 120)
        l.add(to: .main, forMode: .common)
    }
    override func viewDidLayoutSubviews() {
        guard scroll.frame.isEmpty else { return }
        scroll.frame = view.bounds
        let c = Lines(frame: CGRect(x: 0, y: 0, width: view.bounds.width, height: 60000))
        scroll.addSubview(c); scroll.contentSize = c.bounds.size
        scroll.contentOffset.y = args.contains("top") ? 0 : 30000
        say("start height=\(view.bounds.height) rate=\(scroll.decelerationRate.rawValue)")
    }
    @objc func tick(_ l: CADisplayLink) {
        let p = scroll.isDragging ? "drag" : scroll.isDecelerating ? "slow" : "rest"
        let now = "\(p) y=\(scroll.contentOffset.y) finger=\(scroll.panGestureRecognizer.translation(in: view).y)"
        if now != was { say("t=\(l.timestamp) \(now)"); was = now }
    }
    func scrollViewWillEndDragging(_ s: UIScrollView, withVelocity v: CGPoint, targetContentOffset t: UnsafeMutablePointer<CGPoint>) {
        say("release y=\(s.contentOffset.y) v=\(v.y * 1000) target=\(t.pointee.y)")
    }
    func scrollViewDidEndDecelerating(_ s: UIScrollView) { say("still y=\(s.contentOffset.y)") }
}

final class Scene: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?
    func scene(_ s: UIScene, willConnectTo _: UISceneSession, options _: UIScene.ConnectionOptions) {
        window = UIWindow(windowScene: s as! UIWindowScene)
        window!.rootViewController = Host(); window!.makeKeyAndVisible()
    }
}

final class App: UIResponder, UIApplicationDelegate {
    func application(_: UIApplication, configurationForConnecting s: UISceneSession, options _: UIScene.ConnectionOptions) -> UISceneConfiguration {
        let c = UISceneConfiguration(name: nil, sessionRole: s.role)
        c.delegateClass = Scene.self
        return c
    }
}
UIApplicationMain(CommandLine.argc, CommandLine.unsafeArgv, nil, NSStringFromClass(App.self))
